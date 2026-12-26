//! タスクごとの作業フォルダを、git の worktree で用意する。

mod ahead;
mod branch;
mod git;
mod include;
mod safe;
mod scripts;
mod shelf;
mod source;

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{Mutex, MutexGuard, PoisonError, TryLockError, atomic::AtomicBool},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

pub use scripts::{CLEANUP, SETUP, Script, Scripts, Setup};
pub use source::{CloneError, clone, init, name_of, repositories};

use ahead::Ahead;
use branch::Target;
use git::{
    LOOK, Tree, default_branch, exists, fetch, fetch_all, git, git_offline, git_until, parallel, real, split, stopped,
    tracked, trees,
};
use task::{Base, Branch, Known, Made, Names, Place, WorktreeError, Worktrees};

/// 置き場所の名前の終わり。`<リポジトリ>.worktrees`
const ROOT: &str = ".worktrees";
/// 登録の置き場所に置く、ブランチの覚え書き。作ったものなら、起点のコミットとブランチの名前を 1 行ずつ。初めからあったものなら、空。
/// 前の版で作ったものには、名前が無い（フォルダが、ブランチの名前のとおり）。
const BRANCH: &str = "task-branch";

/// これより前に取ったものは、最新とみなさず、取り直す。
const FRESH: Duration = Duration::from_secs(60);

/// プロジェクトのフォルダ → worktree を置くと決めてある場所。
type Chosen = Box<dyn Fn(&Path) -> Option<PathBuf> + Send + Sync>;

#[derive(Default)]
pub struct GitWorktrees {
    chosen: Option<Chosen>,
    /// 同時に作ると、同じ名前を選んでしまう
    turn: Mutex<()>,
    /// 同時に取りに行くと、片方が失敗する
    fetching: Mutex<()>,
    /// 最新のものを取れたとき。プロジェクトのフォルダと、手元での名前（全部を取ったなら空）ごと
    fetched: Mutex<HashMap<(PathBuf, String), Instant>>,
    ahead: Ahead,
}

/// 順番を待つ。やめさせられたら None。
fn wait_for<'a, T>(turn: &'a Mutex<T>, stop: &AtomicBool) -> Option<MutexGuard<'a, T>> {
    loop {
        match turn.try_lock() {
            Ok(turn) => return Some(turn),
            Err(TryLockError::Poisoned(e)) => return Some(e.into_inner()),
            Err(TryLockError::WouldBlock) if stopped(stop) => return None,
            Err(TryLockError::WouldBlock) => std::thread::sleep(LOOK),
        }
    }
}

/// フォルダを、消す前に隣へ移す。止めている途中のプロセスが書き足しても、半端なものが元の場所に残らない。
fn set_aside(folder: &Path) -> std::io::Result<PathBuf> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis();
    let name = folder.file_name().unwrap_or_default().to_string_lossy();
    let aside = folder.with_file_name(format!(".removing-{now}-{name}"));
    std::fs::rename(folder, &aside).map(|()| aside)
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

/// `tree` の登録の置き場所（`.git/worktrees/<名前>`）。フォルダがもう無くても分かるように、全部から探す。
fn registration(project: &Path, tree: &Tree) -> Option<PathBuf> {
    let all = git(project, &["rev-parse", "--path-format=absolute", "--git-path", "worktrees"]).ok()?;
    let mine = |at: &PathBuf| {
        let link = std::fs::read_to_string(at.join("gitdir")).unwrap_or_default();
        // 相対パスで書く設定もある
        real(&at.join(link.trim_end())) == tree.real.join(".git")
    };
    std::fs::read_dir(all).ok()?.flatten().map(|entry| entry.path()).find(mine)
}

/// 用意してあったものを、ブランチ `branch` の worktree にする。`git worktree add` と同じになるように、フックも動かす。
/// やめさせられたら false。
fn adopt(folder: &Path, branch: &str, stop: &AtomicBool) -> Result<bool, String> {
    let name = format!("refs/heads/{branch}");
    let commit = git(folder, &["rev-parse", &format!("{name}^{{commit}}")])?;
    if !ahead::settle(folder, &commit, stop)? {
        return Ok(false);
    }
    git(folder, &["symbolic-ref", "HEAD", &name])?;
    let hook = ["hook", "run", "--ignore-missing", "post-checkout", "--", &"0".repeat(commit.len()), &commit, "1"];
    git_until(folder, &hook, stop, None, |_| {})
}

