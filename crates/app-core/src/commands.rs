//! アプリの外（CLI・プラグイン）から頼めることの表。名前と引数だけを決め、することは `Core` に任せる。
//! プラグインのコマンドも、同じ口から呼ぶ（`<プラグイン>.<コマンド>`）。画面のメニューも、ここを通る。
//! 画面でできることのうち、データと並びを変えるものは、ここからもできるようにする。

mod board;
mod browser;
mod chat_moves;
mod chat_ops;
mod chats;
mod config;
mod downloads;
mod environment;
mod file;
mod look;
mod notes;
mod notices;
mod page;
mod page_notes;
mod panel;
mod plugins;
mod ports;
mod profiles;
mod quick;
mod select;
mod tabs;
mod text;
mod tidy;
mod wait;
mod worktrees;

use kernel::{Arg, Message, TaskId};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use task::ProjectId;

use crate::{Core, events::By, phrases};
pub(crate) use plugins::broken;
pub(crate) use tabs::{focused, name};

/// 外から頼めること 1 つ。
pub struct Command {
    pub id: &'static str,
    /// CLI で、名前を書かずに並べられる引数
    pub words: &'static [&'static str],
    /// 一覧を返すものの、CLI で出す列
    pub columns: &'static [&'static str],
}

const fn list(id: &'static str, columns: &'static [&'static str]) -> Command {
    Command { id, words: &[], columns }
}

const fn act(id: &'static str, words: &'static [&'static str]) -> Command {
    Command { id, words, columns: &[] }
}

/// 頼めることの全部。足すときは、ここと、対象ごとのファイル（すること）と、`cli-usage`（説明）に足す。
pub const COMMANDS: &[Command] = &[
    list("project.list", &["id", "name", "path", "icon"]),
    act("project.add", &["folder"]),
    act("project.open", &["folder"]),
    act("project.clone", &["url"]),
    act("project.new", &["name"]),
    list("project.find", &["folder"]),
    act("project.rename", &["project", "name"]),
    act("project.icon", &["project", "image"]),
    act("project.relocate", &["project", "folder"]),
    act("project.move", &["project", "place"]),
    act("project.group", &["project", "group"]),
    act("project.remove", &["project"]),
    Command { id: "project.branches", words: &["project"], columns: &["name", "folder"] },
    list("task.list", &["id", "project", "title", "folder", "place", "making", "state", "note"]),
    act("task.add", &["title"]),
    act("task.rename", &["task", "title"]),
    act("task.open", &["task"]),
    act("task.move", &["task", "place"]),
    act("task.pin", &["task"]),
    act("task.unpin", &["task"]),
    act("task.archive", &["task"]),
    act("task.snooze", &["task"]),
    act("task.restore", &["task"]),
    act("task.unread", &["task"]),
    act("task.read", &["task"]),
    act("task.mute", &["task"]),
    act("task.unmute", &["task"]),
    act("task.state", &["state"]),
    act("task.note", &["text"]),
    act("task.parent", &["task", "parent"]),
    act("task.stop", &["task"]),
    act("task.worktree", &["task"]),
    act("task.promote", &["task"]),
    act("task.remove", &["task"]),
    list("port.list", &["port", "tab", "command", "url"]),
    act("port.open", &["port"]),
    act("port.stop", &["port"]),
    list("worktree.list", &["folder", "branch", "task", "state"]),
    act("worktree.remove", &["folder"]),
    list("tab.list", &["tab", "front", "command", "status"]),
    act("tab.open", &[]),
    act("tab.split", &["tab"]),
    act("tab.focus", &["tab"]),
    act("tab.send", &["tab", "text"]),
    act("tab.prompt", &["tab", "text"]),
    act("tab.read", &["tab"]),
    act("tab.mark", &["tab"]),
    act("tab.wait", &["tab"]),
    act("tab.label", &["tab", "text"]),
    act("tab.clear", &["tab"]),
    act("tab.reset", &["tab"]),
    act("tab.move", &["tab", "place"]),
    act("tab.place", &["tab", "side"]),
    act("tab.join", &["tab", "to"]),
    act("tab.detach", &["tab"]),
    act("tab.resize", &["tab", "percent"]),
    act("tab.equalize", &[]),
    act("tab.close", &["tab"]),
    act("file.open", &["path"]),
    list("browser.list", &["tab", "url", "title", "loading"]),
    act("browser.open", &["url"]),
    act("browser.go", &["tab", "url"]),
    act("browser.back", &["tab"]),
    act("browser.forward", &["tab"]),
    act("browser.reload", &["tab"]),
    act("browser.stop", &["tab"]),
    act("browser.answer", &["tab", "answer"]),
    act("browser.size", &["tab", "size"]),
    act("browser.zoom", &["tab", "percent"]),
    act("browser.fit", &["tab"]),
    act("browser.scheme", &["tab", "scheme"]),
    act("browser.mute", &["tab"]),
    act("browser.unmute", &["tab"]),
    act("browser.devtools", &["tab"]),
    act("browser.print", &["tab"]),
    act("browser.apart", &["tab"]),
    act("browser.together", &["tab"]),
    act("browser.trust", &["tab"]),
    list("browser.downloads", &["id", "file", "percent", "now"]),
    act("browser.download-stop", &["download"]),
    act("browser.download-open", &["download"]),
    act("browser.download-reveal", &["download"]),
    act("browser.download-forget", &[]),
    list("browser.servers", &["port", "command"]),
    act("browser.outside", &["tab"]),
    Command { id: "browser.history", words: &[], columns: &["url", "title", "count", "last"] },
    act("browser.forget", &[]),
    list("browser.profiles", &["profile", "name"]),
    act("browser.profile-add", &["name"]),
    act("browser.profile-rename", &["profile", "name"]),
    act("browser.profile-remove", &["profile"]),
    act("browser.clear", &["profile"]),
    list("browser.sites", &["site", "allows"]),
    act("browser.site-forget", &["site"]),
    act("browser.read", &["tab"]),
    act("browser.wait", &["tab"]),
    act("browser.click", &["tab", "target"]),
    act("browser.type", &["tab", "target", "text"]),
    act("browser.press", &["tab", "key"]),
    act("browser.choose", &["tab", "target", "value"]),
    act("browser.hover", &["tab", "target"]),
    act("browser.scroll", &["tab", "down"]),
    act("browser.drag", &["tab", "target", "to"]),
    act("browser.upload", &["tab", "target", "file"]),
    act("browser.shot", &["tab"]),
    act("browser.pdf", &["tab"]),
    act("browser.eval", &["tab", "script"]),
    act("browser.log", &["tab"]),
    act("browser.requests", &["tab"]),
    act("browser.inspect", &["tab", "target"]),
    act("browser.note", &["tab", "target", "text"]),
    act("browser.notes", &["tab"]),
    act("browser.unnote", &["tab", "note"]),
    act("browser.give", &["tab"]),
    list("chat.list", &["chat", "task", "tab", "agent", "status", "title"]),
    act("chat.open", &[]),
    act("chat.send", &["chat", "text"]),
    act("chat.draft", &["chat", "text"]),
    act("chat.attach", &["text"]),
    act("chat.secret", &["name"]),
    act("chat.read", &["chat"]),
    act("chat.wait", &["chat"]),
    act("chat.answer", &["chat", "answer"]),
    act("chat.stop", &["chat"]),
    Command { id: "chat.options", words: &["chat"], columns: &["option", "value", "choices"] },
    act("chat.set", &["chat", "option", "value"]),
    act("chat.setup", &["chat"]),
    Command { id: "chat.subagents", words: &["chat"], columns: &["subagent", "state", "title", "detail", "model"] },
    act("chat.show", &["chat"]),
    act("chat.instead", &["chat", "text"]),
    Command { id: "chat.queue", words: &["chat"], columns: &["waiting", "text"] },
    act("chat.requeue", &["chat", "waiting"]),
    act("chat.unqueue", &["chat", "waiting"]),
    act("chat.merge", &["chat"]),
    act("chat.continue", &["chat"]),
    Command { id: "chat.turns", words: &["chat"], columns: &["number", "result", "text"] },
    Command { id: "chat.changes", words: &["chat", "number"], columns: &["how", "path"] },
    act("chat.rewind", &["chat", "number"]),
    act("chat.undo", &["chat"]),
    act("chat.fork", &["chat"]),
    act("chat.switch", &["chat", "agent"]),
    act("chat.hand", &["chat"]),
    act("chat.again", &["chat"]),
    act("chat.side", &["chat"]),
    act("chat.bring", &["chat"]),
    act("chat.compact", &["chat"]),
    act("chat.clear", &["chat"]),
    act("chat.restart", &["chat"]),
    act("chat.remove", &["chat"]),
    act("diff.open", &[]),
    list("note.list", &["note", "path", "range", "sent", "text"]),
    act("note.add", &["path", "range", "text"]),
    act("note.edit", &["note", "text"]),
    act("note.remove", &["note"]),
    act("note.send", &[]),
    act("text.write", &["how"]),
    act("panel.open", &["view"]),
    act("panel.close", &[]),
    act("notice.show", &["title"]),
    list("config.list", &["key", "value"]),
    act("config.set", &["key", "value"]),
    act("config.reset", &["key"]),
    list("config.importable", &["app", "key", "value"]),
    act("config.import", &["app"]),
    list("env.list", &["name", "value", "run"]),
    act("env.set", &["name", "value"]),
    act("env.remove", &["name"]),
    act("env.import", &["file"]),
    act("env.check", &["name"]),
    list("quick.list", &["name", "place", "run"]),
    act("quick.run", &["name"]),
    act("quick.set", &["name", "run"]),
    act("quick.remove", &["name"]),
    list("plugin.list", &["id", "enabled", "version", "name", "problem"]),
    Command { id: "plugin.choices", words: &["plugin", "key"], columns: &["value", "title"] },
    Command { id: "plugin.rows", words: &["plugin"], columns: &["title", "value", "ratio", "detail", "tone"] },
    Command { id: "plugin.search", words: &["plugin", "query"], columns: &["title", "detail", "command", "args"] },
    Command { id: "plugin.cards", words: &["plugin"], columns: &["task", "text", "detail", "tone", "url"] },
    act("plugin.enable", &["plugin"]),
    act("plugin.disable", &["plugin"]),
    act("plugin.look", &[]),
    list("command.list", &["command", "title"]),
];

/// 外からの頼みで変わったもの。画面が読み直す。
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Change {
    /// プロジェクトとタスクの一覧
    Board,
    /// 一覧に出す、プロジェクトの画像
    Icon {
        project: ProjectId,
    },
    Config,
    /// タスクの、タブと分割の並び
    Layout {
        task: TaskId,
    },
    /// このタスクを画面に出す
    Show {
        task: TaskId,
    },
    /// タスクの無いプロジェクトを選ぶ。どれかは、`Core::take_wanted` で取る
    Project,
    /// worktree ができたが、起点が最新でないか、写せなかったものがある
    Made {
        stale: bool,
        incomplete: bool,
    },
    /// 右のサイドパネル
    Panel,
    /// 行に付けたメモ
    Review {
        task: TaskId,
    },
}

/// 頼まれたこと 1 つ。
struct Ask<'a> {
    id: &'a str,
    args: Value,
    /// 頼んだのが出来事のスクリプトなら、そこまでに動いたもの
    by: &'a By,
}

impl Ask<'_> {
    fn read<T: DeserializeOwned>(self) -> Result<T, Message> {
        let args = if self.args.is_null() { json!({}) } else { self.args };
        serde_json::from_value(args).map_err(|_| {
            // 理由には、渡された値が入る
            log::error!("bad arguments for {}", self.id);
            phrases::error_command_arguments(Arg::Text(self.id.into()))
        })
    }

    fn unknown(self) -> Result<Value, Message> {
        Err(phrases::error_command_unknown(Arg::Text(self.id.into())))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Nothing {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OfTask {
    task: TaskId,
}

/// ページを開く・移るだけで、中を読まないもの。
const PLAIN: &[&str] = &["list", "open", "go", "back", "forward", "reload", "stop"];

const DONE: Result<Value, Message> = Ok(Value::Null);

impl Core {
    /// 名前で頼まれたことをする。返す形は外との約束なので、内の型をそのまま出さない。
    pub fn run(&self, id: &str, mut args: Value) -> Result<Value, Message> {
        let by = &By::take(&mut args);
        self.select(&mut args)?;
        let ask = Ask { id, args, by };
        match id.split_once('.') {
            Some(("project", action)) => self.project_command(action, ask),
            Some(("task", action)) => self.task_command(action, ask),
            Some(("worktree", action)) => self.worktree_command(action, ask),
            Some(("tab", action)) => self.tab_command(action, ask),
            Some(("port", action)) => self.port_command(action, ask),
            Some(("file", action)) => self.file_command(action, ask),
            Some(("browser", action)) => self.browser_command(action, ask),
            Some(("chat", action)) => self.chat_command(action, ask),
            Some(("diff", action)) => self.diff_command(action, ask),
            Some(("note", action)) => self.note_command(action, ask),
            Some(("text", action)) => self.text_command(action, ask),
            Some(("panel", action)) => self.panel_command(action, ask),
            Some(("notice", action)) => self.notice_command(action, ask),
            Some(("config", action)) => self.config_command(action, ask),
            Some(("env", action)) => self.env_command(action, ask),
            Some(("quick", action)) => self.quick_command(action, ask),
            Some(("plugin", action)) => self.plugin_command(action, ask),
            Some(("command", action)) => self.command_list(action, ask),
            Some((plugin, action)) => self.call_plugin(plugin, action, ask, false),
            _ => ask.unknown(),
        }
    }

    /// CLI から頼まれたことをする。ブラウザーのページを読む・操作するものは、設定で断れる。
    pub fn run_outside(&self, id: &str, args: Value) -> Result<Value, Message> {
        let page = id.strip_prefix("browser.").is_some_and(|action| !PLAIN.contains(&action));
        if page && !self.may_automate(&args) {
            return Err(phrases::error_page_automation());
        }
        if id == "browser.answer" && self.grants(&args) {
            return Err(phrases::error_page_permission());
        }
        self.run(id, args).map_err(page::told_outside)
    }

    /// 変わったことを、画面に知らせる。
    pub(crate) fn tell(&self, change: Change) {
        if let Some(changed) = self.changed.get() {
            changed(change);
        }
    }

    /// 閉じてよいか。コマンドが動いているか、保存していない直しがあれば断る（画面では、利用者に確かめる）。`force` なら、確かめない。
    fn check_idle(&self, task: TaskId, panes: &[u32], force: bool) -> Result<(), Message> {
        if force {
            return Ok(());
        }
        match self.unsaved(task, panes, vec![])? {
            files if files.is_empty() => {}
            files => return Err(phrases::error_unsaved(Arg::Text(files.join(", ")))),
        }
        if self.panes_busy(task, panes)? { Err(phrases::error_busy()) } else { Ok(()) }
    }

    pub(crate) fn panes_of(&self, task: TaskId) -> Result<Vec<u32>, Message> {
        Ok(self.layout(task)?.panes().iter().map(|pane| pane.id).collect())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use task::{Place, Plan};

    use super::*;

    const LOGO: &str = "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 9 9'><rect width='9' height='9'/></svg>";

    /// 端末ホストを起動できないアプリと、画面に知らせたことの記録。
    fn core(data: &tempfile::TempDir) -> (Core, Arc<Mutex<Vec<Change>>>) {
        let core = Core::open(data.path(), "/no/such/program".into(), data.path().join("bundled"));
        let told = Arc::new(Mutex::new(vec![]));
        let log = told.clone();
        let _ = core.changed.set(Box::new(move |change| log.lock().unwrap().push(change)));
        (core, told)
    }

    #[test]
    fn every_command_in_the_table_does_something_and_refuses_unknown_arguments() {
        let data = tempfile::tempdir().unwrap();
        let (core, told) = core(&data);
        for command in COMMANDS {
            let key = core.run(command.id, json!({ "typo": 1 })).unwrap_err().key;
            assert_eq!(key, "error-command-arguments", "{}: することを足す", command.id);
        }
        for id in ["tab.fly", "x.list", "x"] {
            assert_eq!(core.run(id, Value::Null).unwrap_err().key, "error-command-unknown");
        }
        assert_eq!(*told.lock().unwrap(), []);
    }

    #[test]
    fn opening_a_folder_shows_the_task_that_works_there() {
        let data = tempfile::tempdir().unwrap();
        let (core, told) = core(&data);
        let web = data.path().canonicalize().unwrap().join("web");
        std::fs::create_dir_all(web.join("src")).unwrap();
        let open = |folder: &std::path::Path| {
            told.lock().unwrap().clear();
            core.run("project.open", json!({ "folder": folder })).map_err(|e| e.key)?;
            Ok::<_, String>(told.lock().unwrap().clone())
        };
        // まだ無ければ足す。タスクが無いので、選ぶだけ
        let added = open(&web).unwrap();
        let project = core.board().unwrap().projects[0].id;
        assert_eq!(
            (added, core.take_wanted(), core.take_wanted()),
            (vec![Change::Board, Change::Project], Some(project), None)
        );
        let git = |args: &[&str]| {
            let user = ["-c", "user.name=a", "-c", "user.email=a@example.com"];
            let done = std::process::Command::new("git").arg("-C").arg(&web).args(user).args(args).status();
            assert!(done.unwrap().success());
        };
        git(&["init", "-q"]);
        git(&["commit", "-q", "--allow-empty", "-m", "a"]);
        core.run("task.add", json!({ "title": "apart", "project": project, "worktree": true })).unwrap();
        let apart = core.board().unwrap().tasks.remove(0);
        // worktree を、まだ作っていない
        let place = Place::New { branch: String::new(), base: String::new(), only: vec![] };
        core.new_task(project, "making", Plan { place, launch: None }).unwrap();
        assert_eq!(open(&web).unwrap(), [Change::Board, Change::Project], "ここで作業しているものは無い");
        let [first, second] = ["a", "b"].map(|title| core.new_task(project, title, Plan::default()).unwrap().id);
        assert_eq!(open(&web).unwrap(), [Change::Board, Change::Show { task: first }]);
        core.open_task(second).unwrap();
        assert_eq!(open(&web).unwrap(), [Change::Board, Change::Show { task: second }], "最後に使っていたもの");
        assert_eq!(core.take_wanted(), None, "後から頼まれたものを出す");
        assert_eq!(open(&web.join("src")).unwrap(), [Change::Board, Change::Show { task: second }], "中のフォルダ");
        let inside = std::path::Path::new(apart.folder.as_ref().unwrap()).join("new");
        std::fs::create_dir(&inside).unwrap();
        assert_eq!(open(&inside).unwrap(), [Change::Show { task: apart.id }]);
        assert_eq!(core.board().unwrap().projects.len(), 1);
        std::fs::create_dir_all(web.join("vendor/lib/.git")).unwrap();
        assert_eq!(open(&web.join("vendor/lib")).unwrap(), [Change::Board, Change::Project], "別のリポジトリ");
        assert_eq!(core.board().unwrap().projects.len(), 2);
        assert_eq!(open(&web.join("typo")), Err("error-folder-missing".into()));
    }

    #[test]
    fn projects_and_tasks_are_managed_like_on_the_screen() {
        let data = tempfile::tempdir().unwrap();
        let (core, told) = core(&data);
        let run = |id: &str, args: Value| core.run(id, args);
        let key = |id: &str, args: Value| core.run(id, args).unwrap_err().key;
        let [web, api] = ["web", "api"].map(|name| data.path().join(name));
        std::fs::create_dir_all(web.join("src")).unwrap();
        std::fs::create_dir_all(&api).unwrap();
        let a = run("project.add", json!({ "folder": web })).unwrap();
        let b = run("project.add", json!({ "folder": api })).unwrap();
        assert_eq!(key("project.add", json!({ "folder": data.path().join("typo") })), "error-folder-missing");
        assert_eq!(
            key("project.add", json!({ "folder": "." })),
            "error-folder-missing",
            "アプリの作業フォルダではない"
        );
        run("project.move", json!({ "project": b, "place": 1 })).unwrap();
        let names = run("project.list", Value::Null).unwrap();
        assert_eq!([&names[0]["name"], &names[1]["name"]], ["api", "web"]);
        // プロジェクトは、中のフォルダからも分かる
        let task = run("task.add", json!({ "title": "x", "folder": web.join("src") })).unwrap();
        run("task.add", json!({ "title": "y", "project": b })).unwrap();
        assert_eq!(key("task.add", json!({ "title": "x", "folder": data.path() })), "error-project-outside");
        assert_eq!(key("task.add", json!({ "title": "x", "project": 99 })), "error-project-unknown");
        run("task.rename", json!({ "task": task, "title": "z" })).unwrap();
        assert_eq!(
            run("task.list", Value::Null).unwrap()[0],
            json!({ "id": task, "project": a, "title": "z", "folder": null, "place": "listed", "making": null, "state": "", "note": "", "unread": false, "muted": false, "parent": null })
        );
        told.lock().unwrap().clear();
        run("task.open", json!({ "task": task })).unwrap();
        run("task.remove", json!({ "task": task })).unwrap();
        assert_eq!(key("project.remove", json!({ "project": b })), "error-project-tasks");
        run("project.remove", json!({ "project": b, "force": true })).unwrap();
        let task = TaskId(task.as_i64().unwrap());
        assert_eq!(*told.lock().unwrap(), [Change::Show { task }, Change::Board, Change::Board]);
        assert_eq!(run("task.list", Value::Null).unwrap(), json!([]));
        assert_eq!(key("task.remove", json!({ "task": task })), "error-task-unknown");
        assert_eq!(key("project.remove", json!({ "project": b })), "error-project-unknown");
    }

    #[test]
    fn tasks_are_arranged_and_put_away_by_name() {
        let data = tempfile::tempdir().unwrap();
        let (core, told) = core(&data);
        let run = |id: &str, args: Value| core.run(id, args);
        let project = run("project.add", json!({ "folder": data.path() })).unwrap();
        let [a, b, c] = ["a", "b", "c"]
            .map(|title| run("task.add", json!({ "title": title, "project": project })).unwrap().as_i64().unwrap());
        let shown = || {
            let one = |t: &Value| (t["id"].as_i64().unwrap(), t["place"].as_str().unwrap().to_owned());
            run("task.list", Value::Null).unwrap().as_array().unwrap().iter().map(one).collect::<Vec<_>>()
        };
        let usual = |id| (id, "listed".to_owned());
        told.lock().unwrap().clear();
        run("task.move", json!({ "task": c, "place": 1 })).unwrap();
        assert_eq!(shown(), [usual(c), usual(a), usual(b)]);
        run("task.pin", json!({ "task": b })).unwrap();
        run("task.archive", json!({ "task": a })).unwrap();
        assert_eq!(*told.lock().unwrap(), [Change::Board; 3]);
        assert_eq!(shown(), [usual(c), (a, "archived".into()), (b, "pinned".into())]);
        run("task.unpin", json!({ "task": b })).unwrap();
        run("task.restore", json!({ "task": a })).unwrap();
        run("task.snooze", json!({ "task": c, "for": "2h" })).unwrap();
        assert_eq!(shown(), [(c, "snoozed".into()), usual(a), usual(b)]);
        let until = core.board().unwrap().tasks[0].snoozed.unwrap() - crate::tidy::now();
        assert!((7100..=7200).contains(&until), "{until}");
        run("task.snooze", json!({ "task": c })).unwrap();
        assert_eq!(core.board().unwrap().tasks[0].snoozed, Some(0));
        assert_eq!(run("task.snooze", json!({ "task": c, "for": "soon" })).unwrap_err().key, "error-length");
        run("task.restore", json!({ "task": c })).unwrap();
        assert_eq!(shown(), [usual(c), usual(a), usual(b)]);
        for (id, more) in [
            ("task.move", json!({ "place": 1 })),
            ("task.state", json!({ "state": "todo" })),
            ("task.note", json!({ "text": "x" })),
            ("task.pin", json!({})),
            ("task.archive", json!({})),
            ("task.snooze", json!({})),
            ("task.stop", json!({})),
        ] {
            let mut args = json!({ "task": 99 });
            args.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            assert_eq!(run(id, args).unwrap_err().key, "error-task-unknown", "{id}");
        }
    }

    #[test]
    fn a_task_added_from_another_goes_under_it_and_projects_are_grouped() {
        let data = tempfile::tempdir().unwrap();
        let (core, _) = core(&data);
        let run = |id: &str, args: Value| core.run(id, args);
        let other = data.path().join("other");
        std::fs::create_dir(&other).unwrap();
        let [a, b] = [data.path(), &other].map(|folder| run("project.add", json!({ "folder": folder })).unwrap());
        let add = |args: Value| run("task.add", args).map_err(|e| e.key);
        let parent = |task: &Value| {
            let all = run("task.list", Value::Null).unwrap();
            all.as_array().unwrap().iter().find(|one| one["id"] == *task).unwrap()["parent"].clone()
        };
        let top = add(json!({ "title": "top", "project": a })).unwrap();
        let inner = add(json!({ "title": "x", "project": a, "from": top })).unwrap();
        let far = add(json!({ "title": "x", "project": b, "from": top })).unwrap();
        let own = add(json!({ "title": "x", "project": a, "from": inner, "parent": top })).unwrap();
        assert_eq!(
            [&inner, &far, &own].map(parent),
            [top.clone(), Value::Null, top.clone()],
            "別のプロジェクトのものは、入れ子にしない"
        );
        assert!(core.board().unwrap().tasks.iter().all(|task| task.by_cli));
        assert_eq!(add(json!({ "title": "x", "project": b, "parent": top })), Err("error-task-parent".into()));
        assert_eq!(core.board().unwrap().tasks.len(), 4, "入れられなければ、足さない");
        run("task.parent", json!({ "task": own, "parent": inner })).unwrap();
        assert_eq!(parent(&own), inner);
        run("task.parent", json!({ "task": own, "parent": 0 })).unwrap();
        assert_eq!(parent(&own), Value::Null);
        run("project.group", json!({ "project": b, "group": " 仕事 " })).unwrap();
        assert_eq!(run("project.list", Value::Null).unwrap()[1]["group"], "仕事");
        assert_eq!(run("port.list", Value::Null).unwrap(), json!([]));
    }

    #[test]
    fn a_task_carries_a_state_and_a_note_for_others_to_read() {
        let data = tempfile::tempdir().unwrap();
        let (core, _) = core(&data);
        let run = |id: &str, args: Value| core.run(id, args);
        let project = run("project.add", json!({ "folder": data.path() })).unwrap();
        let task = run("task.add", json!({ "title": "a", "project": project })).unwrap();
        let set = |state: &str| run("task.state", json!({ "task": task, "state": state })).map_err(|e| e.key);
        let shown = || run("task.list", Value::Null).unwrap()[0].clone();
        run("task.note", json!({ "task": task, "text": "再現した\n直している\n" })).unwrap();
        assert_eq!((set("in-review"), set("typo")), (Ok(Value::Null), Err("error-task-state".into())));
        assert_eq!([&shown()["state"], &shown()["note"]], ["in-review", "再現した\n直している"]);
        run("task.unread", json!({ "task": task })).unwrap();
        run("task.mute", json!({ "task": task })).unwrap();
        assert_eq!([&shown()["unread"], &shown()["muted"]], [true, true]);
        run("task.read", json!({ "task": task })).unwrap();
        run("task.unmute", json!({ "task": task })).unwrap();
        assert_eq!([&shown()["unread"], &shown()["muted"]], [false, false]);
        // 状態の名前は、設定で変えられる。前の名前が付いたものは、そのまま残る
        let states = json!(r#"[" 調査 ", "", "確認", "調査"]"#);
        assert_eq!(run("config.set", json!({ "key": "tasks.states", "value": states })), Ok(json!(["調査", "確認"])));
        assert_eq!((set("調査"), set("in-review")), (Ok(Value::Null), Err("error-task-state".into())));
        assert_eq!(set(""), Ok(Value::Null));
        assert_eq!(shown()["state"], "");
        let long = "あ".repeat(4001);
        assert_eq!(run("task.note", json!({ "task": task, "text": long })).unwrap_err().key, "error-task-note");
    }

    #[test]
    fn a_project_is_shown_by_the_name_and_the_image_given_to_it() {
        let data = tempfile::tempdir().unwrap();
        let (core, told) = core(&data);
        let run = |id: &str, args: Value| core.run(id, args);
        // フォルダの名前は同じ
        let [a, b] = ["a/web", "b/web"].map(|name| {
            let folder = data.path().join(name);
            std::fs::create_dir_all(&folder).unwrap();
            run("project.add", json!({ "folder": folder })).unwrap()
        });
        let shown = || {
            let all = run("project.list", Value::Null).unwrap();
            let one = |project: &Value| (project["id"].clone(), project["name"].clone(), project["icon"].clone());
            all.as_array().unwrap().iter().map(one).collect::<Vec<_>>()
        };
        let usual = [(a.clone(), json!("web"), Value::Null), (b.clone(), json!("web"), Value::Null)];
        assert_eq!(shown(), usual);
        told.lock().unwrap().clear();
        run("project.rename", json!({ "project": b, "name": " サイト " })).unwrap();
        let logo = data.path().join("logo.svg");
        std::fs::write(&logo, LOGO).unwrap();
        run("project.icon", json!({ "project": b, "image": logo })).unwrap();
        let project = ProjectId(b.as_i64().unwrap());
        assert_eq!(*told.lock().unwrap(), [Change::Board, Change::Board, Change::Icon { project }]);
        let changed = [usual[0].clone(), (b.clone(), json!("サイト"), json!(logo))];
        assert_eq!(shown(), changed);
        assert!(core.project_image(project).unwrap().is_some());

        let refused = run("project.icon", json!({ "project": b, "image": data.path().join("none.png") })).unwrap_err();
        assert_eq!(refused.key, "error-project-icon");
        std::fs::remove_file(&logo).unwrap();
        assert_eq!((core.project_image(project), shown()), (Ok(None), changed.into()), "後から消えた画像");
        run("project.rename", json!({ "project": b, "name": "" })).unwrap();
        run("project.icon", json!({ "project": b, "image": "" })).unwrap();
        assert_eq!(shown(), usual);
        for (id, arg) in [("project.rename", "name"), ("project.icon", "image")] {
            assert_eq!(run(id, json!({ "project": 99, arg: "" })).unwrap_err().key, "error-project-unknown");
        }
    }

    #[test]
    fn a_task_with_a_worktree_works_there_with_the_settings_of_its_project() {
        let data = tempfile::tempdir().unwrap();
        let (core, _) = core(&data);
        let run = |id: &str, args: Value| core.run(id, args);
        let web = data.path().canonicalize().unwrap().join("web");
        std::fs::create_dir(&web).unwrap();
        let project = run("project.add", json!({ "folder": web })).unwrap();
        // 表示名は、worktree の場所にも、設定の引き方にも関係しない
        run("project.rename", json!({ "project": project, "name": "サイト" })).unwrap();
        let refused = run("task.add", json!({ "title": "a", "project": project, "worktree": true }));
        assert_eq!(refused.unwrap_err().key, "error-worktree-unavailable");
        let git = |args: &[&str]| {
            let who = ["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false"];
            let ended = std::process::Command::new("git").arg("-C").arg(&web).args(who).args(args).status();
            assert!(ended.unwrap().success());
        };
        git(&["init", "-q"]);
        git(&["commit", "-q", "--allow-empty", "-m", "first"]);
        let task = run("task.add", json!({ "title": "a", "project": project, "branch": "fix/a" })).unwrap();
        let folder = web.with_file_name("web.worktrees").join("fix-a");
        assert_eq!(run("task.list", Value::Null).unwrap()[0]["folder"], json!(folder));
        // 中で足したタスクは、同じプロジェクトに入る
        let inside = run("task.add", json!({ "title": "b", "folder": folder })).unwrap();
        assert_eq!(run("task.list", Value::Null).unwrap()[1]["project"], project);
        // プラグインは worktree で動き、設定は元のプロジェクトのもの
        let plugin = data.path().join("plugins/x");
        std::fs::create_dir_all(&plugin).unwrap();
        let manifest = "id = 'x'\n[[commands]]\nid = 'go'\ntitle = 'Go'\nrun = 'go.sh'\n[[settings]]\nkey = 'word'\ntitle = 'W'\ndefault = ''\nproject = true\n";
        std::fs::write(plugin.join("plugin.toml"), manifest).unwrap();
        std::fs::write(plugin.join("go.sh"), "#!/bin/sh\necho \"$PLUGIN_WORD $(pwd -P)\"").unwrap();
        std::fs::set_permissions(plugin.join("go.sh"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        run("plugin.enable", json!({ "plugin": "x" })).unwrap();
        run("config.set", json!({ "key": "plugins.x.word", "value": "own", "project": project })).unwrap();
        assert_eq!(run("x.go", json!({ "task": task })).unwrap(), json!(format!("own {}", folder.display())));
        // ブランチの名前を付けるプラグインがあれば、付けてもらう。使えない文字は直す
        let namer = |body: &str| {
            std::fs::write(plugin.join("plugin.toml"), format!("branch_run = 'go.sh'\n{manifest}")).unwrap();
            std::fs::write(plugin.join("go.sh"), format!("#!/bin/sh\n{body}")).unwrap();
            let named = run("task.add", json!({ "title": "n", "project": project, "worktree": true })).unwrap();
            let all = run("task.list", Value::Null).unwrap();
            run("task.remove", json!({ "task": named })).unwrap();
            all.as_array().unwrap().last().unwrap()["folder"].as_str().unwrap().rsplit('/').next().unwrap().to_owned()
        };
        assert_eq!(namer("echo \"$PLUGIN_WORD/$1 x\""), "own-n-x");
        assert_eq!([namer("exit 1"), namer("")], ["n", "n"], "付けられなければ、題名から");
        // 失うものがあれば、タスクも残る
        std::fs::write(folder.join("new"), "").unwrap();
        let refused = run("task.remove", json!({ "task": task, "force": true }));
        assert_eq!(refused.unwrap_err().key, "error-worktree-changed");
        assert_eq!(run("task.list", Value::Null).unwrap().as_array().unwrap().len(), 2);
        run("task.remove", json!({ "task": task, "keep": true })).unwrap();
        assert!(folder.join("new").exists());
        std::fs::write(web.join("logo.svg"), LOGO).unwrap();
        git(&["add", "logo.svg"]);
        git(&["commit", "-q", "-m", "logo"]);
        let other = run("task.add", json!({ "title": "c", "project": project, "worktree": true })).unwrap();
        // 中の画像をアイコンに選んでいても、worktree と一緒には無くならない
        let logo = folder.with_file_name("c").join("logo.svg");
        run("project.icon", json!({ "project": project, "image": logo })).unwrap();
        run("task.remove", json!({ "task": other })).unwrap();
        assert!(!folder.with_file_name("c").exists());
        assert_eq!(run("project.list", Value::Null).unwrap()[0]["icon"], json!(web.join("logo.svg")));
        assert_eq!(run("task.list", Value::Null).unwrap()[0]["id"], inside);
    }

    #[test]
    fn what_cannot_be_started_leaves_nothing_behind_and_the_tab_in_use_stays_in_front() {
        let data = tempfile::tempdir().unwrap();
        let (core, told) = core(&data);
        let project = core.add_project(data.path().to_str().unwrap()).unwrap();
        let task = core.add_task(project.id, "a", None).unwrap().task.id;
        let key = |id: &str, args: Value| core.run(id, args).unwrap_err().key;
        let tab = |number: u32| format!("{}.{number}", task.0);
        let first = json!([{ "tab": tab(1), "front": true, "command": null, "label": null, "status": null, "message": null, "result": null, "kind": "terminal", "data": null }]);
        assert_eq!(core.run("tab.list", Value::Null).unwrap(), first);
        assert_eq!(key("tab.open", json!({ "task": task })), "error-terminal-lost");
        assert_eq!(key("tab.split", json!({ "tab": tab(1), "side": "down" })), "error-terminal-lost");
        assert_eq!(core.run("tab.list", json!({ "task": task })).unwrap(), first);
        assert_eq!(*told.lock().unwrap(), [Change::Layout { task }; 2]);
        assert_eq!(key("tab.open", json!({ "task": 99 })), "error-task-unknown");
        assert_eq!(key("tab.label", json!({ "tab": tab(1), "text": "a" })), "error-tab-label", "何も動いていない");
        assert_eq!(core.run("tab.label", json!({ "tab": tab(1), "text": "" })), Ok(Value::Null));
        for (tab, expected) in
            [("99.1", "error-task-unknown"), ("1.99", "error-tab-unknown"), ("x", "error-tab-unknown")]
        {
            assert_eq!(key("tab.read", json!({ "tab": tab })), expected, "{tab}");
        }
    }

    #[test]
    fn tabs_are_rearranged_without_taking_the_front() {
        let data = tempfile::tempdir().unwrap();
        let (core, _) = core(&data);
        let project = core.add_project(data.path().to_str().unwrap()).unwrap();
        let task = core.add_task(project.id, "a", None).unwrap().task.id;
        let ids = |core: &Core| core.panes_of(task).unwrap();
        core.arrange(task, |l| l.add(crate::panes::TERMINAL)).unwrap();
        let [a, b] = ids(&core)[..] else { panic!() };
        core.arrange(task, |l| l.focus(a)).unwrap();
        let tab = |number: u32| format!("{}.{number}", task.0);
        let run = |id: &str, args: Value| core.run(id, args).unwrap();
        let groups = || core.layout(task).unwrap().groups.len();
        run("tab.join", json!({ "tab": tab(b), "to": tab(a), "side": "left" }));
        assert_eq!((groups(), ids(&core)), (1, vec![b, a]));
        run("tab.join", json!({ "tab": tab(b), "to": tab(a) }));
        assert_eq!(ids(&core), [a, b], "同じグループの中");
        run("tab.place", json!({ "tab": tab(b), "side": "up" }));
        assert_eq!(ids(&core), [b, a]);
        run("tab.move", json!({ "tab": tab(b), "place": 2, "inside": true }));
        assert_eq!((groups(), ids(&core)), (1, vec![a, b]), "分割したまま、中の順だけが変わる");
        let ratio = || match &core.layout(task).unwrap().groups[0].root {
            layout::Node::Split(split) => split.ratio,
            layout::Node::Pane(_) => panic!(),
        };
        run("tab.resize", json!({ "tab": tab(b), "percent": 75 }));
        assert_eq!(ratio(), 0.25, "2 つ目の側が 75%");
        run("tab.resize", json!({ "tab": tab(a), "percent": 60, "side": "down" }));
        assert_eq!(ratio(), 0.6);
        let refused = |args: Value| core.run("tab.resize", args).unwrap_err().key;
        assert_eq!(refused(json!({ "tab": tab(a), "percent": 60, "side": "left" })), "error-tab-border");
        for percent in [0, 9, 91, 300, -1] {
            assert_eq!(refused(json!({ "tab": tab(a), "percent": percent })), "error-command-arguments", "{percent}");
        }
        run("tab.equalize", json!({ "task": task }));
        assert_eq!(ratio(), 0.5);
        run("tab.detach", json!({ "tab": tab(b) }));
        run("tab.move", json!({ "tab": tab(b), "place": 1 }));
        assert_eq!((groups(), ids(&core)), (2, vec![b, a]));
        assert_eq!(
            run("tab.list", Value::Null)[1],
            json!({ "tab": tab(a), "front": true, "command": null, "label": null, "status": null, "message": null, "result": null, "kind": "terminal", "data": null })
        );
        run("tab.close", json!({ "tab": tab(b) }));
        assert_eq!(ids(&core), [a]);
    }

    #[test]
    fn settings_are_changed_by_name_and_kept_in_range() {
        let data = tempfile::tempdir().unwrap();
        let (core, told) = core(&data);
        let set = |key: &str, value: Value| core.run("config.set", json!({ "key": key, "value": value }));
        assert_eq!(set("terminal.font_size", json!("900")), Ok(json!(32)));
        assert_eq!(set("terminal.line_height", json!("1")), Ok(json!(1.0)));
        assert_eq!(set("appearance.theme", json!("dark")), Ok(json!("dark")));
        assert_eq!(set("terminal.font", json!("12")), Ok(json!("12")), "文字の項目には、数字も文字のまま");
        assert_eq!(set("general.confirm_close", json!(false)), Ok(json!(false)));
        assert_eq!(*told.lock().unwrap(), [Change::Config; 5]);
        for (key, value, choices) in [
            ("terminal.font_size", "big", None),
            ("appearance.theme", "pink", Some("system, light, dark")),
            ("appearance.status_marks", "expected `x`", Some("dot, symbol")),
            ("general.confirm_close", "1", Some("true, false")),
            ("general.confirm_close", "on", Some("true, false")),
        ] {
            let e = set(key, json!(value)).unwrap_err();
            assert_eq!(e.args.get("choices"), choices.map(|c| Arg::Text(c.into())).as_ref(), "{key}: {}", e.key);
        }
        for key in ["terminal", "terminal.typo", "typo.font"] {
            assert_eq!(set(key, json!("x")).unwrap_err().key, "error-config-unknown", "{key}");
        }
        let all = core.run("config.list", Value::Null).unwrap();
        assert!(all.as_array().unwrap().contains(&json!({ "key": "terminal.font_size", "value": 32 })));
        std::fs::write(data.path().join("config.toml"), "[terminal").unwrap();
        let Message { key, args } = set("terminal.font_size", json!(12)).unwrap_err();
        assert_eq!(key, "error-settings");
        // どちらも文字なので、取り違えてもコンパイルは通る
        let shown = |name: &str| if let Arg::Text(text) = &args[name] { text.clone() } else { String::new() };
        assert!(shown("path").ends_with("config.toml") && shown("detail").contains("line 1"), "{args:?}");
    }

    #[test]
    fn a_theme_is_made_changed_and_removed_by_name() {
        let data = tempfile::tempdir().unwrap();
        let (core, told) = core(&data);
        let set = |key: &str, value: Value| core.run("config.set", json!({ "key": key, "value": value }));
        let key = |key: &str, value: Value| set(key, value).unwrap_err().key;
        let night = json!({ "title": "夜", "base": "dark", "colors": { "panel": "#101010" } });
        assert_eq!(key("appearance.dark_theme", json!("night")), "error-config-value");
        // CLI からは、文字で届く
        assert_eq!(set("themes.night", json!(night.to_string())), Ok(night.clone()));
        assert_eq!(set("appearance.dark_theme", json!("night")), Ok(json!("night")));
        assert_eq!(key("appearance.light_theme", json!("night")), "error-config-value");
        let all = core.run("config.list", Value::Null).unwrap();
        assert!(all.as_array().unwrap().contains(&json!({ "key": "themes.night", "value": night })));
        for (name, value, expected) in [
            ("themes.night.title", json!("x"), "error-config-unknown"),
            ("themes.", night.clone(), "error-config-unknown"),
            ("themes.x", json!("{"), "error-config-value"),
            ("themes.x", json!({ "title": "x", "colors": {} }), "error-config-value"),
        ] {
            assert_eq!(key(name, value), expected, "{name}");
        }
        let wrong = json!({ "title": "x", "base": "dark", "colors": { "panel": "red; }" } });
        let Arg::Text(reason) = &set("themes.x", wrong.clone()).unwrap_err().args["value"] else { panic!() };
        assert!(reason.contains("panel") && reason.contains("#rrggbb"), "{reason}");

        // 画面からの変え方
        assert!(core.change_config(json!({ "themes": { "x": wrong } })).is_err());
        let config = core.change_config(json!({ "themes": { "custom-1": night, "night": null } })).unwrap();
        assert_eq!(config.themes.keys().collect::<Vec<_>>(), ["custom-1"]);
        assert_eq!(set("terminal.font", json!("x")), Ok(json!("x")), "選んでいた配色が無くなっても、ほかは変えられる");
        told.lock().unwrap().clear();
        assert_eq!(core.run("config.reset", json!({ "key": "themes.custom-1" })), Ok(Value::Null));
        assert_eq!(*told.lock().unwrap(), [Change::Config]);
        assert_eq!(
            core.run("config.reset", json!({ "key": "themes.custom-1" })).unwrap_err().key,
            "error-config-unknown"
        );
    }

    #[test]
    fn shortcuts_are_changed_by_name_and_never_taken_from_another() {
        let data = tempfile::tempdir().unwrap();
        let (core, told) = core(&data);
        let folder = data.path().join("plugins/x");
        std::fs::create_dir_all(&folder).unwrap();
        let manifest = "
            id = 'x'
            commands = [
                { id = 'go', title = 'Go', run = 'a', menu = 'tab-new' },
                { id = 'hook', title = 'Hook', run = 'a' },
                { id = 'pick', title = 'Pick', run = 'a', menu = 'tab-new', choices = 'word' },
            ]
            settings = [{ key = 'word', title = 'Word', default = 'a', choices = ['a', 'b'] }]
        ";
        std::fs::write(folder.join("plugin.toml"), manifest).unwrap();
        let set = |id: &str, keys: Value| {
            core.run("config.set", json!({ "key": format!("shortcuts.{id}"), "value": keys })).map_err(|e| e.key)
        };
        let reset = |id: &str| core.run("config.reset", json!({ "key": format!("shortcuts.{id}") })).map_err(|e| e.key);
        let now = |id: &str| {
            let all = core.run("config.list", Value::Null).unwrap();
            let found = all.as_array().unwrap().iter().find(|one| one["key"] == format!("shortcuts.{id}"));
            found.map(|one| one["value"].as_str().unwrap().to_owned())
        };
        let written = || std::fs::read_to_string(data.path().join("config.toml")).unwrap_or_default();
        let key = |key: &str| Err(key.to_owned());

        assert_eq!(now("tab-new").as_deref(), Some("cmd+t"));
        assert_eq!(set("tab-new", json!("Shift+Cmd+T")), Ok(json!("cmd+shift+t")));
        assert_eq!(now("tab-new").as_deref(), Some("cmd+shift+t"));
        assert_eq!(*told.lock().unwrap(), [Change::Config]);
        // 有効にしたプラグインの、画面のメニューから、そのまま動かせるコマンドだけ
        assert_eq!((set("x.go", json!("cmd+t")), now("x.go")), (key("error-config-unknown"), None));
        core.run("plugin.enable", json!({ "plugin": "x" })).unwrap();
        for id in ["x.hook", "x.pick"] {
            assert_eq!(set(id, json!("cmd+t")), key("error-config-unknown"), "{id}");
        }
        assert_eq!(set("x.go", json!("cmd+t")), Ok(json!("cmd+t")));
        // ほかの操作のキーは、標準に戻すときも奪わない
        assert_eq!(set("find", json!("cmd+t")), key("error-shortcut-taken"));
        assert_eq!(reset("tab-new"), key("error-shortcut-taken"));
        assert_eq!((now("find").as_deref(), now("x.go").as_deref()), (Some("cmd+f"), Some("cmd+t")));
        let taken = core.run("config.set", json!({ "key": "shortcuts.find", "value": "cmd+t" })).unwrap_err();
        assert_eq!(
            [&taken.args["by"], &taken.args["keys"]],
            ["x.go", "⌘T"].map(|text| Arg::Text(text.into())).each_ref()
        );
        assert_eq!(set("x.go", json!("")), Ok(json!("")));
        assert_eq!((reset("tab-new"), now("tab-new").as_deref()), (Ok(Value::Null), Some("cmd+t")));
        assert_eq!(set("find", json!("")), Ok(json!("")));
        assert_eq!(now("find").as_deref(), Some(""));
        assert!(written().contains("[shortcuts]\nfind = \"\"\n") && !written().contains("tab-new"), "{}", written());
        for (keys, expected) in [
            (json!("a"), "error-shortcut-input"),
            (json!("cmd+c"), "error-shortcut-system"),
            (json!("cmd-t"), "error-shortcut-unreadable"),
            (json!(1), "error-config-value"),
        ] {
            assert_eq!(set("find", keys), key(expected));
        }
        assert_eq!(set("typo", json!("cmd+k")), key("error-config-unknown"));

        // 手で書いた間違い。ほかのキーと設定は、そのまま使える
        let text = "[terminal]\nfont_size = 15\n[shortcuts]\nfind = 3\nsettings = \"cmd+w\"\nterminals = \"cmd+k\"\n";
        std::fs::write(data.path().join("config.toml"), text).unwrap();
        let loaded = core.load_config();
        assert_eq!((loaded.error, loaded.config.terminal.font_size), (None, 15));
        let all = core.shortcuts(&loaded.config);
        let one = |id: &str| {
            let one = all.iter().find(|one| one.id == id).unwrap();
            (one.keys.as_ref().map(ToString::to_string), one.problem.as_ref().map(|problem| problem.key.as_str()))
        };
        assert_eq!(one("find"), (Some("cmd+f".into()), Some("error-shortcut-input")));
        assert_eq!(one("settings"), (Some("cmd+w".into()), None));
        assert_eq!(one("pane-close"), (None, Some("error-shortcut-taken")));
        assert_eq!(one("terminals"), (Some("cmd+k".into()), None));
        assert_eq!(set("terminals", json!("cmd+j")), Ok(json!("cmd+j")));
        assert!(written().contains("find = 3\n"), "直していないものは、書いてあるまま");
    }

    #[test]
    fn only_an_image_can_be_the_background() {
        let data = tempfile::tempdir().unwrap();
        let (core, told) = core(&data);
        let set = |value: &str| core.run("config.set", json!({ "key": "appearance.background_image", "value": value }));
        let at = |name: &str| data.path().join(name).to_str().unwrap().to_owned();
        std::fs::write(at("text.png"), "not an image").unwrap();
        std::fs::write(at("moving.gif"), b"GIF89a\x01\0\x01\0").unwrap();
        assert_eq!(set(&at("text.png")).unwrap_err().key, "error-background");
        assert_eq!(core.set_background(&at("none.png")).unwrap_err().key, "error-background");
        assert_eq!(core.background(), Ok(None));
        assert!(told.lock().unwrap().is_empty());

        assert_eq!(set(&at("moving.gif")), Ok(json!(at("moving.gif"))));
        let (config, url) = core.set_background(&at("moving.gif")).unwrap();
        assert_eq!(config.appearance.background_image, at("moving.gif"));
        assert_eq!(core.background(), Ok(Some(url)));
        // 後から消したファイル。設定は残り、ほかの項目は変えられる
        std::fs::remove_file(at("moving.gif")).unwrap();
        assert_eq!(core.background().unwrap_err().key, "error-background");
        assert!(core.run("config.set", json!({ "key": "appearance.zoom", "value": 110 })).is_ok());
        assert_eq!(set(""), Ok(json!("")));
        assert_eq!(core.background(), Ok(None));
    }

    #[test]
    fn a_file_in_the_output_goes_to_the_plugins_in_order_until_one_opens_it() {
        let data = tempfile::tempdir().unwrap();
        let (core, _) = core(&data);
        let run = |id: &str, args: Value| core.run(id, args).unwrap();
        let project = run("project.add", json!({ "folder": data.path() }));
        let task = run("task.add", json!({ "title": "a", "project": project }));
        let file = data.path().join("日本語 フォルダ/it's $(id).rs");
        let opened = |at: &[u32]| core.open_with_plugin(TaskId(task.as_i64().unwrap()), &file, at);
        assert!(!opened(&[12]), "開くプラグインが無い");
        for (id, body) in [
            ("refuses", "echo refused >> \"$TASK_PLUGIN_DATA/../said\"; exit 1"),
            (
                "opens",
                "printf '%s|' \"$PLUGIN_APP\" \"$TASK_ID\" \"${TASK_TAB-}\" \"$@\" >> \"$TASK_PLUGIN_DATA/../said\"",
            ),
            ("never", "echo never >> \"$TASK_PLUGIN_DATA/../said\""),
        ] {
            let folder = data.path().join("plugins").join(id);
            std::fs::create_dir_all(&folder).unwrap();
            let setting = "[[settings]]\nkey = 'app'\ntitle = 'App'\ndefault = ''\nproject = true\n";
            std::fs::write(folder.join("plugin.toml"), format!("id = '{id}'\nopen_run = './open.sh'\n{setting}"))
                .unwrap();
            std::fs::write(folder.join("open.sh"), format!("#!/bin/sh\n{body}\n")).unwrap();
            let executable = std::os::unix::fs::PermissionsExt::from_mode(0o755);
            std::fs::set_permissions(folder.join("open.sh"), executable).unwrap();
            run("plugin.enable", json!({ "plugin": id }));
        }
        run("config.set", json!({ "key": "plugins.opens.app", "value": "own", "project": project }));
        assert!(opened(&[12, 5]) && opened(&[]));
        let said = std::fs::read_to_string(data.path().join("plugin-data/said")).unwrap();
        let file = file.display();
        assert_eq!(said, format!("refused\nown|{task}||{file}|12|5|refused\nown|{task}||{file}|"));
        for id in ["opens", "never"] {
            run("plugin.disable", json!({ "plugin": id }));
        }
        assert!(!opened(&[]), "どれも開けない");
    }

    #[test]
    fn the_texts_of_a_plugin_follow_the_language() {
        let data = tempfile::tempdir().unwrap();
        let (core, _) = core(&data);
        let run = |id: &str, args: Value| core.run(id, args).unwrap();
        let folder = data.path().join("plugins/hi");
        std::fs::create_dir_all(&folder).unwrap();
        let manifest = r##"
            id = "hi"
            name = { ja = "やあ", en = "Hi" }
            detail = "same"
            commands = [{ id = "say", title = { ja = "言う", en = "Say" }, run = "say.sh" }]
            settings = [{ key = "word", title = { ja = "言葉", en = "Word" }, detail = { ja = "説明", en = "Detail" }, default = "" }]
            themes = [{ id = "night", title = { ja = "夜", en = "Night" }, base = "dark", colors = {} }]
        "##;
        std::fs::write(folder.join("plugin.toml"), manifest).unwrap();
        std::fs::write(folder.join("say.sh"), "#!/bin/sh\necho \"$TASK_LANGUAGE\"\n").unwrap();
        std::fs::set_permissions(folder.join("say.sh"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        run("plugin.enable", json!({ "plugin": "hi" }));
        for (language, texts) in [
            ("ja", ["やあ", "same", "言う", "言葉", "説明", "夜"]),
            ("en", ["Hi", "same", "Say", "Word", "Detail", "Night"]),
        ] {
            run("config.set", json!({ "key": "general.language", "value": language }));
            let all = &run("plugin.list", Value::Null)[0];
            let (setting, theme) = (&all["settings"][0], &all["themes"][0]);
            let shown =
                [&all["name"], &all["detail"], &all["commands"][0]["title"], &setting["title"], &setting["detail"]];
            assert_eq!([shown.as_slice(), &[&theme["title"]]].concat(), texts);
            assert_eq!(run("command.list", Value::Null)[0]["title"], texts[2]);
            assert_eq!(run("hi.say", Value::Null), language, "スクリプトにも渡る");
        }
    }

    #[test]
    fn what_only_a_page_may_run_is_refused_from_everywhere_else() {
        let data = tempfile::tempdir().unwrap();
        let (core, _) = core(&data);
        let run = |id: &str, args: Value| core.run(id, args);
        let folder = data.path().join("plugins/hi");
        std::fs::create_dir_all(&folder).unwrap();
        let manifest = r##"
            id = "hi"
            commands = [
                { id = "send", title = "Send", run = "send.sh", page_only = true },
                { id = "say", title = "Say", run = "send.sh" },
            ]
            pages = [{ id = "main", title = "Main", file = "a.html" }]
        "##;
        std::fs::write(folder.join("plugin.toml"), manifest).unwrap();
        std::fs::write(folder.join("send.sh"), "#!/bin/sh\necho \"$TASK_ID $*\"\n").unwrap();
        std::fs::set_permissions(folder.join("send.sh"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        let project = run("project.add", json!({ "folder": data.path() })).unwrap();
        let task = TaskId(run("task.add", json!({ "title": "a", "project": project })).unwrap().as_i64().unwrap());
        let page = |command: &str| core.run_from_page("hi", command, task, vec!["a b".into(), "c".into()]);
        assert_eq!(page("send").unwrap_err().key, "error-plugin-off");
        run("plugin.enable", json!({ "plugin": "hi" })).unwrap();
        assert_eq!([page("send"), page("say")], [(); 2].map(|()| Ok(json!(format!("{} a b c", task.0)))));
        for args in [json!({ "args": ["a"] }), json!({ "page": true }), Value::Null] {
            assert_eq!(run("hi.send", args).unwrap_err().key, "error-command-page-only");
        }
        assert_eq!(run("command.list", Value::Null), Ok(json!([{ "command": "hi say", "title": "Say" }])));
        for command in ["fly", "../tab.list", "tab.list", ""] {
            assert_eq!(page(command).unwrap_err().key, "error-command-unknown", "{command}");
        }
    }

    #[test]
    fn a_plugin_is_called_like_a_standard_command_once_it_is_enabled() {
        let data = tempfile::tempdir().unwrap();
        let (core, told) = core(&data);
        let run = |id: &str, args: Value| core.run(id, args);
        let key = |id: &str, args: Value| core.run(id, args).unwrap_err().key;
        let folder = data.path().join("plugins/hi");
        std::fs::create_dir_all(&folder).unwrap();
        let manifest = r##"
            id = "hi"
            version = "1.2"
            author = "example"
            search_run = "say.sh"
            commands = [{ id = "say", title = "Say", run = "say.sh", menu = "tab-new" }]
            env = { HI = "yes", HI_FOLDER = "./more" }
            [[settings]]
            key = "word"
            title = "Word"
            default = "hello"
            project = true
            [[settings]]
            key = "loud"
            title = "Loud"
            default = false
            [[settings]]
            key = "tone"
            title = "Tone"
            default = ""
            choices = ["", "low"]
            choices_run = "tones.sh"
            [[themes]]
            id = "night"
            title = "Night"
            base = "dark"
            colors = { panel = "#000000" }
            [sidebar]
            run = "say.sh"
            every = 60
            [cards]
            run = "say.sh"
            every = 30
        "##;
        std::fs::write(folder.join("plugin.toml"), manifest).unwrap();
        let script = "#!/bin/sh\n[ $# = 0 ] && { echo why >&2; exit 1; }\necho \"$PLUGIN_WORD $1 $PLUGIN_LOUD ${TASK_ID-} ${TASK_TAB-}\"\n";
        std::fs::write(folder.join("say.sh"), script).unwrap();
        std::fs::set_permissions(folder.join("say.sh"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        let say = |more: Value| {
            let mut args = json!({ "args": ["you"] });
            args.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            core.run("hi.say", args)
        };
        assert_eq!(say(json!({})).unwrap_err().key, "error-plugin-off");
        assert_eq!(run("command.list", Value::Null), Ok(json!([])));
        let env = || core.plugin_env();
        assert_eq!(env(), [].into());
        run("plugin.enable", json!({ "plugin": "hi" })).unwrap();
        let more = folder.join("more").display().to_string();
        assert_eq!(env(), [("HI".into(), "yes".into()), ("HI_FOLDER".into(), more)].into());
        assert_eq!(run("command.list", Value::Null), Ok(json!([{ "command": "hi say", "title": "Say" }])));
        assert_eq!(say(json!({})), Ok(json!("hello you false")));
        assert_eq!(key("hi.fly", Value::Null), "error-command-unknown");
        let failed = run("hi.say", Value::Null).unwrap_err();
        assert_eq!((failed.key.as_str(), &failed.args["detail"]), ("error-plugin-failed", &Arg::Text("why".into())));

        // 設定。プロジェクトだけの値が、全体の値より先
        let project = run("project.add", json!({ "folder": data.path() })).unwrap();
        let task = run("task.add", json!({ "title": "a", "project": project })).unwrap();
        let word = |value: &str| json!({ "key": "plugins.hi.word", "value": value });
        assert_eq!(run("config.set", word("hey")), Ok(json!("hey")));
        run("config.set", json!({ "key": "plugins.hi.word", "value": "yo", "project": project })).unwrap();
        run("config.set", json!({ "key": "plugins.hi.loud", "value": "true" })).unwrap();
        assert_eq!(say(json!({})), Ok(json!("hey you true")));
        assert_eq!(say(json!({ "task": task })), Ok(format!("yo you true {task}").into()));
        assert_eq!(say(json!({ "tab": format!("{task}.1") })), Ok(format!("yo you true {task} {task}.1").into()));
        let listed = run("plugin.list", json!({ "project": project })).unwrap();
        let [builtin, version, author] = ["builtin", "version", "author"].map(|key| &listed[0][key]);
        assert_eq!((builtin, version, author), (&json!(false), &json!("1.2"), &json!("example")));
        assert_eq!([&listed[0]["settings"][0]["value"], &listed[0]["settings"][0]["own"]], ["hey", "yo"]);
        let own = || {
            let all = run("config.list", json!({ "project": project })).unwrap();
            let one = |item: &Value| [&item["key"], &item["value"]].map(|text| text.as_str().unwrap().to_owned());
            // worktree の決まりは making.rs で、ブラウザーのものは web.rs で試す
            let other = |key: &str| key.starts_with("worktree.") || key.starts_with("browser.");
            let listed = all.as_array().unwrap().iter();
            listed.filter(|item| !other(item["key"].as_str().unwrap())).map(one).collect::<Vec<_>>()
        };
        let [base, note] = ["changes.base", "changes.message_note"];
        let set = |key: &str, value: &str, project: Option<&Value>| {
            run("config.set", json!({ "key": key, "value": value, "project": project })).map_err(|e| e.key)
        };
        assert_eq!(own(), [[base, ""], [note, ""], ["editor.format", ""], ["plugins.hi.word", "yo"]]);
        set(note, "short", None).unwrap();
        // 起点のブランチは、プロジェクトごとにだけ決める
        assert_eq!(set(base, "develop", None), Err("error-config-project".into()));
        set(base, "develop", Some(&project)).unwrap();
        assert_eq!(own()[..2], [[base, "develop"], [note, "short"]], "決めていなければ、全体の値");
        set(note, "long", Some(&project)).unwrap();
        assert_eq!(own()[1], [note, "long"]);
        for key in [base, note] {
            run("config.reset", json!({ "key": key, "project": project })).unwrap();
        }
        assert_eq!(own()[..2], [[base, ""], [note, "short"]]);
        run("config.reset", json!({ "key": "plugins.hi.word", "project": project })).unwrap();
        run("config.reset", json!({ "key": "plugins.hi.word" })).unwrap();
        assert_eq!(say(json!({ "task": task })), Ok(format!("hello you true {task}").into()));
        assert_eq!(
            key("config.set", json!({ "key": "plugins.hi.loud", "value": "true", "project": project })),
            "error-config-shared"
        );
        assert_eq!(key("config.set", json!({ "key": "plugins.hi.loud", "value": "loud" })), "error-config-choice");
        assert_eq!(key("config.set", json!({ "key": "plugins.hi.typo", "value": "x" })), "error-config-unknown");
        assert_eq!(key("config.set", json!({ "key": "plugins.enabled", "value": "[]" })), "error-config-unknown");

        // 選択肢は、スクリプトに聞く。聞けなければ、宣言に書いてあるもの
        let tones = || run("plugin.choices", json!({ "plugin": "hi", "key": "tone" }));
        let [unset, low] = ["", "low"].map(|v| json!({ "value": v, "title": v, "selected": v.is_empty() }));
        assert_eq!(tones(), Ok(json!([unset, low])));
        let script =
            "#!/bin/sh\nprintf '%s\\tHigh %s\\nmid\\n' \"$1\" \"$PLUGIN_LOUD\" | tee \"$TASK_PLUGIN_DATA/last\"\n";
        std::fs::write(folder.join("tones.sh"), script).unwrap();
        std::fs::set_permissions(folder.join("tones.sh"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        let [tone, mid] =
            [("tone", "High true"), ("mid", "mid")].map(|(v, t)| json!({ "value": v, "title": t, "selected": false }));
        assert_eq!(tones(), Ok(json!([unset, tone, mid])));
        assert!(data.path().join("plugin-data/hi/last").exists());
        assert_eq!(run("config.set", json!({ "key": "plugins.hi.tone", "value": "mid" })), Ok(json!("mid")));
        let selected = |choices: Value| choices.as_array().unwrap().iter().position(|c| c["selected"] == true);
        assert_eq!(selected(tones().unwrap()), Some(2), "今の値に、印が付く");
        run("config.reset", json!({ "key": "plugins.hi.tone" })).unwrap();
        run("plugin.disable", json!({ "plugin": "hi" })).unwrap();
        assert_eq!(tones(), Ok(json!([unset, low])), "有効にしていないものは、動かさない");
        run("plugin.enable", json!({ "plugin": "hi" })).unwrap();
        assert_eq!(key("plugin.choices", json!({ "plugin": "hi", "key": "x" })), "error-config-unknown");

        // 手で書いた設定が間違っていたら、既定の値で動かさない
        let config = data.path().join("config.toml");
        let right = std::fs::read_to_string(&config).unwrap();
        std::fs::write(&config, format!("{right}\n[projects.\"/other\".plugins.hi]\nword = 1\n")).unwrap();
        assert!(say(json!({})).is_ok(), "ほかのプロジェクトの間違いは、関係ない");
        let path = data.path().to_str().unwrap();
        std::fs::write(&config, format!("{right}\n[projects.{path:?}.plugins.hi]\nword = 1\n")).unwrap();
        let wrong = say(json!({ "task": task })).unwrap_err();
        assert_eq!(wrong.args["key"], Arg::Text(format!("projects.{path:?}.plugins.hi.word")));
        std::fs::write(&config, right.replace("loud = true", "loud = \"yes\"")).unwrap();
        let wrong = say(json!({})).unwrap_err();
        assert_eq!(
            (wrong.key.as_str(), &wrong.args["key"]),
            ("error-config-choice", &Arg::Text("plugins.hi.loud".into()))
        );
        // 読めないだけなのに、無効になったと答えると、開いているページが消える
        std::fs::write(&config, "[").unwrap();
        assert_eq!(key("plugin.list", Value::Null), "error-settings");
        std::fs::write(&config, right).unwrap();

        // サイドバーの行。スクリプトは、見ているタスクの設定で動く
        let saying = std::fs::read(folder.join("say.sh")).unwrap();
        std::fs::write(folder.join("say.sh"), "#!/bin/sh\n[ \"$PLUGIN_WORD\" = bad ] && { echo why >&2; exit 1; }\nprintf '%s\\t%s\\t50\\n' \"$PLUGIN_WORD\" \"${TASK_ID-}\"\n").unwrap();
        let rows = |args: Value| run("plugin.rows", args);
        let row = |title: &str, value: &str| json!([{ "title": title, "value": value, "ratio": 50.0, "detail": "", "tone": null, "mark": null, "items": [] }]);
        assert_eq!(rows(json!({ "plugin": "hi" })), Ok(row("hello", "")));
        run("config.set", json!({ "key": "plugins.hi.word", "value": "yo", "project": project })).unwrap();
        assert_eq!(rows(json!({ "plugin": "hi", "task": task })), Ok(row("yo", &task.to_string())));
        run("config.set", json!({ "key": "plugins.hi.word", "value": "bad", "project": project })).unwrap();
        assert_eq!(rows(json!({ "plugin": "hi", "task": task })).unwrap_err().args["detail"], Arg::Text("why".into()));
        run("config.reset", json!({ "key": "plugins.hi.word", "project": project })).unwrap();
        let listed = &run("plugin.list", Value::Null).unwrap()[0];
        assert_eq!((&listed["sidebar"], &listed["cards"]), (&json!({ "every": 60 }), &json!({ "every": 30 })));
        // カードに足すもの。1 つのスクリプトが、全部のタスクの分を出す
        std::fs::write(folder.join("say.sh"), "#!/bin/sh\nprintf '1\\t#12\\t\\tdone\\n'\n").unwrap();
        let card = json!([{ "task": 1, "text": "#12", "detail": "", "tone": "done", "url": null }]);
        assert_eq!(run("plugin.cards", json!({ "plugin": "hi" })), Ok(card));
        run("plugin.disable", json!({ "plugin": "hi" })).unwrap();
        assert_eq!(rows(json!({ "plugin": "hi" })).unwrap_err().key, "error-plugin-off");
        run("plugin.enable", json!({ "plugin": "hi" })).unwrap();
        assert_eq!(rows(json!({ "plugin": "typo" })).unwrap_err().key, "error-plugin-unknown");

        // 探す。タスクを作る前なら、選んでいるプロジェクトの中で、その設定で動く
        std::fs::write(
            folder.join("say.sh"),
            "#!/bin/sh\nprintf '%s\\t%s\\tsay\\t%s\\n' \"$1\" \"$PLUGIN_WORD ${2-}\" \"$PWD\"\n",
        )
        .unwrap();
        let find = |more: Value| {
            let mut args = json!({ "plugin": "hi", "query": "a b" });
            args.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            run("plugin.search", args)
        };
        let hit = |detail: &str, at: &std::path::Path| json!([{ "title": "a b", "detail": detail, "command": "say", "args": [at.canonicalize().unwrap()] }]);
        run("config.set", json!({ "key": "plugins.hi.word", "value": "yo", "project": project })).unwrap();
        assert_eq!(find(json!({})), Ok(hit("hello", &folder)));
        assert_eq!(find(json!({ "task": task })), Ok(hit("yo", data.path())));
        assert_eq!(find(json!({ "project": project, "start": true })), Ok(hit("yo start", data.path())));
        run("config.reset", json!({ "key": "plugins.hi.word", "project": project })).unwrap();
        assert_eq!(run("plugin.list", Value::Null).unwrap()[0]["searches"], true);
        std::fs::write(folder.join("say.sh"), saying).unwrap();

        // 呼んだタブより、渡されたタスク
        let other = run("task.add", json!({ "title": "b", "project": project })).unwrap();
        let said = say(json!({ "tab": format!("{task}.1"), "task": other }));
        assert_eq!(said, Ok(format!("hello you true {other} {task}.1").into()));

        // 配色は、有効にしなくても選べる。無いものと、逆の明るさのものは断る
        run("plugin.disable", json!({ "plugin": "hi" })).unwrap();
        let theme = |key: &str, value: &str| run("config.set", json!({ "key": key, "value": value }));
        assert_eq!(theme("appearance.dark_theme", "hi.night"), Ok(json!("hi.night")));
        assert_eq!(theme("appearance.light_theme", "hi.night").unwrap_err().key, "error-config-value");
        assert_eq!(theme("appearance.dark_theme", "hi.typo").unwrap_err().key, "error-config-value");
        let listed = run("plugin.list", Value::Null).unwrap();
        let night = json!([{ "id": "night", "title": "Night", "base": "dark", "colors": { "panel": "#000000" } }]);
        assert_eq!(listed[0]["themes"], night);
        run("plugin.enable", json!({ "plugin": "hi" })).unwrap();

        // 設定で選んだシェルも渡る
        run("config.set", json!({ "key": "terminal.shell", "value": "/bin/sh" })).unwrap();
        std::fs::write(folder.join("say.sh"), "#!/bin/sh\necho \"$SHELL\"\n").unwrap();
        assert_eq!(say(json!({})), Ok(json!("/bin/sh")));

        // 書き間違えたら、理由が分かり、動かない
        std::fs::write(folder.join("plugin.toml"), "id = \"other\"").unwrap();
        assert_eq!(key("config.set", json!({ "key": "plugins.hi.word", "value": "x" })), "error-plugin-broken");
        let broken = say(json!({})).unwrap_err();
        assert_eq!((broken.key.as_str(), &broken.args["plugin"]), ("error-plugin-broken", &Arg::Text("hi".into())));
        assert_eq!(key("plugin.enable", json!({ "plugin": "hi" })), "error-plugin-broken");
        assert!(run("plugin.list", Value::Null).unwrap()[0]["problem"].as_str().unwrap().contains("folder"));
        run("plugin.disable", json!({ "plugin": "hi" })).unwrap();
        assert_eq!(run("plugin.list", Value::Null).unwrap()[0]["enabled"], false);
        assert_eq!(theme("terminal.font", "x"), Ok(json!("x")), "配色が無くなっても、ほかの設定は変えられる");
        assert_eq!(theme("appearance.dark_theme", ""), Ok(json!("")));
        assert_eq!(key("plugin.enable", json!({ "plugin": "typo" })), "error-plugin-unknown");
        assert!(told.lock().unwrap().contains(&Change::Config));
    }
}
