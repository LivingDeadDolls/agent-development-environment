//! ブランチ。

use changes::{Branch, ChangeError};

use crate::{Repository, act::Hand};

/// 一覧に入れる数。
const MOST: usize = 2000;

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

    /// ブランチを切り替える。コミットしていない変更は、持っていく（重なるものがあれば、切り替えずに断る）。
    /// `remote` なら、`origin/fix` から、手元の `fix` を作る。もうあれば、そちらに切り替える。
    pub(crate) fn switch(&self, name: &str, remote: bool) -> Result<(), ChangeError> {
        self.settled()?;
        // 細工した名前（- で始まるもの）を、git の指定として読ませない
        self.at.commit(&format!("refs/{}/{name}", if remote { "remotes" } else { "heads" }))?;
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
            Err(ChangeError::BranchTaken(_)) => self.moving(&["switch", "--quiet", "--no-guess", own]),
            Err(e) => Err(e),
        }
    }

    /// 新しいブランチを `from`（無ければ、今いる所）から作り、`switch` なら切り替える。
    pub(crate) fn branch(&self, name: &str, from: Option<&str>, switch: bool) -> Result<(), ChangeError> {
        self.at.check_name(name)?;
        let from = from.map(|from| self.at.commit(from)).transpose()?;
        let from: Vec<_> = from.iter().map(String::as_str).collect();
        if !switch {
            return self.git(&[&["branch", "--no-track", name], &from[..]].concat()).map(drop);
        }
        self.settled()?;
        self.moving(&[&["switch", "--quiet", "--no-track", "--create", name], &from[..]].concat())
    }

    /// コミットを取り出す。どのブランチにもいない状態になる。
    pub(crate) fn detach(&self, commit: &str) -> Result<(), ChangeError> {
        self.settled()?;
        self.moving(&["switch", "--quiet", "--detach", &self.at.commit(commit)?])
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
