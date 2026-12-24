//! アプリを開き直しても残すもの。保存していない直しと、最近開いたファイル。

use kernel::{StoreError, TaskId};
use serde::{Deserialize, Serialize};

use crate::Format;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Draft {
    /// 作業フォルダから見たパス
    pub path: String,
    pub text: String,
    pub format: Format,
    /// 直し始めたときの、ファイルの版
    pub version: String,
}

/// 直しの置き場所。タスクを一覧から消すと、一緒に消える。
pub trait Drafts: Send + Sync {
    /// 直しのあるファイルのパス。
    fn paths(&self, task: TaskId) -> Result<Vec<String>, StoreError>;
    /// 無いか、読めなければ None。
    fn load(&self, task: TaskId, path: &str) -> Result<Option<Draft>, StoreError>;
    /// もう無いタスクなら、何もしない。
    fn save(&self, task: TaskId, draft: &Draft) -> Result<(), StoreError>;
    fn remove(&self, task: TaskId, path: &str) -> Result<(), StoreError>;
}

/// 最近開いたファイルの覚え。タスクを一覧から消すと、一緒に消える。
pub trait Recents: Send + Sync {
    /// もう無いタスクなら、何もしない。
    fn note(&self, task: TaskId, path: &str) -> Result<(), StoreError>;
    /// 新しい順。
    fn list(&self, task: TaskId) -> Result<Vec<String>, StoreError>;
}
