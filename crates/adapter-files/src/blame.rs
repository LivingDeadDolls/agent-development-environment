//! 行を、最後に変えたコミット。

use std::path::Path;

use files::Blame;
use git_command::Look;

/// `folder` の中の `path` の、`line` 行目（1 から）を、最後に変えたコミット。
/// git で管理していないか、まだコミットしていない行なら None。
pub fn blame(folder: &Path, path: &str, line: u32) -> Option<Blame> {
    // 開発の道具を入れていない Mac で git を呼ぶと、入れるかを聞く画面が出る。要らないときは呼ばない
    if !folder.ancestors().any(|above| above.join(".git").exists()) {
        return None;
    }
    let told =
        Look::at(folder).bytes(&["blame", "--no-textconv", "--porcelain", "-L", &format!("{line},{line}"), "--", path]);
    read(&String::from_utf8_lossy(&told.ok()?))
}

/// `git blame --porcelain` の、1 行分。
fn read(told: &str) -> Option<Blame> {
    let commit = told.split_whitespace().next().filter(|commit| commit.contains(|c| c != '0'))?;
    // 行の中身は、タブで始まる
    let mut heads = told.lines().skip(1).take_while(|line| !line.starts_with('\t'));
    let find = |name: &str| heads.clone().find_map(|line| line.strip_prefix(name)?.strip_prefix(' '));
    let (author, time) = (find("author")?.to_owned(), find("author-time")?.parse().ok()?);
    let summary = heads.find_map(|line| line.strip_prefix("summary ")).unwrap_or_default().to_owned();
    Some(Blame { commit: commit.into(), author, time, summary })
}

#[cfg(test)]
mod tests {
    use std::{fs, process::Command};

    use super::*;

    #[test]
    fn the_last_commit_that_changed_a_line_is_told() {
        let folder = tempfile::tempdir().unwrap();
        let at = folder.path().join("a b.txt");
        fs::write(&at, "one\ntwo\n").unwrap();
        assert_eq!(blame(folder.path(), "a b.txt", 1), None);
        let git = |args: &[&str]| {
            let who = ["-c", "user.name=書いた 人", "-c", "user.email=a@example.com", "-c", "commit.gpgsign=false"];
            let done = Command::new("git").arg("-C").arg(folder.path()).args(who).args(args).output().unwrap();
            assert!(done.status.success(), "{done:?}");
        };
        git(&["init", "-q"]);
        git(&["add", "."]);
        git(&["commit", "-qm", "初めの 1 つ\n\n本文"]);
        fs::write(&at, "one\ntwo changed\n").unwrap();
        let Blame { commit, author, time, summary } = blame(folder.path(), "a b.txt", 1).unwrap();
        assert_eq!((commit.len(), author.as_str(), summary.as_str()), (40, "書いた 人", "初めの 1 つ"));
        assert!(time > 1_700_000_000);
        // 直していて、まだコミットしていない行・無い行・git が知らないファイル
        for (path, line) in [("a b.txt", 2), ("a b.txt", 9), ("none", 1)] {
            assert_eq!(blame(folder.path(), path, line), None);
        }
    }
}
