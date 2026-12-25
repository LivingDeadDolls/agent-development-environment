//! コミットの履歴。

use serde::Serialize;

use crate::Commit;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum RefKind {
    Branch,
    /// リモートのブランチ
    Remote,
    Tag,
}

/// コミットを指している名前。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Ref {
    pub kind: RefKind,
    /// `fix/a`・`origin/main`・`v1.0` の形
    pub name: String,
}

/// 履歴の中の、コミット 1 つ。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Logged {
    #[serde(flatten)]
    pub commit: Commit,
    pub refs: Vec<Ref>,
}

/// コミットの履歴。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct History {
    /// 今いるコミット。まだ 1 つも無ければ None
    pub head: Option<String>,
    /// 今いるブランチ。どのブランチにもいなければ None
    pub branch: Option<String>,
    /// 新しいものから。子は、いつも親より先にある
    pub commits: Vec<Logged>,
    /// まだ続きがある
    pub more: bool,
}
