//! コミットの履歴。

use changes::{ChangeError, Commit, History, Logged, Ref, RefKind};

use crate::Repository;

impl Repository {
    /// `to` までのコミットのうち、`from` に入っていないもの（`from` が無ければ、全部）。新しいものから `most` 件。
    pub fn commits(&self, from: Option<&str>, to: &str, most: usize) -> Result<Vec<Commit>, ChangeError> {
        let from = from.map(|from| self.commit(from)).transpose()?.map(|from| format!("^{from}"));
        let tips: Vec<_> = [Some(self.commit(to)?), from].into_iter().flatten().collect();
        Ok(self.log(&tips, most)?.into_iter().map(|one| one.commit).collect())
    }

    /// 今いる所までの履歴。push する先と、起点のブランチ（`base`。無ければ、リモートの既定のブランチ）までも入れる。
    /// `all` なら、どのブランチとタグまでも。新しいものから `most` 件。
    pub fn history(&self, base: Option<&str>, all: bool, most: usize) -> Result<History, ChangeError> {
        let head = self.commit("HEAD").ok();
        let mut tips: Vec<_> = head.iter().cloned().collect();
        if all {
            tips.extend(["--branches", "--remotes", "--tags"].map(str::to_owned));
        } else {
            let near = ["@{upstream}", "@{push}"].map(str::to_owned).into_iter().chain(self.base_name(base));
            tips.extend(near.filter_map(|name| self.commit(&name).ok()));
        }
        if tips.is_empty() {
            return Ok(History::default());
        }
        // 図の線は、子が先に並んでいないと引けない
        tips.push("--topo-order".into());
        let mut commits = self.log(&tips, most + 1)?;
        let more = commits.len() > most;
        commits.truncate(most);
        Ok(History { head, branch: self.branch().ok(), commits, more })
    }

    fn log(&self, tips: &[String], most: usize) -> Result<Vec<Logged>, ChangeError> {
        let most = format!("--max-count={most}");
        let format = "--format=%H%x00%P%x00%an%x00%at%x00%D%x00%s";
        let mut args = vec!["log", "--decorate=full", format, &most];
        args.extend(tips.iter().map(String::as_str));
        let found = self.look.text(&args).map_err(ChangeError::Failed)?;
        let one = |line: &str| {
            let [id, parents, author, time, refs, subject] = line.split('\0').collect::<Vec<_>>()[..] else {
                return None;
            };
            let commit = Commit {
                id: id.into(),
                parents: parents.split_whitespace().map(str::to_owned).collect(),
                author: author.into(),
                time: time.parse().unwrap_or_default(),
                subject: subject.into(),
            };
            Some(Logged { commit, refs: refs.split(", ").filter_map(named).collect() })
        };
        Ok(found.lines().filter_map(one).collect())
    }
}

/// `%D` の 1 つ（`HEAD -> refs/heads/main`・`tag: refs/tags/v1`・`refs/remotes/origin/main`）。
fn named(found: &str) -> Option<Ref> {
    let full = found.rsplit(' ').next()?;
    let kinds = [("refs/heads/", RefKind::Branch), ("refs/remotes/", RefKind::Remote), ("refs/tags/", RefKind::Tag)];
    let (kind, name) = kinds.into_iter().find_map(|(place, kind)| Some((kind, full.strip_prefix(place)?)))?;
    // origin/HEAD は、ほかのブランチの別の名前
    let alias = kind == RefKind::Remote && name.ends_with("/HEAD");
    (!alias).then(|| Ref { kind, name: name.into() })
}
