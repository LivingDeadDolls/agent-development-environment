//! 会話の形。保存先と画面に、この形のまま渡す（画面の側は ui/src/domain/chat.ts）。

use std::collections::BTreeMap;

use kernel::TaskId;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::{
    checkpoint::{Snapshot, Work},
    draft::{Attachment, Draft, Takes},
    ports::Numbered,
    session::SecretAsk,
};

/// 会話の番号。消しても、ほかの会話に使い回さない。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ChatId(pub i64);

/// 1 つの会話。やり取り（`Item`）は別に持つ。長い会話でも、一覧や印を出すたびに読まずに済むように。
#[derive(Debug, Clone, PartialEq)]
pub struct Chat {
    pub id: ChatId,
    pub task: TaskId,
    /// 相手のエージェント。プラグインの名前
    pub agent: String,
    pub notes: Notes,
    /// やり取りの、最後の番号（1 から）
    pub last: u32,
}

/// 会話について覚えておくこと。項目を足すときは、既定の値で読めるようにする（前の版が保存したものには無い）。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Notes {
    /// エージェントの側での番号。続きを始めるのに使う
    pub session: Option<String>,
    /// 名前。初めの指示か、エージェントが付けたもの
    pub title: String,
    pub options: Vec<Choice>,
    /// 受け取れるもの。起動するまで分からない
    pub takes: Option<Takes>,
    pub draft: Draft,
    /// 後で使うように取っておいた書きかけ。後に置いたものが、後ろ
    pub shelf: Vec<Draft>,
    /// 添付に付けた、最後の番号
    pub attached: u32,
    /// 順番を待っている指示
    pub queue: Vec<Waiting>,
    /// 今の往復が始まった時刻（UNIX 秒）。開いたときに残っていたら、途中でアプリが終わっている
    pub turn: Option<i64>,
    /// 最後の往復の結果
    pub ended: Option<End>,
    /// その結果を、利用者が見た
    pub seen: bool,
    /// 最後に指示を送ったか、往復が終わった時刻（UNIX 秒）
    pub updated: i64,
    /// エージェントにできること。動いていない間もボタンを出せるように、最後に聞いたものを覚えておく
    pub can: Can,
    /// エージェントの側での、今の会話の終わり
    pub end: Option<Spot>,
    /// 始めるときに写す、別の会話（分岐したとき）。写し終わったら None
    pub from: Option<Spot>,
    /// 分岐する前の会話
    pub origin: Option<ChatId>,
    /// 最後に戻したときの、元に戻すのに要るもの
    pub undo: Option<Undo>,
    /// 戻して取っておいた、やり取りのまとまりの数
    pub groups: u32,
    /// サブエージェントの、エージェントの側での番号と、やり取りの中の番号
    pub subagents: BTreeMap<String, u32>,
    /// 前のやり取りを覚えていない相手に、指示と一緒に渡す要点（相手を替えたときと、別の会話から引き継いだとき）
    pub brief: Option<Brief>,
    /// 元の会話（`origin`）から、どう始めたか
    pub born: Born,
    /// 今の作業が終わったら替える相手
    pub next: Option<Next>,
    /// 契約の枠を使い切っている。ほかの終わり方をした往復で消える
    pub quota: Option<Quota>,
    /// 前に話していた相手ごとの、選んであったもの。その相手に戻ったら、また使う（絞った権限のまま続けられるように）
    pub chosen: BTreeMap<String, Vec<Choice>>,
    /// 最後の往復が終わったときに、まだ続いていたもの（裏で動かしたコマンドなど）の番号。開き直したら、もう止まっている
    pub going: Vec<u32>,
    /// 最後に知らされた、会話の長さ
    pub usage: Option<Usage>,
}

/// 会話が使っている長さ。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Usage {
    /// 使っている長さと、使える長さ（トークン）
    pub used: u64,
    pub size: u64,
    /// ここまでの費用。知らせない相手なら None
    pub cost: Option<Cost>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Cost {
    pub amount: f64,
    /// 通貨（USD など）
    pub currency: String,
}

impl Notes {
    /// まだ送っていないものがある（書きかけか、取っておいたもの）。
    pub fn has_unsent(&self) -> bool {
        !self.draft.is_empty() || !self.shelf.is_empty()
    }
}

/// 元の会話からの、始め方。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Born {
    /// やり取りごと写した
    #[default]
    Fork,
    /// 要点だけを引き継いだ
    Handed,
    /// 元の作業を止めずに、横で質問する。文脈だけを引き継ぐ
    Side,
}

