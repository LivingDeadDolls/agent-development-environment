//! 新しいタスクを、裏で使えるようにする。worktree を作り、決めてあるもの（プラグインのコマンド）を始める。
//! 何が残っているかは、一覧と一緒に保存してある（`task::Plan`）。止まっても、続きから行える。

use std::{
    path::Path,
    sync::mpsc::{Receiver, RecvTimeoutError},
    time::Instant,
};

use kernel::{Message, TaskId};
use layout::Layout;
use serde::Serialize;
use serde_json::json;
use task::{Finished, Known, Launch, Maker, Place, Plan, ProjectId, Task};
use terminal::TerminalId;

use crate::{
    Change, Core,
    errors::task_error,
    events::{By, LIMIT},
    panes::TERMINAL,
};

/// worktree の起点に選べるブランチ。
#[derive(Debug, Serialize)]
pub struct Branch {
    pub name: String,
    pub remote: bool,
    pub folder: Option<String>,
    /// `folder` で作業しているタスク
    pub task: Option<TaskId>,
}

/// 外から頼まれたものに、付いてくること。
#[derive(Default)]
pub(crate) struct Asked {
    pub by: By,
    /// 呼んだタブ。始めるものに伝える
    pub tab: Option<String>,
    /// 準備が終わるまで待ってから、始める
    pub wait: bool,
}

/// 新しいタスクの準備（セットアップのコマンドと、プラグインのもの）。1 つ失敗するたびに届き、全部が終わると切れる。
pub(crate) type Preparing = [Receiver<()>; 2];

/// 全部が終わるまで待つ。失敗したものか、時間内に終わらないものがあれば false。
pub(crate) fn ended_well(preparing: &Preparing) -> bool {
    let start = Instant::now();
    let mut well = true;
    for one in preparing {
        loop {
            match one.recv_timeout(LIMIT.saturating_sub(start.elapsed())) {
                // 失敗したものがあっても、ほかのものを待つ
                Ok(()) => well = false,
                Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) => return false,
            }
        }
    }
    well
}

impl Core {
    pub fn project_branches(&self, project: ProjectId) -> Result<Vec<Branch>, Message> {
        // リンクを通した別の書き方でも、同じ所と分かるように
        let real = |path: &str| Path::new(path).canonicalize().ok();
        let tasks = self.board()?.tasks.into_iter().filter_map(|task| Some((task.id, real(&task.folder?)?)));
        let tasks: Vec<_> = tasks.collect();
        let using = |folder: &str| {
            let at = real(folder)?;
            tasks.iter().find(|(_, folder)| folder.starts_with(&at)).map(|(task, _)| *task)
        };
        let all = self.tasks()?.branches(project).map_err(task_error)?.into_iter();
        let one =
            |Known { name, remote, folder }| Branch { name, remote, task: folder.as_deref().and_then(using), folder };
        Ok(all.map(one).collect())
    }

    /// 起点を決めていないときに使うブランチの名前。プロジェクトの設定は見ない。
    pub fn default_base(&self, project: ProjectId) -> Result<Option<String>, Message> {
        self.everywhere(project)?
            .map_or_else(|| self.tasks()?.default_base(project).map_err(task_error), |b| Ok(Some(b)))
    }

    /// 全体の設定で決めてある起点。このプロジェクトに無ければ None。
    fn everywhere(&self, project: ProjectId) -> Result<Option<String>, Message> {
        let base = self.config_now()?.changes.base;
        let known = || self.tasks()?.branches(project).map_err(task_error);
        Ok(Some(base).filter(|base| !base.is_empty() && known().is_ok_and(|all| all.iter().any(|b| b.name == *base))))
    }

    /// リモートのブランチの、最新のものを取る。取れたら true。
    pub fn fetch_branches(&self, project: ProjectId) -> Result<bool, Message> {
        self.tasks()?.fetch_branches(project).map_err(task_error)
    }

    /// これから、`base` から worktree を作りそうなので、先に用意しておく。
    pub fn prepare_worktree(&self, project: ProjectId, base: &str) -> Result<(), Message> {
        self.tasks()?.prepare(project, base).map_err(task_error)
    }

