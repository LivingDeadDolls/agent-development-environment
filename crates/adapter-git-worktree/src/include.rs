//! 新しい worktree に、git が無視しているファイル（.env など）を写す。何を写すかは、リポジトリの `.worktreeinclude` に書いてある。
//! 書き方は `.gitignore` と同じで、当たったもののうち、git が無視しているものだけを写す（Claude Code などと共通の決まり）。

use std::{collections::HashSet, io, path::Path, sync::atomic::AtomicBool};

use crate::git::{git, stopped};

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

/// 写したら true。
fn copy_one(from: &Path, to: &Path, tree: &Path) -> io::Result<bool> {
    // 起点のコミットに同じ名前のものがあれば、そちらを使う
    if to.symlink_metadata().is_ok() {
        return Ok(false);
    }
    let parent = to.parent().unwrap_or(tree);
    std::fs::create_dir_all(parent)?;
    // 起点のコミットでは、フォルダが外へのリンクになっていることがある
    if !parent.canonicalize()?.starts_with(tree) {
        return Err(io::Error::other("outside of the worktree"));
    }
    if from.is_symlink() {
        return std::os::unix::fs::symlink(std::fs::read_link(from)?, to).map(|()| true);
    }
    // macOS では、中身を分け合う写し（APFS のクローン）になる
    std::fs::copy(from, to).map(|_| true)
}

/// `top`（元のリポジトリ）から `tree`（新しい worktree）に写す。写せないものがあっても続け、全部写せたら true。`stop` が立ったら、途中でやめる。
pub fn copy(top: &Path, tree: &Path, stop: &AtomicBool) -> bool {
    let copied = listed(top).and_then(|paths| {
        let tree = tree.canonicalize().map_err(|e| e.to_string())?;
        let mut copied = HashSet::new();
        let mut complete = true;
        // 途中で失敗しても、残りを写す
        for path in paths.into_iter().take_while(|_| !stopped(stop)) {
            match copy_one(&top.join(&path), &tree.join(&path), &tree) {
                Ok(true) => drop(copied.insert(path)),
                Ok(false) => {}
                Err(e) => {
                    log::warn!("could not copy {path} to a worktree: {e}");
                    complete = false;
                }
            }
        }
        // 無視の決まりが起点のコミットに無いと、写した秘密のものが、コミットに混ざる
        // 取り除いた .gitignore が隠していたものが見えてくるので、無くなるまで聞く
        while !copied.is_empty() {
            let shown = git(&tree, &["ls-files", "-z", "--others", "--exclude-standard"])?;
            let shown: Vec<_> = shown.split_terminator('\0').filter(|path| copied.remove(*path)).collect();
            let Some(first) = shown.first() else { break };
            log::warn!("did not keep {} files ({first}, …) in a worktree: git does not ignore them there", shown.len());
            complete = false;
            for path in shown {
                let at = tree.join(path);
                if let Err(e) = std::fs::remove_file(&at) {
                    log::warn!("could not remove {path} from a worktree: {e}");
                }
                // 空になったフォルダも残さない（空でなければ、消えずに止まる）
                let _ = at.ancestors().skip(1).try_for_each(std::fs::remove_dir);
            }
        }
        Ok(complete)
    });
    copied.inspect_err(|e| log::warn!("could not read {FILE}: {e}")).unwrap_or(false)
}
