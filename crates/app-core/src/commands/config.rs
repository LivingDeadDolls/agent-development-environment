//! 設定。

use config::Config;
use kernel::{Arg, Message};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Ask, Change, Nothing};
use crate::{Core, phrases};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Set {
    /// 分類と項目（`terminal.font_size` など）
    key: String,
    /// 文字で渡すと、項目に合わせて数やオン・オフとして読む
    value: Value,
}

impl Core {
    pub(super) fn config_command(&self, action: &str, ask: Ask) -> Result<Value, Message> {
        match action {
            "list" => {
                let Nothing {} = ask.read()?;
                let all = json!(self.config_now()?);
                let sections = all.as_object().into_iter().flatten();
                let items = sections.flat_map(|(section, items)| {
                    let one = move |(item, value)| json!({ "key": format!("{section}.{item}"), "value": value });
                    items.as_object().into_iter().flatten().map(one)
                });
                Ok(items.collect())
            }
            "set" => {
                let Set { key, value } = ask.read()?;
                let at = format!("/{}", key.replacen('.', "/", 1));
                let mut all = json!(self.config_now()?);
                let item = all.pointer_mut(&at).filter(|item| !item.is_object());
                let item = item.ok_or_else(|| phrases::error_config_unknown(Arg::Text(key.clone())))?;
                let wrong = || {
                    let shown = value.as_str().map_or_else(|| value.to_string(), str::to_owned);
                    phrases::error_config_value(Arg::Text(key.clone()), Arg::Text(shown))
                };
                *item = match value.as_str() {
                    Some(text) if !item.is_string() => serde_json::from_str(text).map_err(|_| wrong())?,
                    _ => value.clone(),
                };
                let changed: Config = serde_json::from_value(all).map_err(|_| wrong())?;
                let saved = json!(self.save_config(changed)?);
                self.tell(Change::Config);
                // 範囲の外の値は、直されている
                Ok(saved.pointer(&at).cloned().unwrap_or_default())
            }
            _ => ask.unknown(),
        }
    }

    /// 今の設定。ファイルを読めなければ失敗（既定の値を土台に保存すると、手で書いたものを失う）。
    fn config_now(&self) -> Result<Config, Message> {
        let loaded = self.load_config();
        loaded.error.map_or(Ok(loaded.config), Err)
    }
}
