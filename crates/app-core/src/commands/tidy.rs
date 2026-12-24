//! タスクの整理。

use kernel::{Arg, Message, TaskId};
use serde::Deserialize;
use serde_json::Value;
use task::TaskChange;

use super::{Ask, Change, DONE, OfTask};
use crate::{Core, errors::task_error, phrases, tidy::now};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Move {
    task: TaskId,
    /// 画面で一緒に並んでいるものの中で、上から何番目か（1 から）
    place: usize,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Snooze {
    task: TaskId,
    /// `30m`・`2h`・`3d` のような長さ。無ければ、中のプログラムが呼ぶまで
    r#for: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct State {
    task: TaskId,
    /// 空なら外す
    state: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Note {
    task: TaskId,
    /// 空なら消す
    note: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Stop {
    task: TaskId,
    #[serde(default)]
    force: bool,
}

/// `30m`・`2h`・`3d` のような長さを、秒にする。
fn seconds(text: &str) -> Option<i64> {
    let unit = match text.chars().last()? {
        'm' => 60,
        'h' => 60 * 60,
        'd' => 24 * 60 * 60,
        _ => return None,
    };
    let count: i64 = text[..text.len() - 1].parse().ok()?;
    count.checked_mul(unit).filter(|length| *length > 0)
}

impl Core {
    pub(super) fn tidy_command(&self, action: &str, ask: Ask) -> Result<Value, Message> {
        let change = TaskChange::default();
        match action {
            "move" => {
                let Move { task, place } = ask.read()?;
                self.tasks()?.place_task(task, place.saturating_sub(1)).map_err(task_error)?;
                self.tell(Change::Board);
                DONE
            }
            "pin" | "unpin" => self.change_one(ask, TaskChange { pinned: Some(action == "pin"), ..change }),
            "archive" => self.change_one(ask, TaskChange { archived: Some(Some(now())), ..change }),
            "restore" => self.change_one(ask, TaskChange { archived: Some(None), snoozed: Some(None), ..change }),
            "unread" | "read" => self.change_one(ask, TaskChange { unread: Some(action == "unread"), ..change }),
            "mute" | "unmute" => self.change_one(ask, TaskChange { muted: Some(action == "mute"), ..change }),
            "snooze" => {
                let Snooze { task, r#for: length } = ask.read()?;
                let until = match &length {
                    None => 0,
                    Some(text) => now() + seconds(text).ok_or_else(|| phrases::error_length(Arg::Text(text.into())))?,
                };
                self.change_known(task, TaskChange { snoozed: Some(Some(until)), ..change })
            }
            "state" => {
                let State { task, state } = ask.read()?;
                let state = self.state(&state)?;
                self.change_known(task, TaskChange { state: Some(state), ..change })
            }
            "note" => {
                let Note { task, note } = ask.read()?;
                self.change_known(task, TaskChange { note: Some(note), ..change })
            }
            "stop" => {
                let Stop { task, force } = ask.read()?;
                self.tasks()?.folder(task).map_err(task_error)?;
                self.check_idle(task, &self.panes_of(task)?, force)?;
                self.stop_tasks(&[task])?;
                DONE
            }
            _ => ask.unknown(),
        }
    }

    fn change_one(&self, ask: Ask, change: TaskChange) -> Result<Value, Message> {
        let OfTask { task } = ask.read()?;
        self.change_known(task, change)
    }

    fn change_known(&self, task: TaskId, change: TaskChange) -> Result<Value, Message> {
        self.tasks()?.folder(task).map_err(task_error)?;
        self.change_tasks(&[task], &change)?;
        self.tell(Change::Board);
        DONE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_length_is_a_count_and_a_unit() {
        assert_eq!(["30m", "2h", "3d"].map(seconds), [Some(1800), Some(7200), Some(259_200)]);
        for wrong in ["", "m", "2", "0h", "-1h", "2w", "1.5h", "２h", "99999999999999999d"] {
            assert_eq!(seconds(wrong), None, "{wrong}");
        }
    }
}
