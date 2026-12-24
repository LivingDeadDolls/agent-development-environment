//! ファイルの木の、フォルダ 1 つ分。

use std::path::Path;

use serde::Serialize;

use crate::{
    FileError, Files, Item,
    place::{below, inside},
};

/// 見せないもの。git の中身と、macOS が置く表示の設定
const HIDDEN: &[&str] = &[".git", ".DS_Store"];
/// 1 つのフォルダで返す数。`node_modules` のような所でも、画面が固まらないように
const MOST: usize = 5000;
/// 中のフォルダがこれより多ければ、つなげて 1 行にできるかは調べない（1 つずつ開くので遅い）
const CHAINED: usize = 1000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Entry {
    pub path: String,
    /// 出す名前。中身がフォルダ 1 つだけのフォルダは、その先とつなげる（`src/main/java`）
    pub name: String,
    pub folder: bool,
    pub link: bool,
    pub ignored: bool,
}

/// フォルダ 1 つの中身。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Listing {
    pub entries: Vec<Entry>,
    /// 多すぎて、入れなかった数
    pub more: usize,
}

impl Files {
    /// `folder` の中のもの。空なら、作業フォルダそのもの。
    pub fn list(&self, root: &Path, folder: &str) -> Result<Listing, FileError> {
        let at = inside(root, folder)?;
        let mut items = self.disk.list(&at).map_err(|e| FileError::new(folder, &e))?;
        items.retain(|item| !HIDDEN.contains(&item.name.as_str()));
        let more = items.len().saturating_sub(MOST);
        if more > 0 {
            // 読むたびに、違うものが残らないように
            items.sort_by(|a, b| (!a.folder, &a.name).cmp(&(!b.folder, &b.name)));
            items.truncate(MOST);
        }
        let chained = items.iter().filter(|item| item.folder).count() <= CHAINED;
        let entry = |item: Item| {
            let name = if chained && item.folder && !item.link { self.chain(&at, item.name) } else { item.name };
            Entry { path: below(folder, &name), name, folder: item.folder, link: item.link, ignored: item.ignored }
        };
        Ok(Listing { entries: items.into_iter().map(entry).collect(), more })
    }

    /// 中身がフォルダ 1 つだけなら、その先の名前をつなげる。
    fn chain(&self, at: &Path, mut name: String) -> String {
        loop {
            // 見せないものがあっても、もう 1 つあるかまで分かる数
            let mut inside = self.disk.some(&at.join(&name), HIDDEN.len() + 2);
            inside.retain(|item| !HIDDEN.contains(&item.name.as_str()));
            match &inside[..] {
                [only] if only.folder && !only.link => name = below(&name, &only.name),
                _ => return name,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{collections::BTreeSet, io};

    use super::*;
    use crate::Disk;

    /// ファイルの絶対パスを並べたもの。`→` で終わる名前は、フォルダへのリンク。
    struct Paper(Vec<String>);

    impl Disk for Paper {
        fn list(&self, folder: &Path) -> io::Result<Vec<Item>> {
            let under = format!("{}/", folder.display().to_string().trim_end_matches('/'));
            let names: BTreeSet<_> = self.0.iter().filter_map(|path| path.strip_prefix(&under)).collect();
            if names.is_empty() {
                return Err(io::ErrorKind::NotFound.into());
            }
            let first =
                |path: &str| path.split_once('/').map_or((path.to_owned(), false), |(name, _)| (name.into(), true));
            let items: BTreeSet<_> = names.into_iter().map(first).collect();
            Ok(items
                .into_iter()
                .map(|(name, folder)| {
                    let link = name.ends_with('→');
                    Item { folder: folder || link, link, ignored: name == "target", name }
                })
                .collect())
        }
        fn some(&self, folder: &Path, most: usize) -> Vec<Item> {
            self.list(folder).unwrap_or_default().into_iter().take(most).collect()
        }
    }

    fn files(paths: &[&str]) -> Files {
        Files::new(Box::new(Paper(paths.iter().map(|path| format!("/w/{path}")).collect())))
    }

    fn names(files: &Files, folder: &str) -> Vec<String> {
        let shown = |e: Entry| format!("{} {}{}", e.name, e.path, if e.ignored { " -" } else { "" });
        files.list(Path::new("/w"), folder).unwrap().entries.into_iter().map(shown).collect()
    }

    #[test]
    fn a_folder_that_only_holds_a_folder_is_joined_with_it() {
        let files = files(&[
            ".DS_Store",
            ".git/HEAD",
            "a.rs",
            "src/main/.DS_Store",
            "src/main/java/A.java",
            "src/main/java/b/B.java",
            "one/link→",
            "inner/.git/HEAD",
            "target/debug/x",
        ]);
        let all = ["a.rs a.rs", "inner inner", "one one", "src/main/java src/main/java", "target/debug target/debug -"];
        assert_eq!(names(&files, ""), all);
        assert_eq!(names(&files, "src/main/java"), ["A.java src/main/java/A.java", "b src/main/java/b"]);
        assert_eq!(names(&files, "src"), ["main/java src/main/java"], "途中のフォルダも読める");
        assert_eq!(files.list(Path::new("/w"), "none"), Err(FileError::Missing("none".into())));
        assert_eq!(files.list(Path::new("/w"), "../x"), Err(FileError::Outside("../x".into())));
    }

    #[test]
    fn a_huge_folder_is_cut_and_the_rest_is_counted() {
        let paths: Vec<_> = (0..MOST + 7).map(|n| format!("m/{n:05}")).chain(["m/z/a".into()]).collect();
        let files = files(&paths.iter().map(String::as_str).collect::<Vec<_>>());
        let Listing { entries, more } = files.list(Path::new("/w"), "m").unwrap();
        assert_eq!((entries.len(), more), (MOST, 8));
        assert_eq!([&entries[0].name, &entries[1].name], ["z", "00000"], "フォルダは残す");
    }
}