    /// 一覧に足す。`making` のあるものは、まだ使えない。続けて、別のスレッドで `make_task` を呼ぶ。
    pub fn new_task(&self, project: ProjectId, title: &str, plan: Plan) -> Result<Task, Message> {
        self.new_task_by(project, title, plan, &By::default()).map(|(task, _)| task)
    }

    /// 作業する所がもう決まっていれば、始めた準備（`route_added`）も返す。worktree なら、できた後に始める。
    pub(crate) fn new_task_by(
        &self,
        project: ProjectId,
        title: &str,
        mut plan: Plan,
        by: &By,
    ) -> Result<(Task, Option<Preparing>), Message> {
        // 決めていなければ、プロジェクトの設定のもの
        if let Place::New { base, .. } = &mut plan.place
            && base.trim().is_empty()
        {
            let own = self.config_now()?.projects.get(&self.project_path(project)?).map(|own| own.base.clone());
            *base = match own.filter(|base| !base.is_empty()) {
                Some(own) => own,
                None => self.everywhere(project)?.unwrap_or_default(),
            };
        }
        if let Some(launch) = &plan.launch {
            self.starter(&launch.command)?;
        }
        let settled = plan.place == Place::Project;
        let task = self.tasks()?.add_task(project, title, plan).map_err(task_error)?;
        // 並びは、読むと保存される
        if !by.is_empty() {
            self.made_by(task.id, &self.layout(task.id).unwrap_or_default(), by);
        }
        let preparing = settled.then(|| self.route_added(task.id, by));
        Ok((task, preparing))
    }

    /// 出来事のスクリプトが作ったタスクなら、初めからあるタブも、スクリプトが作ったもの。
    fn made_by(&self, task: TaskId, layout: &Layout, by: &By) {
        // もう閉じられたものは飛ばす
        for pane in layout.panes() {
            let _ = self.record_maker(TerminalId { task, number: pane.id }, by);
        }
    }

    /// 残っていることを、終わるまで行う。止まったら、その理由を一覧に残す。
    pub fn make_task(&self, task: TaskId) -> Result<(), Message> {
        self.make_task_by(task, &Asked::default()).map(drop)
    }

    /// 返すのは、待った準備に、失敗したものがあったか。
    pub(crate) fn make_task_by(&self, task: TaskId, asked: &Asked) -> Result<bool, Message> {
        let Some(mut maker) = self.tasks()?.make(task).map_err(task_error)? else { return Ok(false) };
        self.tell(Change::Board);
        let done = self.make(task, &mut maker, asked);
        maker.error = done.clone().err();
        drop(maker);
        self.tell(Change::Board);
        done
    }

    /// 止まったタスクの続きを、終わるまで行う。`skip` なら、止まった所を飛ばす（worktree なら、プロジェクトのフォルダで作業する）。
    pub fn resume_task(&self, task: TaskId, skip: bool) -> Result<(), Message> {
        if skip {
            let tasks = self.tasks()?;
            let settled = tasks.folder(task).is_ok();
            tasks.skip(task).map_err(task_error)?;
            if !settled {
                drop(self.route_added(task, &By::default()));
            }
            self.tell(Change::Board);
        }
        self.make_task(task)
    }

    fn make(&self, task: TaskId, maker: &mut Maker, asked: &Asked) -> Result<bool, Message> {
        let settled = maker.plan.place == Place::Project;
        self.name(maker);
        let Finished { stale, incomplete } = maker.make_worktree(|| self.tell(Change::Board)).map_err(task_error)?;
        if stale || incomplete {
            self.tell(Change::Made { stale, incomplete });
        }
        // 準備を待つ間も、タスクを消せるように
        maker.start();
        if maker.plan.launch.is_some() {
            self.clear_tabs(task)?;
        }
        let preparing = (!settled).then(|| self.route_added(task, &asked.by));
        let unprepared = asked.wait && preparing.is_some_and(|preparing| !ended_well(&preparing));
        if let Some(launch) = maker.plan.launch.clone() {
            self.tell(Change::Board);
            self.launch(task, &launch, asked)?;
        }
        maker.finish().map_err(task_error)?;
        Ok(unprepared)
    }

