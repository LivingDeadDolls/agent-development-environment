//! worktree を探し、確かめてから消す。

use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};

use task::WorktreeError;

use crate::{
    BRANCH, GitWorktrees, ROOT, branch,
    git::{Tree, git, real, trees},
    listed::{self, ADOPTED},
    safe,
};

/// フォルダを、消す前に隣へ移す。止めている途中のプロセスが書き足しても、半端なものが元の場所に残らない。
pub(crate) fn set_aside(folder: &Path) -> std::io::Result<PathBuf> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis();
    let name = folder.file_name().unwrap_or_default().to_string_lossy();
    let aside = folder.with_file_name(format!(".removing-{now}-{name}"));
    std::fs::rename(folder, &aside).map(|()| aside)
}

/// 中身を消す。時間がかかる（node_modules など）ので、待たない。アプリを終えても続くように、別のプロセスにする。
pub(crate) fn discard(folder: &Path) {
    // 終わりきっていないプロセスが書き足したり、書き込めないフォルダがあったりして、消し残すことがある。
    // 置き場所が空になったら、それも消す
    let script =
        r#"rm -rf "$1" || { sleep 5; chmod -R u+w "$1"; rm -rf "$1"; }; [ "${2%.worktrees}" = "$2" ] || rmdir "$2""#;
    let mut clean = Command::new("/bin/sh");
    clean.args(["-c", script, "sh"]).arg(folder).arg(folder.parent().unwrap_or(folder));
    match clean.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
        Ok(mut cleaning) => drop(std::thread::spawn(move || cleaning.wait())),
        Err(e) => log::error!("could not clean up a worktree: {e}"),
    }
}

/// `tree` の登録の置き場所（`.git/worktrees/<名前>`）。フォルダがもう無くても分かるように、全部から探す。
pub(crate) fn registration(project: &Path, tree: &Tree) -> Option<PathBuf> {
    let all = git(project, &["rev-parse", "--path-format=absolute", "--git-path", "worktrees"]).ok()?;
    let mine = |at: &PathBuf| {
        let link = std::fs::read_to_string(at.join("gitdir")).unwrap_or_default();
        // 相対パスで書く設定もある
        real(&at.join(link.trim_end())) == tree.real.join(".git")
    };
    std::fs::read_dir(all).ok()?.flatten().map(|entry| entry.path()).find(mine)
}

/// 片付けるもの。
pub(crate) struct Found {
    /// 登録。もう手で外されていれば None
    pub tree: Option<Tree>,
    /// フォルダがまだある
    pub here: bool,
}

impl GitWorktrees {
    /// 確かめた `tree` を消す。`named` は、ブランチの名前を付けたフォルダ。`here` は、フォルダがまだあるか。
    pub(crate) fn take_away(project: &Path, tree: &Tree, here: bool, named: &Path) -> Result<(), WorktreeError> {
        let stuck = |detail: String| WorktreeError::Stuck { folder: tree.path.clone(), detail };
        let path = Path::new(&tree.path);
        // 途中で切り替えたブランチと、初めからあったものは、このタスクのために作ったものではない
        let start = registration(project, tree).map(|at| std::fs::read_to_string(at.join(BRANCH)).ok());
        // 前の版で作ったものには、覚え書きが無い。置き場所の名前で見分ける
        let usual = || path.parent().is_some_and(|place| place.to_string_lossy().ends_with(ROOT));
        let keep = start.as_ref().is_none_or(|start| match start.as_deref() {
            Some(start) => matches!(start, "" | ADOPTED),
            None => !usual(),
        });
        let own = tree.branch.as_deref().and_then(|branch| branch.strip_prefix("refs/heads/"));
        let own = own.filter(|branch| !keep && named.file_name().is_some_and(|name| *name == *branch::folder(branch)));
        // 隣に移してから、登録を外す
        let aside = here.then(|| set_aside(path)).transpose().map_err(|e| stuck(e.to_string()))?;
        // 登録は、この 1 件だけを外す（prune は、今見えていないほかの worktree の登録まで消す）
        if let Err(detail) = git(project, &["worktree", "remove", "--", &tree.path]) {
            if let Some(aside) = aside
                && let Err(e) = std::fs::rename(&aside, path)
            {
                log::error!("could not put a worktree back from {}: {e}", aside.display());
            }
            return Err(stuck(detail));
        }
        aside.as_deref().map(discard);
        if let Some(own) = own {
            Self::remove_merged(project, own, start.flatten());
        }
        Ok(())
    }

