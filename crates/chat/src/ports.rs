use std::{collections::BTreeMap, path::PathBuf};

use kernel::{StoreError, TaskId};
use serde::Serialize;

use crate::{
    draft::Body,
    model::{Chat, ChatId, Detail, Item, Notes},
};

/// やり取りの中の番号（1 から）が付いたもの。
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Numbered {
    pub number: u32,
    /// サブエージェントの中のものなら、そのサブエージェントの番号
    #[serde(skip_serializing_if = "Option::is_none")]
    pub within: Option<u32>,
    pub item: Item,
}

/// 保存するもの 1 つ。
pub struct Written<'a> {
    pub number: u32,
    pub within: Option<u32>,
    pub item: &'a Item,
    pub detail: Option<&'a Detail>,
}

/// やり取りの入れ替え。戻した分を取っておき、元に戻すときに、また見えるようにする。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Swap {
    /// この番号から `to` までの、見えているものを取っておく
    pub from: u32,
    pub to: u32,
    /// 取っておくまとまりの番号
    pub group: u32,
    /// また見えるようにするまとまり
    pub back: Option<u32>,
}

/// 会話の保存先。
pub trait ChatRepository: Send + Sync {
    /// 全部の会話。やり取りは含まない。
    fn load(&self) -> Result<Vec<Chat>, StoreError>;
    fn add(&self, task: TaskId, agent: &str) -> Result<ChatId, StoreError>;
    /// 会話と、変わったやり取りだけを書く。もう無い会話なら、何もしない。
    fn save(&self, chat: ChatId, notes: &Notes, items: &[Written]) -> Result<(), StoreError>;
    /// 会話そのもの（None）か、`within` 番のサブエージェントのやり取りの、`before` より前の、最後の `count` 個。
    /// 番号の順で、間の番号が抜けていることがある。戻して取っておいたものは入れない。
    fn items(&self, chat: ChatId, within: Option<u32>, before: u32, count: u32) -> Result<Vec<Numbered>, StoreError>;
    /// `number` 番のもの。どのサブエージェントのものでもよい。
    fn item(&self, chat: ChatId, number: u32) -> Result<Option<Numbered>, StoreError>;
    fn detail(&self, chat: ChatId, number: u32) -> Result<Option<Detail>, StoreError>;
    /// 相手のエージェントを替える。
    fn set_agent(&self, chat: ChatId, agent: &str) -> Result<(), StoreError>;
    /// `last` 番までのやり取りを写した、新しい会話を足す。タスクと相手は、同じもの。
    fn fork(&self, chat: ChatId, last: u32, notes: &Notes) -> Result<ChatId, StoreError>;
    /// やり取りを入れ替え、`notes` も一緒に書く。取っておいたものは、`items` には出ない。
    fn swap(&self, chat: ChatId, notes: &Notes, swap: Swap) -> Result<(), StoreError>;
    fn remove(&self, chat: ChatId) -> Result<(), StoreError>;
    /// 利用者の指示だけを、`before` より前から、最後の `count` 個。番号の順。
    fn sent(&self, chat: ChatId, before: u32, count: u32) -> Result<Vec<Numbered>, StoreError>;
    /// 添付の中身を書く。会話が無くなれば、一緒に消える。
    fn put_body(&self, chat: ChatId, id: u32, body: &Body) -> Result<(), StoreError>;
    fn body(&self, chat: ChatId, id: u32) -> Result<Option<Body>, StoreError>;
    /// `Body` の `small` だけ。
    fn small(&self, chat: ChatId, id: u32) -> Result<Option<String>, StoreError>;
    fn remove_body(&self, chat: ChatId, id: u32) -> Result<(), StoreError>;
    /// 添付の中身を全部、ほかの会話のものにする。
    fn move_bodies(&self, from: ChatId, to: ChatId) -> Result<(), StoreError>;
}

/// エージェントの起動に要るもの。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Start {
    pub program: PathBuf,
    /// 作業するフォルダ
    pub folder: String,
    /// 環境変数の全部
    pub env: BTreeMap<String, String>,
    /// 次の指示の候補を、出してもらう
    pub suggests: bool,
}

/// エージェントが終わった。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Exit {
    /// 終了コード。合図で終わったなら None
    pub code: Option<i32>,
    /// 標準エラー出力の、終わりのほう
    pub said: String,
}

pub type OnLine = Box<dyn Fn(&str) + Send>;
pub type OnExit = Box<dyn FnOnce(Exit) + Send>;

/// エージェントのプログラムを動かす口。
pub trait Agents: Send + Sync {
    /// 標準出力の 1 行ごとに `on_line` を、最後の行の後に 1 回だけ `on_exit` を、別のスレッドから呼ぶ。
    /// 起動できなければ、その理由（開発者向けの説明）。
    fn start(&self, start: &Start, on_line: OnLine, on_exit: OnExit) -> Result<Box<dyn Agent>, String>;
}

/// 動いているエージェント。手放すと、子ごと止める（待たない）。
pub trait Agent: Send {
    /// 標準入力に 1 行を送る。待たずに戻る。終わった後なら、何もしない。
    fn write(&self, line: String);
}
