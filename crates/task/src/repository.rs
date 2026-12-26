use std::path::Path;

use kernel::{StoreError, TaskId};

use crate::{Board, Plan, Project, ProjectId, Task};

/// 一覧の保存先。
pub trait TaskRepository: Send + Sync {
    fn load(&self) -> Result<Board, StoreError>;
    /// タスクを読まずに、一覧と同じ順でプロジェクトを返す。
    fn projects(&self) -> Result<Vec<Project>, StoreError>;
    fn project(&self, project: ProjectId) -> Result<Option<Project>, StoreError>;
    /// タスクと、所属するプロジェクトのフォルダを一緒に読む。どちらかが無ければ None。
    fn task_with_project_folder(&self, task: TaskId) -> Result<Option<(Task, String)>, StoreError>;
    /// 同じパスがもうあれば、足さずにその番号を返す。
    fn add_project(&self, path: &str) -> Result<ProjectId, StoreError>;
    /// None なら、フォルダの名前に戻す。プロジェクトが無ければ false。
    fn rename_project(&self, project: ProjectId, name: Option<&str>) -> Result<bool, StoreError>;
    /// `image` は、一覧に出す画像の絶対パス。None なら、自動で探すものに戻す。プロジェクトが無ければ false。
    fn set_project_icon(&self, project: ProjectId, image: Option<&str>) -> Result<bool, StoreError>;
    /// `plan` は、使えるようにするまでに残っていること。
    fn add_task(&self, project: ProjectId, title: &str, plan: Option<&Plan>) -> Result<TaskId, StoreError>;
    /// プロジェクトのフォルダそのもの（`Task::home`）。まだ無ければ作る。
    fn home_task(&self, project: ProjectId) -> Result<TaskId, StoreError>;
    /// タスクだけの作業フォルダと、まだ残っていることを覚える。タスクが無ければ false。
    fn settle_task(&self, task: TaskId, folder: Option<&str>, plan: Option<&Plan>) -> Result<bool, StoreError>;
    /// タスクが無いか、`Task::home` なら false。
    fn rename_task(&self, task: TaskId, title: &str) -> Result<bool, StoreError>;
    /// 最後に開いたタスクとして覚える。もう無ければ、何も覚えていないことになる。
    fn open_task(&self, task: TaskId) -> Result<(), StoreError>;
    /// 全部のタスクの整理（ピン留めなど）と並びを、`act` で変えて保存する。間に、ほかの変更は入らない。
    fn edit_tasks(&self, act: &mut dyn FnMut(&mut Vec<Task>)) -> Result<(), StoreError>;
    /// もう無ければ何もしない。
    fn remove_task(&self, task: TaskId) -> Result<(), StoreError>;
    /// 一覧に出す順を覚える。`order` に無いものは、その後に足した順で出す。
    fn order_projects(&self, order: &[ProjectId]) -> Result<(), StoreError>;
    /// 空なら消し、一緒に消した `Task::home` を返す。ほかのタスクがあれば、消さずに件数を返す。件数の確認と削除はひと続きに行う。
    fn remove_empty_project(&self, project: ProjectId) -> Result<Result<Vec<TaskId>, i64>, StoreError>;
    /// 中のタスクも消し、消したタスクを返す。もう無ければ何もしない。
    fn remove_project(&self, project: ProjectId) -> Result<Vec<TaskId>, StoreError>;
    /// 一覧の見せ方（幅、たたんだ段など）。形は画面が決める。まだ覚えていなければ None。
    fn load_view(&self) -> Result<Option<String>, StoreError>;
    fn save_view(&self, view: &str) -> Result<(), StoreError>;
}

/// プロジェクトの画像の探し先。返すのは、画像の URL（data: で、中身ごと）。
pub trait ProjectImages: Send + Sync {
    /// フォルダの中から探す。
    fn find(&self, folder: &Path) -> Option<String>;
    /// 利用者が選んだ画像。無いか、画像として使えなければ None。
    fn read(&self, image: &Path) -> Option<String>;
}
