//! ブランチ。

use changes::{Branch, ChangeError};

use crate::{Repository, act::Hand};

/// 一覧に入れる数。
const MOST: usize = 2000;
/// 1 回に渡すパスの数。
const PASSED: usize = 500;

impl Repository {
    /// 手元とリモートのブランチ。新しいものから。
    pub fn branches(&self) -> Result<Vec<Branch>, ChangeError> {
        let format = "%(refname)%00%(HEAD)%00%(worktreepath)%00%(committerdate:unix)%00%(symref)%00%(contents:subject)";
        let args = ["for-each-ref", "--sort=-committerdate", &format!("--count={MOST}"), &format!("--format={format}")];
        let found = self.look.text(&[&args[..], &["refs/heads", "refs/remotes"]].concat());
        let one = |line: &str| {
            let [name, head, tree, time, link, subject] = line.split('\0').collect::<Vec<_>>()[..] else { return None };
            let local = name.strip_prefix("refs/heads/");
            // origin/HEAD は、ほかのブランチの別の名前
            let name = local.or(name.strip_prefix("refs/remotes/").filter(|_| link.is_empty()))?;
            let current = head == "*";
            Some(Branch {
                name: name.into(),
                remote: local.is_none(),
                current,
                elsewhere: (!current && !tree.is_empty()).then(|| tree.into()),
                time: time.parse().unwrap_or_default(),
                subject: subject.into(),
            })
        };
        Ok(found.map_err(ChangeError::Failed)?.lines().filter_map(one).collect())
    }

    /// `name`、`name-2`、`name-3`… のうち、最初の、まだ無いブランチ。リモートにだけあるものも数える（同じ名前で作ると、そこに push してしまう）。
    pub fn free_branch(&self, name: &str) -> Result<String, ChangeError> {
        let own = |branch: Branch| match branch.name.split_once('/') {
            Some((_, name)) if branch.remote => name.to_lowercase(),
            _ => branch.name.to_lowercase(),
        };
        let all: Vec<_> = self.branches()?.into_iter().map(own).collect();
        let inside = |name: &str, above: &str| name.strip_prefix(above).is_some_and(|rest| rest.starts_with('/'));
        // `fix` があると、`fix/a` は作れない。番号を付けても同じなので、つないだ名前にする
        let blocked = all.iter().any(|one| inside(&name.to_lowercase(), one));
        let name = if blocked { name.replace('/', "-") } else { name.to_owned() };
        // `fix/a` があると、`fix` も作れない
        let taken =
            |name: &String| all.iter().any(|one| *one == name.to_lowercase() || inside(one, &name.to_lowercase()));
        let mut names = std::iter::once(name.clone()).chain((2..).map(|n| format!("{name}-{n}")));
        names.find(|name| !taken(name)).ok_or(ChangeError::BranchTaken(name))
    }

    /// ブランチに使える名前か。
    fn check_name(&self, name: &str) -> Result<(), ChangeError> {
        let full = format!("refs/heads/{name}");
        if name.starts_with('-') || self.look.text(&["check-ref-format", &full]).is_err() {
            return Err(ChangeError::BranchName(name.into()));
        }
        // macOS のディスクは大文字と小文字を区別しないので、`PROJ-1` と `proj-1` も同じとみなす
        let same = self.look.text(&["for-each-ref", "--ignore-case", "--count=1", &full]);
        if same.is_ok_and(|same| !same.is_empty()) { Err(ChangeError::BranchTaken(name.into())) } else { Ok(()) }
    }
}

