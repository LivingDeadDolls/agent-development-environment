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
    pub item: Item,
}

/// 保存するもの 1 つ。
pub struct Written<'a> {
    pub number: u32,
    pub item: &'a Item,
    pub detail: Option<&'a Detail>,
}

/// 会話の保存先。
pub trait ChatRepository: Send + Sync {
    /// 全部の会話。やり取りは含まない。
    fn load(&self) -> Result<Vec<Chat>, StoreError>;
    fn add(&self, task: TaskId, agent: &str) -> Result<ChatId, StoreError>;
    /// 会話と、変わったやり取りだけを書く。もう無い会話なら、何もしない。
    fn save(&self, chat: ChatId, notes: &Notes, items: &[Written]) -> Result<(), StoreError>;
    /// `before` より前の、最後の `count` 個。番号の順。
    fn items(&self, chat: ChatId, before: u32, count: u32) -> Result<Vec<Numbered>, StoreError>;
    fn detail(&self, chat: ChatId, number: u32) -> Result<Option<Detail>, StoreError>;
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