    /// 登録されている全部と、`folder` のあるものの番号。
    pub(crate) fn find(project: &Path, folder: &Path) -> Result<(Vec<Tree>, Option<usize>), WorktreeError> {
        let stuck = |detail: String| WorktreeError::Stuck { folder: folder.display().to_string(), detail };
        let all = trees(project).map_err(stuck)?;
        let (at, home) = (real(folder), real(project));
        // 本体と、プロジェクト自身のいる worktree は、決して選ばない。残りのうち、いちばん外側がこのタスクのもの
        // （`folder` は worktree の中のフォルダのことがあり、その中に別の worktree があることもある）
        let mine = |tree: &Tree| at.starts_with(&tree.real) && !home.starts_with(&tree.real);
        let mine = (1..all.len()).filter(|&i| mine(&all[i])).min_by_key(|&i| all[i].real.as_os_str().len());
        Ok((all, mine))
    }

    /// `folder` のある worktree。もう無ければ失敗。
    pub(crate) fn here(project: &Path, folder: &Path) -> Result<Tree, WorktreeError> {
        let (all, mine) = Self::find(project, folder)?;
        let tree = mine.and_then(|i| all.into_iter().nth(i)).filter(|tree| tree.real.exists());
        let detail = "not a registered worktree".to_owned();
        tree.ok_or_else(|| WorktreeError::Stuck { folder: folder.display().to_string(), detail })
    }

    /// `folder` のある worktree を見つけ、消してよいかを確かめる。`save` は、`safe::to_remove` と同じ。
    pub(crate) fn look(project: &Path, folder: &Path, save: bool) -> Result<Found, WorktreeError> {
        let shown = || folder.display().to_string();
        let stuck = |detail: String| WorktreeError::Stuck { folder: shown(), detail };
        let (all, mine) = Self::find(project, folder)?;
        let at = real(folder);
        let place = mine.map_or(&at, |i| &all[i].real);
        let here = place.exists();
        if here {
            // 登録が無いのにフォルダがあるなら、何か分からないので触らない
            let i = mine.ok_or_else(|| stuck("not a registered worktree".into()))?;
            safe::to_remove(&all[i], &all, save, &|args| git(&all[i].real, args))?;
        } else if place.ancestors().nth(2).is_some_and(|base| !base.exists()) {
            // 置き場所（<場所>/<リポジトリ>.worktrees/<ブランチ>）の外まで見えないなら、ディスクが外れているだけかもしれない
            return Err(WorktreeError::Away(shown()));
        }
        Ok(Found { tree: mine.and_then(|i| all.into_iter().nth(i)), here })
    }

    /// `branch` を、取り込み済みか、起点（`start`）から進んでいなければ消す。`git branch -d` に任せると、push しただけで
    /// 取り込み済みとみなす。
    pub(crate) fn remove_merged(project: &Path, branch: &str, start: Option<String>) {
        let tip = format!("refs/heads/{branch}");
        let within = |into: String| git(project, &["merge-base", "--is-ancestor", &tip, &into]).is_ok();
        if listed::targets(project).into_iter().chain(start).any(within) {
            let _ = git(project, &["branch", "-D", "--", branch]);
        }
    }

    /// `tree` の覚え書き。
    pub(crate) fn note(project: &Path, tree: &Tree) -> Option<String> {
        std::fs::read_to_string(registration(project, tree)?.join(BRANCH)).ok()
    }
}
