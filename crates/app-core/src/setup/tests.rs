use std::process::Command;

use serde_json::{Value, json};

use super::*;

/// git で管理しているプロジェクトが 1 つある、端末ホストを起動できないアプリ。
struct App {
    data: tempfile::TempDir,
    web: PathBuf,
    core: Core,
    project: Value,
}

impl App {
    fn new() -> Self {
        let data = tempfile::tempdir().unwrap();
        let web = data.path().canonicalize().unwrap().join("web");
        std::fs::create_dir(&web).unwrap();
        let core = Core::open(data.path(), "/no/such/program".into(), "".into());
        let project = core.run("project.add", json!({ "folder": web })).unwrap();
        let app = Self { data, web, core, project };
        app.git(&["init", "-q"]);
        app.git(&["commit", "-q", "--allow-empty", "-m", "first"]);
        app
    }

    fn git(&self, args: &[&str]) {
        let who = ["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false"];
        assert!(Command::new("git").arg("-C").arg(&self.web).args(who).args(args).status().unwrap().success());
    }

    fn set(&self, item: &str, value: &str) {
        let key = format!("worktree.{item}");
        self.core.run("config.set", json!({ "key": key, "value": value, "project": self.project })).unwrap();
    }

    /// リポジトリに、ファイルを置く。
    fn commit(&self, name: &str, text: &str) {
        std::fs::write(self.web.join(name), text).unwrap();
        self.git(&["add", "."]);
        self.git(&["commit", "-q", "-m", "x"]);
    }

    fn task(&self) -> (TaskId, PathBuf) {
        let task = self.core.run("task.add", json!({ "title": "x", "project": self.project, "worktree": true }));
        let task = TaskId(task.unwrap().as_i64().unwrap());
        (task, self.core.tasks().unwrap().folder(task).unwrap().into())
    }

    /// 今のものを、タブで許可したことにする。
    fn allow(&self, folder: &Path, name: &'static str) {
        let script = self.core.setups.scripts.find(folder, name).unwrap();
        let ask = Some("?".to_owned());
        let setup =
            Setup { title: "".into(), folder: script.folder.clone(), command: "".into(), files: vec![script], ask };
        let (program, env) = self.core.setups.scripts.in_tab(&setup, "/bin/sh").unwrap();
        let answer = "echo | \"$0\" job > /dev/null 2>&1";
        assert!(Command::new("/bin/sh").args(["-c", answer, &program]).envs(env).status().unwrap().success());
    }

    fn plan(&self, folder: &Path) -> Option<(String, Vec<&'static str>, Option<String>)> {
        let config = self.core.load_config().config;
        let own = config.projects.get(self.web.to_str().unwrap()).map(|own| own.worktree.clone()).unwrap_or_default();
        let setup = self.core.setups.plan(folder, own, |message| message.key)?;
        Some((setup.command, setup.files.iter().map(|script| script.name).collect(), setup.ask))
    }
}

#[test]
fn what_runs_on_creation_is_the_setting_or_else_the_files_after_they_are_allowed() {
    let app = App::new();
    let (_, folder) = app.task();
    assert_eq!(app.plan(&folder), None, "どちらも無い");
    let ask = |key: &str| Some(key.to_owned());
    app.commit(CLEANUP, "true");
    let (_, folder) = app.task();
    assert_eq!(app.plan(&folder), Some(("".into(), vec![CLEANUP], ask("setup-ask-cleanup"))));
    app.set("cleanup", "true");
    assert_eq!(app.plan(&folder), None, "設定にあれば、リポジトリのものは動かさない");
    app.set("cleanup", "");
    app.commit(SETUP, "true");
    let (_, folder) = app.task();
    let both = format!("sh -e {SETUP}");
    assert_eq!(app.plan(&folder), Some((both.clone(), vec![SETUP, CLEANUP], ask("setup-ask-both"))));
    app.allow(&folder, SETUP);
    assert_eq!(app.plan(&folder), Some((both.clone(), vec![SETUP, CLEANUP], ask("setup-ask-both"))));
    app.set("run", "ask");
    assert_eq!(app.plan(&folder), Some((both.clone(), vec![SETUP, CLEANUP], ask("setup-ask-both"))));
    app.allow(&folder, CLEANUP);
    assert_eq!(app.plan(&folder), Some((both, vec![SETUP], ask("setup-ask-files"))));
    app.set("run", "auto");
    app.set("setup", " make deps ");
    assert_eq!(app.plan(&folder), Some(("make deps".into(), vec![], None)));
    app.set("run", "ask");
    assert_eq!(app.plan(&folder), Some(("make deps".into(), vec![], ask("setup-ask"))));
    app.set("run", "never");
    assert_eq!(app.plan(&folder), None);
}

