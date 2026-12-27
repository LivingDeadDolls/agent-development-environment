//! タスクの作業フォルダの中のファイル。

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::PoisonError,
};

use adapter_files::{LocalDisk, Watch, changes, watch};
use files::{FileError, Listing, Mark, Moved, listing, marks};
use kernel::{Arg, Message, TaskId};
use serde_json::json;

use crate::{
    Core,
    control::quote,
    errors::{file_error, open_error, task_error},
    phrases,
};

/// 設定の `general.editor` に書く、既定のアプリ。
pub(crate) const DEFAULT_APP: &str = "default";

#[derive(Default)]
pub(crate) struct Watching {
    /// 開始と停止のうち、いちばん新しい番号。開始より先に停止が届いても覚えておく。
    latest: Option<u64>,
    active: Option<(u64, Watch)>,
}

impl Core {
    pub fn work_folder(&self, task: TaskId) -> Result<PathBuf, Message> {
        self.tasks()?.folder(task).map(PathBuf::from).map_err(task_error)
    }

    /// 画面に出す、作業フォルダの場所。ホームは「~」にする。
    pub fn work_place(&self, task: TaskId) -> Result<String, Message> {
        Ok(short(&self.work_folder(task)?, std::env::home_dir().as_deref()))
    }

    /// それぞれのフォルダ（作業フォルダから見たパス。空なら作業フォルダそのもの）の中身。もう無いか、読めないフォルダは None。
    pub fn list_files(&self, task: TaskId, folders: &[String]) -> Result<Vec<Option<Listing>>, Message> {
        let root = self.work_folder(task)?;
        let one = |folder: &String| match listing(&LocalDisk, &root, folder) {
            Ok(listing) => Ok(Some(listing)),
            Err(FileError::Missing(_)) if folder.is_empty() => {
                Err(phrases::error_project_folder_missing(Arg::Text(root.display().to_string())))
            }
            Err(e) if folder.is_empty() => Err(file_error(e)),
            Err(_) => Ok(None),
        };
        folders.iter().map(one).collect()
    }

    /// git から見て変わったファイルと、それが入っているフォルダの印。
    pub fn file_marks(&self, task: TaskId) -> Result<BTreeMap<String, Mark>, Message> {
        Ok(marks(changes(&self.work_folder(task)?)))
    }

    /// 作業フォルダの中で変わったもののパスを、`tell` に渡し続ける（多すぎれば None、git の状態は `.git`）。
    /// 見張るのは、画面に出ている 1 つだけ。`id` は頼む順に増やし、やめるときに同じ番号を渡す。
    pub fn watch_files(
        &self,
        id: u64,
        task: TaskId,
        tell: impl Fn(Option<Vec<String>>) + Send + 'static,
    ) -> Result<(), Message> {
        // 見張れなくても、読み直せば使える。つながらないフォルダでは長く待つので、鍵を持たずに行う
        let new = watch(&self.work_folder(task)?, tell).map_err(|e| log::warn!("could not watch files: {e}"));
        let mut watching = self.watching.lock().unwrap_or_else(PoisonError::into_inner);
        if watching.latest.is_none_or(|latest| latest < id) {
            watching.latest = Some(id);
            watching.active = new.ok().map(|watch| (id, watch));
        }
        Ok(())
    }

    /// この番号の見張りだけをやめる。頼みは、順に届くとは限らない。
    pub fn unwatch_files(&self, id: u64) {
        let mut watching = self.watching.lock().unwrap_or_else(PoisonError::into_inner);
        watching.latest = watching.latest.max(Some(id));
        watching.active = watching.active.take().filter(|(watched, _)| *watched != id);
    }

    /// 空のファイルかフォルダを作る。
    pub fn create_file(&self, task: TaskId, path: &str, folder: bool) -> Result<(), Message> {
        self.files.create(&self.work_folder(task)?, path, folder).map_err(file_error)
    }

    /// 名前か場所を変える。見せているタブも付いてくる。
    pub fn rename_file(&self, task: TaskId, from: &str, to: &str) -> Result<(), Message> {
        self.files.rename(&self.work_folder(task)?, from, to).map_err(file_error)?;
        self.follow(task, &[(from.into(), to.into())])
    }

    /// `folder`（空なら作業フォルダそのもの）の中へ動かし、動かした後のパスを返す。
    pub fn shift_files(&self, task: TaskId, paths: &[String], folder: &str) -> Result<Vec<String>, Message> {
        let Moved { moved, failed } = self.files.shift(&self.work_folder(task)?, paths, folder);
        // 途中で止まっても、動いた分のタブと直しは、付いていかせる
        self.follow(task, &moved)?;
        failed.map_or_else(|| Ok(moved.into_iter().map(|(_, to)| to).collect()), |e| Err(file_error(e)))
    }

    /// `folder` の中へ写し、写した先のパスを返す。`paths` は、外のもの（絶対パス）でもよい。
    pub fn copy_files(&self, task: TaskId, paths: &[String], folder: &str) -> Result<Vec<String>, Message> {
        self.files.copy(&self.work_folder(task)?, paths, folder).map_err(file_error)
    }

    /// ごみ箱に入れる。
    pub fn trash_files(&self, task: TaskId, paths: &[String]) -> Result<(), Message> {
        self.files.trash(&self.work_folder(task)?, paths).map_err(file_error)
    }

    /// 上の 5 つのうち、最後にしたことを、元に戻す。戻すものが無ければ false。
    pub fn undo_files(&self, task: TaskId) -> Result<bool, Message> {
        let Some(Moved { moved, failed }) = self.files.undo(&self.work_folder(task)?) else { return Ok(false) };
        self.follow(task, &moved)?;
        failed.map_or(Ok(true), |e| Err(file_error(e)))
    }

