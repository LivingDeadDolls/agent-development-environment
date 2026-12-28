//! コミットの履歴。

use changes::{ChangeError, Commit};

use crate::Repository;

impl Repository {
    /// `to` までのコミットのうち、`from` に入っていないもの（`from` が無ければ、全部）。新しいものから `most` 件。
    pub fn commits(&self, from: Option<&str>, to: &str, most: usize) -> Result<Vec<Commit>, ChangeError> {
        let to = self.commit(to)?;
        let from = from.map(|from| self.commit(from)).transpose()?.map(|from| format!("^{from}"));
        let most = format!("--max-count={most}");
        let mut args = vec!["log", "--format=%H%x00%an%x00%s", &most, &to];
        args.extend(from.as_deref());
        let found = self.look.text(&args).map_err(ChangeError::Failed)?;
        let one = |line: &str| {
            let [id, author, subject] = line.split('\0').collect::<Vec<_>>()[..] else { return None };
            Some(Commit { id: id.into(), author: author.into(), subject: subject.into() })
        };
        Ok(found.lines().filter_map(one).collect())
    }
}