#[test]
fn a_task_is_kept_when_the_command_before_deletion_goes_wrong() {
    let app = App::new();
    let remove =
        |task, cleanup| app.core.remove_task(task, false, &cleanup).map_err(|e| (e.key, format!("{:?}", e.args)));
    app.set("cleanup", "echo why; echo \"$PWD $TASK_ID\" > ../ran; exit 3");
    let (task, folder) = app.task();
    let (key, args) = remove(task, Cleanup::Run).unwrap_err();
    assert!(key == "error-cleanup-failed" && args.contains("why"), "{key} {args}");
    let ran = folder.parent().unwrap().join("ran");
    assert_eq!(std::fs::read_to_string(&ran).unwrap(), format!("{} {}\n", folder.display(), task.0));
    assert!(folder.exists() && app.core.board().unwrap().tasks.len() == 1);
    std::fs::remove_file(&ran).unwrap();
    app.set("cleanup", "echo half; sleep 60");
    let (key, args) = remove(task, Cleanup::Run).unwrap_err();
    assert!(key == "error-cleanup-late" && args.contains("half") && folder.exists(), "{key} {args}");
    remove(task, Cleanup::Skip).unwrap();
    assert!(!folder.exists());

    // worktree を残すときと、専用のものが無いとき
    app.set("cleanup", "exit 1");
    let (kept, _) = app.task();
    app.core.remove_task(kept, true, &Cleanup::Run).unwrap();
    let plain = app.core.run("task.add", json!({ "title": "y", "project": app.project })).unwrap();
    app.core.run("task.remove", json!({ "task": plain })).unwrap();
}

#[test]
fn only_the_setup_command_inherits_the_event_that_opened_its_tab() {
    use std::os::unix::fs::PermissionsExt;

    let data = tempfile::tempdir().unwrap();
    let setups = Setups::new(data.path());
    let events = Events::default();
    let tab = TerminalId { task: TaskId(1), number: 1 };
    events.made(tab, &By::take(&mut json!({ "by": "relay/task-added" })));
    let shell = data.path().join("shell");
    let script = "#!/bin/sh\nif [ \"$1\" = -lic ]; then exec /bin/sh -c \"$2\"; fi\necho shell=${TASK_BY-unset}\n";
    std::fs::write(&shell, script).unwrap();
    std::fs::set_permissions(&shell, std::fs::Permissions::from_mode(0o755)).unwrap();
    let own = Worktree { setup: "echo setup=$TASK_BY".into(), ..Default::default() };
    let setup = setups.plan(data.path(), own, |message| message.key).unwrap();
    setups.starting.lock().unwrap().insert(tab, setup);
    let start = || Start {
        folder: data.path().display().to_string(),
        shell: shell.display().to_string(),
        env: BTreeMap::new(),
    };
    let job = setups.start(tab, start(), &events).unwrap();
    let output = Command::new(job.shell).envs(job.env).output().unwrap();
    let said = String::from_utf8(output.stdout).unwrap();
    assert!(
        output.status.success() && said.contains("setup=relay/task-added") && said.contains("shell=unset"),
        "{said}"
    );
    assert!(!setups.start(tab, start(), &events).unwrap().env.contains_key("TASK_BY"));
}

#[test]
fn a_cleanup_started_by_an_event_keeps_its_origin() {
    let app = App::new();
    app.set("cleanup", "echo \"$TASK_BY\" > ../origin");
    let (task, folder) = app.task();
    let by = "relay/task-added";
    app.core.run("task.remove", json!({ "task": task, "by": by })).unwrap();
    let origin = folder.parent().unwrap().join("origin");
    assert_eq!(std::fs::read_to_string(origin).unwrap().trim(), by);
}

#[test]
fn a_cleanup_file_runs_only_as_it_was_allowed() {
    let app = App::new();
    app.commit(CLEANUP, "touch ../cleaned\n");
    let (task, folder) = app.task();
    let remove = |task| app.core.remove_task(task, false, &Cleanup::Run).map_err(|e| e.key);
    let cleaned = folder.parent().unwrap().join("cleaned");
    assert_eq!(remove(task), Err("error-cleanup-refused".into()));
    assert!(folder.exists() && !cleaned.exists());
    app.allow(&folder, CLEANUP);
    assert_eq!(remove(task), Ok(()));
    assert!(!folder.exists() && cleaned.exists());
    std::fs::remove_file(&cleaned).unwrap();
    // 作ったときに何も聞かないプロジェクトでは、リポジトリのものは使わない
    app.commit(CLEANUP, "touch ../cleaned # changed\n");
    let (task, _) = app.task();
    assert_eq!(remove(task), Err("error-cleanup-refused".into()));
    app.set("run", "never");
    assert_eq!(remove(task), Ok(()));
    assert!(!cleaned.exists());
}

