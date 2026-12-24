use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// 右のサイドパネル。どのタスクでも、同じ幅で同じものを見せる。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Panel {
    pub open: bool,
    /// 幅（px）。窓に入りきる幅かは、画面が決める
    pub width: u32,
    /// 前に出している中身の名前。ここでは読まない
    pub view: String,
    /// 中身が覚えておくもの（中身の名前 → 値）。ここでは読まない
    pub data: BTreeMap<String, Value>,
}

impl Default for Panel {
    fn default() -> Self {
        Self { open: false, width: 300, view: String::new(), data: BTreeMap::new() }
    }
}
