//! 利用者が頼んだことをする口と、ステージ・コミット。

use std::{
    collections::BTreeMap,
    path::Path,
    thread,
    time::{Duration, Instant},
};

use changes::{Act, Area, ChangeError, File};
use git_command::{Failure, Stop, act};

use crate::Repository;

/// ほかの git（エージェントのものなど）が使い終わるのを待つ時間。
const PATIENCE: Duration = Duration::from_millis(if cfg!(test) { 800 } else { 5000 });

/// 利用者が頼んだことをする口。
pub struct Hand<'a> {
    pub(crate) at: &'a Repository,
    /// 起点のブランチ。無ければ、リモートの既定のブランチ
    pub(crate) base: Option<&'a str>,
    /// 環境変数の全部。フックが、利用者の入れた道具を見つけられるように、シェルのもの
    pub(crate) env: &'a BTreeMap<String, String>,
    pub(crate) stop: &'a Stop,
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
    pub fn by<'a>(&'a self, base: Option<&'a str>, env: &'a BTreeMap<String, String>, stop: &'a Stop) -> Hand<'a> {
        Hand { at: self, base, env, stop }
    }
}

impl Hand<'_> {
    /// 頼まれたことをする。コミットしたら、その番号、破棄したら、控えの番号を返す。
    pub fn run(&self, act: &Act) -> Result<Option<String>, ChangeError> {
        match act {
            Act::Stage { paths } => self.stage(paths.as_deref()),
            Act::Unstage { paths } => self.unstage(paths.as_deref()),
            Act::Discard { paths } => return self.discard(paths.as_deref()).map(Some),
            Act::Restore { id } => self.restore(id),
            Act::Commit { message, staged, amend } => {
                return self.commit(message, staged.as_deref(), amend.as_deref()).map(Some);
            }
            Act::Fetch => self.fetch(),
            Act::Pull => self.pull(),
            Act::Push => self.push(),
            Act::Sync => self.pull().and_then(|()| self.push()),
            Act::Replace { tip, lease } => self.replace(tip, lease),
            Act::Switch { branch, remote } => self.switch(branch, *remote),
            Act::Branch { name, from, switch } => self.branch(name, from.as_deref(), *switch),
            Act::Detach { commit } => self.detach(commit),
            Act::Update { merge } => self.update(*merge),
            Act::Pick { commit, undo } => self.pick_commit(commit, *undo),
            Act::Step { step } => self.step(*step),
            Act::Resolve { path, take } => self.resolve(path, *take),
        }
        .map(|()| None)
    }

    pub(crate) fn git(&self, args: &[&str]) -> Result<String, ChangeError> {
        self.given(args, b"")
    }

    /// `input` を標準入力に渡す。
    pub(crate) fn given(&self, args: &[&str], input: &[u8]) -> Result<String, ChangeError> {
        self.patiently(|| self.once(args, input))
    }

    /// 1 回だけ頼む。ほかの git が使っていたら、`Locked`。
    pub(crate) fn once(&self, args: &[&str], input: &[u8]) -> Result<String, ChangeError> {
        act(&self.at.top, self.env, args, input, self.stop).map_err(|failure| match failure {
            Failure::Said(said) if said.contains("index.lock") => {
                ChangeError::Locked(self.at.git.join("index.lock").display().to_string())
            }
            failure => failed(failure),
        })
    }

    /// ほかの git が使っている間は、少し待って、やり直す。
    pub(crate) fn patiently<T>(&self, act: impl Fn() -> Result<T, ChangeError>) -> Result<T, ChangeError> {
        // 送信前の照合やフックにかかった分は、ロックを待つ時間に数えない
        let mut waiting = None;
        loop {
            match act() {
                Err(ChangeError::Locked(_)) if self.at.let_go() => {}
                Err(ChangeError::Locked(_)) if waiting.get_or_insert_with(Instant::now).elapsed() < PATIENCE => {
                    thread::sleep(Duration::from_millis(200));
                }
                done => return done,
            }
        }
    }

    /// ファイルを渡して頼む。何千あっても渡せるように、標準入力に書く。
    pub(crate) fn with(&self, args: &[&str], paths: &[&str]) -> Result<(), ChangeError> {
        self.patiently(|| self.with_once(args, paths))
    }

    pub(crate) fn with_once(&self, args: &[&str], paths: &[&str]) -> Result<(), ChangeError> {
        if paths.is_empty() {
            return Ok(());
        }
        // フックに引き継がれると、中の git の * が効かなくなるので、ファイルを渡すものだけに付ける
        let args = [&["--literal-pathspecs"], args, &["--pathspec-from-file=-", "--pathspec-file-nul"]].concat();
        self.once(&args, paths.join("\0").as_bytes()).map(drop)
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
    pub(crate) fn stage(&self, paths: Option<&[String]>) -> Result<(), ChangeError> {
        // `git add -A` に任せない。中に別のリポジトリがあると、その番号を入れるか、全体が失敗する
        let files = self.pick(paths, &[Area::Unstaged, Area::Untracked])?;
        let paths = files.iter().map(|file| file.path.as_str());
        // 入っていたフォルダが、リンクかファイルに替わっていると、`git add` には渡せない
        let (gone, paths): (Vec<_>, Vec<_>) = paths.partition(|path| self.at.blocked(path).is_some());
        if !gone.is_empty() {
            self.given(&["update-index", "--force-remove", "-z", "--stdin"], gone.join("\0").as_bytes())?;
        }
        self.with(&["add", "-A"], &paths)
    }

    /// ステージから外す。作業フォルダのファイルは変わらない。
    pub(crate) fn unstage(&self, paths: Option<&[String]>) -> Result<(), ChangeError> {
        // `git reset` に任せない。途中のマージまで、無かったことになる
        let files = self.pick(paths, &[Area::Staged])?;
        // 名前を変えたものは、前の名前のほうも戻す
        let paths: Vec<_> = files.iter().flat_map(|file| [Some(&file.path), file.old.as_ref()]).flatten().collect();
        let paths: Vec<_> = paths.into_iter().map(String::as_str).collect();
        // まだコミットが無いと、戻す先が無い
        let first = self.at.commit("HEAD").is_err();
        self.with(if first { &["rm", "--cached", "-qf"] } else { &["restore", "--staged"] }, &paths)
    }

    /// コミットし、その番号を返す。`amend` は、直す前のコミット（無ければ、新しく作る）。`seen` は、見ていた `Changes::staged`。
    /// どちらも、見ていた後に変わっていたら断る。`seen` が無ければ、全部をステージしてからコミットする。
    pub(crate) fn commit(&self, message: &str, seen: Option<&str>, amend: Option<&str>) -> Result<String, ChangeError> {
        let check = || {
            let status = self.at.status()?;
            // ほかの人が、その後にコミットしていると、そちらのメッセージを書き換えてしまう
            if amend.is_some() && amend != status.head.as_deref() {
                return Err(ChangeError::Moved);
            }
            if status.files.iter().any(|file| file.area == Area::Conflicted) {
                return Err(ChangeError::Conflicted);
            }
            Ok(status)
        };
        // 全部を選んだときも、ステージするのは初めの 1 回だけ
        let expected = if let Some(seen) = seen {
            seen.to_owned()
        } else {
            let mut status = check()?;
            if status.files.iter().any(|file| matches!(file.area, Area::Unstaged | Area::Untracked)) {
                self.stage(None)?;
                status = check()?;
            }
            status.staged
        };
        let how: &[&str] = if amend.is_some() { &["--amend"] } else { &[] };
        let args = [&["commit", "--file=-"], how].concat();
        let lock = self.at.git.join("index.lock");
        // ほかの git を待ったら、ステージと、直す前のコミットを確かめる所からやり直す
        self.patiently(|| {
            // ロックの間に読むと、書き換え中のものがまだ見えない
            if lock.exists() {
                return Err(ChangeError::Locked(lock.display().to_string()));
            }
            let status = check()?;
            if status.staged != expected {
                return Err(ChangeError::Moved);
            }
            // マージの途中なら、変わったものが無くてもコミットする
            let staged = status.files.iter().any(|file| file.area == Area::Staged);
            if !staged && amend.is_none() && self.at.doing().is_none() {
                return Err(ChangeError::Nothing);
            }
            // 標準入力から渡すと、# で始まる行も残る
            self.once(&args, message.as_bytes())
        })
        .map_err(|e| match e {
            ChangeError::Failed(said) if said.contains("Please tell me who you are") => ChangeError::Nameless,
            e => e,
        })?;
        self.at.commit("HEAD")
    }
}
