//! 作業フォルダの中のファイルを、そのままの形で画面に見せる（`work://<タスク>/<パス>`。配るのは apps/desktop の work.rs）。

use std::path::{Path, PathBuf};

use adapter_files::part;
use files::{mime, range};
use kernel::{Message, TaskId};

use crate::{Core, documents::files_in};

/// 一度に渡す量。動画は、見る所だけを少しずつ頼んでくる
const CHUNK: u64 = 4 << 20;
/// 範囲を書かずに頼まれたとき（画像や PDF）は、全部を渡す。これより大きいものは渡さない
const WHOLE: u64 = 256 << 20;

/// ファイルの一部。
#[derive(Debug, PartialEq, Eq)]
pub struct Part {
    pub bytes: Vec<u8>,
    /// 何バイト目からか。全部なら None
    pub from: Option<u64>,
    /// ファイル全部の大きさ
    pub size: u64,
    pub mime: &'static str,
}

impl Core {
    /// `path` は URL のパス（`/` で始まる。外のファイルなら `//` で始まる）。見せてよいのは、作業フォルダの中のものと、そのタスクで開いているものだけ。
    /// `asked` は `Range` の中身。無いか、見せられなければ None。
    pub fn view_part(&self, task: TaskId, path: &str, asked: Option<&str>) -> Option<Part> {
        let path = path.strip_prefix('/')?;
        let file = self.viewable(task, path).ok()??;
        let size = file.metadata().ok()?.len();
        let whole = |(from, to): (u64, u64)| (Some(from), from, to.min(from + CHUNK));
        let (from, start, end) = match asked.and_then(|asked| range(asked, size)) {
            Some(asked) => whole(asked),
            None if size > WHOLE => return None,
            None => (None, 0, size),
        };
        let bytes = part(&file, start, end).map_err(|e| log::warn!("could not read {path}: {e}")).ok()?;
        Some(Part { bytes, from, size, mime: mime(path) })
    }

    /// 見せてよいファイルの、絶対パス。
    pub(crate) fn viewable(&self, task: TaskId, path: &str) -> Result<Option<PathBuf>, Message> {
        let root = self.work_folder(task)?;
        if let Ok(file) = self.files.within(&root, path) {
            return Ok(Some(file));
        }
        // 外のファイルと、外を指すリンクは、利用者が開いたものだけ
        let open = files_in(&self.layout(task)?).iter().any(|(_, file)| file.path == path);
        Ok(open.then(|| root.join(Path::new(path))))
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, os::unix::fs::symlink};

    use super::*;
    use crate::Place;

    #[test]
    fn only_files_of_the_task_and_open_ones_can_be_viewed() {
        let data = tempfile::tempdir().unwrap();
        let work = data.path().canonicalize().unwrap().join("work");
        fs::create_dir_all(work.join("src")).unwrap();
        let outside = work.with_file_name("secret.png");
        fs::write(&outside, "secret").unwrap();
        fs::write(work.join("src/a.png"), "0123456789").unwrap();
        symlink(&outside, work.join("link.png")).unwrap();
        let core = Core::open(data.path(), "/no/such/program".into(), "".into());
        let project = core.add_project(work.to_str().unwrap()).unwrap();
        let task = core.add_task(project.id, "a", None).unwrap().task.id;
        let view = |path: &str, asked: Option<&str>| {
            let Part { bytes, from, size, mime } = core.view_part(task, path, asked)?;
            Some((String::from_utf8(bytes).unwrap(), from, size, mime))
        };
        assert_eq!(view("/src/a.png", None), Some(("0123456789".into(), None, 10, "image/png")));
        assert_eq!(view("/src/a.png", Some("bytes=2-4")), Some(("234".into(), Some(2), 10, "image/png")));
        let absolute = format!("/{}", outside.display());
        for path in ["/none.png", "/../secret.png", "/src/../../secret.png", "/link.png", &absolute, "src/a.png", "/src", "/"] {
            assert_eq!(view(path, None), None, "{path}");
        }
        assert_eq!(core.view_part(TaskId(99), "/src/a.png", None), None);
        // 利用者が開いたものは、外にあっても見せる
        for path in ["link.png", outside.to_str().unwrap()] {
            core.show_file(task, path, Place::default(), false, true).unwrap();
        }
        assert_eq!(view("/link.png", None).unwrap().0, "secret");
        assert_eq!(view(&absolute, None).unwrap().0, "secret");
    }
}
