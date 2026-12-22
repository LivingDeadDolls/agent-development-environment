use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// 人に見せる文。文章ではなく、文言の表のキーと差し込む値で持つ。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Message {
    pub key: String,
    #[serde(default)]
    pub args: BTreeMap<String, Arg>,
}

/// 差し込む値。文字列に入れてよいのは、タスク名やパスなど利用者のデータだけ。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Arg {
    Number(f64),
    Text(String),
}

impl Message {
    pub fn new(key: &str) -> Self {
        Self { key: key.into(), args: BTreeMap::new() }
    }
}
