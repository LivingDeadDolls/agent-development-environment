//! 消して失うものが無いか。

use std::{fs, io, os::unix::fs::PermissionsExt, path::Path};

use task::WorktreeError;

use crate::git::{Tree, git, git_bytes};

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
    let marked = git_bytes(tree, &["ls-files", "-v", "--stage", "-z"])?;
    // 大文字の H が、ふつうのファイル。S は skip-worktree、小文字は assume-unchanged
    let hidden = |line: &&[u8]| line.first().is_some_and(|c| *c == b'S' || c.is_ascii_lowercase());
    for line in marked.split(|b| *b == 0).filter(hidden) {
        let Some((fields, path)) = str::from_utf8(line).ok().and_then(|line| line.split_once('\t')) else {
            return Ok(true);
        };
        let [tag, mode, id, "0"] = fields.split(' ').collect::<Vec<_>>()[..] else { return Ok(true) };
        let at = tree.join(path);
        let info = match at.symlink_metadata() {
            // sparse-checkout で置いていないものは、変更も無い
            Err(e) if e.kind() == io::ErrorKind::NotFound && matches!(tag, "S" | "s") => continue,
            Err(e) if matches!(e.kind(), io::ErrorKind::NotFound | io::ErrorKind::NotADirectory) => return Ok(true),
            Err(e) => return Err(e.to_string()),
            Ok(info) => info,
        };
        let same = match mode {
            "100644" | "100755" if info.is_file() => {
                let executable = info.permissions().mode() & 0o100 != 0;
                executable == (mode == "100755") && git(tree, &["hash-object", "--", path])? == id
            }
            "120000" if info.is_symlink() => {
                let target = fs::read_link(at).map_err(|e| e.to_string())?;
                git_bytes(tree, &["cat-file", "blob", id])? == target.as_os_str().as_encoded_bytes()
            }
            // 取得したサブモジュールは別に調べる
            "160000" => info.is_dir(),
            _ => false,
        };
        if !same {
            return Ok(true);
        }
    }
    Ok(false)
}
