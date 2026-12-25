//! 送る前の指示と、指示に付けるもの。保存先と画面に、この形のまま渡す（画面の側は ui/src/domain/draft.ts）。

use serde::{Deserialize, Serialize};

use crate::acp::{plain, uri};

/// 1 回の指示に付けられる数。
pub const MOST: usize = 20;
/// 1 回の指示に付けられる、中身の合計（バイト）。エージェントのサービスが 1 回に受け取る量に収まるように。
pub const TOTAL: u64 = 20 * 1024 * 1024;
/// 抜き出した文 1 つの長さ（バイト）。これより長いものは、ファイルで渡すほうがよい。
pub const LONG: usize = 1024 * 1024;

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
    /// 抜き出した文
    Excerpt {
        source: Source,
        /// 元の場所（`file:///w/a.rs#L3-10`、URL など）。エージェントにも渡す。無ければ空
        uri: String,
        /// 初めの部分
        brief: String,
        lines: u32,
        bytes: u64,
        /// 利用者が付けたコメント
        note: String,
    },
}

/// 抜き出した元。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    File,
    Diff,
    Terminal,
    /// Web ページ
    Page,
    /// エージェントの返事
    Reply,
    /// 秘密の値の置き場所（値は入っていない）
    Secret,
    /// 貼り付けた文など
    #[default]
    Text,
}

impl Attached {
    /// 送るときに、中身の占める大きさ。
    pub fn bytes(&self) -> u64 {
        match self {
            Self::Image { bytes, .. } | Self::Excerpt { bytes, .. } => *bytes,
            Self::File { .. } => 0,
        }
    }
}

/// 別に保存する、添付の中身。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Body {
    pub mime: String,
    /// 文か、画像の base64（エージェントにも画面にも、この形で渡す）
    pub data: String,
    /// 画像を小さく見せる JPEG（base64）。文なら空
    pub small: String,
}

/// 抜き出した所を、エージェントに渡す URI にする。`at` は、`folder`（作業フォルダの絶対パス）から見たパスと行（`src/a.rs:3-10`）か、URL。
pub fn place(folder: &str, at: &str) -> String {
    if at.is_empty() || at.contains("://") {
        return at.into();
    }
    let lines = at.rsplit_once(':').filter(|(_, lines)| {
        lines.split('-').all(|line| !line.is_empty() && line.bytes().all(|byte| byte.is_ascii_digit()))
    });
    let (path, lines) = lines.map_or((at, String::new()), |(path, lines)| (path, format!("#L{lines}")));
    let path = if path.starts_with('/') { path.into() } else { format!("{folder}/{path}") };
    format!("{}{lines}", uri(&path))
}

/// これから付けるもの。
#[derive(Debug, Clone, PartialEq)]
pub struct Added {
    pub name: String,
    pub kind: Attached,
    pub body: Option<Body>,
}

impl Added {
    /// 抜き出した文。`uri` は元の場所、`note` は利用者のコメントで、どちらも空でよい。
    /// 見えない文字は除く。Web ページなどに、利用者に見えない指示を混ぜられるため。
    pub fn excerpt(source: Source, name: &str, uri: &str, text: &str, note: &str) -> Self {
        let text = plain(text);
        let (lines, bytes) = (text.lines().count() as u32, text.len() as u64);
        let brief = text.lines().map(str::trim).filter(|line| !line.is_empty()).take(3).collect::<Vec<_>>().join("\n");
        let brief = brief.chars().take(BRIEF).collect();
        let kind = Attached::Excerpt { source, uri: plain(uri), brief, lines, bytes, note: plain(note) };
        let body = Body { mime: "text/plain".into(), data: text, small: String::new() };
        Self { name: plain(name).replace('\n', " "), kind, body: Some(body) }
    }
}

/// エージェントが、指示として受け取れるもの（ACP の promptCapabilities）。文と、ファイルの場所は、必ず受け取る。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Takes {
    pub images: bool,
    /// 指示とは分けた文（ACP の embeddedContext）。受け取れなければ、指示の後ろにつなげる
    pub texts: bool,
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