/// 契約の枠を使い切ったこと。時刻は UNIX 秒。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Quota {
    /// 枠が戻る時刻。分からなければ None
    pub resets: Option<i64>,
    /// 続けて断られた回数（初めは 0）
    pub tries: usize,
    /// 戻ったら続けるように、利用者が決めた
    pub auto: bool,
    /// 自動で続ける時刻
    pub retry: Option<i64>,
}

/// これまでの会話の要点。中身は、渡すときに作る。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Brief {
    /// どの会話の、何番まで
    pub chat: ChatId,
    pub last: u32,
    /// 初めに付ける説明（利用者の言語）
    pub intro: String,
    /// 付けて渡した指示の番号。まだなら None
    pub given: Option<u32>,
}

/// 次の相手。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Next {
    pub agent: String,
    /// 要点に付ける説明
    pub intro: String,
}

/// 会話を戻したときに、取っておいたもの。元に戻すときは、今のものと入れ替える。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Undo {
    /// 取っておいたやり取りの、まとまりの番号
    pub group: u32,
    /// 取っておいたものと、今のものが分かれる所。入れ替えるのは、この番号から後ろ
    pub start: u32,
    /// 戻したときの、最後の番号。これより後のものは、戻した後に足したもの
    pub last: u32,
    /// 戻した往復の数
    pub turns: u32,
    /// エージェントの側での会話と、その位置
    pub session: Option<String>,
    pub from: Option<Spot>,
    pub end: Option<Spot>,
    pub title: String,
    /// ファイルも戻したなら、その前と後の様子
    pub files: Option<Held>,
    /// 相手と、渡す要点。戻した範囲で、相手を替えていることがある
    #[serde(default)]
    pub agent: String,
    #[serde(default)]
    pub brief: Option<Brief>,
}

/// ファイルを戻す前と後の、作業フォルダの様子。after が None なら、戻している途中で終わった
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Held {
    pub before: Snapshot,
    pub after: Option<Snapshot>,
}

/// エージェントにできること（ACP で名乗ったもの）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Can {
    /// 作業の途中で、指示を渡せる
    pub steer: bool,
    /// 会話を写して、別の会話を始められる
    pub fork: bool,
    /// 会話を要約して、短くできる
    pub compact: bool,
}

/// エージェントの側での、会話の中の位置。そこまでを写して、別の会話を始められる。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Spot {
    /// どの会話か（写したものには、写す前の位置が残っている）
    pub session: String,
    /// その中のどこか（ACP の session cursor）。None なら、終わり
    pub cursor: Option<String>,
}

/// 順番を待っている指示 1 つ。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Waiting {
    pub id: u64,
    pub text: String,
    #[serde(default)]
    pub attachments: Vec<Attachment>,
    /// 作業の途中で渡していて、返事を待っている
    #[serde(skip)]
    pub(crate) handed: bool,
    /// 作業の途中で渡そうとして、ちょうど終わったので返ってきた。ほかのものより先に送る
    #[serde(skip)]
    pub(crate) returned: bool,
}

/// エージェントが選ばせるもの 1 つ（モデル、権限モードなど）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Choice {
    pub id: String,
    pub name: String,
    pub detail: String,
    /// 何の選択か（ACP の category。mode・model・thought_level など）。分からなければ空
    pub category: String,
    /// 今の値。文字か、オンとオフ
    pub value: Value,
    /// 選べるもの。オンとオフなら空
    pub picks: Vec<Pick>,
}

impl Choice {
    pub fn takes(&self, value: &Value) -> bool {
        match value {
            Value::Bool(_) => self.value.is_boolean(),
            Value::String(value) => self.picks.iter().any(|pick| pick.value == *value),
            _ => false,
        }
    }
}

/// 選べるもの 1 つ。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pick {
    pub value: String,
    pub name: String,
    pub detail: String,
}

