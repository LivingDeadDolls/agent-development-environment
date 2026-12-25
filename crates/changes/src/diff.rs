//! 差分。

use serde::{Deserialize, Serialize};

use crate::File;

/// 何と何を比べるか。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Scope {
    /// コミットしていない変更の全部。まだ管理していないものも入る
    Uncommitted,
    /// ステージした分
    Staged,
    /// ステージしていない分。まだ管理していないものも入る
    Unstaged,
    /// ブランチ `base` と分かれてからの全部。コミットしていないものも入る。無ければ、起点のブランチ
    Branch { base: Option<String> },
    /// そのうちの、コミットした分
    Committed { base: Option<String> },
    /// 1 つのコミット。1 つ前（いくつもあれば、1 つ目の親）と比べる
    Commit { id: String },
    /// 2 つの記録（git の tree）。会話の 1 往復で変わったものなど
    Trees { from: String, to: String },
}

/// 比べる片方の側。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Point {
    /// コミット（か tree）の番号
    Tree(String),
    /// ステージした分
    Index,
    /// 作業フォルダ
    Work,
}

/// 比べて違うファイル。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Listing {
    /// 前と後。1 つずつの中身を聞くときに、そのまま渡す（聞く間にブランチが進んでも、一覧と同じもの同士を比べる）
    pub from: Point,
    pub to: Point,
    pub files: Vec<File>,
    /// 多すぎて、`files` に入れなかった数
    pub more: u32,
}

/// 差分を聞くファイル。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Wanted {
    pub path: String,
    /// 名前を変える前のパス
    pub old: Option<String>,
    /// まだ管理していない。全部を、足したものとして見せる
    pub fresh: bool,
}

/// ファイル 1 つの差分。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Patch {
    pub hunks: Vec<Hunk>,
    /// 文字のファイルではない
    pub binary: bool,
    /// 大きすぎて、途中までしか入っていない
    pub cut: bool,
    /// 種類（`100755` は実行できるファイル、`120000` はリンク）が変わったときの、前と後
    pub modes: Option<(String, String)>,
    /// 中身の印。同じ差分なら、いつも同じ
    pub version: String,
}

/// 続いた変更のひとまとまり。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Hunk {
    /// 変わる前の、始まりの行（1 から。前のものが空なら 0）
    pub old: u32,
    /// 変わった後の、始まりの行
    pub new: u32,
    /// git が見つけた、入っている関数など
    pub title: String,
    /// 1 文字目が、同じ行は空白、足した行は `+`、消した行は `-`。`\` で始まるものは、すぐ上の行の終わりに改行が無いこと
    pub lines: Vec<String>,
}
