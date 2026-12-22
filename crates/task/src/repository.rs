use kernel::TaskId;

use crate::{Board, ProjectId};

/// 一覧の保存先。
pub trait TaskRepository: Send + Sync {
    fn load(&self) -> Result<Board, StoreError>;
    /// 同じパスがもうあれば、足さずにその番号を返す。
    fn add_project(&self, path: &str) -> Result<ProjectId, StoreError>;
    fn add_task(&self, project: ProjectId, title: &str) -> Result<TaskId, StoreError>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreError {
    /// 新しい版のアプリが書いたデータ。壊さないように、読み書きしない
    Newer,
    /// 保存先が返した、開発者向けの説明
    Failed(String),
}
