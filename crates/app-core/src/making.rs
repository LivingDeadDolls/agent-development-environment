//! 新しいタスクを、裏で使えるようにする。worktree を作り、決めてあるもの（プラグインのコマンド）を始める。
//! 何が残っているかは、一覧と一緒に保存してある（`task::Plan`）。止まっても、続きから行える。

use std::{path::Path, sync::mpsc::Receiver};

use kernel::{Message, TaskId};
use layout::Layout;
use serde::Serialize;
use serde_json::json;
use task::{Finished, Known, Launch, Maker, Place, Plan, ProjectId, Rules, Task, TaskError};
use terminal::TerminalId;

use crate::{Change, Core, errors::task_error, events::By, panes::TERMINAL};

/// worktree の起点に選べるブランチ。
#[derive(Debug, Serialize)]
pub struct Branch {
    pub name: String,
    pub remote: bool,
    pub folder: Option<String>,
    /// `folder` で作業しているタスク
    pub task: Option<TaskId>,
}

/// 始めるもののうち、画面のある会話。続きは、相手のプラグイン。
pub(crate) const CHAT_WITH: &str = "chat.";

/// 外から頼まれたものに、付いてくること。
#[derive(Default)]
pub(crate) struct Asked {
    pub by: By,
    /// 呼んだタブ。始めるものに伝える
    pub tab: Option<String>,
    /// プラグインの準備が終わるまで待ってから、始める
    pub wait: bool,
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

    /// 一覧に足す。`making` のあるものは、まだ使えない。続けて、別のスレッドで `make_task` を呼ぶ。
    pub fn new_task(&self, project: ProjectId, title: &str, plan: Plan) -> Result<Task, Message> {
        self.new_task_by(project, title, plan, &By::default()).map(|(task, _)| task)
    }

    /// 作業する所がもう決まっていれば、始めたプラグインの準備（`route_added`）も返す。worktree なら、できた後に始める。
    pub(crate) fn new_task_by(
        &self,
        project: ProjectId,
        title: &str,
        mut plan: Plan,
        by: &By,
    ) -> Result<(Task, Option<Receiver<()>>), Message> {
        // 並べているだけのフォルダで、いくつものタスクを混ぜて作業させない
        if self.is_scratch(project)? {
            return Ok((self.new_scratch_task(title, plan.launch)?, None));
        }
        if let Some(launch) = &plan.launch {
            self.check_launch(launch)?;
        }
        let vacant = match &plan.place {
            // もうどこかで使っていて、どのタスクのものでもなければ、そこで作業する
            Place::Existing { branch, .. } => self.vacant(project, branch)?,
            _ => None,
        };
        self.fill_base(&mut plan.place, &self.project_path(project)?)?;
        let settled = vacant.is_some() || plan.place == Place::Project;
        let tasks = self.tasks()?;
        let task = self.add_titled(title, plan.launch.clone(), |title, launch| match vacant {
            Some(folder) => tasks.add_task_in(project, title, &folder, launch),
            None => tasks.add_task(project, title, Plan { launch, ..plan }),
        })?;
        self.made_by(task.id, &self.layout(task.id).unwrap_or_default(), by);
        let preparing = settled.then(|| self.route_added(task.id, by));
        Ok((task, preparing))
    }

    /// `add` で、一覧に足す。名前を決めていなければ、中の会話の題に合わせる（付くまでは、最初の指示の 1 行目か、決まった名前）。
    pub(crate) fn add_titled(
        &self,
        title: &str,
        launch: Option<Launch>,
        add: impl FnOnce(&str, Option<Launch>) -> Result<Task, TaskError>,
    ) -> Result<Task, Message> {
        let blank = title.trim().is_empty();
        let prompted = launch.as_ref().is_some_and(|launch| !launch.prompt.trim().is_empty());
        let own = self.untitled();
        let mut task = add(if blank && !prompted { &own } else { title }, launch).map_err(task_error)?;
        if blank {
            self.name_by_itself(task.id)?;
            task.auto = true;
        }
        Ok(task)
    }

    /// 起点を選んでいなければ、`project`（フォルダ）の設定で決めてあるものにする。
    fn fill_base(&self, place: &mut Place, project: &str) -> Result<(), Message> {
        if let Place::New { base, .. } = place
            && base.trim().is_empty()
        {
            *base = self.config_now()?.worktree_in(project).base;
        }
        Ok(())
    }

