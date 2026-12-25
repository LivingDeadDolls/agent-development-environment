//! タスクの作業フォルダの変更（ソース管理）。

use std::{
    collections::{BTreeMap, HashMap},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    thread,
    time::{Duration, Instant},
};

use adapter_git::{Repository, Stop};
use adapter_git_worktree::{is_managed, repositories, working_trees};
use adapter_image::Picture;
use changes::{
    Act, Branch, ChangeError, Changes, Commit, Conflict, Discarded, History, Listing, Patch, Point, Scope, Wanted,
};
use kernel::{Arg, Message, TaskId};
use layout::Content;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{
    Change, Core,
    errors::{change_error, task_error},
    panes::{DIFF, HISTORY},
    phrases,
};

/// 聞いたシェルの環境変数を使う時間。`.zshrc` などを直したら、このうちに効く。
const FRESH: Duration = Duration::from_secs(10 * 60);

/// 差分で見せる画像の、大きさの上限（バイト）
const PICTURE: usize = 20 << 20;

/// 裏で取ってくるのを、同じプロジェクトで、少なくとも空ける時間。画面が頼む間（ui/src/app/changes.svelte.ts の FETCH）より、少し短くする
const AGAIN: Duration = Duration::from_secs(150);
/// 裏で取ってくるのを、待つ時間
const FETCHING: Duration = Duration::from_secs(60);

/// 履歴の、一番多く読む数。
const LOGGED: usize = 10_000;

type Environment = Arc<BTreeMap<String, String>>;

/// 動いている操作の番号と、どのタスクのものかと、やめさせる口。
type Stoppable = (u32, TaskId, Box<dyn Fn() + Send>);

/// 利用者が頼んだ、変更への操作。
#[derive(Default)]
pub(crate) struct Acting {
    /// 動いているもの
    running: Mutex<Vec<Stoppable>>,
    /// フォルダ → シェルの環境変数と、聞いた時刻
    shells: Mutex<HashMap<PathBuf, (Instant, Environment)>>,
    /// プロジェクトのフォルダ → 裏で取ってきた時刻と、やめさせる口
    fetched: Mutex<HashMap<String, (Instant, Stop)>>,
    /// 中にいくつものリポジトリがある作業フォルダで、見ているもの
    chosen: Mutex<BTreeMap<TaskId, String>>,
}

/// 作業フォルダの中のリポジトリ（作業フォルダからのパス）。作業フォルダがリポジトリの中なら、どれも空。
#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Inside {
    pub all: Vec<String>,
    /// 見ているもの
    pub chosen: String,
}

impl Acting {
    fn running(&self) -> MutexGuard<'_, Vec<Stoppable>> {
        self.running.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn fetched(&self) -> MutexGuard<'_, HashMap<String, (Instant, Stop)>> {
        self.fetched.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `act` を、`stop_change` でやめられるようにして行う。
    pub(crate) fn during<T>(&self, task: TaskId, stop: impl Fn() + Send + 'static, act: impl FnOnce() -> T) -> T {
        let id = {
            let mut running = self.running();
            let id = running.last().map_or(0, |(id, ..)| id + 1);
            running.push((id, task, Box::new(stop)));
            id
        };
        let done = act();
        self.running().retain(|(one, ..)| *one != id);
        done
    }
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
        Scope::Branch { .. } | Scope::Committed { .. } => 1,
        Scope::Commit { .. } => 2,
        Scope::Trees { .. } => 3,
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
            let turn = kept.map_or(0, |(_, data)| data.turn) + 1;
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

    /// 履歴のタブを出す。もうあれば、それを使う。
    pub fn show_history(&self, task: TaskId) -> Result<(), Message> {
        self.managed_folder(task)?;
        self.arrange(task, |l| {
            let shown = l.panes().iter().find(|pane| pane.kind == HISTORY).map(|pane| pane.id);
            match shown {
                Some(pane) => l.focus(pane),
                None => l.add(HISTORY),
            }
        })?;
        self.tell(Change::Layout { task });
        Ok(())
    }

