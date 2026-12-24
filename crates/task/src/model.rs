use kernel::TaskId;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ProjectId(pub i64);

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Project {
    pub id: ProjectId,
    /// 一覧に出す名前（フォルダの名前）
    pub name: String,
    pub path: String,
}

impl Project {
    pub fn new(id: ProjectId, path: String) -> Self {
        let name = path.rsplit('/').next().filter(|n| !n.is_empty()).unwrap_or(&path).to_string();
        Self { id, name, path }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Task {
    pub id: TaskId,
    pub project: ProjectId,
    pub title: String,
    /// このタスクだけの作業フォルダ（worktree）。無ければ、プロジェクトのフォルダで作業する
    pub folder: Option<String>,
}

/// 足したタスク。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Added {
    pub task: Task,
    /// 最新のものを取れなかったので、worktree は、前に取ったものから始まっている
    pub stale: bool,
    /// worktree に写すと決めてあるのに、写せなかったものがある
    pub incomplete: bool,
}

/// 一覧の全部。プロジェクトは並べ替えた順、タスクは足した順。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Board {
    pub projects: Vec<Project>,
    pub tasks: Vec<Task>,
    /// 最後に開いたタスク
    pub opened: Option<TaskId>,
}