/// 片付けるもの。
struct Found {
    /// 登録。もう手で外されていれば None
    tree: Option<Tree>,
    /// フォルダがまだある
    here: bool,
}

impl GitWorktrees {
    /// `chosen` は、プロジェクトのフォルダから、worktree を置く場所を引くもの。無ければ、リポジトリの隣に置く。
    pub fn new(chosen: impl Fn(&Path) -> Option<PathBuf> + Send + Sync + 'static) -> Self {
        Self { chosen: Some(Box::new(chosen)), ..Self::default() }
    }

    /// 取れたら、始めたときを覚える。`name` は、手元での名前。
    fn fetched(&self, project: &Path, name: &str, start: Instant, done: bool) -> bool {
        if done {
            let mut all = self.fetched.lock().unwrap_or_else(PoisonError::into_inner);
            all.insert((project.into(), name.into()), start);
        }
        done
    }

    /// 取ったばかりか。
    fn is_fresh(&self, project: &Path, name: &str) -> bool {
        let all = self.fetched.lock().unwrap_or_else(PoisonError::into_inner);
        let recent = |name: &str| all.get(&(project.into(), name.into())).is_some_and(|at| at.elapsed() < FRESH);
        recent(name) || recent("")
    }

    /// リポジトリの一番上のフォルダと、worktree を置くフォルダ。決めてある場所には、いくつものリポジトリのものが
    /// 入るので、リポジトリの名前のフォルダで分ける。
    fn places(&self, project: &Path) -> Result<[PathBuf; 2], WorktreeError> {
        let top = PathBuf::from(git(project, &["rev-parse", "--show-toplevel"]).map_err(WorktreeError::Failed)?);
        let name = top.file_name().unwrap_or_default().to_string_lossy();
        let root = match self.chosen.as_ref().and_then(|chosen| chosen(project)) {
            Some(place) => place.join(&*name),
            None => top.with_file_name(format!("{name}{ROOT}")),
        };
        Ok([top, root])
    }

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

    /// `branch` を、取り込み済みか、起点（`start`）から進んでいなければ消す。`git branch -d` に任せると、push しただけで
    /// 取り込み済みとみなす。
    fn remove_merged(project: &Path, branch: &str, start: Option<String>) {
        let into = default_branch(project).map(|branch| tracked("origin", &branch));
        let merged = |into: String| {
            git(project, &["merge-base", "--is-ancestor", &format!("refs/heads/{branch}"), &into]).is_ok()
        };
        if ["HEAD".to_owned()].into_iter().chain(into).chain(start).any(merged) {
            let _ = git(project, &["branch", "-D", "--", branch]);
        }
    }
}

impl Worktrees for GitWorktrees {
    fn available(&self, project: &Path) -> bool {
        // 開発の道具を入れていない Mac で git を呼ぶと、入れるかを聞く画面が出る。要らないときは呼ばない
        project.ancestors().any(|folder| folder.join(".git").exists())
            // 管理していないフォルダ（無視されているものなど）は、worktree には無い
            && git_offline(project, &["rev-parse", "--verify", "--quiet", "HEAD:./"]).is_ok()
    }

    fn branches(&self, project: &Path) -> Result<Vec<Known>, WorktreeError> {
        if !self.available(project) {
            return Err(WorktreeError::Unavailable);
        }
        branch::all(project).map_err(WorktreeError::Failed)
    }

    fn default_base(&self, project: &Path) -> Option<String> {
        if !self.available(project) {
            return None;
        }
        let here = || git(project, &["symbolic-ref", "--quiet", "--short", "HEAD"]).ok();
        default_branch(project).map(|branch| format!("origin/{branch}")).or_else(here)
    }

    fn refresh(&self, project: &Path) -> bool {
        let on = AtomicBool::new(false);
        let _turn = wait_for(&self.fetching, &on);
        self.fetched(project, "", Instant::now(), fetch_all(project, &on))
    }