    pub(crate) fn repository(&self, task: TaskId) -> Result<Repository, Message> {
        Repository::find(&self.managed_folder(task)?).map_err(change_error)
    }

    /// 中にいくつものリポジトリがあれば、ソース管理は、そのうちの 1 つを見る。初めは、名前の順で 1 つ目。
    pub fn repositories_in(&self, task: TaskId) -> Result<Inside, Message> {
        let folder = self.work_folder(task)?;
        if is_managed(&folder) {
            return Ok(Inside::default());
        }
        // タスクの worktree を並べたフォルダには、worktree だけがある
        let found =
            Some(repositories(&folder)).filter(|found| !found.is_empty()).unwrap_or_else(|| working_trees(&folder));
        let all = found.iter().filter_map(|one| Some(one.strip_prefix(&folder).ok()?.display().to_string()));
        let all: Vec<_> = all.collect();
        let chosen = self.acting.chosen.lock().unwrap_or_else(PoisonError::into_inner).get(&task).cloned();
        let chosen = chosen.filter(|one| all.contains(one)).or_else(|| all.first().cloned()).unwrap_or_default();
        Ok(Inside { all, chosen })
    }

    pub fn choose_repository(&self, task: TaskId, path: String) {
        self.acting.chosen.lock().unwrap_or_else(PoisonError::into_inner).insert(task, path);
    }

    /// ソース管理の相手にするフォルダ。無ければ断る（ディスクが外れているなど）。
    fn managed_folder(&self, task: TaskId) -> Result<PathBuf, Message> {
        let folder = self.work_folder(task)?;
        let missing = || phrases::error_project_folder_missing(Arg::Text(folder.display().to_string()));
        folder.is_dir().then_some(()).ok_or_else(missing)?;
        let Inside { chosen, .. } = self.repositories_in(task)?;
        Ok(if chosen.is_empty() { folder } else { folder.join(chosen) })
    }

