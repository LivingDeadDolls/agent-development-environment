//! タスクの作業フォルダの変更（ソース管理）。

use std::{
    collections::{BTreeMap, HashMap},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant},
};

use adapter_git::{Repository, Stop};
use changes::{Act, Branch, ChangeError, Changes, Discarded, Listing, Patch, Point, Scope};
use kernel::{Arg, Message, TaskId};

use crate::{Core, errors::change_error, phrases};

/// 聞いたシェルの環境変数を使う時間。`.zshrc` などを直したら、このうちに効く。
const FRESH: Duration = Duration::from_secs(10 * 60);

type Environment = Arc<BTreeMap<String, String>>;

/// 利用者が頼んだ、変更への操作。
#[derive(Default)]
pub(crate) struct Acting {
    /// 動いているもの
    running: Mutex<Vec<(TaskId, Stop)>>,
    /// フォルダ → シェルの環境変数と、聞いた時刻
    shells: Mutex<HashMap<PathBuf, (Instant, Environment)>>,
}

impl Core {
    fn repository(&self, task: TaskId) -> Result<Repository, Message> {
        Repository::find(&self.managed_folder(task)?).map_err(change_error)
    }

    /// 作業フォルダ。無ければ断る（ディスクが外れているなど）。
    fn managed_folder(&self, task: TaskId) -> Result<PathBuf, Message> {
        let folder = self.work_folder(task)?;
        let missing = || phrases::error_project_folder_missing(Arg::Text(folder.display().to_string()));
        folder.is_dir().then_some(()).ok_or_else(missing)?;
        Ok(folder)
    }

    /// 作業フォルダの、git から見た今の様子。git で管理していなければ None。
    pub fn changes(&self, task: TaskId) -> Result<Option<Changes>, Message> {
        match Repository::find(&self.managed_folder(task)?) {
            Err(ChangeError::Unmanaged) => Ok(None),
            found => found.and_then(|repository| repository.changes(None)).map(Some).map_err(change_error),
        }
    }

    /// `scope` で違うファイル。
    pub fn changed_files(&self, task: TaskId, scope: &Scope) -> Result<Listing, Message> {
        self.repository(task)?.files(scope).map_err(change_error)
    }

    /// ファイル 1 つの差分。`from` と `to` は、`changed_files` の返したもの（ほかの項目は `Repository::patch`）。
    pub fn patch(
        &self,
        task: TaskId,
        sides: (&Point, &Point),
        path: &str,
        old: Option<&str>,
        fresh: bool,
        spaces: bool,
    ) -> Result<Patch, Message> {
        self.repository(task)?.patch(sides, path, old, fresh, spaces).map_err(change_error)
    }

    /// 比べている片方の側の、中身の全部。文字のファイルでないか、大きすぎれば None。
    pub fn change_text(&self, task: TaskId, at: &Point, path: &str) -> Result<Option<String>, Message> {
        self.repository(task)?.text(at, path).map_err(change_error)
    }

    pub fn branches(&self, task: TaskId) -> Result<Vec<Branch>, Message> {
        self.repository(task)?.branches().map_err(change_error)
    }

    /// 破棄した変更の控え。
    pub fn discarded(&self, task: TaskId) -> Result<Vec<Discarded>, Message> {
        Ok(self.repository(task)?.discarded())
    }

    /// 頼まれたことをする。フックや通信で、長くかかることがある。返すものは `Act` の説明にある。
    pub fn change(&self, task: TaskId, act: &Act) -> Result<Option<String>, Message> {
        let folder = self.managed_folder(task)?;
        let repository = Repository::find(&folder).map_err(change_error)?;
        let stop = Stop::default();
        let running = || self.acting.running.lock().unwrap_or_else(PoisonError::into_inner);
        running().push((task, stop.clone()));
        let done = repository.by(None, &self.shell_environment(&folder), &stop).run(act);
        running().retain(|(_, one)| !one.same(&stop));
        done.map_err(change_error)
    }

    /// タスクで動いている操作を、途中でやめる。
    pub fn stop_change(&self, task: TaskId) {
        let running = self.acting.running.lock().unwrap_or_else(PoisonError::into_inner);
        running.iter().filter(|(one, _)| *one == task).for_each(|(_, stop)| stop.stop());
    }

