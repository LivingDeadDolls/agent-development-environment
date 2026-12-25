use std::path::Path;

use kernel::{StoreError, TaskId};

use crate::{Board, Plan, ProjectId, Task};

/// 一覧の保存先。
pub trait TaskRepository: Send + Sync {
    fn load(&self) -> Result<Board, StoreError>;
    /// 同じパスがもうあれば、足さずにその番号を返す。
    fn add_project(&self, path: &str) -> Result<ProjectId, StoreError>;
    /// None なら、フォルダの名前に戻す。プロジェクトが無ければ false。
    fn rename_project(&self, project: ProjectId, name: Option<&str>) -> Result<bool, StoreError>;
    /// `image` は、一覧に出す画像の絶対パス。None なら、自動で探すものに戻す。プロジェクトが無ければ false。
    fn set_project_icon(&self, project: ProjectId, image: Option<&str>) -> Result<bool, StoreError>;
    /// 空なら、グループから外す。プロジェクトが無ければ false。
    fn group_project(&self, project: ProjectId, group: &str) -> Result<bool, StoreError>;
    /// フォルダを付け替える。プロジェクトが無いか、そのフォルダが、もうほかのプロジェクトのものなら false。
    fn set_project_path(&self, project: ProjectId, path: &str) -> Result<bool, StoreError>;
    /// `plan` は、使えるようにするまでに残っていること。
    fn add_task(&self, project: ProjectId, title: &str, plan: Option<&Plan>) -> Result<TaskId, StoreError>;
    /// タスクだけの作業フォルダと、まだ残っていることを覚える。タスクが無ければ false。
    fn settle_task(&self, task: TaskId, folder: Option<&str>, plan: Option<&Plan>) -> Result<bool, StoreError>;
    /// `project` のフォルダで作業するものにする（親子は、同じプロジェクトのものだけなので、外れる）。タスクが無ければ false。
    fn rehome_task(&self, task: TaskId, project: ProjectId) -> Result<bool, StoreError>;
    /// タスクが無ければ false。
    fn rename_task(&self, task: TaskId, title: &str) -> Result<bool, StoreError>;
    /// 最後に開いたタスクとして覚え、未読の印を消す。もう無ければ、何も覚えていないことになる。
    fn open_task(&self, task: TaskId) -> Result<(), StoreError>;
    /// 全部のタスクの整理（ピン留めなど）と並びを、`act` で変えて保存する。間に、ほかの変更は入らない。
    fn edit_tasks(&self, act: &mut dyn FnMut(&mut Vec<Task>)) -> Result<(), StoreError>;
    /// 下に入れ子になっていたものは、1 つ上のものの下に入る。もう無ければ何もしない。
    fn remove_task(&self, task: TaskId) -> Result<(), StoreError>;
    /// 一覧に出す順を覚える。`order` に無いものは、その後に足した順で出す。
    fn order_projects(&self, order: &[ProjectId]) -> Result<(), StoreError>;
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
