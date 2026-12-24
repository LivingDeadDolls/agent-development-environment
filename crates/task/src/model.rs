use kernel::TaskId;
use serde::{Deserialize, Deserializer, Serialize};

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
    /// まとめて出すグループの名前。入れていなければ空
    pub group: String,
}

impl Project {
    /// `name` は、利用者が決めた名前。
    pub fn new(id: ProjectId, path: String, name: Option<String>, icon: Option<String>) -> Self {
        let folder_name = path.rsplit('/').next().filter(|n| !n.is_empty()).unwrap_or(&path).to_string();
        Self { id, name: name.unwrap_or_else(|| folder_name.clone()), path, folder_name, icon, group: String::new() }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Task {
    pub id: TaskId,
    pub project: ProjectId,
    pub title: String,
    /// このタスクだけの作業フォルダ（worktree）。無ければ、プロジェクトのフォルダで作業する
    pub folder: Option<String>,
    /// 一覧の一番上に出しておく
    pub pinned: bool,
    /// 片付けた時刻（UNIX 秒）。一覧の下にたたむだけで、中のターミナルは動いたまま
    pub archived: Option<i64>,
    /// この時刻（UNIX 秒）まで、一覧の下にたたんでおく。0 なら、時刻を決めていない（中のプログラムが呼ぶまで）
    pub snoozed: Option<i64>,
    /// 後で見るための印。開くと消える
    pub unread: bool,
    /// 中のプログラムのことを知らせない
    pub muted: bool,
    /// 状態の名前。付けていなければ空
    pub state: String,
    /// 利用者やエージェントが書いたメモ
    pub note: String,
    /// 最後に、続きを頼まれたか、中のプログラムの状態が変わった時刻（UNIX 秒）
    pub active: i64,
    /// このタスクから分けたもの。一覧では、その下に入れ子で出す。いつも同じプロジェクトのもの
    pub parent: Option<TaskId>,
    /// CLI から足した（エージェントが分けた仕事など）
    pub by_cli: bool,
    /// 名前を決めていないので、中のプログラムが付けた題に合わせる
    pub auto: bool,
}

/// 一覧で出る段。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Place {
    /// プロジェクトの中
    Listed,
    Pinned,
    Snoozed,
    Archived,
}

impl Task {
    /// まだ整理していないタスク。
    pub fn new(id: TaskId, project: ProjectId, title: String, folder: Option<String>) -> Self {
        Self {
            id,
            project,
            title,
            folder,
            pinned: false,
            archived: None,
            snoozed: None,
            unread: false,
            muted: false,
            state: String::new(),
            note: String::new(),
            active: 0,
            parent: None,
            by_cli: false,
            auto: false,
        }
    }

    pub fn place(&self) -> Place {
        match self {
            Self { archived: Some(_), .. } => Place::Archived,
            Self { snoozed: Some(_), .. } => Place::Snoozed,
            Self { pinned: true, .. } => Place::Pinned,
            _ => Place::Listed,
        }
    }

    /// 一覧で、同じ段に並ぶか。プロジェクトの中でなければ、どのプロジェクトのものも一緒に並ぶ。
    pub(crate) fn beside(&self, other: &Self) -> bool {
        self.place() == other.place() && (self.place() != Place::Listed || self.project == other.project)
    }
}

/// タスクの整理の変更。書いた項目だけを変える。
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TaskChange {
    pub pinned: Option<bool>,
    #[serde(deserialize_with = "written")]
    pub archived: Option<Option<i64>>,
    #[serde(deserialize_with = "written")]
    pub snoozed: Option<Option<i64>>,
    pub unread: Option<bool>,
    pub muted: Option<bool>,
    pub state: Option<String>,
    pub note: Option<String>,
    #[serde(deserialize_with = "written")]
    pub parent: Option<Option<TaskId>>,
}

/// null と書いてあるもの（空にする）を、書いていないもの（変えない）と分ける。
fn written<'de, T: Deserialize<'de>, D: Deserializer<'de>>(from: D) -> Result<Option<T>, D::Error> {
    T::deserialize(from).map(Some)
}

impl TaskChange {
    pub(crate) fn apply(&self, task: &mut Task) {
        let Self { pinned, archived, snoozed, unread, muted, state, note, parent } = self.clone();
        task.pinned = pinned.unwrap_or(task.pinned);
        task.archived = archived.unwrap_or(task.archived);
        task.snoozed = snoozed.unwrap_or(task.snoozed);
        task.unread = unread.unwrap_or(task.unread);
        task.muted = muted.unwrap_or(task.muted);
        task.parent = parent.unwrap_or(task.parent);
        state.into_iter().for_each(|state| task.state = state);
        note.into_iter().for_each(|note| task.note = note.trim_end().into());
    }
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

/// 一覧の全部。プロジェクトもタスクも、並べ替えた順（後から足したものは、最後）。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Board {
    pub projects: Vec<Project>,
    pub tasks: Vec<Task>,
    /// 最後に開いたタスク
    pub opened: Option<TaskId>,
}
