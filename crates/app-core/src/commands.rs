//! アプリの外（CLI・プラグイン）から頼めることの表。名前と引数だけを決め、することは `Core` に任せる。

use kernel::{Arg, Message, TaskId};
use layout::{Layout, Side};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};
use terminal::TerminalId;

use crate::{
    Core,
    core::TERMINAL,
    errors::{host_error, task_error},
    phrases,
};

/// 外から頼めること 1 つ。
pub struct Command {
    pub id: &'static str,
    /// CLI で、名前を書かずに並べられる引数
    pub words: &'static [&'static str],
    /// 一覧を返すものの、CLI で出す列
    pub columns: &'static [&'static str],
}

/// 頼めることの全部。足すときは、ここと、下の `Core::run`（すること）と、`cli-usage`（説明）に足す。
pub const COMMANDS: &[Command] = &[
    Command { id: "project.list", words: &[], columns: &["id", "name", "path"] },
    Command { id: "task.list", words: &[], columns: &["id", "project", "title"] },
    Command { id: "tab.list", words: &[], columns: &["tab", "front", "command"] },
    Command { id: "tab.open", words: &[], columns: &[] },
    Command { id: "tab.split", words: &["tab"], columns: &[] },
    Command { id: "tab.focus", words: &["tab"], columns: &[] },
    Command { id: "tab.send", words: &["tab", "text"], columns: &[] },
    Command { id: "tab.read", words: &["tab"], columns: &[] },
];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Nothing {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct List {
    task: Option<TaskId>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Open {
    task: TaskId,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Split {
    tab: String,
    side: Option<Side>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Focus {
    tab: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Send {
    tab: String,
    text: String,
    /// 続けて Enter を押す
    #[serde(default)]
    enter: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Read {
    tab: String,
    lines: Option<usize>,
}

/// 外でのタブの名前（`<タスク>.<ペイン>`）。
pub(crate) fn name(TerminalId { task, number }: TerminalId) -> String {
    format!("{}.{number}", task.0)
}

impl Core {
    /// 名前で頼まれたことをする。返す形は外との約束なので、内の型をそのまま出さない。
    pub fn run(&self, id: &str, args: Value) -> Result<Value, Message> {
        match id {
            "project.list" => {
                let Nothing {} = read(id, args)?;
                let one = |p: task::Project| json!({ "id": p.id, "name": p.name, "path": p.path });
                Ok(self.board()?.projects.into_iter().map(one).collect())
            }
            "task.list" => {
                let Nothing {} = read(id, args)?;
                let one = |t: task::Task| json!({ "id": t.id, "project": t.project, "title": t.title });
                Ok(self.board()?.tasks.into_iter().map(one).collect())
            }
            "tab.list" => {
                let List { task } = read(id, args)?;
                let tasks = self.board()?.tasks.into_iter().map(|t| t.id).filter(|id| task.is_none_or(|t| t == *id));
                let tabs = tasks.map(|task| self.tabs_of(task)).collect::<Result<Vec<_>, _>>()?;
                Ok(tabs.into_iter().flatten().collect())
            }
            "tab.open" => {
                let Open { task } = read(id, args)?;
                self.tasks()?.folder(task).map_err(task_error)?;
                self.open_behind(task, |l| l.add(TERMINAL))
            }
            "tab.split" => {
                let Split { tab, side } = read(id, args)?;
                let TerminalId { task, number } = self.tab(&tab)?;
                self.open_behind(task, |l| l.split(number, side.unwrap_or(Side::Right), TERMINAL))
            }
            "tab.focus" => {
                let TerminalId { task, number } = self.tab(&read::<Focus>(id, args)?.tab)?;
                self.focus_pane(task, number)?;
                self.tell(task);
                Ok(Value::Null)
            }
            "tab.send" => {
                let Send { tab, text, enter } = read(id, args)?;
                let terminal = self.tab(&tab)?;
                let joined = self.join_terminal(terminal)?;
                if joined.ended {
                    return Err(phrases::error_tab_ended(Arg::Text(tab)));
                }
                let text = text + if enter { "\r" } else { "" };
                self.terminals.write(joined.listener, text.as_bytes(), false);
                // 画面に出していないので、まだ誰も見ていないことにする（中の問い合わせに、次に開いた画面が答える）
                self.terminals.detach(joined.listener, 0);
                // 同じ接続で頼んだことは、順に行われる。返事が来たら、もう打ち込んでいる
                self.terminals.front(terminal).map_err(host_error)?;
                Ok(Value::Null)
            }
            "tab.read" => {
                let Read { tab, lines } = read(id, args)?;
                let joined = self.join_terminal(self.tab(&tab)?)?;
                self.terminals.detach(joined.listener, 0);
                Ok(terminal::text(&joined.output, joined.size, lines).into())
            }
            _ => Err(phrases::error_command_unknown(Arg::Text(id.into()))),
        }
    }

    /// 名前の指すタブ。もう無ければ失敗。
    fn tab(&self, name: &str) -> Result<TerminalId, Message> {
        let unknown = || phrases::error_tab_unknown(Arg::Text(name.into()));
        let (task, number) = name.split_once('.').ok_or_else(unknown)?;
        let (task, number) = task.parse().ok().zip(number.parse().ok()).ok_or_else(unknown)?;
        let terminal = TerminalId { task: TaskId(task), number };
        // 無いタスクの並びを聞くと、最初のタブがあるものとして返る
        self.tasks()?.folder(terminal.task).map_err(task_error)?;
        let found = self.layout(terminal.task)?.panes().iter().any(|pane| pane.id == number);
        found.then_some(terminal).ok_or_else(unknown)
    }

    fn tabs_of(&self, task: TaskId) -> Result<Vec<Value>, Message> {
        let layout = self.layout(task)?;
        let front = focused(&layout);
        let panes: Vec<_> = layout.panes().iter().map(|pane| pane.id).collect();
        let commands = self.pane_commands(task, &panes);
        let one = |(number, command): (&u32, Option<String>)| {
            let tab = name(TerminalId { task, number: *number });
            json!({ "tab": tab, "front": Some(*number) == front, "command": command })
        };
        Ok(panes.iter().zip(commands).map(one).collect())
    }

    /// 新しいタブを開いて、シェルを起動する。使っているタブは、前に出したままにする（打っている途中のことがある）。
    fn open_behind(&self, task: TaskId, open: impl FnOnce(&mut Layout)) -> Result<Value, Message> {
        let mut new = 0;
        self.arrange(task, |layout| {
            let front = focused(layout);
            open(layout);
            // 番号は増えていくだけなので、一番大きいものが、今足したもの
            new = layout.panes().iter().map(|pane| pane.id).max().unwrap_or_default();
            if let Some(front) = front {
                layout.focus(front);
            }
        })?;
        let terminal = TerminalId { task, number: new };
        let opened = self.join_terminal(terminal).map(|joined| self.terminals.detach(joined.listener, 0));
        if opened.is_err() {
            self.arrange(task, |layout| layout.close(new))?;
        }
        self.tell(task);
        opened.map(|()| name(terminal).into())
    }

    /// 並びを変えたことを、画面に知らせる。
    fn tell(&self, task: TaskId) {
        if let Some(changed) = self.changed.get() {
            changed(task);
        }
    }
}

/// 使っているペイン。
fn focused(layout: &Layout) -> Option<u32> {
    layout.groups.iter().find(|group| Some(group.id) == layout.active).map(|group| group.focused)
}

fn read<T: DeserializeOwned>(id: &str, args: Value) -> Result<T, Message> {
    let args = if args.is_null() { json!({}) } else { args };
    serde_json::from_value(args).map_err(|e| {
        log::error!("bad arguments for {id}: {e}");
        phrases::error_command_arguments(Arg::Text(id.into()))
    })
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    #[test]
    fn every_command_in_the_table_does_something_and_refuses_unknown_arguments() {
        let data = tempfile::tempdir().unwrap();
        let core = Core::open(data.path(), "/no/such/program".into());
        for command in COMMANDS {
            let key = core.run(command.id, json!({ "typo": 1 })).unwrap_err().key;
            assert_eq!(key, "error-command-arguments", "{}: Core::run に足す", command.id);
        }
        assert_eq!(core.run("tab.fly", Value::Null).unwrap_err().key, "error-command-unknown");
    }

    #[test]
    fn what_cannot_be_started_leaves_nothing_behind_and_the_tab_in_use_stays_in_front() {
        let data = tempfile::tempdir().unwrap();
        // 起動できない端末ホスト
        let core = Core::open(data.path(), "/no/such/program".into());
        let told = Arc::new(Mutex::new(vec![]));
        let log = told.clone();
        let _ = core.changed.set(Box::new(move |task| log.lock().unwrap().push(task)));
        let project = core.add_project(data.path().to_str().unwrap()).unwrap();
        let task = core.add_task(project.id, "a").unwrap().id;
        let key = |id: &str, args: Value| core.run(id, args).unwrap_err().key;
        let first = json!([{ "tab": format!("{}.1", task.0), "front": true, "command": null }]);
        assert_eq!(core.run("tab.list", Value::Null).unwrap(), first);
        assert_eq!(key("tab.open", json!({ "task": task })), "error-terminal-lost");
        assert_eq!(key("tab.split", json!({ "tab": format!("{}.1", task.0), "side": "down" })), "error-terminal-lost");
        assert_eq!(core.run("tab.list", json!({ "task": task })).unwrap(), first);
        assert_eq!(*told.lock().unwrap(), [task, task]);
        assert_eq!(key("tab.open", json!({ "task": 99 })), "error-task-unknown");
        for (tab, expected) in
            [("99.1", "error-task-unknown"), ("1.99", "error-tab-unknown"), ("x", "error-tab-unknown")]
        {
            assert_eq!(key("tab.read", json!({ "tab": tab })), expected, "{tab}");
        }
    }
}
