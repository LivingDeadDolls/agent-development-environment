use std::path::Path;

use kernel::TaskId;

use crate::{Board, ProjectId};

/// 一覧の保存先。
pub trait TaskRepository: Send + Sync {
    fn load(&self) -> Result<Board, StoreError>;
    /// 同じパスがもうあれば、足さずにその番号を返す。
    fn add_project(&self, path: &str) -> Result<ProjectId, StoreError>;
    fn add_task(&self, project: ProjectId, title: &str) -> Result<TaskId, StoreError>;
    /// タスクが無ければ false。
    fn rename_task(&self, task: TaskId, title: &str) -> Result<bool, StoreError>;
    /// もう無ければ何もしない。
    fn remove_task(&self, task: TaskId) -> Result<(), StoreError>;
    /// 中のタスクも消し、消したタスクを返す。もう無ければ何もしない。
    fn remove_project(&self, project: ProjectId) -> Result<Vec<TaskId>, StoreError>;
}

/// プロジェクトの画像の探し先。
pub trait ProjectImages: Send + Sync {
    /// 画像の URL（data: で、中身ごと）。
    fn find(&self, folder: &Path) -> Option<String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreError {
    /// ほかのアプリが使っている
    InUse,
    /// 新しい版のアプリが書いたデータ。壊さないように、読み書きしない
    Newer,
    /// 保存先が返した、開発者向けの説明
    Failed(String),
}
