use std::{path::Path, sync::atomic::AtomicBool};

use serde::Serialize;

use crate::Place;

/// タスクごとの作業フォルダ（git の worktree）を、作って片付けるもの。`project` は、プロジェクトのフォルダ。
/// `stop` が立ったら、途中でやめる（`WorktreeError::Stopped`）。
pub trait Worktrees: Send + Sync {
    /// 作れるプロジェクトか。
    fn available(&self, project: &Path) -> bool;
    /// 起点に選べるブランチ。最後のコミットが新しい順。
    fn branches(&self, project: &Path) -> Result<Vec<Known>, WorktreeError>;
    /// 作れそうか。すぐに分かる間違い（使えない名前など）だけを、通信せずに見る。
    fn check_place(&self, project: &Path, place: &Place) -> Result<(), WorktreeError>;
    /// 起点にするコミット。`from` は、ブランチかコミットで、空なら origin の既定のブランチ。
    /// ネットワークの先に聞くので、時間がかかることがある。
    /// `only` は、中にいくつものリポジトリがあるプロジェクトで、使うもの（プロジェクトからのパス。空なら全部）。
    fn base(&self, project: &Path, from: &str, only: &[String], stop: &AtomicBool) -> Result<Base, WorktreeError>;
    /// ブランチとフォルダを作り、git が無視しているもののうち、写すと決めてあるものを写す。失敗したら、何も残さない。
    fn create(
        &self,
        project: &Path,
        base: &Base,
        branch: Branch,
        rules: &Rules,
        stop: &AtomicBool,
    ) -> Result<Made, WorktreeError>;
    /// `folder` を消してよいか。失うものがあれば断る。もう無いのは、失敗ではない。`save` なら、`save` で移せるものは数えない。
    fn check(&self, project: &Path, folder: &Path, save: bool) -> Result<(), WorktreeError>;
    /// `folder` で、今選んでいるブランチ。git で管理していないか、ブランチを選んでいなければ None。すぐに返す。
    fn branch(&self, folder: &Path) -> Option<String>;
    /// 確かめてから消す。`create` が付けたブランチは、取り込み済みのときだけ一緒に消す。
    fn remove(&self, project: &Path, folder: &Path) -> Result<(), WorktreeError>;
    /// 消すと失うものを、後で取り出せる所に移す。コミットしていない変更は `git stash`、どのブランチにも無いコミットは、新しいブランチ。
    fn save(&self, project: &Path, folder: &Path) -> Result<(), WorktreeError>;
    /// 今ある worktree。本体と、プロジェクト自身のいるものは除く。1 つごとに git に聞くので、多いと時間がかかる。
    fn list(&self, project: &Path) -> Result<Vec<Listed>, WorktreeError>;
    /// タスクの worktree `folder` は、`create` が作ったものか（`adopt` で引き取ったものなら false）。
    fn made(&self, project: &Path, folder: &Path) -> bool;
    /// `folder` は、プロジェクトの中の、ただのフォルダ（worktree ではない）か。
    fn is_plain(&self, project: &Path, folder: &Path) -> bool;
    /// `folder` は、worktree の一番上か（中のフォルダなら false）。
    fn is_whole(&self, project: &Path, folder: &Path) -> bool;
    /// 本体のフォルダが `before` から動いたことを、worktree（`folders`）に知らせる。一緒に動いていたものは、新しい所を返す。
    fn mend(&self, before: &Path, project: &Path, folders: &[String]) -> Vec<Option<String>>;
    /// 前からある worktree を、タスクで使えるようにする。返すのは、作業するフォルダ。
    fn adopt(&self, project: &Path, folder: &Path) -> Result<String, WorktreeError>;
}

/// 今ある worktree 1 つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub folder: String,
    /// どのブランチにもいなければ None
    pub branch: Option<String>,
    /// `create` が作ったもの
    pub made: bool,
    /// 変更が、本体の今のブランチか、origin の既定のブランチに入っている
    pub merged: bool,
    /// 最後にコミットかブランチの切り替えをした時刻（1970 年からの秒）
    pub used: u64,
    /// 消すと失うものがあれば、その理由
    pub problem: Option<WorktreeError>,
    /// 失うものを `save` で移せば、消せる
    pub saveable: bool,
}

/// 設定で決めてある、作り方。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Rules {
    /// 置くフォルダ。空なら、リポジトリの隣。`/` か `~` で始まらなければ、リポジトリの中
    pub place: String,
    /// 付けるブランチの名前の、先頭に付ける文字。`{user}` は、Git の利用者名になる
    pub prefix: String,
}

/// 今あるブランチ 1 つ。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Known {
    /// `main` か、`origin/main` など
    pub name: String,
    /// リモートのもの（手元に取ってある分）
    pub remote: bool,
    /// 使っている作業フォルダ。プロジェクトのフォルダのこともある
    pub folder: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Base {
    /// リポジトリ（プロジェクトからのパス。プロジェクト自身が入っているものなら空）→ コミット
    pub commits: Vec<(String, String)>,
    /// 最新のものを取れなかったので、前に取ったもの
    pub stale: bool,
}

impl Base {
    /// プロジェクト自身が入っているリポジトリのコミット。
    pub fn one(commit: String, stale: bool) -> Self {
        Self { commits: vec![(String::new(), commit)], stale }
    }
}

/// 作った worktree。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Made {
    /// 作業するフォルダ
    pub folder: String,
    /// 写すと決めてあるのに、写せなかったものがある
    pub incomplete: bool,
}

/// 使うブランチ。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Branch<'a> {
    /// このとおりの名前で作る。使えなければ断る
    Exact(&'a str),
    /// これを元に、使える名前を付けて作る
    Near(&'a str),
    /// 今あるもの。リモートのものなら、手元に作る。手元にあったものは、片付けるときも残す
    Existing(&'a str),
}

/// 作れない・消せない理由。フォルダの付いたものは、その場所を見せる。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorktreeError {
    /// git で管理していないフォルダか、まだコミットが無い
    Unavailable,
    /// ブランチに使えない名前
    BranchName(String),
    /// もうあるブランチ
    BranchTaken(String),
    /// 別の作業フォルダで使っているブランチ
    BranchInUse(String),
    /// 起点にするブランチかコミットが無い
    UnknownBase(String),
    /// プロジェクトのフォルダが、起点のコミットにまだ無い
    NotCommitted(String),
    /// 途中でやめた
    Stopped,
    /// コミットしていない変更がある
    Changed(String),
    /// どのブランチにも入っていないコミットがある
    Detached(String),
    /// 中に別の worktree がある
    Nested(String),
    /// 中のサブモジュールを取得してある
    Submodule(String),
    /// `git worktree lock` で固定してある
    Pinned(String),
    /// 置き場所ごと見えない（ディスクが外れているなど）
    Away(String),
    /// 作れなかった、そのほかの理由（英語の説明）
    Failed(String),
    /// 消せなかった、そのほかの理由
    Stuck { folder: String, detail: String },
}
