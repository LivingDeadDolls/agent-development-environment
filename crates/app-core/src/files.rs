//! タスクの作業フォルダの中のファイル。

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::PoisonError,
};

use adapter_files::{LocalDisk, changes, watch};
use files::{FileError, Listing, Mark, listing, marks};
use kernel::{Arg, Message, TaskId};

use crate::{
    Core,
    errors::{file_error, open_error, task_error},
    phrases,
};

impl Core {
    pub fn work_folder(&self, task: TaskId) -> Result<PathBuf, Message> {
        self.tasks()?.folder(task).map(PathBuf::from).map_err(task_error)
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
    /// 見張るのは、画面に出ている 1 つだけ。次に呼ぶと入れ替わる。`id` は、やめるときに渡す番号。
    pub fn watch_files(
        &self,
        id: u64,
        task: TaskId,
        tell: impl Fn(Option<Vec<String>>) + Send + 'static,
    ) -> Result<(), Message> {
        // 見張れなくても、読み直せば使える。つながらないフォルダでは長く待つので、鍵を持たずに行う
        let new = watch(&self.work_folder(task)?, tell).map_err(|e| log::warn!("could not watch files: {e}"));
        let mut watching = self.watching.lock().unwrap_or_else(PoisonError::into_inner);
        // 待つ間に、新しい頼みが先に始まっていれば、そちらを残す（番号は、頼んだ順に増える）
        if watching.as_ref().is_none_or(|(newer, _)| *newer < id) {
            *watching = new.ok().map(|watch| (id, watch));
        }
        Ok(())
    }

    /// もうほかのものに入れ替わっていれば、何もしない（頼みは、順に届くとは限らない）。
    pub fn unwatch_files(&self, id: u64) {
        let mut watching = self.watching.lock().unwrap_or_else(PoisonError::into_inner);
        *watching = watching.take().filter(|(watched, _)| *watched != id);
    }

    /// 空のファイルかフォルダを作る。
    pub fn create_file(&self, task: TaskId, path: &str, folder: bool) -> Result<(), Message> {
        self.files.create(&self.work_folder(task)?, path, folder).map_err(file_error)
    }

    /// 中身のある新しいファイルを作る。
    pub fn add_file(&self, task: TaskId, path: &str, bytes: &[u8]) -> Result<(), Message> {
        self.files.add(&self.work_folder(task)?, path, bytes).map_err(file_error)
    }

    /// 名前か場所を変える。見せているタブも付いてくる。
    pub fn rename_file(&self, task: TaskId, from: &str, to: &str) -> Result<(), Message> {
        self.files.rename(&self.work_folder(task)?, from, to).map_err(file_error)?;
        self.follow(task, &[(from.into(), to.into())])
    }

    /// `folder`（空なら作業フォルダそのもの）の中へ動かし、動かした後のパスを返す。
    pub fn shift_files(&self, task: TaskId, paths: &[String], folder: &str) -> Result<Vec<String>, Message> {
        let moved = self.files.shift(&self.work_folder(task)?, paths, folder).map_err(file_error)?;
        // 初めからそこにあったものは、入っていない
        let name = |path: &str| path.rsplit('/').next().unwrap_or_default().to_owned();
        let from = |to: &String| paths.iter().find(|path| name(path) == name(to)).cloned();
        let pairs: Vec<_> = moved.iter().filter_map(|to| Some((from(to)?, to.clone()))).collect();
        self.follow(task, &pairs)?;
        Ok(moved)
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
        let back = self.files.undo(&self.work_folder(task)?).map_err(file_error)?;
        back.map_or(Ok(false), |moved| self.follow(task, &moved).map(|()| true))
    }

    /// 既定のアプリで開く。
    pub fn open_file(&self, task: TaskId, path: &str) -> Result<(), Message> {
        self.links.open_path(&self.work_folder(task)?.join(Path::new(path))).map_err(open_error)
    }

    /// Finder で場所を示す。
    pub fn reveal_file(&self, task: TaskId, path: &str) -> Result<(), Message> {
        self.links.reveal(&self.work_folder(task)?.join(Path::new(path))).map_err(open_error)
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, sync::mpsc::channel, time::Duration};

    use super::*;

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
        while told.recv_timeout(Duration::from_secs(5)).is_ok() {}
        assert!(told.recv().is_err(), "やめたら、届かない");

        fs::remove_dir_all(&work).unwrap();
        assert_eq!(core.list_files(task, &[String::new()]).unwrap_err().key, "error-project-folder-missing");
        assert_eq!(core.list_files(TaskId(99), &[]).unwrap_err().key, "error-task-unknown");
        assert!(core.watch_files(2, task, |_| {}).is_ok(), "見張れなくても、続ける");
    }
}