#[test]
fn a_cleanup_file_can_be_allowed_while_deleting_but_only_as_it_was_shown() {
    let app = App::new();
    app.commit(CLEANUP, "touch ../cleaned\n");
    let (task, folder) = app.task();
    let remove = |cleanup| app.core.remove_task(task, false, &cleanup);
    let refused = remove(Cleanup::Run).unwrap_err();
    assert_eq!(refused.args["content"], Arg::Text("touch ../cleaned\n".into()));
    // 見ている間に変わった。git には、変わっていないと答えさせる
    let git =
        |args: &[&str]| assert!(Command::new("git").arg("-C").arg(&folder).args(args).status().unwrap().success());
    git(&["update-index", "--assume-unchanged", CLEANUP]);
    std::fs::write(folder.join(CLEANUP), "touch ../other\n").unwrap();
    git(&["update-index", "--no-assume-unchanged", CLEANUP]);
    app.core.clean_up(task, &Cleanup::Allow("touch ../cleaned\n".into()), &By::default()).unwrap_err();
    let ran = |name: &str| folder.parent().unwrap().join(name).exists();
    assert!(!ran("cleaned") && !ran("other"));
    git(&["checkout", "-q", CLEANUP]);
    remove(Cleanup::Allow("touch ../cleaned\n".into())).unwrap();
    assert!(ran("cleaned") && !folder.exists());
    // 許可は、次のタスクでも残る
    let (next, _) = app.task();
    app.core.remove_task(next, false, &Cleanup::Run).unwrap();
}

#[test]
fn the_end_of_a_setup_is_told_to_who_waits() {
    let app = App::new();
    app.set("setup", "true");
    // シェルを起動できない。タスクは残り、開きかけたタブは残らない
    let args = json!({ "title": "x", "project": app.project, "worktree": true, "wait": true });
    assert_eq!(app.core.run("task.add", args).unwrap_err().key, "error-task-unprepared");
    let task = app.core.board().unwrap().tasks[0].id;
    assert_eq!(app.core.layout(task).unwrap().panes().len(), 1);

    let tab = TerminalId { task, number: 9 };
    let watch = || {
        let (ended, end) = channel();
        let one = Watched { ended, idle: 0, most: STARTING };
        app.core.setups.watched.lock().unwrap().insert(tab, one);
        end
    };
    let see = |status, result| app.core.watch_setups(&[(tab, Front { status, result, ..Front::default() })]);
    let done = watch();
    (0..STARTING - 1).for_each(|_| see(None, None));
    see(Some(Status::Working), None);
    assert!(done.try_recv().is_err_and(|e| e == std::sync::mpsc::TryRecvError::Empty), "まだ動いている");
    see(None, Some(Status::Done));
    assert_eq!(done.iter().count(), 0);
    let failed = watch();
    see(None, Some(Status::Error));
    assert_eq!(failed.iter().count(), 1);
    let refused = watch();
    see(Some(Status::Blocked), None);
    (0..STARTED).for_each(|_| app.core.watch_setups(&[]));
    assert_eq!(refused.iter().count(), 1);
}

#[test]
fn the_commands_are_set_for_one_project() {
    let app = App::new();
    let run = |id: &str, args: Value| app.core.run(id, args).map_err(|e| e.key);
    let key = "worktree.run";
    assert_eq!(run("config.set", json!({ "key": key, "value": "ask" })), Err("error-config-project".into()));
    let set = |key: &str, value: &str| run("config.set", json!({ "key": key, "value": value, "project": app.project }));
    assert_eq!(set(key, "ask"), Ok(json!("ask")));
    assert_eq!(set(key, "often"), Err("error-config-choice".into()));
    assert_eq!(set("worktree.typo", "x"), Err("error-config-unknown".into()));
    let listed = || {
        let all = run("config.list", json!({ "project": app.project })).unwrap();
        let one = |item: &Value| (item["key"].as_str().unwrap().to_owned(), item["value"].as_str().unwrap().to_owned());
        // ブラウザーのものは web.rs で試す
        let ours = |item: &&Value| !item["key"].as_str().unwrap().starts_with("browser.");
        all.as_array().unwrap().iter().filter(ours).map(one).collect::<BTreeMap<_, _>>()
    };
    let all = |run: &str| {
        let mut all = BTreeMap::from([(key.to_owned(), run.to_owned())]);
        let blank = [
            "changes.base",
            "worktree.folder",
            "worktree.naming",
            "worktree.branch_naming",
            "worktree.setup",
            "worktree.cleanup",
        ];
        all.extend(blank.map(|key| (key.into(), String::new())));
        all
    };
    assert_eq!(listed(), all("ask"));
    run("config.reset", json!({ "key": key, "project": app.project })).unwrap();
    assert_eq!(listed(), all("auto"));
    assert_eq!(std::fs::read_to_string(app.data.path().join("config.toml")).unwrap().trim(), "");
}