    /// 空けてある名前を、プラグインに付けてもらう。付けられなければ、いつもの付け方にする。
    fn name(&self, maker: &mut Maker) {
        let Some(namer) = maker.plan.namer.take() else { return };
        let Task { project, title, .. } = maker.task();
        let named = self.generate_names(*project, &namer, title);
        let mut unused = String::new();
        let (branch, folder) = match &mut maker.plan.place {
            Place::New { branch, folder, .. } => (branch, folder),
            Place::Existing { folder, .. } => (&mut unused, folder),
            Place::Project => return,
        };
        if let Some(names) = named {
            let fill = |own: &mut String, named| own.trim().is_empty().then(|| *own = named);
            fill(folder, names.worktree);
            fill(branch, names.branch);
        }
        maker.named();
        self.tell(Change::Board);
    }

    /// 決めてあるものを始める前に、タブを片付ける。初めからあるものは、まだ誰も使っていない。やり直しなら、前に始めかけたもの。
    /// 動いているセットアップのコマンドは、止めない。
    // shortcut: やり直すと、終わったセットアップの出力も閉じる。読み返したいと言われたら、そのタブも覚えて残す
    fn clear_tabs(&self, task: TaskId) -> Result<(), Message> {
        let preparing = self.setups.watching();
        for pane in self.layout(task)?.panes() {
            if !preparing.contains(&TerminalId { task, number: pane.id }) {
                self.close_pane(task, pane.id)?;
            }
        }
        Ok(())
    }

    /// 決めてあるものを、新しいタブで始める。
    fn launch(
        &self,
        task: TaskId,
        Launch { command, prompt, settings }: &Launch,
        asked: &Asked,
    ) -> Result<(), Message> {
        // 「- 」で始まる箇条書きなどが、オプションとして読まれないように
        let prompt = format!("{}{}", if prompt.trim().starts_with('-') { " " } else { "" }, prompt.trim());
        let args: Vec<_> = Some(prompt).filter(|prompt| !prompt.is_empty()).into_iter().collect();
        let by = asked.by.env().map(|(_, by)| by);
        let started = self
            .run(command, json!({ "task": task, "tab": asked.tab, "args": args, "settings": settings, "by": by }))
            .map(drop);
        // 何も開かれなければ、いつものターミナルを出す
        let layout = self.arrange(task, |layout| {
            if layout.groups.is_empty() {
                layout.add(TERMINAL);
            }
        })?;
        self.made_by(task, &layout, &asked.by);
        started
    }
}

/// すぐに使えるタスク。
#[cfg(test)]
#[derive(Debug)]
pub struct Added {
    pub task: Task,
}

#[cfg(test)]
impl Core {
    /// 使えるようになるまで待つ。`worktree` は、作る worktree のブランチの名前（空なら、題名から）。
    pub fn add_task(&self, project: ProjectId, title: &str, worktree: Option<&str>) -> Result<Added, Message> {
        let place = |branch: &str| Place::New { branch: branch.into(), base: String::new(), folder: String::new() };
        let place = worktree.map(place).unwrap_or_default();
        let id = self.new_task(project, title, Plan { place, ..Plan::default() })?.id;
        self.make_task(id)?;
        let task = self.board()?.tasks.into_iter().find(|task| task.id == id);
        Ok(Added { task: task.expect("足したばかり") })
    }
}

#[cfg(test)]
mod tests {
    use std::{
        path::PathBuf,
        process::Command,
        sync::{Arc, Mutex},
    };

    use serde_json::Value;
    use task::Step;

    use super::*;

    /// 1 回コミットしたリポジトリのプロジェクトと、プラグイン x のあるアプリ。x の start は、渡されたものを `ran` に書き足す。
    struct Room {
        data: tempfile::TempDir,
        core: Core,
        project: ProjectId,
        told: Arc<Mutex<Vec<Change>>>,
    }

