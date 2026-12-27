use std::{
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    process::Command,
    time::{Duration, Instant},
};

use super::*;

/// `App::release` を呼ぶまで終わらないスクリプト。
const STUCK: &str = "echo start >> \"$LOG\"; until [ -e \"$LOG.go\" ]; do sleep 0.1; done; echo end >> \"$LOG\"";

/// git で管理しているプロジェクトが 1 つある、端末ホストを起動できないアプリ。
struct App {
    data: tempfile::TempDir,
    core: Core,
    project: Value,
}

impl App {
    fn new() -> Self {
        let data = tempfile::tempdir().unwrap();
        let web = data.path().canonicalize().unwrap().join("web");
        std::fs::create_dir(&web).unwrap();
        for args in [&["init", "-q"][..], &["commit", "-q", "--allow-empty", "-m", "first"]] {
            let who = ["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false"];
            assert!(Command::new("git").arg("-C").arg(&web).args(who).args(args).status().unwrap().success());
        }
        let core = Core::open(data.path(), "/no/such/program".into(), "".into());
        let project = core.run("project.add", json!({ "folder": web })).unwrap();
        Self { data, core, project }
    }

    /// 出来事 `on` のときに `body` を動かすプラグインを置き、有効にする。`body` の `$LOG` は、`log` で読むファイル。
    fn plugin(&self, id: &str, on: &[&str], body: &str) {
        let folder = self.data.path().join("plugins").join(id);
        std::fs::create_dir_all(&folder).unwrap();
        let events: String = on.iter().map(|on| format!("[[events]]\non = \"{on}\"\nrun = \"./go.sh\"\n")).collect();
        let word = "[[settings]]\nkey = \"word\"\ntitle = \"\"\ndefault = \"-\"\nproject = true\n";
        std::fs::write(folder.join("plugin.toml"), format!("id = \"{id}\"\n{events}{word}")).unwrap();
        let log = self.data.path().join("log");
        std::fs::write(folder.join("go.sh"), format!("#!/bin/sh\nLOG='{}'\n{body}\n", log.display())).unwrap();
        std::fs::set_permissions(folder.join("go.sh"), PermissionsExt::from_mode(0o755)).unwrap();
        self.run("plugin.enable", json!({ "plugin": id }));
    }

    fn run(&self, id: &str, args: Value) -> Value {
        self.core.run(id, args).unwrap()
    }

    /// 足したタスクと、その作業フォルダ。
    fn task(&self, title: &str, more: Value) -> (TaskId, PathBuf) {
        let mut args = json!({ "title": title, "project": self.project });
        args.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        let task = TaskId(self.run("task.add", args).as_i64().unwrap());
        (task, self.core.tasks().unwrap().folder(task).unwrap().into())
    }

    /// `STUCK` を終わらせる。
    fn release(&self) {
        std::fs::write(self.data.path().join("log.go"), "").unwrap();
    }

    /// 動いているスクリプトが終わるまで待ち、ここまでに残したものを、並べ替えて返す。
    fn log(&self) -> Vec<String> {
        let start = Instant::now();
        while lock(&self.core.events.running).values().any(|count| *count > 0) {
            assert!(start.elapsed() < Duration::from_secs(30), "終わらない");
            thread::sleep(Duration::from_millis(10));
        }
        let log = std::fs::read_to_string(self.data.path().join("log")).unwrap_or_default();
        let _ = std::fs::remove_file(self.data.path().join("log"));
        let mut lines: Vec<_> = log.lines().map(str::to_owned).collect();
        lines.sort();
        lines
    }
}

