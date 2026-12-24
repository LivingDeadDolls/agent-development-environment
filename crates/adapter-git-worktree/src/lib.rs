//! タスクごとの作業フォルダを、git の worktree で用意する。

mod git;
mod include;
mod safe;

use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{Mutex, PoisonError},
    time::{SystemTime, UNIX_EPOCH},
};

use git::{Tree, default_branch, exists, fetch, git, git_offline, real, remote, trees};
use task::{Base, Branch, Made, WorktreeError, Worktrees};

/// 置き場所の名前の終わり。`<リポジトリ>.worktrees`
const ROOT: &str = ".worktrees";

#[derive(Default)]
pub struct GitWorktrees {
    /// 同時に作ると、同じ名前を選んでしまう
    turn: Mutex<()>,
}

/// ブランチの名前に使える部分だけを残す。日本語だけの題名などで空になったら task。
fn slug(text: &str) -> String {
    let words = |part: &str| {
        let words = part.split(|c: char| !c.is_ascii_alphanumeric()).filter(|word| !word.is_empty());
        words.collect::<Vec<_>>().join("-").to_lowercase()
    };
    let parts: Vec<_> = text.split('/').map(words).filter(|part| !part.is_empty()).collect();
    let short: String = parts.join("/").chars().take(40).collect();
    let short = short.trim_end_matches(['-', '/']);
    if short.is_empty() { "task".into() } else { short.into() }
}

/// ブランチのためのフォルダの名前。
fn folder_name(branch: &str) -> String {
    branch.replace('/', "-")
}

/// `name`、`name-2`、`name-3`… のうち、最初の空いているもの。
fn free(name: &str, taken: impl Fn(&str) -> bool) -> String {
    let names = std::iter::once(name.to_owned()).chain((2..).map(|n| format!("{name}-{n}")));
    names.into_iter().find(|name| !taken(name)).unwrap_or_default()
}

/// `fix/login` に対する `fix` が、もうブランチとしてあるか。あると、その下には作れない。
/// `Fix/…` があるときも避ける。ディスクでは同じフォルダに入り、git が片付けるときに、片方が消える。
fn blocked(project: &Path, branch: &str) -> bool {
    let above = Path::new(branch).ancestors().skip(1).filter(|above| !above.as_os_str().is_empty());
    let all = git(project, &["for-each-ref", "--format=%(refname)", "refs/heads"]).unwrap_or_default();
    above.into_iter().any(|above| {
        let above = format!("refs/heads/{}", above.display());
        let under = format!("{above}/");
        let differs = |start: &str| start != under && start.eq_ignore_ascii_case(&under);
        exists(project, &above) || all.lines().any(|name| name.get(..under.len()).is_some_and(differs))
    })
}

/// 開発の道具を入れていない Mac で git を呼ぶと、入れるかを聞く画面が出る。要らないときは呼ばない。
fn in_repository(folder: &Path) -> bool {
    folder.ancestors().any(|folder| folder.join(".git").exists())
}

/// もうあるブランチか。origin にだけあるものも数える（同じ名前で作ると、push できない）。
/// macOS のディスクは大文字と小文字を区別しないので、`PROJ-1` と `proj-1` も同じとみなす。
fn taken(project: &Path, branch: &str) -> bool {
    let [here, under, there] = [format!("refs/heads/{branch}"), format!("refs/heads/{branch}/**"), remote(branch)];
    let found = git(project, &["for-each-ref", "--ignore-case", "--count=1", &here, &under, &there]);
    found.is_ok_and(|found| !found.is_empty()) || blocked(project, branch)
}

