use kernel::TaskId;
use serde::{Deserialize, Serialize};

use crate::Making;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ProjectId(pub i64);

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Project {
    pub id: ProjectId,
    /// 利用者が決めた名前。決めていなければ、フォルダの名前
    pub name: String,
    pub path: String,
    pub folder_name: String,
    /// 利用者が選んだ、一覧に出す画像の絶対パス。もう無いこともある
    pub icon: Option<String>,
}

impl Project {
    /// `name` は、利用者が決めた名前。
    pub fn new(id: ProjectId, path: String, name: Option<String>, icon: Option<String>) -> Self {
        let folder_name = path.rsplit('/').next().filter(|n| !n.is_empty()).unwrap_or(&path).to_string();
        Self { id, name: name.unwrap_or_else(|| folder_name.clone()), path, folder_name, icon }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Task {
    pub id: TaskId,
    pub project: ProjectId,
    pub title: String,
    /// このタスクだけの作業フォルダ（worktree）。無ければ、プロジェクトのフォルダで作業する
    pub folder: Option<String>,
    /// まだ使えないタスク（worktree を作っている途中など）の様子
    pub making: Option<Making>,
}

impl Task {
    /// 使えるタスク。
    pub fn new(id: TaskId, project: ProjectId, title: String, folder: Option<String>) -> Self {
        Self { id, project, title, folder, making: None }
    }
}

/// 一覧の全部。プロジェクトは並べ替えた順、タスクは足した順。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Board {
    pub projects: Vec<Project>,
    pub tasks: Vec<Task>,
    /// 最後に開いたタスク
    pub opened: Option<TaskId>,
}