    /// 今いるブランチ。git で管理していないか、どのブランチにもいなければ None。
    pub fn current_branch(&self, task: TaskId) -> Option<String> {
        self.repository(task).ok()?.branch().ok()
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

    /// 選んである、起点のブランチ。タスクのもの、プロジェクトの設定の順に見る。どちらも無ければ None で、リモートの既定のブランチを使う。
    fn base(&self, task: TaskId) -> Option<String> {
        self.review(task).ok()?.base.or_else(|| {
            let project = self.tasks().ok()?.project_folder(task).ok()?;
            let base = self.load_config().config.projects.get(&project)?.base.clone();
            (!base.is_empty()).then_some(base)
        })
    }

    /// `scope` で違うファイル。
    pub fn changed_files(&self, task: TaskId, scope: &Scope) -> Result<Listing, Message> {
        let repository = self.repository(task)?;
        let base = || repository.base_name(self.base(task).as_deref());
        let scope = match scope {
            Scope::Branch { base: None } => &Scope::Branch { base: base() },
            Scope::Committed { base: None } => &Scope::Committed { base: base() },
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

    /// 比べている片方の側の、画像。画像でないか、使えないものなら None。
    pub fn change_image(&self, task: TaskId, at: &Point, path: &str) -> Result<Option<Picture>, Message> {
        let (bytes, cut) = self.repository(task)?.content(at, path, PICTURE).map_err(change_error)?;
        Ok(if cut { None } else { adapter_image::picture(path, &bytes) })
    }

    /// ぶつかったファイルの、まだ決めていない所。1 か所ずつは決められないものなら None。
    pub fn conflicts(&self, task: TaskId, path: &str) -> Result<Option<Vec<Conflict>>, Message> {
        self.repository(task)?.conflicts(path).map_err(change_error)
    }

    pub fn branches(&self, task: TaskId) -> Result<Vec<Branch>, Message> {
        self.repository(task)?.branches().map_err(change_error)
    }

    /// `to` までのコミットのうち、`from` に入っていないもの。新しいものから 100 件まで。
    pub fn commits(&self, task: TaskId, from: Option<&str>, to: &str) -> Result<Vec<Commit>, Message> {
        self.repository(task)?.commits(from, to, 100).map_err(change_error)
    }

    /// コミットの履歴。`all` なら、どのブランチとタグまでも。新しいものから `most` 件。
    pub fn history(&self, task: TaskId, all: bool, most: usize) -> Result<History, Message> {
        let most = most.min(LOGGED);
        let mut history =
            self.repository(task)?.history(self.base(task).as_deref(), all, most).map_err(change_error)?;
        // これより多くは出さないので、続きがあっても、読めるようには見せない
        history.more &= most < LOGGED;
        Ok(history)
    }

    /// コミットのメッセージの全部。
    pub fn commit_message(&self, task: TaskId, commit: &str) -> Result<String, Message> {
        self.repository(task)?.message(commit).map_err(change_error)
    }

    /// 破棄した変更の控え。
    pub fn discarded(&self, task: TaskId) -> Result<Vec<Discarded>, Message> {
        Ok(self.repository(task)?.discarded())
    }

    /// 頼まれたことをする。フックや通信で、長くかかることがある。返すものは `Act` の説明にある。
    pub fn change(&self, task: TaskId, act: &Act) -> Result<Option<String>, Message> {
        let folder = self.managed_folder(task)?;
        // 裏で取ってきている途中だと、同じものを書き換えようとして、頼まれたほうが失敗することがある
        let project = self.tasks()?.project_folder(task).map_err(task_error)?;
        self.acting.fetched().get(&project).iter().for_each(|(_, stop)| stop.stop());
        let stop = Stop::default();
        let stopping = stop.clone();
        let run = || {
            let env = self.shell_environment(&folder);
            Repository::find(&folder)?.by(self.base(task).as_deref(), &env, &stop).run(act)
        };
        self.acting.during(task, move || stopping.stop(), run).map_err(change_error)
    }

    /// リモートの新しいものを、利用者の見ていない所で取ってくる。設定で選んだときだけで、同じプロジェクトでは間を空ける。
    pub fn fetch_behind(&self, task: TaskId) -> Result<(), Message> {
        if !self.load_config().config.changes.fetch {
            return Ok(());
        }
        let project = self.tasks()?.project_folder(task).map_err(task_error)?;
        let folder = self.managed_folder(task)?;
        let stop = Stop::default();
        {
            let mut fetched = self.acting.fetched();
            if fetched.get(&project).is_some_and(|(at, _)| at.elapsed() < AGAIN) {
                return Ok(());
            }
            fetched.insert(project, (Instant::now(), stop.clone()));
        }
        let late = stop.clone();
        thread::spawn(move || {
            thread::sleep(FETCHING);
            late.stop();
        });
        let repository = Repository::find(&folder).map_err(change_error)?;
        let env = self.shell_environment(&folder);
        repository.by(self.base(task).as_deref(), &env, &stop).fetch_behind().map_err(change_error)
    }

    /// タスクで動いている操作を、途中でやめる。
    pub fn stop_change(&self, task: TaskId) {
        self.acting.running().iter().filter(|(_, one, _)| *one == task).for_each(|(.., stop)| stop());
    }

    /// `title`（コミットメッセージの 1 行目など）から付けた、まだ無いブランチの名前。メッセージを書くプラグインに付けてもらい、できなければ、
    /// `title` の英数字から付ける。`stop_change` で、途中でやめられる。
    pub fn free_branch(&self, task: TaskId, title: &str) -> Result<String, Message> {
        let stop = adapter_plugin_folder::Stop::default();
        let stopping = stop.clone();
        let named = self.acting.during(task, move || stopping.stop(), || self.name_from(task, title, &stop));
        if stop.stopped() {
            return Err(phrases::error_change_stopped());
        }
        let name = adapter_git_worktree::slug(named.as_deref().unwrap_or(title));
        self.repository(task)?.free_branch(&name).map_err(change_error)
    }

    /// 作業フォルダを、git で管理し始める。
    pub fn start_managing(&self, task: TaskId) -> Result<(), Message> {
        let folder = self.managed_folder(task)?;
        adapter_git::init(&folder, &self.shell_environment(&folder)).map_err(change_error)
    }

    /// `folder` で開いたシェルと同じ環境変数。git のフックが、利用者の入れた道具を見つけられるように。
    pub(crate) fn shell_environment(&self, folder: &Path) -> Environment {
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
    use std::{fs, process::Command};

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
    fn one_of_many_repositories_is_looked_at_and_can_be_chosen() {
        let data = tempfile::tempdir().unwrap();
        let root = data.path().canonicalize().unwrap().join("all");
        for name in ["api", "web"] {
            std::fs::create_dir_all(root.join(name)).unwrap();
            adapter_git_worktree::init(&root.join(name)).unwrap();
            std::fs::write(root.join(name).join(name), "1").unwrap();
        }
        let core = Core::open(data.path(), "/no/such/program".into(), "".into());
        let project = core.add_project(root.to_str().unwrap()).unwrap();
        let task = core.add_task(project.id, "a", None).unwrap().task.id;
        let shown = || core.changes(task).unwrap().unwrap().files.into_iter().map(|file| file.path).collect::<Vec<_>>();
        assert_eq!(core.repositories_in(task).unwrap().all, ["api", "web"]);
        assert_eq!(shown(), ["api"]);
        core.choose_repository(task, "web".into());
        assert_eq!((shown(), core.repositories_in(task).unwrap().chosen), (vec!["web".into()], "web".to_owned()));
        // リポジトリの中なら、選ばせない
        adapter_git_worktree::init(&root).unwrap();
        assert_eq!(core.repositories_in(task), Ok(Inside::default()));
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
    fn a_file_is_compared_with_the_last_commit() {
        let (_data, web, core, task) = place();
        core.start_managing(task).unwrap();
        fs::write(web.join("a"), "1\r\n2\r\n").unwrap();
        assert_eq!(core.committed_text(task, "a").as_deref(), Ok(""), "まだ 1 度もコミットしていない");
        for args in [&["add", "."][..], &["-c", "user.name=t", "-c", "user.email=t@example.com", "commit", "-qm", "1"]]
        {
            let done = Command::new("git").arg("-C").arg(&web).args(["-c", "commit.gpgsign=false"]).args(args).status();
            assert!(done.unwrap().success());
        }
        fs::write(web.join("a"), "3\n").unwrap();
        fs::write(web.join("new"), "x").unwrap();
        assert_eq!(core.committed_text(task, "a").as_deref(), Ok("1\n2\n"), "改行は、画面と同じにそろえる");
        assert_eq!(core.committed_text(task, "new").as_deref(), Ok(""));
        assert_eq!(core.committed_text(task, "/etc/hosts").unwrap_err().key, "error-change-outside");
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
    }

    #[test]
    fn the_history_has_one_tab() {
        let (_data, _web, core, task) = place();
        core.show_history(task).unwrap();
        core.show_changes(task, Scope::Uncommitted, None, true).unwrap();
        core.show_history(task).unwrap();
        let layout = core.layout(task).unwrap();
        let front = layout.groups.iter().find(|group| Some(group.id) == layout.active).unwrap().focused;
        let shown: Vec<_> = layout.panes().iter().filter(|pane| pane.kind == HISTORY).map(|pane| pane.id).collect();
        assert_eq!(shown, [front]);
        assert_eq!(core.history(task, false, 1).unwrap_err().key, "error-change-unmanaged");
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
            let act = Act::Commit { message: "x".into(), staged: None, amend: None, on: None };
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
        assert!(core.acting.running().is_empty());
    }
}
