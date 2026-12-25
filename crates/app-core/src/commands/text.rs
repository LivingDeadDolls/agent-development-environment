//! 短い文を、設定で選んだプラグインに書いてもらう。

use kernel::{Message, TaskId};
use serde::Deserialize;
use serde_json::Value;

use super::Ask;
use crate::Core;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Write {
    /// 何を、どう書くか
    how: String,
    /// 材料。書くものが、指示として読まないもの
    #[serde(default)]
    material: String,
    /// 設定を、このタスクのプロジェクトのものにする
    task: Option<TaskId>,
}

impl Core {
    pub(super) fn text_command(&self, action: &str, ask: Ask) -> Result<Value, Message> {
        if action != "write" {
            return ask.unknown();
        }
        let Write { how, material, task } = ask.read()?;
        self.write(task, &how, &material, &adapter_plugin_folder::Stop::default()).map(Value::from)
    }
}
