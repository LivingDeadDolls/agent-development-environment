//! 利用者が頼んだこと: ステージとコミット。

use std::{
    collections::BTreeMap,
    path::Path,
    thread,
    time::{Duration, Instant},
};

use changes::{Area, ChangeError, File};
use git_command::{Failure, Stop, act};

use crate::Repository;

/// ほかの git（エージェントのものなど）が使い終わるのを待つ時間。
const PATIENCE: Duration = Duration::from_millis(if cfg!(test) { 800 } else { 5000 });

/// 利用者が頼んだことをする口。
pub struct Hand<'a> {
    pub(crate) at: &'a Repository,
    /// 環境変数の全部。フックが、利用者の入れた道具を見つけられるように、シェルのもの
    pub(crate) env: &'a BTreeMap<String, String>,
    pub(crate) stop: &'a Stop,
}

/// 何をコミットするか。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Commit<'a> {
    /// ステージした分。`Changes::staged` を渡し、見た後に変わっていたら断る
    Staged(&'a str),
    /// 全部をステージしてから
    All,
}

/// `git init`。
pub fn init(folder: &Path, env: &BTreeMap<String, String>) -> Result<(), ChangeError> {
    act(folder, env, &["init", "--quiet"], b"", &Stop::default()).map(drop).map_err(failed)
}

fn failed(failure: Failure) -> ChangeError {
    match failure {
        Failure::Stopped => ChangeError::Stopped,
        Failure::Said(said) => ChangeError::Failed(said),
    }
}

impl Repository {
    pub fn by<'a>(&'a self, env: &'a BTreeMap<String, String>, stop: &'a Stop) -> Hand<'a> {
        Hand { at: self, env, stop }
    }
}

impl Hand<'_> {
    pub(crate) fn git(&self, args: &[&str]) -> Result<String, ChangeError> {
        self.given(args, b"")
    }

    /// `input` を標準入力に渡す。ほかの git が使っている間は、少し待って、やり直す。
    pub(crate) fn given(&self, args: &[&str], input: &[u8]) -> Result<String, ChangeError> {
        let end = Instant::now() + PATIENCE;
        loop {
            match act(&self.at.top, self.env, args, input, self.stop) {
                Err(Failure::Said(said)) if said.contains("index.lock") => {
                    if Instant::now() > end {
                        return Err(ChangeError::Locked(self.at.git.join("index.lock").display().to_string()));
                    }
                    thread::sleep(Duration::from_millis(200));
                }
                done => return done.map_err(failed),
            }
        }
    }

    /// ファイルを渡して頼む。何千あっても渡せるように、標準入力に書く。
    pub(crate) fn with(&self, args: &[&str], paths: &[&str]) -> Result<(), ChangeError> {
        // フックに引き継がれると、中の git の * が効かなくなるので、ファイルを渡すものだけに付ける
        let args = [&["--literal-pathspecs"], args, &["--pathspec-from-file=-", "--pathspec-file-nul"]].concat();
        self.given(&args, paths.join("\0").as_bytes()).map(drop)
    }

    /// 頼まれたもののうち、今も `areas` にあるもの。`paths` が無ければ全部。末尾が `/` のものは、フォルダの中の全部。
    pub(crate) fn pick(&self, paths: Option<&[String]>, areas: &[Area]) -> Result<Vec<File>, ChangeError> {
        let wanted = |file: &File| {
            let Some(paths) = paths else { return true };
            paths.iter().any(|path| *path == file.path || path.ends_with('/') && file.path.starts_with(path.as_str()))
        };
        let mut files = self.at.status()?.files;
        files.retain(|file| areas.contains(&file.area) && wanted(file));
        if files.is_empty() { Err(ChangeError::Moved) } else { Ok(files) }
    }

    /// ステージする。`paths` が無ければ全部。ぶつかっているものは、入れない（直したことになってしまう）。
    pub fn stage(&self, paths: Option<&[String]>) -> Result<(), ChangeError> {
        // `git add -A` に任せない。中に別のリポジトリがあると、その番号を入れるか、全体が失敗する
        let files = self.pick(paths, &[Area::Unstaged, Area::Untracked])?;
        self.with(&["add", "-A"], &files.iter().map(|file| file.path.as_str()).collect::<Vec<_>>())
    }

    /// ステージから外す。作業フォルダのファイルは変わらない。
    pub fn unstage(&self, paths: Option<&[String]>) -> Result<(), ChangeError> {
        // `git reset` に任せない。途中のマージまで、無かったことになる
        let files = self.pick(paths, &[Area::Staged])?;
        // 名前を変えたものは、前の名前のほうも戻す
        let paths: Vec<_> = files.iter().flat_map(|file| [Some(&file.path), file.old.as_ref()]).flatten().collect();
        let paths: Vec<_> = paths.into_iter().map(String::as_str).collect();
        // まだコミットが無いと、戻す先が無い
        let first = self.at.commit("HEAD").is_err();
        self.with(if first { &["rm", "--cached", "-qf"] } else { &["restore", "--staged"] }, &paths)
    }

    /// コミットし、その番号を返す。`amend` なら、前のコミットを直す。
    pub fn commit(&self, message: &str, what: Commit, amend: bool) -> Result<String, ChangeError> {
        let status = self.at.status()?;
        let has = |area| status.files.iter().any(|file| file.area == area);
        if has(Area::Conflicted) {
            return Err(ChangeError::Conflicted);
        }
        match what {
            Commit::Staged(seen) if seen != status.staged => return Err(ChangeError::Moved),
            Commit::All if has(Area::Unstaged) || has(Area::Untracked) => self.stage(None)?,
            // マージの途中なら、変わったものが無くてもコミットする
            _ if !has(Area::Staged) && !amend && self.at.doing().is_none() => return Err(ChangeError::Nothing),
            _ => {}
        }
        let amend: &[&str] = if amend { &["--amend"] } else { &[] };
        // 標準入力から渡すと、# で始まる行も残る
        self.given(&[&["commit", "--file=-"], amend].concat(), message.as_bytes()).map_err(|e| match e {
            ChangeError::Failed(said) if said.contains("Please tell me who you are") => ChangeError::Nameless,
            e => e,
        })?;
        self.at.commit("HEAD")
    }
}
