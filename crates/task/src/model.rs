use kernel::TaskId;
use serde::{Deserialize, Deserializer, Serialize};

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
    /// 一覧の一番上に出しておく
    pub pinned: bool,
    /// 片付けた時刻（UNIX 秒）。一覧の下にたたむだけで、中のターミナルは動いたまま
    pub archived: Option<i64>,
    /// プロジェクトのフォルダそのもの。プロジェクトを選んだときに開く。プロジェクトに 1 つで、一覧には並ばず、名前も無い
    pub home: bool,
    /// 紐付けたもの（Issue や PR など）の番号。プラグインが付ける。無ければ空
    pub label: String,
}

impl Task {
    /// 使えて、まだ整理していないタスク。
    pub fn new(id: TaskId, project: ProjectId, title: String, folder: Option<String>) -> Self {
        Self {
            id,
            project,
            title,
            folder,
            making: None,
            pinned: false,
            archived: None,
            home: false,
            label: String::new(),
        }
    }

    /// 一覧で、同じ段に並ぶか。ピン留めの段には、どのプロジェクトのものも並ぶ。
    pub(crate) fn beside(&self, other: &Self) -> bool {
        !self.home
            && !other.home
            && self.archived.is_some() == other.archived.is_some()
            && self.pinned == other.pinned
            && (self.pinned || self.project == other.project)
    }
}

/// タスクの整理の変更。書いた項目だけを変える。
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TaskChange {
    pub pinned: Option<bool>,
    #[serde(deserialize_with = "written")]
    pub archived: Option<Option<i64>>,
    pub label: Option<String>,
}

/// null と書いてあるもの（空にする）を、書いていないもの（変えない）と分ける。
fn written<'de, T: Deserialize<'de>, D: Deserializer<'de>>(from: D) -> Result<Option<T>, D::Error> {
    T::deserialize(from).map(Some)
}

impl TaskChange {
    pub(crate) fn apply(&self, task: &mut Task) {
        let Self { pinned, archived, label } = self.clone();
        if let Some(label) = label {
            task.label = label;
        }
        task.pinned = pinned.unwrap_or(task.pinned);
        task.archived = archived.unwrap_or(task.archived);
    }
}

/// 一覧の全部。プロジェクトもタスクも、並べ替えた順（後から足したものは、最後）。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Board {
    pub projects: Vec<Project>,
    pub tasks: Vec<Task>,
    /// 最後に開いたタスク
    pub opened: Option<TaskId>,
}
