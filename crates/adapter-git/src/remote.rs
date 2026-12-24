//! リモートとのやりとり。

use changes::ChangeError;

use crate::{Repository, act::Hand};

impl Repository {
    pub(crate) fn remotes(&self) -> Vec<String> {
        self.look.text(&["remote"]).unwrap_or_default().lines().map(str::to_owned).collect()
    }

    /// `origin/main` の形の名前の、リモート。手元のブランチなら None。
    pub(crate) fn remote_of(&self, name: &str) -> Option<String> {
        let theirs = |remote: &String| name.strip_prefix(remote.as_str()).is_some_and(|rest| rest.starts_with('/'));
        self.remotes().into_iter().find(theirs)
    }

    /// 今いるブランチ。どのブランチにもいなければ、断る。
    fn branch(&self) -> Result<String, ChangeError> {
        self.look.text(&["symbolic-ref", "--quiet", "--short", "HEAD"]).map_err(|_| ChangeError::Detached)
    }

    /// 初めて push する先のリモート。
    fn first_remote(&self) -> Result<String, ChangeError> {
        let remotes = self.remotes();
        let chosen = self.look.text(&["config", "remote.pushDefault"]).ok().filter(|name| remotes.contains(name));
        let origin = remotes.iter().find(|name| *name == "origin").or(remotes.first()).cloned();
        chosen.or(origin).ok_or(ChangeError::NoRemote)
    }
}

impl Hand<'_> {
    /// リモートの新しいものを取ってくる。手元のブランチは変えない。`base` は、起点のブランチ。
    pub fn fetch(&self, base: Option<&str>) -> Result<(), ChangeError> {
        let own = self.at.branch().ok().and_then(|branch| self.at.tracked(&branch)).map(|(remote, _)| remote);
        let base = self.at.base_name(base).and_then(|base| self.at.remote_of(&base));
        let mut remotes: Vec<_> = own.into_iter().chain(base).collect();
        remotes.dedup();
        if remotes.is_empty() {
            remotes.push(self.at.first_remote()?);
        }
        remotes.iter().try_for_each(|remote| self.git(&["fetch", "--quiet", remote]).map(drop))
    }

    /// 取り込む。両方が進んでいたら、利用者の設定（`pull.rebase` など）に従い、無ければマージする。
    pub fn pull(&self) -> Result<(), ChangeError> {
        let branch = self.at.branch()?;
        self.at.tracked(&branch).ok_or(ChangeError::NoRemote)?;
        // 決めていないと、git は聞くだけで何もしない
        let set = |key: &str| self.at.look.text(&["config", key]).is_ok();
        let chosen = set("pull.rebase") || set("pull.ff") || set(&format!("branch.{branch}.rebase"));
        let how: &[&str] = if chosen { &[] } else { &["--no-rebase"] };
        self.halted(self.git(&[&["pull"], how].concat()))
    }

    /// push する。初めてなら、リモートに同じ名前のブランチを作り、push する先として覚える。
    pub fn push(&self) -> Result<(), ChangeError> {
        let branch = self.at.branch()?;
        let (remote, theirs, first) = match self.at.tracked(&branch) {
            Some((remote, theirs)) => (remote, theirs, &[][..]),
            None => (self.at.first_remote()?, format!("refs/heads/{branch}"), &["--set-upstream"][..]),
        };
        self.send(first, &remote, &branch, &theirs)
    }

    /// 書き換えた後の push。リモートの先端が `tip`（利用者が見たもの）で、それを自分が前に持っていたときだけ、置き換える。
    pub fn replace(&self, tip: &str) -> Result<(), ChangeError> {
        let branch = self.at.branch()?;
        let (remote, theirs) = self.at.tracked(&branch).ok_or(ChangeError::NoRemote)?;
        // git の --force-if-includes は、先端を指定すると何も見ないので、こちらで見る
        if !self.at.had(&branch, tip) {
            return Err(ChangeError::Behind);
        }
        self.send(&[&format!("--force-with-lease={theirs}:{tip}")], &remote, &branch, &theirs)
    }

    fn send(&self, how: &[&str], remote: &str, branch: &str, theirs: &str) -> Result<(), ChangeError> {
        let what = format!("refs/heads/{branch}:{theirs}");
        self.git(&[&["push"], how, &[remote, &what]].concat()).map(drop).map_err(|e| match e {
            ChangeError::Failed(said)
                if ["(non-fast-forward)", "(fetch first)", "(stale info)", "(remote ref updated since checkout)"]
                    .iter()
                    .any(|why| said.contains(why)) =>
            {
                ChangeError::Behind
            }
            e => e,
        })
    }
}
