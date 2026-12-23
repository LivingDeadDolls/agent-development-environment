//! タブと、中のターミナル。

use std::time::{Duration, Instant};

use kernel::{Arg, Message, TaskId};
use layout::{Layout, Side};
use serde::Deserialize;
use serde_json::{Value, json};
use terminal::TerminalId;

use super::{Ask, Change, DONE, OfTask};
use crate::{
    Core,
    core::TERMINAL,
    errors::{host_error, task_error},
    phrases,
};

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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Split {
    tab: String,
    side: Option<Side>,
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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Move {
    tab: String,
    /// タブ列の左から何番目か（1 から。分割したものは、まとめて 1 つ）
    place: usize,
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
struct Close {
    tab: String,
    #[serde(default)]
    force: bool,
}

/// 外でのタブの名前（`<タスク>.<ペイン>`）。
pub(crate) fn name(TerminalId { task, number }: TerminalId) -> String {
    format!("{}.{number}", task.0)
}

impl Core {
    pub(super) fn tab_command(&self, action: &str, ask: Ask) -> Result<Value, Message> {
        match action {
            "list" => {
                let List { task } = ask.read()?;
                let tasks = self.board()?.tasks.into_iter().map(|t| t.id).filter(|id| task.is_none_or(|t| t == *id));
                let tabs = tasks.map(|task| self.tabs_of(task)).collect::<Result<Vec<_>, _>>()?;
                Ok(tabs.into_iter().flatten().collect())
            }
            "open" => {
                let OfTask { task } = ask.read()?;
                self.tasks()?.folder(task).map_err(task_error)?;
                self.open_behind(task, |l| l.add(TERMINAL))
            }
            "split" => {
                let Split { tab, side } = ask.read()?;
                let TerminalId { task, number } = self.tab(&tab)?;
                self.open_behind(task, |l| l.split(number, side.unwrap_or(Side::Right), TERMINAL))
            }
            "focus" => {
                let TerminalId { task, number } = self.tab(&ask.read::<OfTab>()?.tab)?;
                self.focus_pane(task, number)?;
                self.tell(Change::Layout { task });
                self.tell(Change::Show { task });
                DONE
            }
            "send" => {
                let Send { tab, text, enter } = ask.read()?;
                let terminal = self.tab(&tab)?;
                let mut joined = self.join_terminal(terminal)?;
                // 開いた直後のシェルが、打てるようになるまで待つ。早すぎると、打った文字がプロンプトの前にも出る
                let start = Instant::now();
                while joined.output.is_empty() && !joined.ended && start.elapsed() < Duration::from_secs(3) {
                    self.terminals.detach(joined.listener, 0);
                    std::thread::sleep(Duration::from_millis(50));
                    joined = self.join_terminal(terminal)?;
                }
                if joined.ended {
                    return Err(phrases::error_tab_ended(Arg::Text(tab)));
                }
                let text = text + if enter { "\r" } else { "" };
                self.terminals.write(joined.listener, text.as_bytes(), false);
                // 画面に出していないので、まだ誰も見ていないことにする（中の問い合わせに、次に開いた画面が答える）
                self.terminals.detach(joined.listener, 0);
                // 同じ接続で頼んだことは、順に行われる。返事が来たら、もう打ち込んでいる
                self.terminals.front(terminal).map_err(host_error)?;
                DONE
            }
            "read" => {
                let Read { tab, lines } = ask.read()?;
                let joined = self.join_terminal(self.tab(&tab)?)?;
                self.terminals.detach(joined.listener, 0);
                Ok(terminal::text(&joined.output, joined.size, lines).into())
            }
            "move" => {
                let Move { tab, place } = ask.read()?;
                let TerminalId { task, number } = self.tab(&tab)?;
                self.arrange_behind(task, |l| {
                    if let Some(group) = group_of(l, number) {
                        l.move_group(group, place.saturating_sub(1));
                    }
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

    /// 新しいタブを開いて、シェルを起動する。
    fn open_behind(&self, task: TaskId, open: impl FnOnce(&mut Layout)) -> Result<Value, Message> {
        let mut new = 0;
        self.arrange(task, |layout| {
            keeping_front(layout, open);
            // 番号は増えていくだけなので、一番大きいものが、今足したもの
            new = layout.panes().iter().map(|pane| pane.id).max().unwrap_or_default();
        })?;
        let terminal = TerminalId { task, number: new };
        let opened = self.join_terminal(terminal).map(|joined| self.terminals.detach(joined.listener, 0));
        if opened.is_err() {
            self.arrange(task, |layout| layout.close(new))?;
        }
        self.tell(Change::Layout { task });
        opened.map(|()| name(terminal).into())
    }

    fn arrange_behind(&self, task: TaskId, act: impl FnOnce(&mut Layout)) -> Result<Value, Message> {
        self.arrange(task, |layout| keeping_front(layout, act))?;
        self.tell(Change::Layout { task });
        DONE
    }
}

/// 使っているタブを、前に出したままにする（打っている途中のことがある）。
fn keeping_front(layout: &mut Layout, act: impl FnOnce(&mut Layout)) {
    let front = focused(layout);
    act(layout);
    if let Some(front) = front {
        layout.focus(front);
    }
}

/// 使っているペイン。
fn focused(layout: &Layout) -> Option<u32> {
    layout.groups.iter().find(|group| Some(group.id) == layout.active).map(|group| group.focused)
}

fn group_of(layout: &Layout, pane: u32) -> Option<u32> {
    layout.groups.iter().find(|group| group.panes().iter().any(|p| p.id == pane)).map(|group| group.id)
}