/// やり取りに並ぶもの 1 つ。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Item {
    /// 利用者の指示。spot は、エージェントの側での、この指示のすぐ前。steered は、作業の途中で渡したもの。
    /// files は、渡す前の作業フォルダの様子
    User {
        text: String,
        #[serde(default)]
        attachments: Vec<Attachment>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        spot: Option<Spot>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        steered: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        files: Option<Snapshot>,
    },
    /// エージェントの返事（Markdown）
    Agent {
        text: String,
    },
    /// 考えている内容
    Thought {
        text: String,
    },
    Tool(Tool),
    /// 作業リスト
    Plan {
        steps: Vec<Step>,
    },
    Permission(Permission),
    Question(Question),
    /// エージェントからの知らせ。severity は info・warning・error
    Notice {
        severity: String,
        title: String,
        detail: String,
    },
    /// アプリからの知らせ。name と value は、`Unset` なら選ばせるものの名前と値、`Switched` なら新しい相手と前の相手
    Note {
        note: Note,
        name: String,
        value: String,
    },
    /// 会話を要約して、短くした
    Compaction(Compaction),
    /// エージェントが返事として出した画像。中身は `Detail` にある
    Image {
        mime: String,
    },
    /// サブエージェント。中でのやり取りは、これの番号を `Numbered::within` に持つ
    Subagent(Subagent),
    /// 会話を戻した。turns は、戻した往復の数
    Rewound {
        turns: u32,
    },
    /// 往復の終わり。detail は、エージェントが返した失敗の説明。spot は、エージェントの側での、この往復のすぐ後。
    /// work は、この往復で変わったファイル
    End {
        result: End,
        seconds: i64,
        detail: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        spot: Option<Spot>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        work: Option<Work>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Note {
    /// 前のやり取りを引き継げず、エージェントの側では、ここから新しい会話になった
    Fresh,
    /// 選んであった値にできなかった
    Unset,
    /// 利用者が、エージェントの側を新しい会話にした
    Cleared,
    /// 時間がかかりすぎるので、作業フォルダの様子を残すのをやめた
    Unrecorded,
    /// 相手のエージェントを替えた
    Switched,
    /// エージェントが画像を受け取れないので、すぐ上の指示を送っていない
    NoImages,
    /// 添付の中身を読めないので、すぐ上の指示を送っていない
    Lost,
}

/// 往復の終わり方。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum End {
    Done,
    /// 利用者が止めた
    Stopped,
    /// 1 回に書ける量か、1 回にできる回数の上限に達した
    Limit,
    /// エージェントが断った
    Refused,
    /// 契約の枠を使い切った
    Quota,
    Failed,
    /// 途中でアプリが終わった
    Closed,
}

/// 道具の呼び出し（コマンド、ファイルの変更、読み取りなど）。中身は `Detail`。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tool {
    pub title: String,
    /// 種類（ACP の ToolKind。read・edit・execute など）
    pub kind: String,
    pub progress: Progress,
    /// 触っているファイル
    pub places: Vec<Place>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Progress {
    Pending,
    InProgress,
    Completed,
    Failed,
    /// 終わる前に止められた
    Cancelled,
}

impl Progress {
    pub fn is_over(self) -> bool {
        !matches!(self, Self::Pending | Self::InProgress)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Place {
    /// 作業するフォルダの中なら、そこから見たパス
    pub path: String,
    pub line: Option<u64>,
}

/// 道具の呼び出しの中身。大きいことがあるので、利用者が開いたときだけ読む。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Detail {
    pub content: Vec<Content>,
    /// 動かしたコマンドの出力。書かれるそばから伸びる
    #[serde(default)]
    pub log: String,
    /// 道具に渡したものと、返ってきたもの。形は道具が決める
    pub input: Value,
    pub output: Value,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Content {
    /// Markdown
    Text { text: String },
    /// ファイルの変更。old が None なら、新しいファイル。path は `Place` と同じ
    Diff { path: String, old: Option<String>, new: String },
    /// 画像。data は base64
    Image { mime: String, data: String },
    /// まだ画面に出せないものと、大きすぎるもの。kind は ACP での種類
    Other { kind: String },
}

/// 会話の要約（圧縮）。before と after は、会話の長さ（トークン）。分からなければ None。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Compaction {
    pub progress: Progress,
    /// 要約した中身（Markdown）。エージェントが見せなければ空
    pub summary: String,
    /// 失敗した理由
    pub error: String,
    pub before: Option<u64>,
    pub after: Option<u64>,
}

/// エージェントが作った、別のエージェント。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Subagent {
    /// 親が付けた名前と役割。空のことがある
    pub title: String,
    pub detail: String,
    /// 使っているモデル。分からなければ空
    pub model: String,
    /// Pending なら、様子が分からない
    pub progress: Progress,
    /// 利用者が、これだけを止められる
    pub stoppable: bool,
    /// 今の作業を始めた時刻（UNIX 秒）
    pub since: i64,
}

/// 作業リストの 1 行。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Step {
    pub text: String,
    pub progress: Progress,
}

/// 許可の確認。計画の確認も、これで来る。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Permission {
    /// どの呼び出しのことか（やり取りの中の番号）。頼まれた中身は、そこにある
    pub tool: u32,
    pub options: Vec<Allow>,
    /// 選んだもの。答えを待っているか、答えずに終わったら None
    pub answer: Option<String>,
}

/// 許可の選び方 1 つ。どこまで許可するかは、エージェントが name に書く。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Allow {
    pub id: String,
    pub name: String,
    /// allow_once・allow_always・reject_once・reject_always
    pub kind: String,
}