    fn prepare(&self, project: &Path, from: &str) -> Result<(), WorktreeError> {
        let base = self.base(project, from, &AtomicBool::new(false))?;
        let [top, root] = self.places(project)?;
        self.ahead.prepare(&top, &root, &base)
    }

    fn end(&self) {
        self.ahead.end();
    }

    fn check_place(&self, project: &Path, place: &Place) -> Result<(), WorktreeError> {
        let (branch, base, folder) = match place {
            Place::Project => return Ok(()),
            Place::New { branch, base, folder } => (branch.trim(), base.trim(), folder.trim()),
            Place::Existing { branch, folder } => ("", branch.trim(), folder.trim()),
        };
        if !self.available(project) {
            return Err(WorktreeError::Unavailable);
        }
        if !folder.is_empty() {
            let [_, root] = self.places(project)?;
            branch::check_folder(folder, |name| root.join(name).exists())?;
        }
        if !branch.is_empty() {
            branch::check_new(project, branch)?;
        }
        if let Place::Existing { .. } = place {
            return branch::existing(project, base).map(drop);
        }
        // リモートのものは、まだ取っていないだけかもしれない
        let known = base.is_empty() || branch::commit(project, base).is_some() || split(project, base).is_some();
        if known { Ok(()) } else { Err(WorktreeError::UnknownBase(base.into())) }
    }

    fn base(&self, project: &Path, from: &str, stop: &AtomicBool) -> Result<Base, WorktreeError> {
        if !self.available(project) {
            return Err(WorktreeError::Unavailable);
        }
        let unknown = || WorktreeError::UnknownBase(from.into());
        // 同じ名前のタグより、ブランチを先に見る
        let local = Some(format!("refs/heads/{from}")).filter(|local| exists(project, local));
        let remote = match from {
            "" => default_branch(project).map(|branch| ("origin".to_owned(), branch)),
            from => split(project, from).filter(|_| local.is_none()),
        };
        let Some((remote, branch)) = remote else {
            let from = if from.is_empty() { "HEAD" } else { local.as_deref().unwrap_or(from) };
            return Ok(Base { commit: branch::commit(project, from).ok_or_else(unknown)?, stale: false });
        };
        let turn = wait_for(&self.fetching, stop).ok_or(WorktreeError::Stopped)?;
        let name = tracked(&remote, &branch);
        let latest = self.is_fresh(project, &name)
            || self.fetched(project, &name, Instant::now(), fetch(project, &remote, &branch, stop));
        drop(turn);
        if stopped(stop) {
            return Err(WorktreeError::Stopped);
        }
        let commit = branch::commit(project, &name).ok_or_else(unknown)?;
        Ok(Base { commit, stale: !latest })
    }

    fn usable(&self, project: &Path, names: Names) -> Result<Names, WorktreeError> {
        let [_, root] = self.places(project)?;
        Ok(branch::usable(project, &names, |name| root.join(name).exists()))
    }

