//! 作業フォルダの中のファイルを、本物のディスクで読み書きする。

mod changes;
mod disk;
mod finder;
mod names;
mod search;
#[cfg(test)]
mod tests;
mod watch;

pub use changes::changes;
pub use finder::Finder;
pub use search::SearchError;
pub use watch::{Watch, watch};

use std::{
    collections::HashSet,
    ffi::OsString,
    fs::{DirEntry, read_dir},
    io,
    path::Path,
};

use files::{Folders, Item};
use ignore::WalkBuilder;

pub struct LocalDisk;

impl Folders for LocalDisk {
    fn list(&self, folder: &Path) -> io::Result<Vec<Item>> {
        let kept = kept(folder);
        let ignored = |entry: &DirEntry| !kept.contains(&entry.file_name());
        // 読んでいる間に消えたものは、無かったことにする
        Ok(read_dir(folder)?.flatten().map(|entry| item(&entry, ignored(&entry))).collect())
    }

    fn only_folder(&self, folder: &Path, hidden: &[&str]) -> Option<Item> {
        // ホームのすぐ下は、読むだけで、macOS が利用者に許可を尋ねるものがある（書類・デスクトップなど）
        if folder.parent().is_some_and(|above| std::env::home_dir().is_some_and(|home| above == home)) {
            return None;
        }
        // 大きなフォルダを全部読まない。つなげるときだけ、無視の規則も調べる。
        let visible = |entry: &DirEntry| !hidden.contains(&entry.file_name().to_string_lossy().as_ref());
        let mut children = read_dir(folder).ok()?.flatten().filter(visible);
        let only = children.next()?;
        if children.next().is_some() || !only.file_type().ok()?.is_dir() {
            return None;
        }
        Some(item(&only, !kept(folder).contains(&only.file_name())))
    }
}

fn item(entry: &DirEntry, ignored: bool) -> Item {
    let kind = entry.file_type().ok();
    let link = kind.is_some_and(|kind| kind.is_symlink());
    let folder = if link { entry.path().is_dir() } else { kind.is_some_and(|kind| kind.is_dir()) };
    Item { name: entry.file_name().to_string_lossy().into_owned(), folder, link, ignored }
}

/// フォルダの中のもののうち、git が無視していないもの。git で管理していなければ、全部。
fn kept(folder: &Path) -> HashSet<OsString> {
    // hidden: 名前が . で始まるものも。ignore: ripgrep だけの .ignore は、git とは関係が無い
    let walk = WalkBuilder::new(folder).max_depth(Some(1)).hidden(false).ignore(false).build();
    walk.flatten().filter(|entry| entry.depth() == 1).map(|entry| entry.file_name().to_owned()).collect()
}

#[cfg(test)]
mod folders {
    use std::{fs, os::unix::fs::symlink};

    use super::*;

    #[test]
    fn ignore_rules_apply_to_joined_folders_and_children_named_like_their_parent() {
        let place = tempfile::tempdir().unwrap();
        let root = place.path().join("web");
        for folder in [".git", "web", "pkg/cache/files", "src/lib/files"] {
            fs::create_dir_all(root.join(folder)).unwrap();
        }
        fs::write(root.join(".gitignore"), "/web/\n/pkg/cache/").unwrap();
        let entries = files::listing(&LocalDisk, &root, "").unwrap().entries;
        let ignored = |path: &str| entries.iter().find(|e| e.path == path).unwrap().ignored;
        assert!(ignored("pkg/cache/files"));
        assert!(!ignored("src/lib/files"));
        assert!(ignored("web"));
    }

    #[test]
    fn what_is_in_a_folder_is_told_with_links_and_what_git_ignores() {
        let root = tempfile::tempdir().unwrap();
        let at = |name: &str| root.path().join(name);
        fs::create_dir_all(at("src/deep")).unwrap();
        fs::create_dir(at("target")).unwrap();
        for name in ["改行\nの名前", ".env", "a.log", "src/b.log", "src/keep.log", ".ignored-by-rg"] {
            fs::write(at(name), "").unwrap();
        }
        fs::write(at(".ignore"), ".ignored-by-rg").unwrap();
        symlink(at("src"), at("to-folder")).unwrap();
        symlink(at("none"), at("broken")).unwrap();
        let show = |folder: &str| {
            let mark = |item: Item| {
                let marks = [(item.folder, "/"), (item.link, "→"), (item.ignored, "-")];
                item.name + &marks.iter().filter(|(on, _)| *on).map(|(_, mark)| *mark).collect::<String>()
            };
            let mut all: Vec<_> = LocalDisk.list(&at(folder)).unwrap().into_iter().map(mark).collect();
            all.sort();
            all
        };
        let expected =
            [".env", ".ignore", ".ignored-by-rg", "a.log", "broken→", "src/", "target/", "to-folder/→", "改行\nの名前"];
        assert_eq!(show(""), expected, "git で管理していない");

        // git init の代わり。無視の規則は、上のフォルダのものも効く
        fs::create_dir(at(".git")).unwrap();
        fs::write(at(".gitignore"), "*.log\n/target\n!keep.log\n.env").unwrap();
        let expected = [
            ".env-",
            ".git/",
            ".gitignore",
            ".ignore",
            ".ignored-by-rg",
            "a.log-",
            "broken→",
            "src/",
            "target/-",
            "to-folder/→",
            "改行\nの名前",
        ];
        assert_eq!(show(""), expected);
        assert_eq!(show("src"), ["b.log-", "deep/", "keep.log"]);
        assert_eq!(LocalDisk.list(&at("none")).unwrap_err().kind(), io::ErrorKind::NotFound);
        assert_eq!(LocalDisk.only_folder(&at("src"), &[]), None);
        assert_eq!(LocalDisk.only_folder(&at("none"), &[]), None);
    }
}
