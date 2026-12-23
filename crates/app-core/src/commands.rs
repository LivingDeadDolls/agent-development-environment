//! アプリの外（CLI・プラグイン）から頼めることの表。名前と引数だけを決め、することは `Core` に任せる。
//! 画面でできることのうち、データと並びを変えるものは、ここからもできるようにする。

mod board;
mod config;
mod tabs;

use kernel::{Arg, Message, TaskId};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};

use crate::{Core, phrases};
pub(crate) use tabs::name;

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
    list("project.list", &["id", "name", "path"]),
    act("project.add", &["folder"]),
    act("project.move", &["project", "place"]),
    act("project.remove", &["project"]),
    list("task.list", &["id", "project", "title"]),
    act("task.add", &["title"]),
    act("task.rename", &["task", "title"]),
    act("task.open", &["task"]),
    act("task.remove", &["task"]),
    list("tab.list", &["tab", "front", "command"]),
    act("tab.open", &[]),
    act("tab.split", &["tab"]),
    act("tab.focus", &["tab"]),
    act("tab.send", &["tab", "text"]),
    act("tab.read", &["tab"]),
    act("tab.move", &["tab", "place"]),
    act("tab.place", &["tab", "side"]),
    act("tab.join", &["tab", "to"]),
    act("tab.detach", &["tab"]),
    act("tab.equalize", &[]),
    act("tab.close", &["tab"]),
    list("config.list", &["key", "value"]),
    act("config.set", &["key", "value"]),
];

/// 外からの頼みで変わったもの。画面が読み直す。
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Change {
    /// プロジェクトとタスクの一覧
    Board,
    Config,
    /// タスクの、タブと分割の並び
    Layout {
        task: TaskId,
    },
    /// このタスクを画面に出す
    Show {
        task: TaskId,
    },
}

/// 頼まれたこと 1 つ。
struct Ask<'a> {
    id: &'a str,
    args: Value,
}

