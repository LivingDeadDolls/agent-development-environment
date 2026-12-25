//! 作業フォルダの中のファイル。

mod blame;
mod change;
mod document;
mod draft;
mod marks;
mod names;
mod place;
mod search;
mod serve;
mod symbols;
mod text;
mod tree;

pub use blame::Blame;
pub use change::Moved;
pub use document::{Document, Locked};
pub use draft::{Draft, Drafts, Recents};
pub use marks::{Mark, marks};
pub use names::{Found, FoundFiles, FoundSymbol, Name, find};
pub use search::{Hit, Hits, Query, Searched, cut, globs};
pub use serve::{mime, range, viewable};
pub use symbols::{Symbol, SymbolKind, has_symbols, symbols};
pub use text::{Coding, Format, decode, plain};
pub use tree::{Entry, Folders, Item, Listing, listing};

use std::{
    io,
    path::{Path, PathBuf},
    sync::Mutex,
};

use change::Undo;

/// 途中の `String` は、呼んだときに渡されたパス（たいていは、作業フォルダから見たもの）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileError {
    /// 作業フォルダの外
    Outside(String),
    Missing(String),
    /// 読み書きの許可が無い
    Denied(String),
    /// 同じ名前のものが、もうある
    Taken(String),
    /// 読んだ後に、外で書き換えられた
    Changed(String),
    /// 作った後に、中身が入った
    Used(String),
    /// 元の文字コードに無い文字がある
    Unwritable {
        letter: char,
        encoding: String,
    },
    Full,
    Failed {
        path: String,
        /// 開発者向けの説明
        detail: String,
    },
}

impl FileError {
    pub fn new(path: &str, e: &io::Error) -> Self {
        match e.kind() {
            // 途中のフォルダが、ファイルに替わった
            io::ErrorKind::NotFound | io::ErrorKind::NotADirectory => Self::Missing(path.into()),
            io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem => Self::Denied(path.into()),
            io::ErrorKind::AlreadyExists => Self::Taken(path.into()),
            io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => Self::Full,
            _ => Self::Failed { path: path.into(), detail: e.to_string() },
        }
    }
}

/// ファイル 1 つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contents {
    /// 頼まれた大きさを超えていれば None
    pub bytes: Option<Vec<u8>>,
    pub size: u64,
    pub writable: bool,
}

/// ディスクの読み書き。リンクは、書いてあるときだけたどる。
pub trait Disk: Send + Sync {
    /// リンクを全部たどった、本当の場所。
    fn real(&self, path: &Path) -> io::Result<PathBuf>;
    /// 中身を読む（リンクはたどる）。ふつうのファイルでないもの（パイプなど）は、読まずに失敗。
    fn read(&self, file: &Path, most: u64) -> io::Result<Contents>;
    /// あるファイルの中身を入れ替える。途中で失敗しても、前の中身が残る。権限・拡張属性・作った日は変えない。
    fn replace(&self, file: &Path, bytes: &[u8]) -> io::Result<()>;
    /// 新しいファイルを作る。もうあれば失敗（AlreadyExists）。途中のフォルダも作る。
    fn create(&self, file: &Path, bytes: &[u8]) -> io::Result<()>;
    /// 新しいフォルダを作る。もうあれば失敗（AlreadyExists）。途中のフォルダも作る。
    fn create_folder(&self, folder: &Path) -> io::Result<()>;
    /// 名前か場所を変える。`to` がもうあれば失敗（AlreadyExists）。
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()>;
    /// 中身ごと写す。`to` がもうあれば失敗（AlreadyExists）。
    fn copy(&self, from: &Path, to: &Path) -> io::Result<()>;
    /// `made`（作った空のもの）が空のままで、`top` までの途中のフォルダにも、ほかに何も入っていないか。
    fn unused(&self, top: &Path, made: &Path) -> bool;
    /// ごみ箱に入れ、その中での場所を返す。
    fn trash(&self, path: &Path) -> io::Result<PathBuf>;
}

pub struct Files {
    disk: Box<dyn Disk>,
    /// 外で変わっていないかを確かめてから、書き終えるまで持つ
    saving: Mutex<()>,
    /// 元に戻せる操作（作業フォルダと、戻し方）。新しいものが後ろ
    done: Mutex<Vec<(PathBuf, Undo)>>,
}

impl Files {
    pub fn new(disk: Box<dyn Disk>) -> Self {
        Self { disk, saving: Mutex::default(), done: Mutex::default() }
    }
}