impl Hand<'_> {
    /// 途中の操作があれば断る。切り替えると、途中のものが分からなくなる。
    pub(crate) fn settled(&self) -> Result<(), ChangeError> {
        if self.at.doing().is_some() { Err(ChangeError::Doing) } else { Ok(()) }
    }

    /// どのブランチにもいない間にしたコミットがあれば断る。離れると、どこからもたどれなくなる。
    fn rooted(&self) -> Result<(), ChangeError> {
        if self.at.look.text(&["symbolic-ref", "--quiet", "HEAD"]).is_ok() {
            return Ok(());
        }
        let alone = ["rev-list", "--count", "HEAD", "--not", "--branches", "--tags", "--remotes"];
        let alone = self.at.look.text(&alone).ok().and_then(|count| count.parse().ok()).unwrap_or(0);
        if alone > 0 { Err(ChangeError::Alone(alone)) } else { Ok(()) }
    }

    /// 無視しているファイル（`.env` など）が、`to` のもので置き換わるなら断る。git は、要らないものとみなして、黙って上書きする。
    /// `merge` なら、相手が分かれた後に足したものだけを見る（ほかは、触られない）。
    pub(crate) fn keeps_ignored(&self, to: &str, merge: bool) -> Result<(), ChangeError> {
        let Ok(head) = self.at.commit("HEAD") else { return Ok(()) };
        let from = if merge { self.at.look.text(&["merge-base", &head, to]).unwrap_or(head) } else { head };
        self.spares(&["--diff-filter=A", &from, to])
    }

    /// `what`（`git diff-tree` への指定）で変わるもののうち、手元で無視しているものがあれば、断る。
    pub(crate) fn spares(&self, what: &[&str]) -> Result<(), ChangeError> {
        let args = [&["diff-tree", "-r", "-z", "--name-only", "--no-renames", "--no-commit-id"], what].concat();
        let changed = self.at.look.text(&args).map_err(ChangeError::Failed)?;
        let here = changed.split_terminator('\0').filter(|path| self.at.top.join(path).symlink_metadata().is_ok());
        let mut ignored = vec![];
        for part in here.collect::<Vec<_>>().chunks(PASSED) {
            // ほかのもの（管理していないだけのもの）は、git が断る
            let ask = ["ls-files", "--others", "--ignored", "--exclude-standard", "-z", "--"];
            let found = self.at.look.text(&[&ask, part].concat()).map_err(ChangeError::Failed)?;
            ignored.extend(found.split_terminator('\0').map(str::to_owned));
        }
        if ignored.is_empty() { Ok(()) } else { Err(ChangeError::Overlaps(ignored.join("\n"))) }
    }

    /// ブランチを切り替える。コミットしていない変更は、持っていく（重なるものがあれば、切り替えずに断る）。
    /// `remote` なら、`origin/fix` から、手元の `fix` を作る。同じコミットの `fix` がもうあれば、それに切り替える。
    pub(crate) fn switch(&self, name: &str, remote: bool) -> Result<(), ChangeError> {
        self.settled()?;
        self.rooted()?;
        let to = self.at.commit(&format!("refs/{}/{name}", if remote { "remotes" } else { "heads" }))?;
        self.keeps_ignored(&to, false)?;
        // 細工した名前（- で始まるもの）を、git の指定として読ませない
        if name.starts_with('-') {
            return Err(ChangeError::BranchName(name.into()));
        }
        if !remote {
            return self.moving(&["switch", "--quiet", "--no-guess", name]);
        }
        let theirs = self.at.remote_of(name).ok_or_else(|| ChangeError::Unknown(name.into()))?;
        let own = &name[theirs.len() + 1..];
        match self.at.check_name(own) {
            Ok(()) => self.moving(&["switch", "--quiet", "--create", own, "--track", &format!("refs/remotes/{name}")]),
            // 手元の同じ名前のものが、別のコミットなら、選んだものとは違う所に移ってしまう
            Err(ChangeError::BranchTaken(_)) if self.at.commit(&format!("refs/heads/{own}")) == Ok(to) => {
                self.moving(&["switch", "--quiet", "--no-guess", own])
            }
            Err(e) => Err(e),
        }
    }

    /// 新しいブランチを `from`（無ければ、今いる所）から作り、`switch` なら切り替える。
    pub(crate) fn branch(&self, name: &str, from: Option<&str>, switch: bool) -> Result<(), ChangeError> {
        self.at.check_name(name)?;
        // リモートにだけあると、push したときに、その（ほかの人の）ブランチに入ってしまう
        let theirs = |remote: &String| self.at.commit(&format!("refs/remotes/{remote}/{name}")).is_ok();
        if self.at.remotes().iter().any(theirs) {
            return Err(ChangeError::BranchTaken(name.into()));
        }
        let from = from.map(|from| self.at.commit(from)).transpose()?;
        let from: Vec<_> = from.iter().map(String::as_str).collect();
        if !switch {
            return self.git(&[&["branch", "--no-track", name], &from[..]].concat()).map(drop);
        }
        self.settled()?;
        if let [from] = from[..] {
            self.rooted()?;
            self.keeps_ignored(from, false)?;
        }
        self.moving(&[&["switch", "--quiet", "--no-track", "--create", name], &from[..]].concat())
    }

    /// コミットを取り出す。どのブランチにもいない状態になる。
    pub(crate) fn detach(&self, commit: &str) -> Result<(), ChangeError> {
        self.settled()?;
        self.rooted()?;
        let to = self.at.commit(commit)?;
        self.keeps_ignored(&to, false)?;
        self.moving(&["switch", "--quiet", "--detach", &to])
    }

    /// 作業フォルダのファイルを書き換えるもの。重なる変更があれば、git が何もせずに断る。
    pub(crate) fn moving(&self, args: &[&str]) -> Result<(), ChangeError> {
        self.git(args).map(drop).map_err(|e| match e {
            ChangeError::Failed(said) if said.contains("would be overwritten by") => {
                let files = said.lines().filter_map(|line| line.strip_prefix('\t'));
                ChangeError::Overlaps(files.collect::<Vec<_>>().join("\n"))
            }
            e => e,
        })
    }
}
