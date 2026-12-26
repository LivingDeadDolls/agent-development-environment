//! タブと、中のターミナル。

use std::{
    ops::RangeInclusive,
    sync::PoisonError,
    time::{Duration, Instant},
};

use kernel::{Arg, Message, TaskId};
use layout::{Content, Layout, Pane, Side};
use serde::Deserialize;
use serde_json::{Value, json};
use task::TaskError;
use terminal::{Front, ListenerId, Status, TerminalId};

use super::{Ask, Change, DONE, OfTask};
use crate::{
    Core,
    errors::{host_error, task_error},
    events::By,
    panes::TERMINAL,
    phrases,
};

/// 打ち込んだ後の Enter。
#[derive(Clone, Copy, PartialEq)]
enum Enter {
    No,
    Yes,
    /// 打っている間に確認待ちになっていたら、押さない（答えたことになってしまう）
    Free,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct List {
    task: Option<TaskId>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OfTab {
    tab: String,
}

/// `kind` と `data` は、開くものの種類と、何を見せるか（`layout::Content`）。無ければ、ターミナル。
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Open {
    task: TaskId,
    kind: Option<String>,
    #[serde(default)]
    data: Value,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Split {
    tab: String,
    side: Option<Side>,
    kind: Option<String>,
    #[serde(default)]
    data: Value,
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
struct Prompt {
    tab: String,
    text: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Read {
    tab: String,
    lines: Option<usize>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Label {
    tab: String,
    /// 空なら外す
    text: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Move {
    tab: String,
    /// タブ列の左から何番目か（1 から。分割したものは、まとめて 1 つ）
    place: usize,
    /// タブ列ではなく、グループの中で何番目か（画面の順）
    #[serde(default)]
    inside: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Place {
    tab: String,
    side: Side,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Join {
    tab: String,
    to: String,
    side: Option<Side>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Resize {
    tab: String,
    /// 境目で分けた 2 つを合わせた中で、タブのいる側が占める割合
    percent: u8,
    /// どの側の境目を動かすか。無ければ、一番近いもの
    side: Option<Side>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Close {
    tab: String,
    #[serde(default)]
    force: bool,
}

/// 分割の割合にできるもの（%）。画面では、狭めても 100px は残る。ここでは大きさが分からないので、既定の窓でそれに近い所までにする。
const SHARES: RangeInclusive<u8> = 10..=90;

/// 外でのタブの名前（`<タスク>.<ペイン>`）。
pub(crate) fn name(TerminalId { task, number }: TerminalId) -> String {
    format!("{}.{number}", task.0)
}

impl Core {
    pub(super) fn tab_command(&self, action: &str, ask: Ask) -> Result<Value, Message> {
        match action {
            "list" => {
                let List { task } = ask.read()?;
                if let Some(task) = task {
                    // 無いタスクでも、並びだけを聞くと最初のタブが返る。指定した 1 件だけ確かめる。
                    return match self.tasks()?.folder(task) {
                        Ok(_) => self.tabs_of(task).map(Value::Array),
                        Err(TaskError::UnknownTask) => Ok(Value::Array(vec![])),
                        Err(error) => Err(task_error(error)),
                    };
                }
                // 全部の一覧では、読めないタスクを飛ばす。ほかのタスクのものまで、見えなくなる
                let tabs: Vec<_> = self.board()?.tasks.into_iter().filter_map(|t| self.tabs_of(t.id).ok()).collect();
                Ok(tabs.into_iter().flatten().collect())
            }
            "open" => {
                let by = ask.by;
                let Open { task, kind, data } = ask.read()?;
                self.tasks()?.folder(task).map_err(task_error)?;
                self.open_behind(task, "", kind.map(|kind| Content { kind, data }), by, Layout::add)
            }
            "split" => {
                let by = ask.by;
                let Split { tab, side, kind, data } = ask.read()?;
                let TerminalId { task, number } = self.tab(&tab)?;
                let content = kind.map(|kind| Content { kind, data });
                self.open_behind(task, &tab, content, by, |l, new| l.split(number, side.unwrap_or(Side::Right), new))
            }
            "focus" => {
                let by = ask.by;
                let TerminalId { task, number } = self.tab(&ask.read::<OfTab>()?.tab)?;
                if !by.is_empty() {
                    return DONE;
                }
                self.focus_pane(task, number)?;
                // 画面がまだ読み込まれていなければ、これで開く。保存できなくても、下の知らせで移る
                let _ = self.open_task(task);
                self.tell(Change::Layout { task });
                self.tell(Change::Show { task });
                DONE
            }
            "send" => self.send_to_tab(ask.read()?, std::thread::sleep),
            "prompt" => {
                let Prompt { tab, text } = ask.read()?;
                self.prompt(&tab, &text)?;
                DONE
            }
            "read" => {
                let Read { tab, lines } = ask.read()?;
                let joined = self.join_terminal(self.terminal_tab(&tab)?)?;
                self.terminals.detach(joined.listener, 0);
                Ok(terminal::text(&joined.output, joined.size, lines).into())
            }
            "label" => {
                let Label { tab, text } = ask.read()?;
                let front = self.terminals.label(self.tab(&tab)?, &text).map_err(host_error)?;
                // 動き始める前に頼まれたものは、付かない。付くまで頼み直せるように、失敗にする
                if front.label.is_none() && !text.is_empty() {
                    return Err(phrases::error_tab_label(Arg::Text(tab)));
                }
                DONE
            }
            "move" => {
                let Move { tab, place, inside } = ask.read()?;
                let TerminalId { task, number } = self.tab(&tab)?;
                let index = place.saturating_sub(1);
                self.arrange_behind(task, |l| match group_of(l, number) {
                    Some(group) if !inside => l.move_group(group, index),
                    _ => l.move_pane(number, index),
                })
            }
            "place" => {
                let Place { tab, side } = ask.read()?;
                let TerminalId { task, number } = self.tab(&tab)?;
                self.arrange_behind(task, |l| l.place(number, side))
            }
            "join" => {
                let Join { tab, to, side } = ask.read()?;
                let (TerminalId { task, number }, target) = (self.tab(&tab)?, self.tab(&to)?);
                if target.task != task {
                    return Err(phrases::error_tab_elsewhere());
                }
                let side = side.unwrap_or(Side::Right);
                self.arrange_behind(task, |l| match group_of(l, number) {
                    Some(group) if Some(group) != group_of(l, target.number) => l.merge(group, target.number, side),
                    _ => l.place_beside(number, target.number, side),
                })
            }
            "detach" => {
                let TerminalId { task, number } = self.tab(&ask.read::<OfTab>()?.tab)?;
                self.arrange_behind(task, |l| l.detach(number))
            }
            "resize" => {
                let id = ask.id;
                let Resize { tab, percent, side } = ask.read()?;
                if !SHARES.contains(&percent) {
                    return Err(phrases::error_command_arguments(Arg::Text(id.into())));
                }
                let TerminalId { task, number } = self.tab(&tab)?;
                let mut moved = false;
                self.arrange_behind(task, |l| moved = l.resize_pane(number, side, f64::from(percent) / 100.0))?;
                if moved { DONE } else { Err(phrases::error_tab_border(Arg::Text(tab))) }
            }
            "equalize" => {
                let OfTask { task } = ask.read()?;
                self.tasks()?.folder(task).map_err(task_error)?;
                self.arrange_behind(task, Layout::equalize)
            }
            "close" => {
                let Close { tab, force } = ask.read()?;
                let TerminalId { task, number } = self.tab(&tab)?;
                self.check_idle(task, &[number], force)?;
                self.close_pane(task, number)?;
                self.tell(Change::Layout { task });
                DONE
            }
            _ => ask.unknown(),
        }
    }

    fn send_to_tab(&self, Send { tab, text, enter }: Send, mut wait: impl FnMut(Duration)) -> Result<Value, Message> {
        let terminal = self.terminal_tab(&tab)?;
        let mut joined = self.join_input(terminal)?;
        // 開いた直後のシェルが、打てるようになるまで待つ。早すぎると、打った文字がプロンプトの前にも出る
        let start = Instant::now();
        while !joined.has_output && !joined.ended && start.elapsed() < Duration::from_secs(3) {
            self.terminals.detach(joined.listener, 0);
            wait(Duration::from_millis(50));
            joined = self.join_input(terminal)?;
        }
        if joined.ended {
            self.terminals.detach(joined.listener, 0);
            return Err(phrases::error_tab_ended(Arg::Text(tab)));
        }
        self.type_in(terminal, joined.listener, &text, if enter { Enter::Yes } else { Enter::No })?;
        DONE
    }

    /// 中で動いているエージェントの入力欄に、文を貼り付けて送る。
    pub(crate) fn prompt(&self, tab: &str, text: &str) -> Result<(), Message> {
        let terminal = self.terminal_tab(tab)?;
        let front = self.terminals.front(terminal).map_err(host_error)?;
        // シェルなどに貼ると、文の 1 行ずつが、コマンドとして動く
        if !front.command.is_some_and(|command| self.told_programs().contains(&command)) {
            return Err(phrases::error_tab_agent(Arg::Text(tab.into())));
        }
        // 選択肢を出しているときに送ると、最後の Enter で選んでしまう
        if front.status == Some(Status::Blocked) {
            return Err(phrases::error_tab_blocked(Arg::Text(tab.into())));
        }
        let joined = self.join_terminal(terminal)?;
        // 貼り付けを受け取らないものは、端末を読んでいない（`-p` を付けて動かしたものなど）。終わった後に、シェルがコマンドとして読む
        if !terminal::pastes(&joined.output) {
            self.terminals.detach(joined.listener, 0);
            return Err(phrases::error_tab_agent(Arg::Text(tab.into())));
        }
        // 制御文字は除く。写したファイルの中身に、貼り付けの終わりの印が混ざっていると、続きは打ったものになる
        let text: String = text.chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\t')).collect();
        self.type_in(terminal, joined.listener, &format!("\x1b[200~{text}\x1b[201~"), Enter::Free)
    }

    /// 指示を打ち込める、エージェントのコマンドの名前。
    fn told_programs(&self) -> Vec<String> {
        let enabled = self.load_config().config.plugins.enabled;
        let on = self.installed().into_iter().filter(|plugin| enabled.contains(&plugin.id));
        let agents = on.filter_map(|plugin| plugin.manifest.ok()).filter(|m| m.commands.iter().any(|c| c.prompt));
        agents.flat_map(|manifest| manifest.programs).collect()
    }

    /// 画面に出さずに付いたターミナルに打ち込んで、離れる。
    fn type_in(&self, terminal: TerminalId, listener: ListenerId, text: &str, enter: Enter) -> Result<(), Message> {
        let front = || self.terminals.front(terminal).map_err(host_error);
        let turn = self.typing.lock().unwrap_or_else(PoisonError::into_inner);
        self.terminals.write(listener, text.as_bytes(), false);
        // 文字に続けて届くと、貼り付けとみなして、Enter を改行にするプログラムがある（Codex は 120ms 以内）
        if enter != Enter::No && !text.is_empty() {
            std::thread::sleep(Duration::from_millis(200));
        }
        let held = enter == Enter::Free && front().is_ok_and(|front| front.status == Some(Status::Blocked));
        if enter != Enter::No && !held {
            self.terminals.write(listener, b"\r", false);
            self.typed.add(terminal.task);
        }
        drop(turn);
        // 画面に出していないので、まだ誰も見ていないことにする（中の問い合わせに、次に開いた画面が答える）
        self.terminals.detach(listener, 0);
        // 同じ接続で頼んだことは、順に行われる。返事が来たら、もう打ち込んでいる
        front()?;
        if held { Err(phrases::error_tab_blocked(Arg::Text(name(terminal)))) } else { Ok(()) }
    }

    /// 名前の指すタブ。もう無ければ失敗。
    pub(super) fn tab(&self, name: &str) -> Result<TerminalId, Message> {
        let unknown = || phrases::error_tab_unknown(Arg::Text(name.into()));
        let (task, number) = name.split_once('.').ok_or_else(unknown)?;
        let (task, number) = task.parse().ok().zip(number.parse().ok()).ok_or_else(unknown)?;
        let terminal = TerminalId { task: TaskId(task), number };
        // 無いタスクの並びを聞くと、最初のタブがあるものとして返る
        self.tasks()?.folder(terminal.task).map_err(task_error)?;
        let found = self.layout(terminal.task)?.panes().iter().any(|pane| pane.id == number);
        found.then_some(terminal).ok_or_else(unknown)
    }

    /// 名前の指す、ターミナルのタブ。
    fn terminal_tab(&self, name: &str) -> Result<TerminalId, Message> {
        let terminal = self.tab(name)?;
        let layout = self.layout(terminal.task)?;
        match layout.panes().iter().find(|pane| pane.id == terminal.number && pane.kind != TERMINAL) {
            Some(pane) => Err(phrases::error_tab_not_terminal(Arg::Text(pane.kind.clone()), Arg::Text(name.into()))),
            None => Ok(terminal),
        }
    }

    fn tabs_of(&self, task: TaskId) -> Result<Vec<Value>, Message> {
        let layout = self.layout(task)?;
        let front = focused(&layout);
        let panes: Vec<_> = layout.panes().iter().map(|pane| pane.id).collect();
        let fronts = self.pane_fronts(task, &panes, &[]);
        let one = |(pane, now): (&Pane, Front)| {
            let tab = name(TerminalId { task, number: pane.id });
            json!({ "tab": tab, "front": Some(pane.id) == front, "command": now.command, "label": now.label, "status": now.status, "message": now.message, "result": now.result, "kind": pane.kind, "data": pane.data })
        };
        Ok(layout.panes().into_iter().zip(fronts).map(one).collect())
    }

    /// 新しいタブを開いて、ターミナルならシェルを起動する。`from` は、分けるタブの名前。
    pub(super) fn open_behind(
        &self,
        task: TaskId,
        from: &str,
        content: Option<Content>,
        by: &By,
        open: impl FnOnce(&mut Layout, Content),
    ) -> Result<Value, Message> {
        let content = self.content(task, content)?;
        let shell = content.kind == TERMINAL;
        let terminal = self.add_behind(task, from, content, by, open)?;
        if shell {
            self.start_behind(terminal)?;
        }
        self.tell(Change::Layout { task });
        Ok(name(terminal).into())
    }

    /// タブを足す。シェルは、まだ起動しない。
    pub(crate) fn add_behind(
        &self,
        task: TaskId,
        from: &str,
        content: Content,
        by: &By,
        open: impl FnOnce(&mut Layout, Content),
    ) -> Result<TerminalId, Message> {
        let newest = |layout: &Layout| layout.panes().iter().map(|pane| pane.id).max();
        let mut added = None;
        self.arrange(task, |layout| {
            let last = newest(layout);
            keeping_front(layout, |layout| open(layout, content));
            // 番号は増えていくだけなので、一番大きいものが、今足したもの。分けるタブがその間に閉じられたら、足されていない
            added = newest(layout).filter(|_| newest(layout) != last);
        })?;
        let new = added.ok_or_else(|| phrases::error_tab_unknown(Arg::Text(from.into())))?;
        let terminal = TerminalId { task, number: new };
        self.events.made(terminal, by);
        Ok(terminal)
    }

    /// 足したタブのシェルを起動する。できなければ、タブを消す。
    pub(crate) fn start_behind(&self, terminal: TerminalId) -> Result<(), Message> {
        let opened =
            self.join_behind(terminal, Box::new(|_| {})).map(|(listener, _)| self.terminals.detach(listener, 0));
        if opened.is_err() {
            self.arrange(terminal.task, |layout| layout.close(terminal.number))?;
            self.tell(Change::Layout { task: terminal.task });
        }
        opened
    }

    fn arrange_behind(&self, task: TaskId, act: impl FnOnce(&mut Layout)) -> Result<Value, Message> {
        self.arrange(task, |layout| keeping_front(layout, act))?;
        self.tell(Change::Layout { task });
        DONE
    }
}

/// 使っているタブを、前に出したままにする（打っている途中のことがある）。後ろのグループで最後に使っていたタブも変えない
/// （前のものを閉じると、続きがそこに打たれる）。
fn keeping_front(layout: &mut Layout, act: impl FnOnce(&mut Layout)) {
    let used: Vec<_> = layout.groups.iter().map(|group| group.focused).chain(focused(layout)).collect();
    act(layout);
    used.into_iter().for_each(|pane| layout.focus(pane));
}

/// 使っているペイン。
pub(crate) fn focused(layout: &Layout) -> Option<u32> {
    layout.groups.iter().find(|group| Some(group.id) == layout.active).map(|group| group.focused)
}

fn group_of(layout: &Layout, pane: u32) -> Option<u32> {
    layout.groups.iter().find(|group| group.panes().iter().any(|p| p.id == pane)).map(|group| group.id)
}

#[cfg(test)]
mod tests {
    use std::{
        sync::mpsc::{Sender, channel},
        thread,
    };

    use terminal::{OnExit, OnOutput, Pty, PtyError, PtyProcess, Size, Start};

    use super::*;

    #[derive(Clone)]
    struct Shell {
        started: Sender<(OnOutput, OnExit)>,
        typed: Sender<Vec<u8>>,
    }

    impl Pty for Shell {
        fn spawn(&self, _: &Start, _: Size, out: OnOutput, exit: OnExit) -> Result<Box<dyn PtyProcess>, PtyError> {
            self.started.send((out, exit)).unwrap();
            Ok(Box::new(self.clone()))
        }
    }

    impl PtyProcess for Shell {
        fn write(&self, data: &[u8]) {
            self.typed.send(data.to_vec()).unwrap();
        }
        fn resize(&self, _: Size) {}
        fn busy(&self) -> bool {
            false
        }
        fn command(&self) -> Option<String> {
            None
        }
    }

    #[test]
    fn listing_one_task_keeps_the_tabs_of_an_archived_task_in_layout_order() {
        let data = tempfile::tempdir().unwrap();
        let core = Core::open(data.path(), "/no/such/program".into(), "".into());
        let project = core.add_project(data.path().to_str().unwrap()).unwrap();
        let [other, task] = ["a", "b"].map(|title| core.add_task(project.id, title, None).unwrap().task.id);
        let list = |task| core.run("tab.list", json!({ "task": task })).unwrap();
        let tab = format!("{}.1", task.0);
        assert_eq!(list(TaskId(99)), json!([]));
        assert_eq!(list(task)[0]["tab"], tab, "まだ並びを保存していないタスク");
        let split = json!({ "tab": tab, "side": "left", "kind": "diff", "data": { "path": "a" } });
        let diff = core.run("tab.split", split).unwrap();
        core.run("task.archive", json!({ "task": task })).unwrap();
        let tabs = list(task);
        assert_eq!(tabs.as_array().unwrap().len(), 2);
        assert_eq!(tabs[0]["tab"], diff);
        assert_eq!(tabs[0]["data"]["path"], "a");
        assert_eq!(tabs[1]["tab"], tab);
        assert_eq!(tabs[1]["front"], true);
        assert_eq!(core.run("tab.list", Value::Null).unwrap(), json!([list(other)[0], tabs[0], tabs[1]]));
    }

    #[test]
    fn listing_one_task_reads_only_that_task_and_reports_read_errors() {
        let data = tempfile::tempdir().unwrap();
        let core = Core::open(data.path(), "/no/such/program".into(), "".into());
        let project = core.add_project(data.path().to_str().unwrap()).unwrap();
        let [fine, broken] = ["a", "b"].map(|title| core.add_task(project.id, title, None).unwrap().task.id);
        let list = |task| core.run("tab.list", json!({ "task": task }));
        let edit = |sql: &str| {
            let mut cmd = std::process::Command::new("/usr/bin/sqlite3");
            assert!(cmd.arg(data.path().join("state.db")).arg(sql).status().unwrap().success());
        };
        let expected = list(fine).unwrap();
        core.layout(broken).unwrap();
        edit(&format!("UPDATE layouts SET data = '{{' WHERE task = {}", broken.0));
        assert_eq!(list(broken).unwrap_err().key, "error-store-failed");
        assert_eq!(core.run("tab.list", Value::Null).unwrap(), expected);
        // 別の行に文字列として読めない値を入れ、一覧全体を読んでいないことを確かめる。
        edit(&format!("DELETE FROM layouts WHERE task = {0}; UPDATE tasks SET title = x'ff' WHERE id = {0}", broken.0));
        assert_eq!(core.run("tab.list", Value::Null).unwrap_err().key, "error-store-failed");
        assert_eq!(list(broken).unwrap_err().key, "error-store-failed");
        assert_eq!(list(fine).unwrap(), expected);
        assert_eq!(list(TaskId(99)).unwrap(), json!([]));
        edit("PRAGMA user_version = 9999");
        assert_eq!(list(TaskId(99)).unwrap_err().key, "error-store-newer");
    }

    #[test]
    fn sending_to_a_background_tab_waits_for_its_first_output_and_keeps_it_for_reading() {
        let data = tempfile::tempdir().unwrap();
        let core = Core::open(data.path(), "/no/such/program".into(), "".into());
        let project = core.add_project(data.path().to_str().unwrap()).unwrap();
        let task = core.add_task(project.id, "a", None).unwrap().task.id;
        let folder = data.path().join("terminals");
        std::fs::create_dir_all(&folder).unwrap();
        let (started, shell) = channel();
        let (typed, keys) = channel();
        let host = thread::spawn(move || adapter_terminal_host::serve(&folder, Box::new(Shell { started, typed })));
        let start = Instant::now();
        while !core.terminals.reach() {
            assert!(start.elapsed() < Duration::from_secs(10));
            thread::sleep(Duration::from_millis(10));
        }

        let tab = core.run("tab.open", json!({ "task": task })).unwrap();
        let (out, exit) = shell.try_recv().unwrap();
        core.run("task.archive", json!({ "task": task })).unwrap();
        let send = Send { tab: tab.as_str().unwrap().into(), text: "ls".into(), enter: false };
        // 実時間には頼らず、待ちに入ったところで初めてシェルから出力する。
        let mut prompts = [b"".as_slice(), b"ready$ "].into_iter();
        core.send_to_tab(send, |_| out(prompts.next().unwrap())).unwrap();
        assert_eq!(prompts.len(), 0);
        assert_eq!(keys.try_recv().unwrap(), b"ls");
        // 打ちかけではまだ戻さず、Enter を押したときに一覧に戻す。
        core.bring_back(&[], &[]).unwrap();
        assert!(core.board().unwrap().tasks[0].archived.is_some());
        core.run("tab.send", json!({ "tab": tab, "text": "", "enter": true })).unwrap();
        assert_eq!(keys.try_iter().flatten().collect::<Vec<_>>(), b"\r");
        core.bring_back(&[], &[]).unwrap();
        assert!(core.board().unwrap().tasks[0].archived.is_none());
        exit();
        let ended = core.run("tab.send", json!({ "tab": tab, "text": "again" })).unwrap_err();
        assert_eq!(ended.key, "error-tab-ended");
        assert!(keys.try_recv().is_err());
        assert_eq!(core.run("tab.read", json!({ "tab": tab })).unwrap(), "ready$");

        core.stop_terminals(core.find_terminals().unwrap().unwrap()).unwrap();
        host.join().unwrap();
    }

    #[test]
    fn changing_a_group_behind_does_not_change_the_tab_used_last_in_it() {
        let mut layout = Layout::default();
        layout.add("t");
        layout.add("t");
        let used = |layout: &Layout| layout.groups.iter().map(|group| group.focused).collect::<Vec<_>>();
        let [front, behind] = used(&layout)[..] else { panic!() };
        layout.split(behind, Side::Right, "t");
        let beside = focused(&layout).unwrap();
        layout.focus(behind);
        layout.focus(front);
        keeping_front(&mut layout, |l| l.move_pane(beside, 0));
        keeping_front(&mut layout, |l| l.split(beside, Side::Down, "t"));
        assert_eq!((focused(&layout), used(&layout)), (Some(front), vec![front, behind]));
        // 最後に使っていたものが閉じられたら、残りのもの
        keeping_front(&mut layout, |l| l.close(behind));
        assert_eq!((focused(&layout), used(&layout)), (Some(front), vec![front, beside]));
    }

    #[test]
    fn a_tab_that_vanished_while_being_split_is_not_answered_with_another() {
        let data = tempfile::tempdir().unwrap();
        let core = Core::open(data.path(), "/no/such/program".into(), "".into());
        let project = core.add_project(data.path().to_str().unwrap()).unwrap();
        let task = core.add_task(project.id, "a", None).unwrap().task.id;
        // tab() で確かめた後に、99 が閉じられた
        let got = core
            .open_behind(task, "1.99", None, &By::default(), |l, new| l.split(99, Side::Right, new))
            .unwrap_err()
            .key;
        let left = core.layout(task).unwrap().panes().len();
        assert_eq!((got.as_str(), left), ("error-tab-unknown", 1));
    }
}
