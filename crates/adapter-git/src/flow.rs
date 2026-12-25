//! マージやリベースのように、途中で止まることのある操作。

use changes::{Area, ChangeError, Operation, Point, Step, Take};

use crate::{Repository, act::Hand};

/// ぶつかったファイルの、こちらの側と、相手の側の番号。
pub(crate) const OURS: &str = "2";
pub(crate) const THEIRS: &str = "3";

/// ぶつかったファイルの、片方の側。
pub(crate) struct Blob {
    pub number: String,
    /// `100644` など。リンクは `120000`、サブモジュールは `160000`
    pub kind: String,
    id: String,
}

impl Repository {
    /// ぶつかったファイルの、それぞれの側。消した側は、入らない。
    pub(crate) fn sides(&self, path: &str) -> Result<Vec<Blob>, ChangeError> {
        let found = self.look.text(&["ls-files", "--unmerged", "-z", "--", path]).map_err(ChangeError::Failed)?;
        let one = |record: &str| {
            let (fields, _) = record.split_once('\t')?;
            let [kind, id, number] = fields.split(' ').collect::<Vec<_>>()[..] else { return None };
            Some(Blob { number: number.into(), kind: kind.into(), id: id.into() })
        };
        Ok(found.split_terminator('\0').filter_map(one).collect())
    }
}

impl Hand<'_> {
    /// ぶつかって止まっていたら、そう返す。ほかの理由（フックが断ったなど）は、git の言ったことを見せる。
    pub(crate) fn halted(&self, done: Result<String, ChangeError>) -> Result<(), ChangeError> {
        let conflicted = || self.at.status().is_ok_and(|now| now.files.iter().any(|f| f.area == Area::Conflicted));
        match done {
            Err(ChangeError::Failed(_)) if conflicted() => Err(ChangeError::Conflicted),
            done => done.map(drop),
        }
    }

    /// 起点のブランチの新しい分を取り込む。`merge` でなければ、その上に付け直す（リベース）。
    pub(crate) fn update(&self, merge: bool) -> Result<(), ChangeError> {
        self.settled()?;
        self.clean()?;
        let base = self.at.base_name(self.base).ok_or(ChangeError::NoBase)?;
        if let Some(remote) = self.at.remote_of(&base) {
            self.git(&["fetch", "--quiet", &remote])?;
        }
        let to = self.at.commit(&base)?;
        self.keeps_ignored(&to, merge)?;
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
    pub(crate) fn pick_commit(&self, commit: &str, undo: bool) -> Result<(), ChangeError> {
        self.settled()?;
        self.clean()?;
        let commit = self.at.commit(commit)?;
        // マージしたコミットは、1 つ目の親との差を使う
        let merged = self.at.commit(&format!("{commit}^2")).is_ok();
        // `.env` などを、管理から外したコミットを打ち消すと、昔の中身に戻る。書き換えただけのコミットでも、相手の中身になる
        match self.at.commit(&format!("{commit}^1")) {
            Ok(parent) => self.spares(&[&parent, &commit])?,
            Err(_) => self.spares(&["--root", &commit])?,
        }
        let how: &[&str] = if undo { &["revert", "--no-edit"] } else { &["cherry-pick"] };
        let parent: &[&str] = if merged { &["--mainline=1"] } else { &[] };
        let done = self.git(&[how, parent, &[&commit]].concat());
        // もう入っていると、足すものが無くて止まる
        let empty = |said: &str| ["nothing to commit", "nothing added to commit"].iter().any(|why| said.contains(why));
        if matches!(&done, Err(ChangeError::Failed(said)) if empty(said)) && self.clean().is_ok() {
            if self.at.doing().is_some() {
                self.git(&[how[0], "--abort"])?;
            }
            return Err(ChangeError::Applied);
        }
        self.halted(done)
    }

    /// 止まっている操作を続ける・飛ばす・やめる。
    pub(crate) fn step(&self, step: Step) -> Result<(), ChangeError> {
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
    pub(crate) fn resolve(&self, path: &str, take: Take) -> Result<(), ChangeError> {
        let wanted = [path.to_owned()];
        self.pick(Some(&wanted), &[Area::Conflicted])?;
        if take == Take::Now {
            let text = self.at.text(&Point::Work, path).unwrap_or_default().unwrap_or_default();
            if ["<<<<<<< ", ">>>>>>> "].iter().all(|mark| text.lines().any(|line| line.starts_with(mark))) {
                return Err(ChangeError::Conflicted);
            }
            return self.with(&["add", "-A"], &[path]);
        }
        let sides = self.at.sides(path)?;
        let side = |number: &str| sides.iter().find(|side| side.number == number);
        // リンクに書くと、指す先のファイルが書き換わる。サブモジュールは、中身の無い番号
        let plain = |number: &str| side(number).is_some_and(|side| side.kind.starts_with("100"));
        let link = self.at.inside(path).is_ok_and(|at| at.is_symlink());
        if take == Take::Both && (link || !plain(OURS) || !plain(THEIRS)) {
            return Err(ChangeError::Binary);
        }
        let number = if take == Take::Theirs { THEIRS } else { OURS };
        // 手で直しかけた分も置き換わるので、控えを残す
        match side(number) {
            _ if take == Take::Both => {
                let both = self.at.merged(path, &["--union"])?;
                self.rewrite(path, &both, None)?;
            }
            // そちらの側では、消している
            None => {
                self.with(&["rm", "--cached", "-qf"], &[path])?;
                return self.at.take(&[path]).map(drop);
            }
            // サブモジュールは、使うコミットだけを決める。`git checkout` では変わらない
            Some(Blob { kind, id, .. }) if kind == "160000" => {
                let chosen = format!("{kind},{id},{path}");
                return self.git(&["update-index", "--add", "--cacheinfo", &chosen]).map(drop);
            }
            _ => {
                let held = self.patiently(|| self.at.hold())?;
                let kept = self.at.take(&[path])?;
                self.lay(&[path], Some(number), &kept)?;
                drop(held);
            }
        }
        self.with(&["add", "-A"], &[path])
    }
}
