//! 作業フォルダの変更を、`git` コマンドで読み、変える。

mod act;
mod branches;
mod diff;
mod discard;
mod flow;
mod log;
mod remote;
mod shelf;
mod status;

pub use act::{Hand, init};
pub use git_command::Stop;

use std::{
    hash::{DefaultHasher, Hasher},
    path::{Component, Path, PathBuf},
};

use changes::ChangeError;
use git_command::Look;

/// 1 つの作業フォルダの、git のリポジトリ。聞くたびに作る（外で変わるので、覚えておかない）。
pub struct Repository {
    look: Look,
    /// 作業ツリーの一番上
    top: PathBuf,
    /// 作業フォルダが、`top` から見てどこか（末尾は `/`）。一番上なら空
    prefix: String,
    /// この作業ツリーの記録（worktree なら `.git/worktrees/<名前>`）
    git: PathBuf,
    /// worktree の登録を外しても残る、リポジトリ全体の記録
    common: PathBuf,
}

impl Repository {
    /// `folder` の入っているリポジトリ。
    pub fn find(folder: &Path) -> Result<Self, ChangeError> {
        // 開発の道具を入れていない Mac で git を呼ぶと、入れるかを聞く画面が出る。要らないときは呼ばない
        if !folder.ancestors().any(|above| above.join(".git").exists()) {
            return Err(ChangeError::Unmanaged);
        }
        let look = Look::at(folder);
        let ask = [
            "rev-parse",
            "--path-format=absolute",
            "--show-toplevel",
            "--git-dir",
            "--git-common-dir",
            "--show-prefix",
        ];
        // ほかの人の持ち物なので読まない、などの理由があるので、git の言ったことを見せる
        let found = look.bytes(&ask).map_err(ChangeError::Failed)?;
        let found = String::from_utf8_lossy(&found);
        let [top, git, common, prefix] = found.lines().collect::<Vec<_>>()[..] else {
            return Err(ChangeError::Unmanaged);
        };
        Ok(Self {
            look: look.moved(Path::new(top)),
            top: top.into(),
            prefix: prefix.into(),
            git: git.into(),
            common: common.into(),
        })
    }

    /// `folder`（無ければ `top`）から見た `path` を、`top` から見たものにする。外を指していれば None。消したものも指せるように、あるかは見ない。
    pub fn inner(&self, folder: Option<&Path>, path: &str) -> Option<String> {
        let mut at = PathBuf::new();
        for part in folder.unwrap_or(&self.top).join(path).components() {
            match part {
                Component::ParentDir => drop(at.pop()),
                Component::CurDir => {}
                part => at.push(part),
            }
        }
        let inner = at.strip_prefix(&self.top).ok()?.to_str()?;
        (!inner.is_empty()).then(|| inner.into())
    }

    /// `name` の指すコミット。
    pub fn commit(&self, name: &str) -> Result<String, ChangeError> {
        let found =
            self.look.text(&["rev-parse", "--verify", "--quiet", "--end-of-options", &format!("{name}^{{commit}}")]);
        found.map_err(|_| ChangeError::Unknown(name.into()))
    }

    /// コミットのメッセージの全部。
    pub fn message(&self, commit: &str) -> Result<String, ChangeError> {
        let commit = self.commit(commit)?;
        self.look.text(&["log", "--max-count=1", "--format=%B", &commit]).map_err(ChangeError::Failed)
    }

    /// 今いるコミット。まだ 1 つも無ければ、`nothing`。
    fn head(&self) -> Result<String, ChangeError> {
        self.commit("HEAD").or_else(|_| self.nothing())
    }

    /// 何も入っていない tree。番号の付け方（SHA-1 か SHA-256）は、リポジトリで違う。
    fn nothing(&self) -> Result<String, ChangeError> {
        let empty = self.look.given(&["hash-object", "-t", "tree", "--stdin"], b"").map_err(ChangeError::Failed)?;
        Ok(String::from_utf8_lossy(&empty).trim().to_owned())
    }
}

/// 中身の印。同じ中身なら、同じになる。
fn mark(bytes: &[u8]) -> String {
    let mut hasher = DefaultHasher::new();
    hasher.write(bytes);
    format!("{:016x}", hasher.finish())
}

#[cfg(test)]
mod tests;
