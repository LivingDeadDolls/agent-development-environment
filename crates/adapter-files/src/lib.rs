//! 作業フォルダの中のファイルを、本物のディスクで読み書きする。

mod archive;
mod blame;
mod changes;
mod database;
mod disk;
mod finder;
mod lines;
mod names;
mod search;
#[cfg(test)]
mod tests;
mod tidy;
mod watch;

pub use archive::{ArchiveEntry, ArchiveError, chapters, entries, entry};
pub use blame::blame;
pub use changes::changes;
pub use database::{DataRows, DataTable, rows, tables};
pub use finder::Finder;
pub use lines::{Lines, Portion};
pub use search::SearchError;
pub use tidy::{formatter, tidy};
pub use watch::{Watch, watch};

use std::{
    collections::HashSet,
    ffi::OsString,
    fs::{DirEntry, File, read_dir},
    io::{self, Read, Seek, SeekFrom},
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

    fn some(&self, folder: &Path, most: usize) -> Vec<Item> {
        // ホームのすぐ下は、読むだけで、macOS が利用者に許可を尋ねるものがある（書類・デスクトップなど）
        if folder.parent().is_some_and(|above| std::env::home_dir().is_some_and(|home| above == home)) {
            return vec![];
        }
        let all = read_dir(folder).into_iter().flatten().flatten();
        all.take(most).map(|entry| item(&entry, false)).collect()
    }
}

/// ファイルの一部（始まりと、終わりの次。バイトの番号）。
pub fn part(file: &Path, from: u64, to: u64) -> io::Result<Vec<u8>> {
    let mut file = File::open(file)?;
    file.seek(SeekFrom::Start(from))?;
    let mut bytes = vec![];
    file.take(to.saturating_sub(from)).read_to_end(&mut bytes)?;
    Ok(bytes)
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
    walk.flatten().map(|entry| entry.file_name().to_owned()).collect()
}

#[cfg(test)]
mod folders {
    use std::{fs, os::unix::fs::symlink};

    use super::*;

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
        assert_eq!(LocalDisk.some(&at("src"), 2).len(), 2);
        assert_eq!(LocalDisk.some(&at("none"), 2), []);
    }
}
