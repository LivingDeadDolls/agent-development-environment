use serde::Serialize;

/// 行を、最後に変えたコミット。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Blame {
    pub commit: String,
    pub author: String,
    /// 書かれた時刻（1970 年からの秒）
    pub time: i64,
    /// コミットメッセージの 1 行目
    pub summary: String,
}