/// 質問。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Question {
    pub message: String,
    pub fields: Vec<Field>,
    /// 答え（key → 値）。答えないことにしたら空。答えを待っているか、答えずに終わったら None
    pub answer: Option<Map<String, Value>>,
}

impl Question {
    /// 答えとして渡せる値か。
    pub fn takes(&self, answer: &Map<String, Value>) -> bool {
        let fits =
            |(key, value): (&String, &Value)| self.fields.iter().any(|field| field.key == *key && field.takes(value));
        let filled = |field: &Field| !field.required || answer.contains_key(&field.key);
        answer.iter().all(fits) && self.fields.iter().all(filled)
    }
}

/// 質問の欄 1 つ。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Field {
    pub key: String,
    pub title: String,
    pub detail: String,
    pub required: bool,
    pub kind: FieldKind,
    /// `One` と `Many` で選べるもの
    pub picks: Vec<Pick>,
    /// 初めから入れておく値。無ければ null
    pub default: Value,
}

impl Field {
    fn takes(&self, value: &Value) -> bool {
        let known = |value: &Value| self.picks.iter().any(|pick| *value == pick.value);
        match self.kind {
            FieldKind::Text => value.is_string(),
            FieldKind::Number => value.is_number(),
            FieldKind::Integer => value.is_i64(),
            FieldKind::Switch => value.is_boolean(),
            FieldKind::One => known(value),
            FieldKind::Many => value.as_array().is_some_and(|all| all.iter().all(known)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldKind {
    Text,
    Number,
    Integer,
    Switch,
    /// 1 つを選ぶ
    One,
    /// いくつでも選ぶ
    Many,
}

/// 画面に出す、会話の今。
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct View {
    pub agent: String,
    pub title: String,
    pub phase: Phase,
    /// 今の往復が始まった時刻（UNIX 秒）
    pub since: Option<i64>,
    pub options: Vec<Choice>,
    /// 受け取れるもの。まだ分からなければ None
    pub takes: Option<Takes>,
    /// 書きかけの指示に付けたもの
    pub attachments: Vec<Attachment>,
    pub queue: Vec<Waiting>,
    /// 利用者が直している、待っている指示
    pub held: Option<u64>,
    /// 答えを待っているもの（やり取りの中の番号）
    pub asks: Vec<u32>,
    /// エージェントが頼んでいる、秘密の値
    pub secrets: Vec<SecretAsk>,
    /// そのうち、サブエージェントの中のものの中身。許可なら、頼まれた道具も。会話そのもののやり取りには出ないので、ここで渡す
    pub asked: Vec<Numbered>,
    /// 動いているサブエージェント
    pub subagents: Vec<Numbered>,
    pub problem: Option<Problem>,
    pub can: Can,
    /// 分岐する前か、引き継ぐ前の会話
    pub origin: Option<ChatId>,
    pub usage: Option<Usage>,
    pub born: Born,
    /// 最後に戻したのを、元に戻せる
    pub undo: bool,
    /// 今の作業が終わったら替わる相手
    pub next: Option<String>,
    /// 次の指示に、これまでの要点が付く
    pub briefing: bool,
    pub quota: Option<Quota>,
    /// 次の指示の候補。無ければ空
    pub suggestion: String,
    /// 取っておいた書きかけの、名前
    pub shelf: Vec<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    /// エージェントが動いていない。指示を送ると起動する
    #[default]
    Idle,
    Starting,
    /// 指示を待っている
    Ready,
    Working,
    /// 止めるように頼んで、終わるのを待っている
    Stopping,
}

/// エージェントを始められなかったか、途中で終わった理由。detail は、エージェントが出した説明。
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Problem {
    pub kind: ProblemKind,
    pub detail: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProblemKind {
    Failed,
    /// 足りないものを入れると、始められる
    Setup,
    /// サインインが要る
    Auth,
    /// 話す形の版が違う
    Version,
}

/// タブとサイドバーに出す状態。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Working,
    /// 利用者の答えを待っている
    Blocked,
    Done,
    Error,
}

impl End {
    pub fn status(self) -> Option<Status> {
        match self {
            Self::Done => Some(Status::Done),
            Self::Stopped => None,
            Self::Limit | Self::Refused | Self::Quota | Self::Failed | Self::Closed => Some(Status::Error),
        }
    }
}

/// タブに出すもの。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Front {
    /// 名前。まだ付いていなければ None
    pub title: Option<String>,
    pub status: Option<Status>,
    /// 状態の説明（何の許可を待っているか、返事の初めの部分）
    pub message: Option<String>,
    /// 状態が変わった回数
    pub changes: u32,
    /// アプリを開いてからの、最後の結果。`status` と違い、利用者が見ても残る。次の作業が始まるまで
    pub result: Option<Status>,
}
