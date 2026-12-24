//! 作業フォルダの中のファイル。

mod marks;
mod place;
mod tree;

pub use marks::{Mark, marks};
pub use tree::{Entry, Listing};

use std::{io, path::Path};

/// 途中の `String` は、作業フォルダから見たパス。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileError {
    /// 作業フォルダの外
    Outside(String),
    Missing(String),
    /// 読み書きの許可が無い
    Denied(String),
    Failed {
        path: String,
        /// 開発者向けの説明
        detail: String,
    },
}

impl FileError {
    fn new(path: &str, e: &io::Error) -> Self {
        match e.kind() {
            // 途中のフォルダが、ファイルに替わった
            io::ErrorKind::NotFound | io::ErrorKind::NotADirectory => Self::Missing(path.into()),
            io::ErrorKind::PermissionDenied => Self::Denied(path.into()),
            _ => Self::Failed { path: path.into(), detail: e.to_string() },
        }
    }
}

/// フォルダの中の 1 つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub name: String,
    /// リンクなら、指す先がフォルダか
    pub folder: bool,
    pub link: bool,
    /// git が無視している
    pub ignored: bool,
}

/// ディスクの読み書き。
pub trait Disk: Send + Sync {
    /// フォルダの中のもの。順は決まっていない。
    fn list(&self, folder: &Path) -> io::Result<Vec<Item>>;
    /// フォルダの中のものを、`most` 件だけ。`ignored` は調べない。読めなければ空。
    fn some(&self, folder: &Path, most: usize) -> Vec<Item>;
}

pub struct Files {
    disk: Box<dyn Disk>,
}

impl Files {
    pub fn new(disk: Box<dyn Disk>) -> Self {
        Self { disk }
    }
}