    fn create(
        &self,
        project: &Path,
        base: &Base,
        branch: Branch,
        name: &str,
        stop: &AtomicBool,
    ) -> Result<Made, WorktreeError> {
        let ask = |args: &[&str]| git(project, args).map_err(WorktreeError::Failed);
        let [top, root] = self.places(project)?;
        // プロジェクトがリポジトリの中のフォルダなら、worktree でも同じ所で作業する
        let inside = ask(&["rev-parse", "--show-prefix"])?;
        let used = |name: &str| root.join(name).exists();
        let turn = wait_for(&self.turn, stop).ok_or(WorktreeError::Stopped)?;
        let Target { branch, folder, make } = Target::choose(project, base, branch, name, &used)?;
        let failed = |e: std::io::Error| WorktreeError::Place(root.display().to_string(), e.to_string());
        // `..` を残すと、git の登録と違う書き方になる
        let root = std::fs::create_dir_all(&root).and_then(|()| root.canonicalize()).map_err(failed)?;
        let folder = root.join(folder);
        let shown = folder.display().to_string();
        let failed = |e: std::io::Error| WorktreeError::Failed(e.to_string());
        // 場所を取っておく。もうあれば、ここで終える。下の後始末は、今作ったものだけを消す
        std::fs::create_dir(&folder).map_err(failed)?;
        let branched = make.as_ref().map(|make| ask(&make.iter().map(String::as_str).collect::<Vec<_>>()));
        let new = matches!(branched, Some(Ok(_)));
        // 名前と場所は決まったので、ファイルを取り出すのに時間がかかっても、ほかのものを待たせない
        drop(turn);
        let fill = || {
            branched.transpose()?;
            let added = if self.ahead.take(&top, &folder, stop) {
                adopt(&folder, &branch, stop)
            } else if stopped(stop) {
                Ok(false)
            } else {
                let add = [&parallel(project)[..], &["worktree", "add", "--quiet", &shown, &branch]].concat();
                git_until(project, &add, stop, None, |_| {})
            };
            if !added.map_err(WorktreeError::Failed)? {
                return Err(WorktreeError::Stopped);
            }
            let note = git(&folder, &["rev-parse", "--path-format=absolute", "--git-path", BRANCH]);
            let start = if new { format!("{}\n{branch}", base.commit) } else { String::new() };
            std::fs::write(note.map_err(WorktreeError::Failed)?, start).map_err(failed)?;
            // origin にまだ入っていないフォルダは、worktree には無い
            let place = folder.join(inside).canonicalize();
            let place = place.map_err(|_| WorktreeError::NotCommitted(project.display().to_string()))?;
            let incomplete = !include::copy(&top, &folder, stop);
            if stopped(stop) {
                Err(WorktreeError::Stopped)
            } else {
                Ok(Made { folder: place.display().to_string(), incomplete })
            }
        };
        fill().inspect_err(|_| {
            // 作りかけを残さない
            let _ = set_aside(&folder).map(|aside| discard(&aside));
            let _ = git(project, &["worktree", "remove", "--force", "--force", &shown]);
            if new {
                let _ = git(project, &["branch", "-D", "--", &branch]);
            }
        })
    }

    fn check(&self, project: &Path, folder: &Path) -> Result<(), WorktreeError> {
        Self::look(project, folder).map(drop)
    }

    fn remove(&self, project: &Path, folder: &Path) -> Result<(), WorktreeError> {
        let Found { tree: Some(tree), here } = Self::look(project, folder)? else { return Ok(()) };
        let stuck = |detail: String| WorktreeError::Stuck { folder: tree.path.clone(), detail };
        let path = Path::new(&tree.path);
        // 途中で切り替えたブランチと、初めからあったものは、このタスクのために作ったものではない。覚え書きは、前の版で作ったものには無い
        let note = registration(project, &tree).map(|at| std::fs::read_to_string(at.join(BRANCH)).ok());
        let keep = note.as_ref().is_none_or(|note| note.as_deref() == Some(""));
        let note = note.flatten().unwrap_or_default();
        let (start, made) = note.split_once('\n').map_or((note.as_str(), None), |(start, made)| (start, Some(made)));
        let own = tree.branch.as_deref().and_then(|branch| branch.strip_prefix("refs/heads/"));
        let same = |branch: &str| path.file_name().is_some_and(|name| *name == *branch::folder(branch));
        let own = own.filter(|branch| !keep && made.map_or_else(|| same(branch), |made| made == *branch));
        // 隣に移してから、登録を外す
        let aside = here.then(|| set_aside(path)).transpose().map_err(|e| stuck(e.to_string()))?;
        // 登録は、この 1 件だけを外す（prune は、今見えていないほかの worktree の登録まで消す）
        let unregister = || git(project, &["worktree", "remove", "--", &tree.path]).map(drop);
        if let Err(detail) = shelf::pass_on(project, &tree, unregister) {
            if let Some(aside) = aside
                && let Err(e) = std::fs::rename(&aside, path)
            {
                log::error!("could not put a worktree back from {}: {e}", aside.display());
            }
            return Err(stuck(detail));
        }
        aside.as_deref().map(discard);
        if let Some(own) = own {
            Self::remove_merged(project, own, Some(start.to_owned()).filter(|start| !start.is_empty()));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