    impl Room {
        fn new() -> Self {
            let data = tempfile::tempdir().unwrap();
            let core = Core::open(data.path(), "/no/such/program".into(), "".into());
            let told = Arc::new(Mutex::new(vec![]));
            let log = told.clone();
            let _ = core.changed.set(Box::new(move |change| log.lock().unwrap().push(change)));
            let web = data.path().canonicalize().unwrap().join("web");
            std::fs::create_dir(&web).unwrap();
            let project = core.add_project(web.to_str().unwrap()).unwrap().id;
            let room = Self { data, core, project, told };
            room.git(&["init", "-q", "-b", "main"]);
            room.git(&["commit", "-q", "--allow-empty", "-m", "first"]);
            room.git(&["branch", "dev"]);
            let plugin = room.data.path().join("plugins/x");
            std::fs::create_dir_all(&plugin).unwrap();
            let manifest = "id = 'x'\n[[commands]]\nid = 'go'\ntitle = 'Go'\nrun = 'go.sh'\n[[commands]]\nid = 'start'\ntitle = 'X'\nrun = 'go.sh'\nprompt = true\n[[settings]]\nkey = 'word'\ntitle = 'W'\ndefault = ''\n";
            std::fs::write(plugin.join("plugin.toml"), manifest).unwrap();
            room.script("");
            room.core.run("plugin.enable", json!({ "plugin": "x" })).unwrap();
            room
        }

        fn web(&self) -> PathBuf {
            self.data.path().canonicalize().unwrap().join("web")
        }

        fn git(&self, args: &[&str]) {
            let who = ["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false"];
            let ended = Command::new("git").arg("-C").arg(self.web()).args(who).args(args).status();
            assert!(ended.unwrap().success());
        }

        /// start が、書き足した後にすること。
        fn script(&self, then: &str) {
            let path = self.data.path().join("plugins/x/go.sh");
            let body = format!(
                "#!/bin/sh\necho \"$TASK_ID|$PLUGIN_WORD$*|$(pwd -P)\" >> '{}'\n{then}\n",
                self.ran().display()
            );
            std::fs::write(&path, body).unwrap();
            std::fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        }

        fn ran(&self) -> PathBuf {
            self.data.path().join("ran")
        }

        fn new_task(&self, title: &str, place: Place, prompt: Option<&str>) -> TaskId {
            let launch = prompt.map(|prompt| Launch {
                command: "x.start".into(),
                prompt: prompt.into(),
                settings: [("word".into(), "own".into())].into(),
            });
            self.core.new_task(self.project, title, Plan { place, launch, namer: None }).unwrap().id
        }

        /// 状態の印の出ているタスク。
        fn marked(&self) -> Vec<(TaskId, terminal::Status)> {
            self.core.active().unwrap().into_iter().filter_map(|one| Some((one.task, one.status?))).collect()
        }

        fn task(&self, task: TaskId) -> Task {
            self.core.board().unwrap().tasks.into_iter().find(|one| one.id == task).unwrap()
        }

        fn add(&self, mut args: Value) -> Result<Value, String> {
            args["project"] = json!(self.project);
            self.core.run("task.add", args).map_err(|e| e.key)
        }
    }

    fn new(branch: &str, base: &str) -> Place {
        Place::New { branch: branch.into(), base: base.into(), folder: String::new() }
    }

    #[test]
    fn what_was_chosen_starts_in_the_new_worktree() {
        let room = Room::new();
        let task = room.new_task("", new("", ""), Some(" fix it\nplease "));
        assert_eq!(room.task(task).title, "fix it");
        let waiting = room.core.run("tab.open", json!({ "task": task })).unwrap_err().key;
        assert_eq!(waiting, "error-task-making", "まだ、開く所が無い");
        assert_eq!(room.marked(), [(task, terminal::Status::Error)], "始めていなければ、止まっている");
        room.core.make_task(task).unwrap();
        let folder = room.web().with_file_name("web.worktrees").join("fix-it");
        assert_eq!((room.task(task).making, room.task(task).folder.as_deref()), (None, folder.to_str()));
        let ran = std::fs::read_to_string(room.ran()).unwrap();
        assert_eq!(ran, format!("{}|ownfix it\nplease|{}\n", task.0, folder.display()));
        assert_eq!(room.core.layout(task).unwrap().panes().len(), 1, "何も開かれなければ、いつものターミナル");
        assert!(room.told.lock().unwrap().iter().all(|change| !matches!(change, Change::Made { .. })));
        assert_eq!(room.marked(), []);
        // worktree も指示も無しでも、始められる
        let plain = room.new_task("b", Place::Project, Some(" "));
        let focus = || room.core.run("tab.focus", json!({ "tab": format!("{}.1", plain.0) })).unwrap();
        let shown = || room.told.lock().unwrap().contains(&Change::Show { task: plain });
        focus();
        assert!(!shown(), "始めたものがタブを前に出しても、利用者の見ている所は変えない");
        room.core.make_task(plain).unwrap();
        let ran = std::fs::read_to_string(room.ran()).unwrap();
        assert!(ran.ends_with(&format!("\n{}|own|{}\n", plain.0, room.web().display())), "{ran}");
    }