/// 中身を消す。時間がかかる（node_modules など）ので、待たない。アプリを終えても続くように、別のプロセスにする。
fn discard(folder: &Path) {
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

/// 片付けるもの。
struct Found {
    /// 登録。もう手で外されていれば None
    tree: Option<Tree>,
    /// フォルダがまだある
    here: bool,
}

impl GitWorktrees {
    /// `folder` のある worktree を見つけ、消してよいかを確かめる。
    fn look(project: &Path, folder: &Path) -> Result<Found, WorktreeError> {
        let shown = || folder.display().to_string();
        let stuck = |detail: String| WorktreeError::Stuck { folder: shown(), detail };
        let all = trees(project).map_err(stuck)?;
        let (at, home) = (real(folder), real(project));
        // 本体と、プロジェクト自身のいる worktree は、決して選ばない。残りのうち、いちばん外側がこのタスクのもの
        // （`folder` は worktree の中のフォルダのことがあり、その中に別の worktree があることもある）
        let mine = |tree: &Tree| at.starts_with(&tree.real) && !home.starts_with(&tree.real);
        let mine = (1..all.len()).filter(|&i| mine(&all[i])).min_by_key(|&i| all[i].real.as_os_str().len());
        let place = mine.map_or(&at, |i| &all[i].real);
        let here = place.exists();
        if here {
            // 登録が無いのにフォルダがあるなら、何か分からないので触らない
            let i = mine.ok_or_else(|| stuck("not a registered worktree".into()))?;
            safe::to_remove(&all[i], &all)?;
        } else if place.ancestors().nth(2).is_some_and(|base| !base.exists()) {
            // 置き場所（<場所>/<リポジトリ>.worktrees/<ブランチ>）の外まで見えないなら、ディスクが外れているだけかもしれない
            return Err(WorktreeError::Away(shown()));
        }
        Ok(Found { tree: mine.and_then(|i| all.into_iter().nth(i)), here })
    }

    /// 付けたブランチを、取り込み済みなら消す。`git branch -d` に任せると、push しただけで取り込み済みとみなす。
    fn remove_merged(project: &Path, tree: &Tree) {
        let Some(branch) = tree.branch.as_deref().and_then(|branch| branch.strip_prefix("refs/heads/")) else { return };
        // 途中で切り替えたブランチは、このタスクのために作ったものではない
        if tree.real.file_name().is_none_or(|name| name.to_string_lossy() != folder_name(branch)) {
            return;
        }
        let into = ["HEAD".to_owned()].into_iter().chain(default_branch(project).map(|branch| remote(&branch)));
        let merged = |into: String| {
            git(project, &["merge-base", "--is-ancestor", &format!("refs/heads/{branch}"), &into]).is_ok()
        };
        if into.into_iter().any(merged) {
            let _ = git(project, &["branch", "-D", "--", branch]);
        }
    }
}

impl Worktrees for GitWorktrees {
    fn available(&self, project: &Path) -> bool {
        in_repository(project)
            // 管理していないフォルダ（無視されているものなど）は、worktree には無い
            && git_offline(project, &["rev-parse", "--verify", "--quiet", "HEAD:./"]).is_ok()
    }

    fn branch(&self, folder: &Path) -> Option<String> {
        in_repository(folder).then(|| git_offline(folder, &["symbolic-ref", "--quiet", "--short", "HEAD"]).ok())?
    }

    fn base(&self, project: &Path) -> Result<Base, WorktreeError> {
        if !self.available(project) {
            return Err(WorktreeError::Unavailable);
        }
        let branch = default_branch(project);
        let stale = branch.as_deref().is_some_and(|branch| !fetch(project, branch));
        let from = branch.map_or("HEAD".into(), |branch| remote(&branch));
        let commit = git(project, &["rev-parse", "--verify", &format!("{from}^{{commit}}")]);
        Ok(Base { commit: commit.map_err(WorktreeError::Failed)?, stale })
    }

    fn create(&self, project: &Path, base: &Base, branch: Branch) -> Result<Made, WorktreeError> {
        let ask = |args: &[&str]| git(project, args).map_err(WorktreeError::Failed);
        let top = PathBuf::from(ask(&["rev-parse", "--show-toplevel"])?);
        // プロジェクトがリポジトリの中のフォルダなら、worktree でも同じ所で作業する
        let inside = ask(&["rev-parse", "--show-prefix"])?;
        let root = top.with_file_name(format!("{}{ROOT}", top.file_name().unwrap_or_default().to_string_lossy()));
        let used = |name: &str| root.join(name).exists();
        let turn = self.turn.lock().unwrap_or_else(PoisonError::into_inner);
        let (branch, name) = match branch {
            Branch::Exact(branch) => {
                let valid = git(project, &["check-ref-format", &format!("refs/heads/{branch}")]).is_ok();
                if !valid || branch.starts_with('-') {
                    return Err(WorktreeError::BranchName(branch.into()));
                }
                if taken(project, branch) {
                    return Err(WorktreeError::BranchTaken(branch.into()));
                }
                (branch.to_owned(), free(&folder_name(branch), used))
            }
            Branch::Near(text) => {
                let near = slug(text);
                let near = if blocked(project, &near) { folder_name(&near) } else { near };
                let branch = free(&near, |name| taken(project, name) || used(&folder_name(name)));
                let name = folder_name(&branch);
                (branch, name)
            }
        };
        let folder = root.join(name);
        let shown = folder.display().to_string();
        // 名前がぶつかったら、ここで終える。下の後始末は、今作ったブランチだけを消す
        ask(&["branch", "--no-track", "--", &branch, &base.commit])?;
        let made = ask(&["worktree", "add", "--quiet", &shown, &branch]).and_then(|_| {
            // origin にまだ入っていないフォルダは、worktree には無い
            let place = folder.join(inside).canonicalize();
            place.map_err(|_| WorktreeError::NotCommitted(project.display().to_string()))
        });
        let place = made.inspect_err(|_| {
            // 作りかけを残さない。どちらも、上で今作ったもの
            let _ = git(project, &["worktree", "remove", "--force", &shown]);
            let _ = git(project, &["branch", "-D", "--", &branch]);
            let _ = std::fs::remove_dir(&root);
        })?;
        // 名前は決まったので、写すのに時間がかかっても、ほかのものを待たせない
        drop(turn);
        Ok(Made { folder: place.display().to_string(), incomplete: !include::copy(&top, &folder) })
    }

    fn check(&self, project: &Path, folder: &Path) -> Result<(), WorktreeError> {
        Self::look(project, folder).map(drop)
    }

    fn remove(&self, project: &Path, folder: &Path) -> Result<(), WorktreeError> {
        let Found { tree: Some(tree), here } = Self::look(project, folder)? else { return Ok(()) };
        let stuck = |detail: String| WorktreeError::Stuck { folder: tree.path.clone(), detail };
        let path = Path::new(&tree.path);
        // 隣に移してから、登録を外す。止めている途中のプロセスが書き足しても、半端なものが元の場所に残らない
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let aside = path.with_file_name(format!(".removing-{now}-{name}"));
        if here {
            std::fs::rename(path, &aside).map_err(|e| stuck(e.to_string()))?;
        }
        // 登録は、この 1 件だけを外す（prune は、今見えていないほかの worktree の登録まで消す）
        if let Err(detail) = git(project, &["worktree", "remove", "--", &tree.path]) {
            if here && let Err(e) = std::fs::rename(&aside, path) {
                log::error!("could not put a worktree back from {}: {e}", aside.display());
            }
            return Err(stuck(detail));
        }
        if here {
            discard(&aside);
        }
        Self::remove_merged(project, &tree);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