#[test]
fn only_tabs_still_open_keep_their_maker() {
    let app = App::new();
    let by = "a/tab-done";
    let (task, _) = app.task("x", json!({ "by": by }));
    let (other, _) = app.task("y", json!({ "by": by }));
    let first = TerminalId { task, number: 1 };
    let kept = TerminalId { task: other, number: 1 };
    let tabs = || lock(&app.core.events.made).keys().copied().collect::<Vec<_>>();
    let tab = app.run("tab.open", json!({ "task": task, "kind": "diff", "by": by }));
    assert_eq!(tabs().len(), 3);
    app.run("tab.close", json!({ "tab": tab }));
    assert_eq!(tabs(), [first, kept]);
    let failed = app.core.run("tab.open", json!({ "task": task, "by": by }));
    assert_eq!(failed.unwrap_err().key, "error-terminal-lost");
    assert_eq!(tabs(), [first, kept]);
    app.run("task.remove", json!({ "task": task }));
    assert_eq!(tabs(), [kept]);
    // tab.open が作業フォルダを確かめた後に、タスクの削除が先に済んだ。
    let by = By::take(&mut json!({ "by": by }));
    let late = app.core.add_behind(task, "", crate::panes::DIFF.into(), &by, layout::Layout::add);
    assert_eq!(tabs(), [kept]);
    assert_eq!(late.unwrap_err().key, "error-task-unknown");
    assert_eq!(app.core.record_maker(first, &by).unwrap_err().key, "error-task-unknown");
    assert_eq!(tabs(), [kept]);
    app.run("project.remove", json!({ "project": app.project, "force": true }));
    assert!(tabs().is_empty());
}

#[test]
fn an_enabled_plugin_is_told_what_happened_and_where() {
    let app = App::new();
    let told = "echo \"$TASK_EVENT $TASK_ID ${TASK_TAB-} ${TASK_WORKTREE-no} $PLUGIN_WORD $(pwd -P)\" >> \"$LOG\"";
    for id in ["a", "off"] {
        app.plugin(id, &["task-added", "tab-done"], told);
    }
    app.run("plugin.disable", json!({ "plugin": "off" }));
    app.run("config.set", json!({ "key": "plugins.a.word", "value": "own", "project": app.project }));
    let (own, folder) = app.task("x", json!({ "branch": "fix/x" }));
    assert_eq!(app.log(), [format!("task-added {}  {} own {}", own.0, folder.display(), folder.display())]);
    let (plain, project) = app.task("y", json!({}));
    assert_eq!(app.log(), [format!("task-added {}  no own {}", plain.0, project.display())]);
    let tab = TerminalId { task: plain, number: 1 };
    app.core.route_status(tab, Status::Done);
    assert_eq!(app.log(), [format!("tab-done {} {}.1 no own {}", plain.0, plain.0, project.display())]);
    for status in [Status::Blocked, Status::Error, Status::Working] {
        app.core.route_status(tab, status);
    }
    // 使えない設定の値では、既定の値で動かさない
    let config = app.data.path().join("config.toml");
    let text = std::fs::read_to_string(&config).unwrap();
    std::fs::write(&config, text.replace("\"own\"", "1")).unwrap();
    app.core.route_status(tab, Status::Done);
    assert_eq!(app.log(), [""; 0]);
}

#[test]
fn what_a_script_did_does_not_run_the_same_script_again_and_does_not_switch_the_screen() {
    let app = App::new();
    for id in ["a", "b"] {
        app.plugin(id, &["task-added", "tab-done"], "echo \"$TASK_BY\" >> \"$LOG\"");
    }
    let (users, _) = app.task("x", json!({}));
    assert_eq!(app.log(), ["a/task-added", "b/task-added"]);
    // a のスクリプトが作ったタスクと、その初めからあるタブ
    let (made, _) = app.task("y", json!({ "by": "a/task-added" }));
    assert_eq!(app.log(), ["a/task-added b/task-added"]);
    let done = |task, number| app.core.route_status(TerminalId { task, number }, Status::Done);
    done(made, 1);
    assert_eq!(app.log(), ["a/task-added a/tab-done", "a/task-added b/tab-done"], "ほかの出来事は、同じプラグインにも");
    let (last, _) = app.task("z", json!({ "by": "a/tab-done b/tab-done a/task-added b/task-added" }));
    done(last, 1);
    assert_eq!(app.log(), [""; 0]);
    let new =
        app.core.add_behind(last, "", crate::panes::TERMINAL.into(), &By::default(), layout::Layout::add).unwrap();
    app.core.close_pane(last, 1).unwrap();
    done(last, 1);
    assert!(app.log().is_empty(), "閉じた後で届いた完了では、スクリプトを動かさない");
    // 後から利用者が開いたタブと、利用者のタスクのこと
    for (task, number) in [(last, new.number), (users, 1)] {
        done(task, number);
        assert_eq!(app.log(), ["a/tab-done", "b/tab-done"]);
    }

    let told = Arc::new(Mutex::new(0));
    let count = told.clone();
    let _ = app.core.changed.set(Box::new(move |_| *lock(&count) += 1));
    let show = |by: &str| {
        app.run("tab.focus", json!({ "tab": format!("{}.1", users.0), "by": by }));
        app.run("task.open", json!({ "task": users, "by": by }));
        std::mem::take(&mut *lock(&told))
    };
    assert_eq!([show("a/tab-done"), show("")], [0, 3]);
}

