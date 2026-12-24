use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// 人に見せる文。文章ではなく、文言の表のキーと差し込む値で持つ。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Message {
    pub key: String,
    #[serde(default)]
    pub args: BTreeMap<String, Arg>,
}

/// 差し込む値。文字列に入れてよいのは、タスク名やパスなど利用者のデータだけ。
/// 数は整数だけ（小数は Rust と画面で、複数形の選び方と書式がそろわない）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Arg {
    Number(i64),
    Text(String),
}