    /// プロジェクトのフォルダで作業しているタスクを、worktree に移す。できるまで戻らない。中のものは、元のフォルダで動き続ける。
    pub fn move_out(&self, task: TaskId, mut place: Place) -> Result<(), Message> {
        let tasks = self.tasks()?;
        self.fill_base(&mut place, &tasks.project_folder(task).map_err(task_error)?)?;
        let named = !matches!(&place, Place::New { branch, .. } if branch.trim().is_empty());
        let found = self.board()?.tasks.into_iter().find(|one| one.id == task).filter(|_| !named);
        let naming = found.map(|task| self.name_branch(task.project, &task.title));
        let suggest = |stop: &_| naming.and_then(|wait| wait(stop));
        let Finished { stale, incomplete } =
            tasks.move_out(task, &place, &self.worktree_rules(task)?, suggest).map_err(task_error)?;
        drop(self.route_added(task, &By::default()));
        if stale || incomplete {
            self.tell(Change::Made { stale, incomplete });
        }
        self.tell(Change::Board);
        Ok(())
    }

    /// `move_out` を、途中でやめさせる。
    pub fn stop_moving(&self, task: TaskId) -> Result<(), Message> {
        self.tasks()?.stop_making(Some(task));
        Ok(())
    }

    /// 出来事のスクリプトが作ったタスクなら、初めからあるタブも、スクリプトが作ったもの。
    fn made_by(&self, task: TaskId, layout: &Layout, by: &By) {
        layout.panes().iter().for_each(|pane| self.events.made(TerminalId { task, number: pane.id }, by));
    }

    /// 残っていることを、終わるまで行う。止まったら、その理由を一覧に残す。
    pub fn make_task(&self, task: TaskId) -> Result<(), Message> {
        self.make_task_by(task, &Asked::default()).map(drop)
    }

