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
    /// 起点を決めていないときに使うブランチの名前（`origin/main` など）。どのブランチにもいなければ None。
    fn default_base(&self, project: &Path) -> Option<String>;
    /// リモートのブランチの、最新のものを取る。取れたら true。
    fn refresh(&self, project: &Path) -> bool;
    /// 作れそうか。すぐに分かる間違い（使えない名前など）だけを、通信せずに見る。
    fn check_place(&self, project: &Path, place: &Place) -> Result<(), WorktreeError>;
    /// 起点にするコミット。`from` は、ブランチかコミットで、空なら origin の既定のブランチ。
    /// ネットワークの先に聞くので、時間がかかることがある。
    fn base(&self, project: &Path, from: &str, stop: &AtomicBool) -> Result<Base, WorktreeError>;
    /// これから `from`（`base` と同じ）で作りそうなので、先に用意しておく。使わなければ、しばらくして消す。
    fn prepare(&self, _project: &Path, _from: &str) -> Result<(), WorktreeError> {
        Ok(())
    }
    /// アプリを終える。用意しておいて、使わなかったものを片付ける。
    fn end(&self) {}
    /// 名前の案を、新しく作るときにそのまま使える形にする（使えない文字を除き、もうあれば番号を付ける）。
    fn usable(&self, project: &Path, names: Names) -> Result<Names, WorktreeError>;
    /// ブランチとフォルダを作り、git が無視しているもののうち、写すと決めてあるものを写す。失敗したら、何も残さない。
    /// `name` は、フォルダの名前。空なら、ブランチの名前から付ける。
    fn create(
        &self,
        project: &Path,
        base: &Base,
        branch: Branch,
        name: &str,
        stop: &AtomicBool,
    ) -> Result<Made, WorktreeError>;
    /// `folder` を消してよいか。失うものがあれば断る。もう無いのは、失敗ではない。
    fn check(&self, project: &Path, folder: &Path) -> Result<(), WorktreeError>;
    /// 確かめてから消す。`create` が付けたブランチは、取り込み済みのときだけ一緒に消す。
    fn remove(&self, project: &Path, folder: &Path) -> Result<(), WorktreeError>;
}

/// 新しい worktree に付ける名前。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Names {
    /// フォルダの名前
    pub worktree: String,
    pub branch: String,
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
    pub commit: String,
    /// 最新のものを取れなかったので、前に取ったもの
    pub stale: bool,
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
    /// フォルダに使えない名前
    FolderName(String),
    /// もうあるフォルダ
    FolderTaken(String),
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
    /// 置く場所を用意できなかった。場所と、理由（英語の説明）
    Place(String, String),
    /// 作れなかった、そのほかの理由（英語の説明）
    Failed(String),
    /// 消せなかった、そのほかの理由
    Stuck { folder: String, detail: String },
}