impl Ask<'_> {
    fn read<T: DeserializeOwned>(self) -> Result<T, Message> {
        let args = if self.args.is_null() { json!({}) } else { self.args };
        serde_json::from_value(args).map_err(|e| {
            log::error!("bad arguments for {}: {e}", self.id);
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

const DONE: Result<Value, Message> = Ok(Value::Null);

impl Core {
    /// 名前で頼まれたことをする。返す形は外との約束なので、内の型をそのまま出さない。
    pub fn run(&self, id: &str, args: Value) -> Result<Value, Message> {
        let ask = Ask { id, args };
        match id.split_once('.') {
            Some(("project", action)) => self.project_command(action, ask),
            Some(("task", action)) => self.task_command(action, ask),
            Some(("tab", action)) => self.tab_command(action, ask),
            Some(("config", action)) => self.config_command(action, ask),
            _ => ask.unknown(),
        }
    }

    /// 変わったことを、画面に知らせる。
    fn tell(&self, change: Change) {
        if let Some(changed) = self.changed.get() {
            changed(change);
        }
    }

    /// 止めてよいか。コマンドが動いていたら断る（画面では、利用者に確かめる）。`force` なら、確かめない。
    fn check_idle(&self, task: TaskId, panes: &[u32], force: bool) -> Result<(), Message> {
        if !force && self.panes_busy(task, panes)? { Err(phrases::error_busy()) } else { Ok(()) }
    }

    fn panes_of(&self, task: TaskId) -> Result<Vec<u32>, Message> {
        Ok(self.layout(task)?.panes().iter().map(|pane| pane.id).collect())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    /// 端末ホストを起動できないアプリと、画面に知らせたことの記録。
    fn core(data: &tempfile::TempDir) -> (Core, Arc<Mutex<Vec<Change>>>) {
        let core = Core::open(data.path(), "/no/such/program".into());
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
        assert_eq!(key("task.add", json!({ "title": " ", "project": a })), "error-task-title-blank");
        run("task.rename", json!({ "task": task, "title": "z" })).unwrap();
        assert_eq!(run("task.list", Value::Null).unwrap()[0], json!({ "id": task, "project": a, "title": "z" }));
        told.lock().unwrap().clear();
        run("task.open", json!({ "task": task })).unwrap();
        run("task.remove", json!({ "task": task })).unwrap();
        run("project.remove", json!({ "project": b })).unwrap();
        let task = TaskId(task.as_i64().unwrap());
        assert_eq!(*told.lock().unwrap(), [Change::Show { task }, Change::Board, Change::Board]);
        assert_eq!(run("task.list", Value::Null).unwrap(), json!([]));
        assert_eq!(key("task.remove", json!({ "task": task })), "error-task-unknown");
        assert_eq!(key("project.remove", json!({ "project": b })), "error-project-unknown");
    }

    #[test]
    fn what_cannot_be_started_leaves_nothing_behind_and_the_tab_in_use_stays_in_front() {
        let data = tempfile::tempdir().unwrap();
        let (core, told) = core(&data);
        let project = core.add_project(data.path().to_str().unwrap()).unwrap();
        let task = core.add_task(project.id, "a").unwrap().id;
        let key = |id: &str, args: Value| core.run(id, args).unwrap_err().key;
        let tab = |number: u32| format!("{}.{number}", task.0);
        let first = json!([{ "tab": tab(1), "front": true, "command": null }]);
        assert_eq!(core.run("tab.list", Value::Null).unwrap(), first);
        assert_eq!(key("tab.open", json!({ "task": task })), "error-terminal-lost");
        assert_eq!(key("tab.split", json!({ "tab": tab(1), "side": "down" })), "error-terminal-lost");
        assert_eq!(core.run("tab.list", json!({ "task": task })).unwrap(), first);
        assert_eq!(*told.lock().unwrap(), [Change::Layout { task }; 2]);
        assert_eq!(key("tab.open", json!({ "task": 99 })), "error-task-unknown");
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
        let task = core.add_task(project.id, "a").unwrap().id;
        let ids = |core: &Core| core.panes_of(task).unwrap();
        core.add_group(task).unwrap();
        let [a, b] = ids(&core)[..] else { panic!() };
        core.focus_pane(task, a).unwrap();
        let tab = |number: u32| format!("{}.{number}", task.0);
        let run = |id: &str, args: Value| core.run(id, args).unwrap();
        let groups = || core.layout(task).unwrap().groups.len();
        run("tab.join", json!({ "tab": tab(b), "to": tab(a), "side": "left" }));
        assert_eq!((groups(), ids(&core)), (1, vec![b, a]));
        run("tab.join", json!({ "tab": tab(b), "to": tab(a) }));
        assert_eq!(ids(&core), [a, b], "同じグループの中");
        run("tab.place", json!({ "tab": tab(b), "side": "up" }));
        run("tab.equalize", json!({ "task": task }));
        assert_eq!(ids(&core), [b, a]);
        run("tab.detach", json!({ "tab": tab(b) }));
        run("tab.move", json!({ "tab": tab(b), "place": 1 }));
        assert_eq!((groups(), ids(&core)), (2, vec![b, a]));
        assert_eq!(run("tab.list", Value::Null)[1], json!({ "tab": tab(a), "front": true, "command": null }));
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
        for (key, value) in
            [("terminal.font_size", "big"), ("appearance.theme", "pink"), ("general.confirm_close", "1")]
        {
            assert_eq!(set(key, json!(value)).unwrap_err().key, "error-config-value", "{key}");
        }
        for key in ["terminal", "terminal.typo", "typo.font"] {
            assert_eq!(set(key, json!("x")).unwrap_err().key, "error-config-unknown", "{key}");
        }
        let all = core.run("config.list", Value::Null).unwrap();
        assert!(all.as_array().unwrap().contains(&json!({ "key": "terminal.font_size", "value": 32 })));
        std::fs::write(data.path().join("config.toml"), "[terminal").unwrap();
        assert_eq!(set("terminal.font_size", json!(12)).unwrap_err().key, "error-settings");
    }
}
