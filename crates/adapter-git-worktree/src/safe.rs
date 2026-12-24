//! 消して失うものが無いか。

use std::path::Path;

use task::WorktreeError;

use crate::git::{Tree, git};

/// 失うものがあれば、その理由。`trees` は、登録されている全部。
pub fn to_remove(tree: &Tree, trees: &[Tree]) -> Result<(), WorktreeError> {
    let shown = || tree.path.clone();
    let stuck = |detail| WorktreeError::Stuck { folder: shown(), detail };
    let ask = |args: &[&str]| git(&tree.real, args).map_err(stuck);
    if tree.locked {
        return Err(WorktreeError::Pinned(shown()));
    }
    if !ask(&["status", "--porcelain"])?.is_empty() || hides_changes(&tree.real).map_err(stuck)? {
        return Err(WorktreeError::Changed(shown()));
    }
    // 中に別の worktree（エージェントが作ったものなど）があれば、その変更ごと消えてしまう
    let inside = |other: &&Tree| other.real != tree.real && other.real.starts_with(&tree.real) && other.real.exists();
    if let Some(nested) = trees.iter().find(inside) {
        return Err(WorktreeError::Nested(nested.path.clone()));
    }
    // どのブランチにも無いコミットは、フォルダと一緒に見つからなくなる
    if tree.branch.is_none() && ask(&["for-each-ref", "--contains", "HEAD", "--count=1"])?.is_empty() {
        return Err(WorktreeError::Detached(shown()));
    }
    // 取得したサブモジュールの中には、まだ push していないコミットがあるかもしれない
    let modules = ask(&["rev-parse", "--path-format=absolute", "--git-path", "modules"])?;
    if std::fs::read_dir(modules).is_ok_and(|mut entries| entries.next().is_some()) {
        return Err(WorktreeError::Submodule(shown()));
    }
    Ok(())
}

/// `git update-index` で `git status` から隠したファイル（skip-worktree・assume-unchanged）に、変更があるか。
fn hides_changes(tree: &Path) -> Result<bool, String> {
    let marked = git(tree, &["ls-files", "-v", "-z"])?;
    // 大文字の H が、ふつうのファイル。sparse-checkout で置いていないものは、変更も無い
    let hidden = marked.split_terminator('\0').filter(|l| l.starts_with(|c: char| c == 'S' || c.is_ascii_lowercase()));
    for path in hidden.filter_map(|line| line.get(2..)).filter(|path| tree.join(path).is_file()) {
        let known = git(tree, &["--literal-pathspecs", "ls-files", "--stage", "--", path])?;
        let now = git(tree, &["hash-object", "--", path])?;
        if known.split(' ').nth(1) != Some(&now) {
            return Ok(true);
        }
    }
    Ok(false)
}