    /// 返すのは、待ったプラグインの準備に、失敗したものがあったか。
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
        let usual = if settled { Default::default() } else { self.worktree_rules(task)? };
        // origin に最新のものを聞いている間に、名前を付けてもらう
        let naming = maker.unnamed().map(|(project, title)| self.name_branch(project, title));
        let suggest = |stop: &_| naming.and_then(|wait| wait(stop));
        let Finished { stale, incomplete } =
            maker.make_worktree(&usual, suggest, || self.tell(Change::Board)).map_err(task_error)?;
        if stale || incomplete {
            self.tell(Change::Made { stale, incomplete });
        }
        // 準備を待つ間も、タスクを消せるように
        maker.start();
        let preparing = (!settled).then(|| self.route_added(task, &asked.by));
        // 終わると切れる。どのスクリプトにも、時間の上限がある
        let unprepared = asked.wait && preparing.is_some_and(|preparing| preparing.iter().count() > 0);
        if let Some(launch) = maker.plan.launch.clone() {
            self.tell(Change::Board);
            self.launch(task, &launch, asked)?;
        }
        maker.finish().map_err(task_error)?;
        Ok(unprepared)
    }

    /// このタスクのプロジェクトでの、worktree の作り方。
    fn worktree_rules(&self, task: TaskId) -> Result<Rules, Message> {
        let project = self.tasks()?.project_folder(task).map_err(task_error)?;
        let config::Worktree { place, prefix, .. } = self.config_now()?.worktree_in(&project);
        Ok(Rules { place, prefix })
    }

    /// 決めてあるものを始める。それが、タスクの 1 つ目のタブになる。
    fn launch(&self, task: TaskId, launch: &Launch, asked: &Asked) -> Result<(), Message> {
        let Launch { command, prompt, with } = launch;
        // 初めからあるタブは、まだ誰も使っていない。やり直しなら、前に始めかけたもの
        for pane in self.layout(task)?.panes() {
            self.close_pane(task, pane.id)?;
        }
        let prompt = Some(prompt.trim()).filter(|prompt| !prompt.is_empty());
        let by = asked.by.env().map(|(_, by)| by);
        let started = if let Some(agent) = command.strip_prefix(CHAT_WITH) {
            self.run("chat.open", json!({ "task": task, "agent": agent, "text": prompt, "by": by }))
        } else {
            // 「- 」で始まる箇条書きなどが、オプションとして読まれないように
            let args = prompt.map(|prompt| if prompt.starts_with('-') { format!(" {prompt}") } else { prompt.into() });
            let args: Vec<String> = args.into_iter().collect();
            self.run(command, json!({ "task": task, "tab": asked.tab, "args": args, "with": with, "by": by }))
        };
        let started = started.map(drop);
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
pub struct Added {
    pub task: Task,
}

#[cfg(test)]
impl Core {
    // shortcut: 並んで進めているブランチの試験が、この形で呼んでいる。全部が入ったら、`new_task` に置き換えて消す
    pub fn add_task(&self, project: ProjectId, title: &str, _: Option<&str>) -> Result<Added, Message> {
        self.new_task(project, title, Plan::default()).map(|task| Added { task })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::{
        path::PathBuf,
        process::Command,
        sync::{Arc, Mutex},
    };

    use serde_json::Value;
    use task::Step;

    use super::*;

    /// 1 回コミットしたリポジトリのプロジェクトと、プラグイン x のあるアプリ。x の start は、渡されたものを `ran` に書き足す。
    pub(crate) struct Room {
        data: tempfile::TempDir,
        pub core: Core,
        pub project: ProjectId,
        told: Arc<Mutex<Vec<Change>>>,
    }

    impl Room {
        pub fn new() -> Self {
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
            let manifest = "id = 'x'\nagent_run = 'go.sh'\n[[commands]]\nid = 'go'\ntitle = 'Go'\nrun = 'go.sh'\n[[commands]]\nid = 'start'\ntitle = 'X'\nrun = 'go.sh'\nprompt = true\n[[settings]]\nkey = 'model'\ntitle = ''\ndefault = 'a'\nchoices = ['a', 'b']\n";
            std::fs::write(plugin.join("plugin.toml"), manifest).unwrap();
            room.script("");
            room.core.run("plugin.enable", json!({ "plugin": "x" })).unwrap();
            room
        }

        pub fn web(&self) -> PathBuf {
            self.data.path().canonicalize().unwrap().join("web")
        }

        pub fn git(&self, args: &[&str]) {
            self.ask(args);
        }

        pub fn ask(&self, args: &[&str]) -> String {
            let who = ["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false"];
            let ended = Command::new("git").arg("-C").arg(self.web()).args(who).args(args).output().unwrap();
            assert!(ended.status.success(), "{args:?}: {}", String::from_utf8_lossy(&ended.stderr));
            String::from_utf8(ended.stdout).unwrap()
        }

        /// start が、書き足した後にすること。
        pub fn script(&self, then: &str) {
            let path = self.data.path().join("plugins/x/go.sh");
            let body = format!("#!/bin/sh\necho \"$TASK_ID|$*|$(pwd -P)\" >> '{}'\n{then}\n", self.ran().display());
            std::fs::write(&path, body).unwrap();
            std::fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        }

        pub fn ran(&self) -> PathBuf {
            self.data.path().join("ran")
        }

        fn new_task(&self, title: &str, place: Place, prompt: Option<&str>) -> TaskId {
            let launch =
                prompt.map(|prompt| Launch { command: "x.start".into(), prompt: prompt.into(), ..Launch::default() });
            self.core.new_task(self.project, title, Plan { place, launch }).unwrap().id
        }

        /// 状態の印の出ているタスク。
        fn marked(&self) -> Vec<(TaskId, terminal::Status)> {
            self.core.active().unwrap().into_iter().filter_map(|one| Some((one.task, one.status?))).collect()
        }

        pub fn task(&self, task: TaskId) -> Task {
            self.core.board().unwrap().tasks.into_iter().find(|one| one.id == task).unwrap()
        }

        pub fn add(&self, mut args: Value) -> Result<Value, String> {
            args["project"] = json!(self.project);
            self.core.run("task.add", args).map_err(|e| e.key)
        }
    }

    fn new(branch: &str, base: &str) -> Place {
        Place::new(branch, base)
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
        assert_eq!(ran, format!("{}|fix it\nplease|{}\n", task.0, folder.display()));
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
        assert!(ran.ends_with(&format!("\n{}||{}\n", plain.0, room.web().display())), "{ran}");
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
        // 止まったままでも、外から開けて、片付けられて、消せる
        let task = room.new_task("c", new("", ""), None);
        for id in ["task.open", "task.archive", "task.remove"] {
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
        room.script("exit 1");
        let failed = room.add(json!({ "title": "gone", "worktree": true, "agent": "x" }));
        assert_eq!(failed, Err("error-plugin-failed".into()));
        assert_eq!(room.core.board().unwrap().tasks.len(), 2);
        assert!(!room.web().with_file_name("web.worktrees").join("gone").exists());
    }

    #[test]
    fn what_starts_can_be_set_for_this_time_only_or_be_a_chat() {
        let room = Room::new();
        room.script(&format!("echo \"model=$PLUGIN_MODEL\" >> '{}'", room.ran().display()));
        let started = |with: Value| {
            room.add(json!({ "title": "a", "agent": "x", "with": with }))?;
            Ok(std::fs::read_to_string(room.ran()).unwrap().lines().last().unwrap_or_default().to_owned())
        };
        assert_eq!(started(json!({ "model": "b" })), Ok("model=b".to_owned()));
        assert_eq!(started(json!({})), Ok("model=a".to_owned()));
        assert_eq!(started(json!({ "model": "typo" })), Err("error-config-choice".to_owned()));
        assert_eq!(started(json!({ "typo": "b" })), Err("error-config-unknown".to_owned()));
        let alone = room.add(json!({ "title": "a", "with": { "model": "b" } }));
        assert_eq!(alone, Err("error-command-arguments".into()));
        assert_eq!(room.core.board().unwrap().tasks.len(), 2, "間違いは、作る前に分かる");
        let task = room.add(json!({ "title": "a", "agent": "chat.x", "prompt": "hi" })).unwrap();
        let kinds: Vec<_> = room
            .core
            .layout(TaskId(task.as_i64().unwrap()))
            .unwrap()
            .panes()
            .iter()
            .map(|pane| pane.kind.clone())
            .collect();
        assert_eq!(kinds, ["chat"]);
        assert_eq!(room.add(json!({ "title": "a", "agent": "chat.typo" })), Err("error-plugin-unknown".into()));
    }

    #[test]
    fn a_task_can_move_into_a_worktree_later() {
        let room = Room::new();
        let task = room.add(json!({ "title": "later" })).unwrap();
        let go = |args: Value| {
            let mut all = json!({ "task": task });
            all.as_object_mut().unwrap().extend(args.as_object().unwrap().clone());
            room.core.run("task.worktree", all).map_err(|e| e.key)
        };
        assert_eq!(go(json!({ "base": "typo" })), Err("error-worktree-base".into()));
        assert_eq!(go(json!({ "base": "dev", "checkout": "dev" })), Err("error-command-arguments".into()));
        assert_eq!(room.core.board().unwrap().tasks[0].folder, None);
        go(json!({ "base": "dev" })).unwrap();
        let folder = room.web().with_file_name("web.worktrees").join("later");
        assert_eq!(room.core.board().unwrap().tasks[0].folder.as_deref(), folder.to_str());
        assert_eq!(go(json!({})), Err("error-task-housed".into()));
    }

    #[test]
    fn a_worktree_is_made_in_the_way_decided_for_the_project() {
        let room = Room::new();
        let set = |key: &str, value: &str, project: Option<ProjectId>| {
            let args = json!({ "key": format!("worktree.{key}"), "value": value, "project": project });
            room.core.run("config.set", args).map_err(|e| e.key)
        };
        set("prefix", "x/", None).unwrap();
        set("base", "typo", None).unwrap();
        assert_eq!(room.add(json!({ "title": "a", "worktree": true })), Err("error-worktree-base".into()));
        room.git(&["commit", "-q", "--allow-empty", "-m", "later"]);
        assert_eq!(set("base", "dev", Some(room.project)), Ok(json!("dev")));
        set("place", ".trees", Some(room.project)).unwrap();
        assert_eq!(set("create", "maybe", Some(room.project)), Err("error-config-choice".into()));
        room.add(json!({ "title": "a", "worktree": true })).unwrap();
        let folder = room.web().join(".trees/x-a");
        let heads = [&folder, &room.web()].map(|at| {
            let ended = Command::new("git").arg("-C").arg(at).args(["rev-list", "--count", "HEAD"]).output().unwrap();
            String::from_utf8(ended.stdout).unwrap().trim().to_owned()
        });
        assert_eq!(heads, ["1", "2"], "dev は、main より 1 つ前");
        let listed = room.core.run("config.list", json!({ "project": room.project })).unwrap();
        let listed = listed.as_array().unwrap().iter().map(|one| (one["key"].as_str().unwrap(), &one["value"]));
        let listed = listed.filter_map(|(key, value)| Some(format!("{}={value}", key.strip_prefix("worktree.")?)));
        let mut listed: Vec<_> = listed.collect();
        // 並びは、いっしょに組み立てる crate で変わる（serde_json の preserve_order）
        listed.sort();
        assert_eq!(listed, ["base=\"dev\"", "create=true", "place=\".trees\"", "prefix=\"x/\"", "tidy_days=0"]);
        room.core.run("config.reset", json!({ "key": "worktree.base", "project": room.project })).unwrap();
        assert_eq!(
            room.add(json!({ "title": "b", "worktree": true })),
            Err("error-worktree-base".into()),
            "全体の設定に戻る"
        );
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
            room.core.remove_task(slow, false).unwrap();
            assert_eq!(making.join().unwrap().unwrap_err().key, "error-task-stopped");
        });
        assert_eq!(room.core.board().unwrap().tasks, []);
        assert!(!room.web().with_file_name("web.worktrees").join("slow").exists());
    }
}
