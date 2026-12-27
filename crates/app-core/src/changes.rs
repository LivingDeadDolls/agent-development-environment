//! タスクの作業フォルダの変更（ソース管理）。

use std::{
    collections::{BTreeMap, HashMap},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant},
};

use adapter_git::{Repository, Stop};
use changes::{Act, Branch, ChangeError, Changes, Commit, Discarded, Listing, Patch, Point, Scope, Wanted};
use kernel::{Arg, Message, TaskId};
use layout::Content;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{Change, Core, errors::change_error, panes::DIFF, phrases};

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

/// 差分のペインの `data`。画面の側の形は ui/src/domain/patch.ts の DiffData。
#[derive(Debug, Serialize, Deserialize)]
struct DiffData {
    scope: Scope,
    /// 見せるファイル。無ければ、一番上から
    path: Option<String>,
    /// 開くたびに増える。同じファイルをもう一度見せるときも、画面が気づけるように
    #[serde(default)]
    turn: u32,
}

/// 1 つのタブを使い回すもの。コミットを次々に見ても、手元の変更のタブは入れ替わらない。
fn sort(scope: &Scope) -> u8 {
    match scope {
        Scope::Uncommitted | Scope::Staged | Scope::Unstaged => 0,
        Scope::Branch { .. } => 1,
        Scope::Commit { .. } => 2,
    }
}

impl Core {
    /// 差分のタブを出し、そのペインの番号を返す。同じ種類のものを見せているタブがあれば、使う。`front` でなければ、使っているタブを前に出したままにする。
    pub fn show_changes(&self, task: TaskId, scope: Scope, path: Option<&str>, front: bool) -> Result<u32, Message> {
        self.managed_folder(task)?;
        let mut used = 0;
        self.arrange(task, |l| {
            let before = l.groups.iter().find(|group| Some(group.id) == l.active).map(|group| group.focused);
            let read = |pane: &&layout::Pane| -> Option<(u32, DiffData)> {
                Some((pane.id, serde_json::from_value(pane.data.clone()).ok()?))
            };
            let shown: Vec<_> = l.panes().iter().filter(|pane| pane.kind == DIFF).filter_map(read).collect();
            let kept = shown.iter().find(|(_, data)| data.scope == scope);
            let kept = kept.or_else(|| shown.iter().find(|(_, data)| sort(&data.scope) == sort(&scope)));
            let turn = kept.map_or(0, |(_, data)| data.turn).wrapping_add(1);
            let kept = kept.map(|(pane, _)| *pane);
            let data = json!(DiffData { scope, path: path.map(str::to_owned), turn });
            match kept {
                Some(pane) => {
                    l.set_data(pane, data);
                    l.focus(pane);
                    used = pane;
                }
                None => {
                    l.add(Content { kind: DIFF.into(), data });
                    used = l.panes().iter().map(|pane| pane.id).max().unwrap_or_default();
                }
            }
            if let Some(before) = before.filter(|_| !front) {
                l.focus(before);
            }
        })?;
        self.tell(Change::Layout { task });
        Ok(used)
    }

