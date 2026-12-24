//! 新しい worktree に、git が無視しているファイル（.env など）を写す。何を写すかは、リポジトリの `.worktreeinclude` に書いてある。
//! 書き方は `.gitignore` と同じで、当たったもののうち、git が無視しているものだけを写す（Claude Code などと共通の決まり）。

use std::{collections::HashSet, io, path::Path};

use crate::git::git;

const FILE: &str = ".worktreeinclude";

/// 写すもの（`top` からのパス）。書いていなければ、空。
fn listed(top: &Path) -> Result<Vec<String>, String> {
    let file = top.join(FILE);
    if !file.is_file() {
        return Ok(vec![]);
    }
    let text = std::fs::read_to_string(&file).map_err(|e| e.to_string())?;
    let list = |how: &[&str]| -> Result<Vec<String>, String> {
        let found = git(top, &[&["ls-files", "-z", "--others", "--ignored"], how].concat())?;
        Ok(found.split_terminator('\0').map(str::to_owned).collect())
    };
    let matching = list(&[&format!("--exclude-from={}", file.display())])?;
    // git が無視しているもの。丸ごと無視されているフォルダは、中を並べずに「名前/」の 1 つになる
    let ignored = list(&["--exclude-standard", "--directory"])?;
    let folders = ignored.iter().filter(|path| path.ends_with('/'));
    // shortcut: 名前を * で書いたフォルダ（`secret*/`）は、中を写さない。困ったら、git に当たるかを聞く
    let named = |folder: &str| {
        let name = folder.trim_end_matches('/').rsplit('/').next();
        text.lines().any(|line| line.trim().split('/').any(|part| Some(part) == name))
    };
    // node_modules などの中にある .env まで写すと、入れていないものが入っているように見える。フォルダの名前が書いてあるときだけ、中を写す
    let folders: Vec<_> = folders.filter(|folder| named(folder)).collect();
    let ignored: HashSet<_> = ignored.iter().collect();
    let wanted = |path: &String| ignored.contains(path) || folders.iter().any(|folder| path.starts_with(*folder));
    // 「/」で終わるものは、中にある別のリポジトリ
    Ok(matching.into_iter().filter(|path| !path.ends_with('/') && wanted(path)).collect())
}

fn copy_one(from: &Path, to: &Path, tree: &Path) -> io::Result<()> {
    // 起点のコミットに同じ名前のものがあれば、そちらを使う
    if to.symlink_metadata().is_ok() {
        return Ok(());
    }
    let parent = to.parent().unwrap_or(tree);
    std::fs::create_dir_all(parent)?;
    // 起点のコミットでは、フォルダが外へのリンクになっていることがある
    if !parent.canonicalize()?.starts_with(tree) {
        return Err(io::Error::other("outside of the worktree"));
    }
    if from.is_symlink() {
        return std::os::unix::fs::symlink(std::fs::read_link(from)?, to);
    }
    // macOS では、中身を分け合う写し（APFS のクローン）になる
    std::fs::copy(from, to).map(drop)
}

/// `top`（元のリポジトリ）から `tree`（新しい worktree）に写す。写せないものがあっても続け、全部写せたら true。
pub fn copy(top: &Path, tree: &Path) -> bool {
    let copied = listed(top).and_then(|paths| {
        let tree = tree.canonicalize().map_err(|e| e.to_string())?;
        let copy = |path: &String| {
            let done = copy_one(&top.join(path), &tree.join(path), &tree);
            done.inspect_err(|e| log::warn!("could not copy {path} to a worktree: {e}")).is_ok()
        };
        // 途中で失敗しても、残りを写す
        Ok(paths.iter().filter(|path| !copy(path)).count() == 0)
    });
    copied.inspect_err(|e| log::warn!("could not read {FILE}: {e}")).unwrap_or(false)
}
