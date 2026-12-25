//! 今ある worktree を並べ、いらないものを見分ける。

use std::{
    path::Path,
    process::{Command, Stdio},
    thread,
    time::UNIX_EPOCH,
};

use git_command::Look;
use task::{Listed, WorktreeError};

use crate::{
    BRANCH,
    git::{Tree, default_branch, exists, git, git_until, real, tracked, trees},
    registration,
    safe::{self, Ask},
};

/// 同時に調べる数。1 つごとに `git status` を動かす。
const AT_ONCE: usize = 4;

/// 本体と、プロジェクト自身のいるもの、フォルダがもう無いものは除く。
pub fn all(project: &Path) -> Result<Vec<Listed>, WorktreeError> {
    let trees = trees(project).map_err(WorktreeError::Failed)?;
    let home = real(project);
    let mine: Vec<_> = trees.iter().skip(1).filter(|t| !home.starts_with(&t.real) && t.real.exists()).collect();
    let into = targets(project);
    let mut found = vec![];
    for some in mine.chunks(AT_ONCE) {
        thread::scope(|scope| {
            let looking: Vec<_> = some.iter().map(|tree| scope.spawn(|| one(project, tree, &trees, &into))).collect();
            found.extend(looking.into_iter().filter_map(|one| one.join().ok()));
        });
    }
    Ok(found)
}

fn one(project: &Path, tree: &Tree, all: &[Tree], into: &[String]) -> Listed {
    let at = registration(project, tree);
    let note = at.as_ref().and_then(|at| std::fs::read_to_string(at.join(BRANCH)).ok());
    // 最後に、コミットかブランチの切り替えをしたとき
    let moved = at.and_then(|at| at.join("logs/HEAD").metadata().ok()?.modified().ok());
    let used = moved.and_then(|moved| moved.duration_since(UNIX_EPOCH).ok()).map_or(0, |since| since.as_secs());
    // 見ているだけなので、リポジトリの設定に書かれたプログラムを動かさない
    let look = Look::at(&tree.real);
    let ask = |args: &[&str]| look.text(args);
    let head = ask(&["rev-parse", "--verify", "--quiet", "HEAD"]).ok();
    let check = |save| safe::to_remove(tree, all, save, &ask);
    let problem = check(false).err();
    Listed {
        folder: tree.path.clone(),
        branch: tree.branch.as_deref().and_then(|branch| branch.strip_prefix("refs/heads/")).map(str::to_owned),
        made: note.is_some_and(|note| note != ADOPTED),
        merged: head.is_some_and(|head| into.iter().any(|into| merged(&ask, &head, into))),
        used,
        saveable: problem.is_some() && check(true).is_ok(),
        problem,
    }
}

/// フォルダの大きさ（バイト）。APFS の写しは、元のものと分け合っている分も数える。
pub fn size(folder: &Path) -> Option<u64> {
    let said = Command::new("/usr/bin/du").arg("-sk").arg(folder).stderr(Stdio::null()).output().ok()?.stdout;
    // 読めないものがあっても、読めた分は分かる
    String::from_utf8_lossy(&said).split_whitespace().next()?.parse::<u64>().ok().map(|kilobytes| kilobytes * 1024)
}

/// 覚え書き（`BRANCH`）に、起点のコミットの代わりに書く。初めからあった worktree。
pub const ADOPTED: &str = "adopted";

/// 取り込み先とみなすもの。本体の今のブランチ（どのブランチにもいなければ、無い。試しに取り出しただけのことがある）と、
/// origin の既定のブランチ。
pub fn targets(project: &Path) -> Vec<String> {
    let now = git(project, &["symbolic-ref", "--quiet", "HEAD"]).ok();
    let origin = default_branch(project).map(|branch| tracked("origin", &branch));
    now.into_iter().chain(origin).collect()
}

/// `commit` までの変更が、`into` に入っているか。1 つにまとめて取り込まれたもの（squash）も数える。
/// 変更の中身で見分けるので、空白だけの違いは見落とす。ブランチを消してよいかには使わない。
fn merged(ask: Ask, commit: &str, into: &str) -> bool {
    if ask(&["merge-base", "--is-ancestor", commit, into]).is_ok() {
        return true;
    }
    // 分かれた所からの変更を 1 つにまとめたコミットを作り（どこからも指さない）、同じ変更が取り込み先にあるかを聞く
    let squashed = || {
        let base = ask(&["merge-base", commit, into]).ok()?;
        let who = ["-c", "user.name=-", "-c", "user.email=-", "-c", "commit.gpgsign=false"];
        let make = ["commit-tree", &format!("{commit}^{{tree}}"), "-p", &base, "-m", "-"];
        let one = ask(&[&who[..], &make].concat()).ok()?;
        ask(&["cherry", into, &one]).ok()
    };
    squashed().is_some_and(|said| said.starts_with('-'))
}

/// 消すと失うものを、後で取り出せる所に移す。コミットしていない変更は `git stash`、どのブランチにも無いコミットは、新しいブランチ。
pub fn save(tree: &Tree) -> Result<(), WorktreeError> {
    let stuck = |detail| WorktreeError::Stuck { folder: tree.path.clone(), detail };
    let ask = |args: &[&str]| git(&tree.real, args).map_err(stuck);
    let name = tree.real.file_name().unwrap_or_default().to_string_lossy();
    if tree.branch.is_none() && ask(&["for-each-ref", "--contains", "HEAD", "--count=1"])?.is_empty() {
        let free = (1..).map(|n| if n == 1 { format!("kept/{name}") } else { format!("kept/{name}-{n}") });
        let free = free.into_iter().find(|name| !exists(&tree.real, &format!("refs/heads/{name}")));
        ask(&["branch", "--no-track", "--", &free.unwrap_or_default(), "HEAD"])?;
    }
    if !ask(&["status", "--porcelain"])?.is_empty() {
        let stash = ["stash", "push", "--include-untracked", "--message", &format!("{name} (worktree)")];
        git_until(&tree.real, &stash, &std::sync::atomic::AtomicBool::new(false), None, |_| {}).map_err(stuck)?;
    }
    Ok(())
}
