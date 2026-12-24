//! 送る前の指示と、指示に付けるもの。保存先と画面に、この形のまま渡す（画面の側は ui/src/domain/draft.ts）。

use serde::{Deserialize, Serialize};

/// 1 回の指示に付けられる数。
pub const MOST: usize = 20;
/// 1 回の指示に付けられる、中身の合計（バイト）。エージェントのサービスが 1 回に受け取る量に収まるように。
pub const TOTAL: u64 = 20 * 1024 * 1024;

/// 名前の文字数の上限。
const BRIEF: usize = 100;

/// まだ送っていない指示。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Draft {
    pub text: String,
    pub attachments: Vec<Attachment>,
}

impl Draft {
    pub fn is_empty(&self) -> bool {
        self.text.trim().is_empty() && self.attachments.is_empty()
    }

    /// 一覧に出す名前。文の初めの行か、初めに付けたもの。
    pub fn title(&self) -> String {
        let line = self.text.lines().map(str::trim).find(|line| !line.is_empty());
        let name = || self.attachments.first().map(|one| one.name.as_str());
        line.or_else(name).unwrap_or_default().chars().take(BRIEF).collect()
    }
}

/// 指示に付けたもの 1 つ。中身は大きいので別に保存し（`Body`）、ここには、見せるのに要るものだけを持つ。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Attachment {
    /// 会話の中の番号。中身を引くのに使う
    pub id: u32,
    pub name: String,
    #[serde(flatten)]
    pub kind: Attached,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Attached {
    /// 画像。path は、ファイルから付けたときの、元の場所
    Image { width: u32, height: u32, bytes: u64, path: Option<String> },
    /// ファイルかフォルダの場所（絶対パス）。中身は写さない。エージェントが、要るときに読む
    File { path: String, folder: bool },
}

impl Attached {
    /// 送るときに、中身の占める大きさ。
    pub fn bytes(&self) -> u64 {
        match self {
            Self::Image { bytes, .. } => *bytes,
            Self::File { .. } => 0,
        }
    }
}

/// 別に保存する、添付の中身。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Body {
    pub mime: String,
    /// 画像なら base64（エージェントにも画面にも、この形で渡す）
    pub data: String,
    /// 小さく見せる JPEG（base64）
    pub small: String,
}

/// これから付けるもの。
#[derive(Debug, Clone, PartialEq)]
pub struct Added {
    pub name: String,
    pub kind: Attached,
    pub body: Option<Body>,
}

/// エージェントが、指示として受け取れるもの（ACP の promptCapabilities）。文と、ファイルの場所は、必ず受け取る。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Takes {
    pub images: bool,
}

/// `/` で呼べるもの。エージェント自身のコマンドと、スキル。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Command {
    /// 頭の / は付かない
    pub name: String,
    pub detail: String,
    /// 続けて書くものの説明。無ければ空
    pub hint: String,
}
