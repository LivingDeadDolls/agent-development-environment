//! 利用者への知らせ。中のプログラムの状態の知らせと同じ所に、同じ設定で出す。

use kernel::{Arg, Message, TaskId};
use serde::Deserialize;
use serde_json::Value;

use super::{Ask, DONE, name};
use crate::{Core, phrases};

/// 題と本文に使う文字数の上限。長くても、どこにも全部は出ない。
const LONG: usize = 500;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Show {
    title: String,
    #[serde(default)]
    detail: String,
    /// 押したときに移る所。どちらかは要る。両方あれば、タブ（もう閉じていれば、タスク）
    tab: Option<String>,
    task: Option<TaskId>,
}

impl Core {
    pub(super) fn notice_command(&self, action: &str, ask: Ask) -> Result<Value, Message> {
        match action {
            "show" => {
                let refused = phrases::error_command_arguments(Arg::Text(ask.id.into()));
                let Show { title, detail, tab, task } = ask.read()?;
                let line = |text: String| -> String {
                    text.replace(char::is_control, " ").trim().chars().take(LONG).collect()
                };
                let (title, detail) = (line(title), line(detail));
                if title.is_empty() {
                    return Err(refused);
                }
                let (task, to) = match (tab.map(|tab| self.tab(&tab)), task) {
                    (Some(Ok(tab)), _) => (tab.task, name(tab)),
                    (_, Some(task)) => (task, task.0.to_string()),
                    (Some(Err(e)), None) => return Err(e),
                    (None, None) => return Err(refused),
                };
                self.show_notice(task, &to, title, detail)?;
                DONE
            }
            _ => ask.unknown(),
        }
    }
}