#[test]
fn the_event_chain_reaches_setting_pages_and_choices() {
    let app = App::new();
    app.plugin("relay", &[], r#"echo "${TASK_BY-user}" >> "$LOG""#);
    let manifest = r#"
        id = "relay"
        settings = [{ key = "x", title = "X", default = "", choices = [""], choices_run = "go.sh" }]
        setting_pages = [{ id = "p", title = "P", run = "go.sh" }]
    "#;
    std::fs::write(app.data.path().join("plugins/relay/plugin.toml"), manifest).unwrap();
    let by = "a/task-added b/tab-done";
    app.run("plugin.page", json!({ "plugin": "relay", "page": "p", "by": by }));
    app.run("plugin.choices", json!({ "plugin": "relay", "key": "x", "by": by }));
    assert_eq!(app.log(), [by; 2]);
    app.run("plugin.page", json!({ "plugin": "relay", "page": "p" }));
    assert_eq!(app.log(), ["user"]);
}

#[test]
fn a_task_is_removed_after_the_tidying_but_a_stuck_or_failed_one_does_not_keep_it() {
    let app = App::new();
    app.plugin("a", &["task-removing"], "sleep 0.3; [ -d \"$TASK_WORKTREE\" ] && echo there >> \"$LOG\"");
    app.plugin("b", &["task-removing"], "echo why >&2; exit 1");
    let (task, folder) = app.task("x", json!({ "worktree": true }));
    app.core.remove_task(task, false, &crate::Cleanup::Run).unwrap();
    assert!(!folder.exists());
    assert_eq!(app.log(), ["there"]);
    app.plugin("a", &["task-removing"], STUCK);
    let (task, folder) = app.task("y", json!({ "worktree": true }));
    app.core.remove_task(task, false, &crate::Cleanup::Run).unwrap();
    assert!(!folder.exists());
    // 消せないタスクでは、片付けさせない
    let (task, folder) = app.task("z", json!({ "worktree": true }));
    std::fs::write(folder.join("new"), "").unwrap();
    assert_eq!(app.core.remove_task(task, false, &crate::Cleanup::Run).unwrap_err().key, "error-worktree-changed");
    app.release();
    assert_eq!(app.log(), ["end", "start"], "待たずに消しても、片付けは続く");
    // worktree を残すときと、プロジェクトごと消すとき。どちらも worktree は残るので、伝えない
    app.plugin("a", &["task-removing"], "echo \"$TASK_ID ${TASK_WORKTREE-kept}\" >> \"$LOG\"");
    app.core.remove_task(task, true, &crate::Cleanup::Run).unwrap();
    assert_eq!(app.log(), [format!("{} kept", task.0)]);
    let (task, _) = app.task("z", json!({ "worktree": true }));
    let project = serde_json::from_value(app.project.clone()).unwrap();
    app.core.remove_project(project).unwrap();
    assert_eq!(app.log(), [format!("{} kept", task.0)]);
}

#[test]
fn adding_a_task_can_wait_until_plugins_have_prepared_it() {
    let app = App::new();
    app.plugin("a", &["task-added"], "sleep 0.5; echo ready >> \"$LOG\"");
    let running = || lock(&app.core.events.running).values().sum::<usize>();
    app.task("x", json!({ "wait": true }));
    assert_eq!((running(), app.log()), (0, vec!["ready".into()]));
    // 先に失敗したものがあっても、全部を待つ。タスクは残る
    app.plugin("b", &["task-added"], "exit 1");
    let made = app.core.run("task.add", json!({ "title": "z", "project": app.project, "wait": true }));
    assert_eq!(made.unwrap_err().key, "error-task-unprepared");
    assert_eq!((running(), app.log()), (0, vec!["ready".into()]));
    assert_eq!(app.core.board().unwrap().tasks.len(), 2);
    app.plugin("a", &["task-added"], STUCK);
    app.task("y", json!({}));
    assert!(running() > 0, "頼まなければ、待たない");
    app.release();
    app.log();
}

#[test]
fn only_the_first_run_of_a_program_is_told_as_started() {
    let app = App::new();
    app.plugin("a", &["tab-started"], "echo \"$TASK_EVENT $TASK_TAB\" >> \"$LOG\"");
    let (task, _) = app.task("x", json!({}));
    let tab = TerminalId { task, number: 1 };
    let see = |nth, start, end| {
        let run = Some(terminal::Run { start, end, result: None, nth });
        app.core.settle(&[(tab, Front { run, ..Front::default() })]);
        app.log().join(" ")
    };
    let told = format!("tab-started {}.1", task.0);
    assert_eq!([see(1, 5, None), see(1, 5, None), see(1, 5, Some(9)), see(2, 10, None)], [&told, "", "", ""]);
    assert_eq!([see(1, 20, None), see(1, 20, None)], [&told, ""], "次に動かしたプログラム");
}

#[test]
fn a_status_is_told_once_after_it_has_settled_even_in_the_tab_in_use() {
    let app = App::new();
    app.plugin("a", &["tab-blocked", "tab-done", "tab-error"], "echo \"$TASK_EVENT\" >> \"$LOG\"");
    let (task, _) = app.task("x", json!({}));
    let tab = TerminalId { task, number: 1 };
    let front = |status, result, changes| Front { status, result, changes, ..Front::default() };
    let see = |front: Front| {
        app.core.settle(&[(tab, front)]);
        app.log().join(" ")
    };
    let done = |changes| front(None, Some(Status::Done), changes);
    let working = |changes| front(Some(Status::Working), None, changes);
    assert_eq!([see(done(2)), see(done(2))], [""; 2], "アプリを開く前に終わっていたもの");
    // 作業の途中で、一瞬だけ完了になるもの
    for changes in [3, 5, 7] {
        assert_eq!([see(working(changes)), see(done(changes + 1))], [""; 2]);
    }
    assert_eq!([see(done(10)), see(done(10)), see(done(10))], ["", "tab-done", ""]);
    let blocked = front(Some(Status::Blocked), None, 11);
    assert_eq!([see(blocked.clone()), see(blocked)], ["", "tab-blocked"]);
    // 前の版の端末ホストは、result を知らない
    let old = front(Some(Status::Error), None, 12);
    assert_eq!([see(old.clone()), see(old)], ["", "tab-error"]);
}

#[test]
fn scripts_that_do_not_end_do_not_pile_up() {
    let app = App::new();
    app.plugin("a", &["tab-done"], STUCK);
    app.plugin("b", &["tab-done"], "echo other >> \"$LOG\"");
    let (task, _) = app.task("x", json!({}));
    let done = || app.core.route_status(TerminalId { task, number: 1 }, Status::Done);
    (0..=MOST).for_each(|_| done());
    app.release();
    let log = app.log();
    assert_eq!(log.iter().filter(|line| *line == "start").count(), MOST);
    assert!(log.contains(&"other".into()), "ほかのプラグインは動く");
    done();
    assert_eq!(app.log(), ["end", "other", "start"], "終われば、また動く");
}