    /// 既定のアプリで開く。
    pub fn open_file(&self, task: TaskId, path: &str) -> Result<(), Message> {
        self.links.open_path(&self.work_folder(task)?.join(Path::new(path))).map_err(open_error)
    }

    /// 設定で選べるエディター。（設定に書く値、名前）
    pub fn editors(&self) -> Vec<(String, String)> {
        self.links.editors()
    }

    /// ターミナルに出たファイルを、設定で選んだ所（アプリの中か、エディター）で開く。既定のアプリに任せるときと、開けなければ false。
    /// `at` は、行と桁。
    pub(crate) fn open_chosen(&self, task: TaskId, path: &Path, at: &[u32]) -> bool {
        let editor = self.load_config().config.general.editor;
        match editor.as_str() {
            "" => return self.open_inside(task, path, at),
            DEFAULT_APP => return false,
            _ => {}
        }
        let opened = self.links.open_in(&editor, path, at).is_ok_and(|words| match words {
            Some(words) => self.edit_in_tab(task, &words).is_ok(),
            None => true,
        });
        // 理由には、ターミナルに出たパスが入ることがある
        if !opened {
            log::warn!("{editor} did not open a file");
        }
        opened
    }

    /// ターミナルで使うエディターを、新しいタブで動かす。
    fn edit_in_tab(&self, task: TaskId, words: &[String]) -> Result<(), Message> {
        let tab = self.run("tab.open", json!({ "task": task }))?;
        self.run("tab.focus", json!({ "tab": tab }))?;
        let command: Vec<_> = words.iter().map(|word| quote(word)).collect();
        // ⌃U: 先に打たれていた文字を消す。残すと、コマンドの前に混ざって動かない。空白で始めると、履歴に残らない。
        // エディターを終えたら、タブも閉じる
        let text = format!("\u{15} {} && exit", command.join(" "));
        self.run("tab.send", json!({ "tab": tab, "text": text, "enter": true })).map(drop)
    }

    /// Finder で場所を示す。
    pub fn reveal_file(&self, task: TaskId, path: &str) -> Result<(), Message> {
        self.links.reveal(&self.work_folder(task)?.join(Path::new(path))).map_err(open_error)
    }
}

fn short(folder: &Path, home: Option<&Path>) -> String {
    match home.and_then(|home| folder.strip_prefix(home).ok()) {
        Some(rest) => Path::new("~").join(rest).display().to_string().trim_end_matches('/').into(),
        None => folder.display().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        sync::mpsc::{RecvTimeoutError, channel},
        time::{Duration, Instant},
    };

    use super::*;

    #[test]
    fn a_folder_in_the_home_is_shown_from_there() {
        let shown = |folder| short(Path::new(folder), Some(Path::new("/h/me")));
        assert_eq!(["/h/me/a/b", "/h/me", "/h/mean/a", "/w"].map(shown), ["~/a/b", "~", "/h/mean/a", "/w"]);
    }

    #[test]
    fn the_files_of_a_task_are_those_of_its_folder() {
        let data = tempfile::tempdir().unwrap();
        let work = data.path().join("work");
        fs::create_dir_all(work.join("src")).unwrap();
        fs::write(work.join("src/a.rs"), "").unwrap();
        let core = Core::open(data.path(), "/no/such/program".into(), "".into());
        let project = core.add_project(work.to_str().unwrap()).unwrap();
        let task = core.add_task(project.id, "a", None).unwrap().task.id;
        let names = |listing: &Option<Listing>| {
            listing.as_ref().map(|l| l.entries.iter().map(|e| e.path.clone()).collect::<Vec<_>>())
        };
        let listed = core.list_files(task, &["", "src", "none", "../data"].map(String::from)).unwrap();
        let expected = [Some(vec!["src".to_owned()]), Some(vec!["src/a.rs".to_owned()]), None, None];
        assert_eq!(listed.iter().map(names).collect::<Vec<_>>(), expected);
        assert_eq!(core.file_marks(task), Ok([].into()));

        let (send, told) = channel();
        core.watch_files(1, task, move |paths| drop(send.send(paths))).unwrap();
        core.unwatch_files(7);
        fs::write(work.join("src/b.rs"), "").unwrap();
        while told.recv_timeout(Duration::from_secs(10)).expect("知らせが届く") != Some(vec!["src/b.rs".into()]) {
        }
        core.unwatch_files(1);
        let end = Instant::now() + Duration::from_secs(5);
        while let Some(wait) = end.checked_duration_since(Instant::now())
            && told.recv_timeout(wait).is_ok()
        {}
        assert_eq!(told.try_recv(), Err(std::sync::mpsc::TryRecvError::Disconnected));

        // 7 の見張りは、やめる頼みの後で始まった。
        let (send, told) = channel();
        core.watch_files(7, task, move |paths| drop(send.send(paths))).unwrap();
        assert_eq!(told.recv_timeout(Duration::from_secs(5)), Err(RecvTimeoutError::Disconnected));

        fs::remove_dir_all(&work).unwrap();
        assert_eq!(core.list_files(task, &[String::new()]).unwrap_err().key, "error-project-folder-missing");
        assert_eq!(core.list_files(TaskId(99), &[]).unwrap_err().key, "error-task-unknown");
        assert!(core.watch_files(8, task, |_| {}).is_ok(), "見張れなくても、続ける");
    }
}
