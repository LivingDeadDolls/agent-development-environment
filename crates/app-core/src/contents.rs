//! ZIP・EPUB・SQLite と、大きい文字のファイルの、中を見る。どれも読むだけで、取り出した中身をディスクに書かない。

use std::{
    fmt::Display,
    io,
    path::PathBuf,
    sync::{Arc, PoisonError},
};

use adapter_files::{
    ArchiveEntry, ArchiveError, DataRows, DataTable, Lines, Portion, chapters, entries, entry, rows, tables,
};
use files::FileError;
use kernel::{Message, TaskId};
use serde::Serialize;

use crate::{Core, errors::file_error, phrases};

/// ZIP と、その中のパスの間（`docs/a.zip!/b/c.txt`）。画面の側は ui/src/domain/view.ts の within。
pub(crate) const WITHIN: &str = "!/";
/// 行の場所を覚えておく、大きいファイルの数
const LONG: usize = 4;

/// ZIP の中のもの。
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Archive {
    pub entries: Vec<ArchiveEntry>,
    /// 一覧に入れきれなかった数
    pub more: usize,
}

/// 見せる中身。
pub(crate) enum Content {
    File(PathBuf),
    /// ZIP の中のもの
    Inside(Vec<u8>),
}

impl Core {
    /// `docs/a.zip!/b/c.txt` のように、ZIP の中を指していれば、ZIP のパスと、本当の場所と、中のパス。
    pub(crate) fn packed<'a>(&self, task: TaskId, path: &'a str) -> Option<(&'a str, PathBuf, &'a str)> {
        let (outer, name) = path.split_once(WITHIN)?;
        let file = self.viewable(task, outer).ok().filter(|file| file.is_file())?;
        Some((outer, file, name))
    }

    pub(crate) fn view_content(&self, task: TaskId, path: &str) -> Result<Content, Message> {
        let Some((_, file, name)) = self.packed(task, path) else {
            return self.viewable(task, path).map(Content::File);
        };
        let password = self.passwords.lock().unwrap_or_else(PoisonError::into_inner).get(&file).cloned();
        entry(&file, name, password.as_deref()).map(Content::Inside).map_err(|e| archive_error(e, path))
    }

    /// ZIP の中のものの一覧。
    pub fn archive(&self, task: TaskId, path: &str) -> Result<Archive, Message> {
        let (entries, more) = entries(&self.viewable(task, path)?).map_err(|e| archive_error(e, path))?;
        Ok(Archive { entries, more })
    }

    /// パスワードの付いた ZIP の中を、見られるようにする。`name` は、合っているかを確かめるもの。
    /// 合っていれば、アプリを終えるまで覚える（ディスクには書かない）。
    pub fn unlock_archive(&self, task: TaskId, path: &str, name: &str, password: &str) -> Result<(), Message> {
        let file = self.viewable(task, path)?;
        entry(&file, name, Some(password)).map_err(|e| archive_error(e, path))?;
        self.passwords.lock().unwrap_or_else(PoisonError::into_inner).insert(file, password.into());
        Ok(())
    }

    /// EPUB の章（読む順。中のパス）。
    pub fn book(&self, task: TaskId, path: &str) -> Result<Vec<String>, Message> {
        chapters(&self.viewable(task, path)?).map_err(|e| archive_error(e, path))
    }

    /// SQLite の表とビュー。
    pub fn database(&self, task: TaskId, path: &str) -> Result<Vec<DataTable>, Message> {
        tables(&self.viewable(task, path)?).map_err(|e| database_error(e, path))
    }

    /// SQLite の表の、`from`（0 から）からの行。
    pub fn database_rows(
        &self,
        task: TaskId,
        path: &str,
        table: &str,
        from: usize,
        count: usize,
    ) -> Result<DataRows, Message> {
        rows(&self.viewable(task, path)?, table, from, count).map_err(|e| database_error(e, path))
    }

    /// 大きい文字のファイルの、`from`（0 から）からの行。初めての 1 回だけ、全体を読んで行を数える。
    pub fn long_lines(&self, task: TaskId, path: &str, from: usize, count: usize) -> Result<Portion, Message> {
        let failed = |e: io::Error| match e.kind() {
            io::ErrorKind::InvalidData => phrases::file_binary(),
            _ => file_error(FileError::new(path, &e)),
        };
        let file = self.viewable(task, path)?;
        let long = || self.long.lock().unwrap_or_else(PoisonError::into_inner);
        let known = long().iter().find(|lines| lines.fresh(&file)).cloned();
        let lines = if let Some(lines) = known {
            lines
        } else {
            // 数えるのには時間がかかる。ほかのファイルを待たせない
            let lines = Arc::new(Lines::open(&file).map_err(failed)?);
            let mut long = long();
            long.retain(|one| one.file != file);
            if long.len() == LONG {
                long.remove(0);
            }
            long.push(lines.clone());
            lines
        };
        lines.read(from, count).map_err(failed)
    }
}

fn archive_error(e: ArchiveError, path: &str) -> Message {
    match e {
        ArchiveError::Password => phrases::error_view_password(),
        ArchiveError::Large => phrases::error_view_large(),
        ArchiveError::Missing => file_error(FileError::Missing(path.into())),
        ArchiveError::Broken(detail) => {
            log::warn!("could not read {path}: {detail}");
            phrases::error_view_archive()
        }
    }
}

fn database_error(e: impl Display, path: &str) -> Message {
    log::warn!("could not read {path}: {e}");
    phrases::error_view_database()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::views::tests::opened;

    #[test]
    fn what_is_inside_is_read_only_through_files_of_the_task() {
        let (_data, core, task, work) = opened();
        fs::write(work.join("long.log"), "1 行目\n2 行目\n").unwrap();
        fs::write(work.join("binary"), [0, 1]).unwrap();
        fs::write(work.with_file_name("secret.log"), "secret").unwrap();
        // 名前に ! の付いたフォルダは、ZIP ではない
        fs::create_dir(work.join("a!")).unwrap();
        fs::write(work.join("a!/b.txt"), "b").unwrap();
        assert_eq!(core.view_bytes(task, "a!/b.txt").unwrap(), b"b");
        assert_eq!(core.read_file(task, "a!/b.txt").unwrap().locked, None);
        let read = core.long_lines(task, "long.log", 1, 9).unwrap();
        assert_eq!((read.lines, read.count), (vec!["2 行目".to_owned()], 2));
        // 書き換えられたら、数え直す
        fs::write(work.join("long.log"), "new\n").unwrap();
        assert_eq!(core.long_lines(task, "long.log", 0, 9).unwrap().lines, ["new"]);
        let key = |e: Message| e.key;
        assert_eq!(core.long_lines(task, "binary", 0, 9).map_err(key), Err("file-binary".into()));
        assert_eq!(core.long_lines(task, "../secret.log", 0, 9).map_err(key), Err("error-file-outside".into()));
        assert_eq!(core.archive(task, "long.log").map_err(key), Err("error-view-archive".into()));
        assert_eq!(core.book(task, "long.log").map_err(key), Err("error-view-archive".into()));
        assert_eq!(core.database(task, "long.log").map_err(key), Err("error-view-database".into()));
        assert_eq!(core.view_bytes(task, "long.log!/a").map_err(key), Err("error-view-archive".into()));
    }
}