    /// 作業フォルダを、git で管理し始める。
    pub fn start_managing(&self, task: TaskId) -> Result<(), Message> {
        let folder = self.managed_folder(task)?;
        adapter_git::init(&folder, &self.shell_environment(&folder)).map_err(change_error)
    }

    /// `folder` で開いたシェルと同じ環境変数。git のフックが、利用者の入れた道具を見つけられるように。
    fn shell_environment(&self, folder: &Path) -> Environment {
        let known = || self.acting.shells.lock().unwrap_or_else(PoisonError::into_inner);
        let fresh = known().get(folder).filter(|(asked, _)| asked.elapsed() < FRESH).map(|(_, env)| env.clone());
        fresh.unwrap_or_else(|| {
            let shell = self.load_config().config.terminal.shell;
            let env = Arc::new(adapter_pty::environment(folder, &shell));
            known().insert(folder.into(), (Instant::now(), env.clone()));
            env
        })
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, process::Command, thread};

    use changes::{Area, Next};

    use super::*;

    /// 1 回コミットしたリポジトリと、そこで作業するタスク。
    fn place() -> (tempfile::TempDir, PathBuf, Core, TaskId) {
        let data = tempfile::tempdir().unwrap();
        let web = data.path().canonicalize().unwrap().join("web");
        fs::create_dir(&web).unwrap();
        let core = Core::open(data.path(), "/no/such/program".into(), "".into());
        let project = core.add_project(web.to_str().unwrap()).unwrap();
        let task = core.add_task(project.id, "a", None).unwrap().task.id;
        (data, web, core, task)
    }

    #[test]
    fn a_task_goes_from_an_unmanaged_folder_to_a_commit() {
        let (_data, web, core, task) = place();
        assert_eq!(core.changes(task), Ok(None));
        let scope = Scope::Uncommitted;
        assert_eq!(core.changed_files(task, &scope).unwrap_err().key, "error-change-unmanaged");
        core.start_managing(task).unwrap();
        for (name, value) in [("user.name", "t"), ("user.email", "t@example.com"), ("commit.gpgsign", "false")] {
            assert!(Command::new("git").arg("-C").arg(&web).args(["config", name, value]).status().unwrap().success());
        }
        fs::write(web.join("a"), "1\n").unwrap();
        let changes = core.changes(task).unwrap().unwrap();
        assert_eq!((changes.files[0].area, changes.next), (Area::Untracked, Some(Next::CommitAll)));
        let listed = core.changed_files(task, &scope).unwrap();
        let patch = core.patch(task, (&listed.from, &listed.to), "a", None, true, true).unwrap();
        assert_eq!(patch.hunks[0].lines, ["+1"]);
        assert_eq!(core.change_text(task, &Point::Work, "a").unwrap().as_deref(), Some("1\n"));
        let act = serde_json::json!({ "do": "commit", "message": "first", "staged": null, "amend": false });
        let commit = core.change(task, &serde_json::from_value(act).unwrap()).unwrap().unwrap();
        let after = core.changes(task).unwrap().unwrap();
        assert_eq!((after.head, after.files.len()), (Some(commit), 0));
        assert_eq!(core.branches(task).unwrap().len(), 1);
        assert_eq!(core.discarded(task), Ok(vec![]));
        fs::remove_dir_all(&web).unwrap();
        assert_eq!(core.changes(task).unwrap_err().key, "error-project-folder-missing");
    }

    #[test]
    fn a_long_act_can_be_stopped() {
        let (_data, web, core, task) = place();
        core.start_managing(task).unwrap();
        let hook = web.join(".git/hooks/pre-commit");
        fs::write(&hook, "#!/bin/sh\ntouch started\nsleep 30\n").unwrap();
        fs::set_permissions(&hook, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        fs::write(web.join("a"), "").unwrap();
        thread::scope(|scope| {
            let act = Act::Commit { message: "x".into(), staged: None, amend: false };
            let core = &core;
            let done = scope.spawn(move || core.change(task, &act));
            while !web.join("started").exists() {
                assert!(!done.is_finished(), "{:?}", core.changes(task));
                thread::sleep(Duration::from_millis(20));
            }
            core.stop_change(TaskId(99));
            core.stop_change(task);
            assert_eq!(done.join().unwrap().unwrap_err().key, "error-change-stopped");
        });
        assert!(core.acting.running.lock().unwrap().is_empty());
    }
}