    #[test]
    fn names_left_blank_are_filled_by_a_plugin_or_the_usual_way() {
        let room = Room::new();
        let at = room.data.path().join("plugins/x/plugin.toml");
        let more = "[[settings]]\nkey = 'ai'\ntitle = 'A'\ndefault = true\n[names]\nrun = 'go.sh'\nsetting = 'ai'\n";
        std::fs::write(&at, std::fs::read_to_string(&at).unwrap() + more).unwrap();
        let make = |title: &str, branch: &str, folder: &str| {
            let place = Place::New { branch: branch.into(), base: String::new(), folder: folder.into() };
            let plan = Plan { place, launch: None, namer: Some("x".into()) };
            let task = room.core.new_task(room.project, title, plan).unwrap().id;
            room.core.make_task(task).unwrap();
            let folder = PathBuf::from(room.task(task).folder.unwrap());
            let branch =
                Command::new("git").arg("-C").arg(&folder).args(["branch", "--show-current"]).output().unwrap();
            let name = folder.file_name().unwrap().to_str().unwrap().to_owned();
            [name, String::from_utf8(branch.stdout).unwrap().trim().to_owned()]
        };
        room.script("echo ai-tree; echo ai/branch");
        assert_eq!(make("a", "", ""), ["ai-tree", "ai/branch"]);
        assert_eq!(make("b", "own/b", " "), ["ai-tree-2", "own/b"], "入力したものは変えない");
        assert_eq!(make("c", "", "own"), ["own", "ai/branch-2"]);
        room.script("exit 1");
        assert_eq!(make("usual one", "", ""), ["usual-one", "usual-one"], "付けられなければ、タスクの名前から");
    }

    #[test]
    fn what_stopped_can_be_tried_again_from_there_or_left_out() {
        let room = Room::new();
        room.script("echo why >&2; exit 1");
        let task = room.new_task("a", new("", ""), Some("go"));
        assert_eq!(room.core.make_task(task).unwrap_err().key, "error-plugin-failed");
        let Task { folder, making, .. } = room.task(task);
        let making = making.unwrap();
        assert_eq!((making.step, making.error.unwrap().key.as_str()), (None, "error-plugin-failed"));
        assert!(folder.is_some(), "worktree は、できている");
        room.script("");
        room.core.resume_task(task, false).unwrap();
        assert_eq!((room.task(task).making, room.task(task).folder), (None, folder));
        assert_eq!(std::fs::read_to_string(room.ran()).unwrap().lines().count(), 2);
        // 作る前に、起点が消えた
        let task = room.new_task("b", new("", "dev"), None);
        room.git(&["branch", "-D", "dev"]);
        assert_eq!(room.core.make_task(task).unwrap_err().key, "error-worktree-base");
        room.core.resume_task(task, true).unwrap();
        assert_eq!((room.task(task).making, room.task(task).folder), (None, None), "プロジェクトのフォルダで作業する");
        // 止まったままでも、外から開けて、消せる
        let task = room.new_task("c", new("", ""), None);
        for id in ["task.open", "task.remove"] {
            assert_eq!(room.core.run(id, json!({ "task": task })), Ok(Value::Null), "{id}");
        }
    }

