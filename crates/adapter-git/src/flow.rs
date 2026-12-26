//! マージやリベースのように、途中で止まることのある操作。

use std::{
    fs,
    io::{self, BufRead, BufReader, Read},
    path::Path,
};

use changes::{Area, ChangeError, Operation, Step, Take};

use crate::{Repository, act::Hand, shelf::said, status::binary};

/// ぶつかったファイルの、こちらの側と、相手の側の番号。
const OURS: &str = "2";
const THEIRS: &str = "3";

/// ぶつかったファイルの、片方の側。
struct Blob {
    number: String,
    /// `100644` など。リンクは `120000`、サブモジュールは `160000`
    kind: String,
    id: String,
}

/// 表示用の大きさの上限を超えても、両側の印を探す。長い行も先頭の 8 バイトだけを持つ。
fn has_markers(path: &Path) -> io::Result<bool> {
    match path.symlink_metadata() {
        // 手で消したものや、リンクの指す先は読まない
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e),
        Ok(info) if info.is_symlink() => return Ok(false),
        Ok(info) if !info.is_file() => return Err(io::ErrorKind::InvalidInput.into()),
        Ok(_) => {}
    }
    let mut file = BufReader::new(fs::File::open(path)?);
    if binary(file.fill_buf()?) {
        return Ok(false);
    }
    let (mut ours, mut theirs) = (false, false);
    let mut prefix = Vec::with_capacity(8);
    loop {
        prefix.clear();
        if file.by_ref().take(8).read_until(b'\n', &mut prefix)? == 0 {
            return Ok(false);
        }
        ours |= prefix == b"<<<<<<< ";
        theirs |= prefix == b">>>>>>> ";
        if ours && theirs {
            return Ok(true);
        }
        if !prefix.ends_with(b"\n") {
            file.skip_until(b'\n')?;
        }
    }
}

impl Repository {
    /// ぶつかったファイルの、それぞれの側。消した側は、入らない。
    fn sides(&self, path: &str) -> Result<Vec<Blob>, ChangeError> {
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
        let how: &[&str] = if undo { &["revert", "--no-edit"] } else { &["cherry-pick"] };
        let parent: &[&str] = if merged { &["--mainline=1"] } else { &[] };
        self.halted(self.git(&[how, parent, &[&commit]].concat()))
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
        let conflict = || {
            self.pick(Some(&wanted), &[Area::Conflicted])?
                .into_iter()
                .find(|file| file.path == path)
                .ok_or(ChangeError::Moved)
        };
        if take == Take::Now {
            return self.patiently(|| {
                let file = conflict()?;
                // 親ごと消したときも解決できる。途中がリンクやファイルなら、たどらない
                if self.at.blocked(path).is_some() {
                    return Err(ChangeError::Moved);
                }
                if !file.submodule && has_markers(&self.at.top.join(&file.path)).map_err(said)? {
                    return Err(ChangeError::Conflicted);
                }
                self.with_once(&["add", "-A"], &[path])
            });
        }
        conflict()?;
        let sides = self.at.sides(path)?;
        let side = |number: &str| sides.iter().find(|side| side.number == number);
        // リンクに書くと、指す先のファイルが書き換わる。サブモジュールは、中身の無い番号
        let plain = |number: &str| side(number).is_some_and(|side| side.kind.starts_with("100"));
        let link = self.at.inside(path).is_ok_and(|at| at.is_symlink());
        if take == Take::Both && (link || !plain(OURS) || !plain(THEIRS)) {
            return Err(ChangeError::Binary);
        }
        // 手で直しかけた分も置き換わるので、控えを残す
        let number = if take == Take::Theirs { THEIRS } else { OURS };
        match side(number) {
            _ if take == Take::Both => {
                let both = self.both(path)?;
                let _held = self.patiently(|| self.at.hold())?;
                let mode = self.at.inside(path)?.metadata().map(|info| info.permissions()).ok();
                let kept = self.at.take(&[path])?;
                let write = |made: &Path| {
                    fs::write(made, both)?;
                    mode.map_or(Ok(()), |mode| fs::set_permissions(made, mode))
                };
                self.at.put(path, write).inspect_err(|_| self.at.put_back(&kept))?;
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

    /// 両方の行を残したもの。
    fn both(&self, path: &str) -> Result<Vec<u8>, ChangeError> {
        // 違うタスクで、同じ名前のファイルの衝突を同時に直すことがある
        let folder = tempfile::tempdir().map_err(said)?;
        let mut names = vec![];
        for (stage, name) in [(2, "ours"), (1, "base"), (3, "theirs")] {
            // 両方が足したものには、元が無い
            let blob = self.at.look.bytes(&["cat-file", "blob", &format!(":{stage}:{path}")]);
            let blob = if stage == 1 { blob.unwrap_or_default() } else { blob.map_err(ChangeError::Failed)? };
            if binary(&blob) {
                return Err(ChangeError::Binary);
            }
            let at = folder.path().join(name);
            fs::write(&at, blob).map_err(said)?;
            names.push(at.display().to_string());
        }
        let names: Vec<_> = names.iter().map(String::as_str).collect();
        let args = [&["merge-file", "-p", "--union", "-q"], &names[..]].concat();
        self.at.look.bytes(&args).map_err(ChangeError::Failed)
    }
}
