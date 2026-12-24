//! マージやリベースのように、途中で止まることのある操作。

use std::{env::temp_dir, fs};

use changes::{Area, ChangeError, Operation, Point, Side};
use serde::Deserialize;

use crate::{act::Hand, status::binary};

/// 止まっている操作を、どうするか。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Step {
    Continue,
    /// 今のコミットを入れずに、次へ進む
    Skip,
    /// やめて、始める前に戻す
    Abort,
}

/// ぶつかったファイルを、どれにするか。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Take {
    Ours,
    Theirs,
    /// 両方の行を残す
    Both,
    /// 今のファイルのまま
    Now,
}

impl Hand<'_> {
    /// 途中で止まっていたら、そう返す。
    pub(crate) fn halted(&self, done: Result<String, ChangeError>) -> Result<(), ChangeError> {
        match done {
            Err(ChangeError::Failed(_)) if self.at.doing().is_some() => Err(ChangeError::Conflicted),
            done => done.map(drop),
        }
    }

    /// 起点のブランチの新しい分を取り込む。`merge` でなければ、その上に付け直す（リベース）。
    pub fn update(&self, base: Option<&str>, merge: bool) -> Result<(), ChangeError> {
        self.settled()?;
        self.clean()?;
        let base = self.at.base_name(base).ok_or(ChangeError::NoBase)?;
        if let Some(remote) = self.at.remote_of(&base) {
            self.git(&["fetch", "--quiet", &remote])?;
        }
        let to = self.at.commit(&base)?;
        // マージのコミットの題に、ブランチの名前が入るように
        let how: &[&str] = if merge { &["merge", "--no-edit", &base] } else { &["rebase", "--no-autostash", &to] };
        self.halted(self.git(how))
    }

    /// コミットしていない変更があれば断る。まだ管理していないファイルは、重なれば git が断る。
    fn clean(&self) -> Result<(), ChangeError> {
        let dirty = self.at.status()?.files.iter().any(|file| file.area != Area::Untracked);
        if dirty { Err(ChangeError::Dirty) } else { Ok(()) }
    }

    /// ほかのコミットの変更を、今の先端に足す。`undo` なら、逆の変更を足す（打ち消す）。
    pub fn pick_commit(&self, commit: &str, undo: bool) -> Result<(), ChangeError> {
        self.settled()?;
        self.clean()?;
        let commit = self.at.commit(commit)?;
        // マージしたコミットは、1 つ目の親との差を使う
        let merged = self.at.commit(&format!("{commit}^2")).is_ok();
        let how: &[&str] = if undo { &["revert", "--no-edit"] } else { &["cherry-pick"] };
        let parent: &[&str] = if merged { &["--mainline=1"] } else { &[] };
        self.halted(self.git(&[how, parent, &[&commit]].concat()))
    }

    /// 止まっている操作を続ける・飛ばす・やめる。
    pub fn step(&self, step: Step) -> Result<(), ChangeError> {
        let doing = self.at.doing().ok_or(ChangeError::Moved)?;
        let name = match doing.operation {
            Operation::Merge => "merge",
            Operation::Rebase => "rebase",
            Operation::CherryPick => "cherry-pick",
            Operation::Revert => "revert",
            Operation::Bisect if step == Step::Abort => return self.git(&["bisect", "reset"]).map(drop),
            Operation::Bisect => return Err(ChangeError::Doing),
        };
        let files = self.at.status()?.files;
        match step {
            Step::Continue if files.iter().any(|file| file.area == Area::Conflicted) => Err(ChangeError::Conflicted),
            Step::Continue => self.halted(self.git(&[name, "--continue"])),
            Step::Skip | Step::Abort => {
                // 手で直した分も消えるので、控えを残す
                let changed = files.iter().filter(|file| file.area != Area::Untracked && !file.submodule);
                let changed: Vec<_> = changed.map(|file| file.path.as_str()).collect();
                if !changed.is_empty() {
                    self.at.keep(&changed)?;
                }
                // ステージした後にまた直したものがあると、git は断る
                let staged = |path: &str| files.iter().any(|file| file.area == Area::Staged && file.path == path);
                let again = files.iter().filter(|file| file.area == Area::Unstaged && staged(&file.path));
                let again: Vec<_> = again.map(|file| file.path.as_str()).collect();
                if !again.is_empty() {
                    self.with(&["restore", "--worktree"], &again)?;
                }
                match step {
                    Step::Skip => self.halted(self.git(&[name, "--skip"])),
                    _ => self.git(&[name, "--abort"]).map(drop),
                }
            }
        }
    }

    /// ぶつかったファイルを、1 つに決める。`Now` で、ぶつかった印が残っていれば断る。
    pub fn resolve(&self, path: &str, take: Take) -> Result<(), ChangeError> {
        let wanted = [path.to_owned()];
        let file = self.pick(Some(&wanted), &[Area::Conflicted])?.remove(0);
        let sides = file.sides.ok_or(ChangeError::Moved)?;
        if take == Take::Now {
            let text = self.at.text(&Point::Work, path).unwrap_or_default().unwrap_or_default();
            if ["<<<<<<< ", ">>>>>>> "].iter().all(|mark| text.lines().any(|line| line.starts_with(mark))) {
                return Err(ChangeError::Conflicted);
            }
            return self.with(&["add", "-A"], &[path]);
        }
        // 手で直しかけた分も置き換わるので、控えを残す
        self.at.keep(&[path])?;
        let (side, how) = if take == Take::Theirs { (sides.theirs, "--theirs") } else { (sides.ours, "--ours") };
        match take {
            Take::Both => {
                let both = self.both(path)?;
                fs::write(self.at.inside(path)?, both).map_err(|e| ChangeError::Failed(e.to_string()))?;
            }
            _ if side == Side::Deleted => return self.with(&["rm", "-qf"], &[path]),
            _ => drop(self.git(&["--literal-pathspecs", "checkout", "--quiet", how, "--", path])?),
        }
        self.with(&["add", "-A"], &[path])
    }

    /// 両方の行を残したもの。
    fn both(&self, path: &str) -> Result<Vec<u8>, ChangeError> {
        let failed = |e: std::io::Error| ChangeError::Failed(e.to_string());
        let folder = temp_dir().join(format!("merge-{}-{}", std::process::id(), crate::mark(path.as_bytes())));
        fs::create_dir_all(&folder).map_err(failed)?;
        let merge = || {
            let mut names = vec![];
            for (stage, name) in [(2, "ours"), (1, "base"), (3, "theirs")] {
                // 両方が足したものには、元が無い
                let blob = self.at.look.bytes(&["cat-file", "blob", &format!(":{stage}:{path}")]);
                let blob = if stage == 1 { blob.unwrap_or_default() } else { blob.map_err(ChangeError::Failed)? };
                if binary(&blob) {
                    return Err(ChangeError::Binary);
                }
                let at = folder.join(name);
                fs::write(&at, blob).map_err(failed)?;
                names.push(at.display().to_string());
            }
            let names: Vec<_> = names.iter().map(String::as_str).collect();
            let args = [&["merge-file", "-p", "--union", "-q"], &names[..]].concat();
            self.at.look.bytes(&args).map_err(ChangeError::Failed)
        };
        let done = merge();
        let _ = fs::remove_dir_all(&folder);
        done
    }
}