    #[test]
    fn a_task_made_from_outside_is_ready_or_leaves_nothing() {
        let room = Room::new();
        let task = room.add(json!({ "title": "a", "base": "dev", "agent": "x", "prompt": "- go" })).unwrap();
        let listed = room.core.run("task.list", Value::Null).unwrap()[0].clone();
        assert_eq!((&listed["id"], &listed["making"]), (&task, &Value::Null));
        assert!(std::fs::read_to_string(room.ran()).unwrap().contains("| - go|"), "オプションとして読まれない形で渡る");
        let going_on = room.add(json!({ "title": "b", "checkout": "dev" })).unwrap();
        let used = room.core.run("project.branches", json!({ "project": room.project })).unwrap();
        let used = used.as_array().unwrap().iter().find(|branch| branch["name"] == "dev").unwrap().clone();
        assert_eq!(used["task"], going_on);
        for (args, expected) in [
            (json!({ "title": "c", "checkout": "dev" }), "error-worktree-branch-in-use"),
            (json!({ "title": "c", "checkout": "main" }), "error-worktree-branch-in-use"),
            (json!({ "title": "c", "checkout": "dev", "base": "main" }), "error-command-arguments"),
            (json!({ "title": "c", "base": "typo" }), "error-worktree-base"),
            (json!({ "title": "c", "prompt": "go" }), "error-command-arguments"),
            (json!({ "title": "c", "agent": "typo" }), "error-plugin-unknown"),
            // 始めるものとして選べないコマンド
            (json!({ "title": "c", "agent": "x.go" }), "error-command-unknown"),
        ] {
            assert_eq!(room.add(args.clone()), Err(expected.into()), "{args}");
        }
        // 起点を書かなければ、プロジェクトの設定のもの
        let usual = |branch: &str| {
            let value = json!({ "key": "changes.base", "value": branch, "project": room.project });
            room.core.run("config.set", value).unwrap();
        };
        usual("typo");
        assert_eq!(room.add(json!({ "title": "d", "worktree": true })), Err("error-worktree-base".into()));
        let chosen = room.add(json!({ "title": "d", "base": "main" })).unwrap();
        room.core.run("task.remove", json!({ "task": chosen })).unwrap();
        usual("");
        // 全体の設定は、そのプロジェクトにあるブランチのときだけ使う
        let everywhere = |branch: &str| {
            room.core.run("config.set", json!({ "key": "changes.base", "value": branch })).unwrap();
            room.core.default_base(room.project).unwrap()
        };
        assert_eq!([everywhere("dev"), everywhere("typo")].map(Option::unwrap), ["dev", "main"]);
        let made = room.add(json!({ "title": "e", "worktree": true })).unwrap();
        room.core.run("task.remove", json!({ "task": made })).unwrap();
        everywhere("");
        room.script("exit 1");
        let failed = room.add(json!({ "title": "gone", "worktree": true, "agent": "x" }));
        assert_eq!(failed, Err("error-plugin-failed".into()));
        assert_eq!(room.core.board().unwrap().tasks.len(), 2);
        assert!(!room.web().with_file_name("web.worktrees").join("gone").exists());
    }

    #[test]
    fn removing_a_task_that_is_being_made_stops_it() {
        let room = Room::new();
        let hook = room.web().join(".git/hooks/post-checkout");
        std::fs::create_dir_all(hook.parent().unwrap()).unwrap();
        std::fs::write(&hook, "#!/bin/sh\nsleep 600\n").unwrap();
        std::fs::set_permissions(&hook, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        let slow = room.new_task("slow", new("", ""), None);
        std::thread::scope(|scope| {
            let making = scope.spawn(|| room.core.make_task(slow));
            while room.task(slow).making.unwrap().step != Some(Step::Create) {
                std::thread::yield_now();
            }
            assert_eq!(room.marked(), [(slow, terminal::Status::Working)]);
            room.core.remove_task(slow, false, &crate::Cleanup::Run).unwrap();
            assert_eq!(making.join().unwrap().unwrap_err().key, "error-task-stopped");
        });
        assert_eq!(room.core.board().unwrap().tasks, []);
        assert!(!room.web().with_file_name("web.worktrees").join("slow").exists());
    }
}