    pub(crate) fn repository(&self, task: TaskId) -> Result<Repository, Message> {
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
            found => found
                .and_then(|repository| repository.changes(self.base(task).as_deref()))
                .map(Some)
                .map_err(change_error),
        }
    }

    /// 選んである、起点のブランチ。タスクのもの、プロジェクトの設定、全体の設定の順に見る。どれも無ければ None で、リモートの既定のブランチを使う。
    fn base(&self, task: TaskId) -> Option<String> {
        self.review(task).ok()?.base.or_else(|| {
            let project = self.tasks().ok()?.project_folder(task).ok()?;
            let config = self.load_config().config;
            let own = config.projects.get(&project).map(|own| own.base.clone());
            own.into_iter().chain([config.changes.base]).find(|base| !base.is_empty())
        })
    }

    /// `scope` で違うファイル。
    pub fn changed_files(&self, task: TaskId, scope: &Scope) -> Result<Listing, Message> {
        let repository = self.repository(task)?;
        let scope = match scope {
            Scope::Branch { base: None } => &Scope::Branch { base: repository.base_name(self.base(task).as_deref()) },
            scope => scope,
        };
        repository.files(scope).map_err(change_error)
    }

    /// ファイルごとの差分。`sides` は、`changed_files` の返したもの（ほかは `Repository::patches`）。
    pub fn patches(
        &self,
        task: TaskId,
        sides: (&Point, &Point),
        files: &[Wanted],
        spaces: bool,
    ) -> Result<Vec<Option<Patch>>, Message> {
        Ok(self.repository(task)?.patches(sides, files, spaces))
    }

    /// 比べている片方の側の、中身の全部。文字のファイルでないか、大きすぎれば None。
    pub fn change_text(&self, task: TaskId, at: &Point, path: &str) -> Result<Option<String>, Message> {
        self.repository(task)?.text(at, path).map_err(change_error)
    }

    pub fn branches(&self, task: TaskId) -> Result<Vec<Branch>, Message> {
        self.repository(task)?.branches().map_err(change_error)
    }

    /// `to` までのコミットのうち、`from` に入っていないもの。新しいものから 100 件まで。
    pub fn commits(&self, task: TaskId, from: Option<&str>, to: &str) -> Result<Vec<Commit>, Message> {
        self.repository(task)?.commits(from, to, 100).map_err(change_error)
    }

    /// コミットのメッセージの全部。
    pub fn commit_message(&self, task: TaskId, commit: &str) -> Result<String, Message> {
        self.repository(task)?.message(commit).map_err(change_error)
    }

    /// 破棄した変更の控え。
    pub fn discarded(&self, task: TaskId) -> Result<Vec<Discarded>, Message> {
        self.repository(task)?.discarded().map_err(change_error)
    }

    /// 頼まれたことをする。フックや通信で、長くかかることがある。返すものは `Act` の説明にある。
    pub fn change(&self, task: TaskId, act: &Act) -> Result<Option<String>, Message> {
        let folder = self.managed_folder(task)?;
        let repository = Repository::find(&folder).map_err(change_error)?;
        let stop = Stop::default();
        let running = || self.acting.running.lock().unwrap_or_else(PoisonError::into_inner);
        running().push((task, stop.clone()));
        let done = repository.by(self.base(task).as_deref(), &self.shell_environment(&folder), &stop).run(act);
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
        {
            let mut shells = known();
            let now = Instant::now();
            shells.retain(|_, (asked, _)| now.duration_since(*asked) < FRESH);
            if let Some((_, env)) = shells.get(folder) {
                return env.clone();
            }
        }
        let shell = self.load_config().config.terminal.shell;
        let env = Arc::new(adapter_pty::environment(folder, &shell));
        known().insert(folder.into(), (Instant::now(), env.clone()));
        env
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, process::Command, thread};

    use changes::{Area, Next};

    use super::*;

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
    fn asking_for_a_shell_forgets_old_environments_of_other_folders() {
        let (_data, web, core, _) = place();
        let env = Environment::default();
        let now = Instant::now();
        {
            let mut shells = core.acting.shells.lock().unwrap();
            shells.insert(web.join("old"), (now - FRESH, Environment::default()));
            shells.insert(web.clone(), (now, env.clone()));
        }
        assert!(Arc::ptr_eq(&env, &core.shell_environment(&web)));
        assert_eq!(core.acting.shells.lock().unwrap().len(), 1);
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
        let wanted = [Wanted { path: "a".into(), old: None, fresh: true }];
        let patches = core.patches(task, (&listed.from, &listed.to), &wanted, true).unwrap();
        assert_eq!(patches[0].as_ref().unwrap().hunks[0].lines, ["+1"]);
        assert_eq!(core.change_text(task, &Point::Work, "a").unwrap().as_deref(), Some("1\n"));
        let act = serde_json::json!({ "do": "commit", "message": "first", "staged": null, "amend": null });
        let commit = core.change(task, &serde_json::from_value(act).unwrap()).unwrap().unwrap();
        let after = core.changes(task).unwrap().unwrap();
        assert_eq!((after.head, after.files.len()), (Some(commit), 0));
        assert_eq!(core.branches(task).unwrap().len(), 1);
        assert_eq!(core.discarded(task), Ok(vec![]));
        fs::remove_dir_all(&web).unwrap();
        assert_eq!(core.changes(task).unwrap_err().key, "error-project-folder-missing");
    }

    #[test]
    fn removing_a_task_passes_its_discarded_changes_only_to_its_project() {
        for linked in [false, true] {
            let (_data, web, core, main) = place();
            let git = |args: &[&str]| {
                let who = ["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false"];
                assert!(Command::new("git").arg("-C").arg(&web).args(who).args(args).status().unwrap().success());
            };
            git(&["init", "-q", "-b", "main"]);
            git(&["commit", "-q", "--allow-empty", "-m", "first"]);
            let home = if linked {
                let worktree = web.with_file_name("parent");
                git(&["worktree", "add", "-q", "-b", "parent", worktree.to_str().unwrap()]);
                worktree
            } else {
                web.clone()
            };
            let project = core.add_project(home.to_str().unwrap()).unwrap().id;
            let owner = core.add_task(project, "owner", None).unwrap().task.id;
            let task = core.add_task(project, "topic", Some("topic")).unwrap().task;
            let folder = PathBuf::from(task.folder.unwrap());
            fs::write(folder.join("a"), "saved").unwrap();
            let id = core.change(task.id, &Act::Discard { paths: None }).unwrap().unwrap();
            assert_eq!(core.discarded(task.id).unwrap()[0].id, id);
            assert!(core.discarded(owner).unwrap().is_empty());
            core.remove_task(task.id, false, &crate::Cleanup::Skip).unwrap();
            assert!(!folder.exists());
            assert_eq!(core.discarded(owner).unwrap()[0].id, id);
            let restore = Act::Restore { id };
            if linked {
                assert!(core.discarded(main).unwrap().is_empty());
                assert!(core.change(main, &restore).is_err());
                assert!(!web.join("a").exists());
            }
            core.change(owner, &restore).unwrap();
            assert_eq!(fs::read_to_string(home.join("a")).unwrap(), "saved");
        }
    }

    #[test]
    fn one_tab_is_used_for_each_kind_of_difference() {
        let (_data, _web, core, task) = place();
        let show = |scope: Scope, path: Option<&str>, front| core.show_changes(task, scope, path, front).unwrap();
        let first = show(Scope::Uncommitted, None, true);
        assert_eq!(show(Scope::Staged, Some("a"), true), first);
        let commit = |id: &str| Scope::Commit { id: id.into() };
        let other = show(commit("1"), None, false);
        assert_ne!(other, first);
        assert_eq!(show(commit("2"), None, false), other);
        let layout = core.layout(task).unwrap();
        let data = |pane: u32| layout.panes().into_iter().find(|one| one.id == pane).unwrap().data.clone();
        assert_eq!(data(first), json!({ "scope": { "kind": "staged" }, "path": "a", "turn": 2 }));
        assert_eq!(data(other), json!({ "scope": { "kind": "commit", "id": "2" }, "path": null, "turn": 2 }));
        let front = layout.groups.iter().find(|group| Some(group.id) == layout.active).unwrap().focused;
        assert_eq!((front, layout.panes().len()), (first, 3), "使っているタブは、前に出したまま");

        // CLI から渡されたターンが上限でも同じタブを開き直せる。
        let mut last = data(first);
        last["turn"] = json!(u32::MAX);
        core.arrange(task, |l| l.set_data(first, last)).unwrap();
        assert_eq!(show(Scope::Staged, Some("a"), true), first);
        let updated = core.layout(task).unwrap();
        assert_eq!(updated.panes().iter().find(|p| p.id == first).unwrap().data["turn"], 0);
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
            let act = Act::Commit { message: "x".into(), staged: None, amend: None };
            let core = &core;
            let done = scope.spawn(move || core.change(task, &act));
            while !web.join("started").exists() {
                assert!(!done.is_finished(), "{:?}", core.changes(task));
                thread::sleep(Duration::from_millis(20));
            }
            let stop = core.acting.running.lock().unwrap()[0].1.clone();
            core.stop_change(TaskId(99));
            assert!(!stop.stopped());
            core.stop_change(task);
            assert_eq!(done.join().unwrap().unwrap_err().key, "error-change-stopped");
        });
        assert!(core.acting.running.lock().unwrap().is_empty());
    }
}
