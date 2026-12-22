use std::collections::BTreeMap;

use serde::Deserialize;

/// 依存の表。crate ごとの役割と、使ってよい workspace の crate を書く。
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Table {
    /// 役割ごとの規則
    pub roles: BTreeMap<String, Role>,
    /// workspace の crate ごとの登録
    pub crates: BTreeMap<String, CrateEntry>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Role {
    /// この役割の crate が依存してよい役割
    #[serde(default)]
    pub may_use: Vec<String>,
    /// 推移的にも入ってはいけない外部の crate（例: I/O を持たない crate に tauri）
    #[serde(default)]
    pub forbid: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CrateEntry {
    pub role: String,
    /// 直接依存してよい workspace の crate。これ以外が入ったら落とす
    #[serde(default)]
    pub uses: Vec<String>,
    /// 役割の規則に反するが、理由があって許している依存。理由は表のコメントに書く
    #[serde(default)]
    pub exceptions: Vec<String>,
}

impl Table {
    pub fn parse(text: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(text)
    }
}
