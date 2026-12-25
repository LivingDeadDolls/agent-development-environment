//! タスクごとの作業フォルダを、git の worktree で用意する。

mod branch;
mod git;
mod include;
mod listed;
mod many;
mod remove;
mod safe;
mod source;

use std::{
    fs::File,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, TryLockError, atomic::AtomicBool},
};

pub use listed::size;
pub use source::{CloneError, clone, init, is_managed, name_of, repositories, working_trees};

pub use branch::slug;

use branch::Target;
use git::{
    LOOK, current_branch, default_branch, exists, fetch, git, git_offline, git_until, real, split, stopped, tracked,
};
use listed::ADOPTED;
use remove::{Found, discard, registration, set_aside};
use task::{Base, Branch, Known, Listed, Made, Place, Rules, WorktreeError, Worktrees};

/// 置き場所の名前の終わり。`<リポジトリ>.worktrees`
const ROOT: &str = ".worktrees";
/// 登録の置き場所に置く、覚え書き。作ったブランチなら、起点のコミット。初めからあったブランチなら、空。初めからあった worktree なら `ADOPTED`。
const BRANCH: &str = "task-branch";

#[derive(Default)]
pub struct GitWorktrees {
    /// 同時に作ると、同じ名前を選んでしまう
    turn: Mutex<()>,
    /// 同時に取りに行くと、片方が失敗する
    fetching: Mutex<()>,
}

/// 順番を待つ。やめさせられたら None。
fn wait_for<'a>(turn: &'a Mutex<()>, stop: &AtomicBool) -> Option<MutexGuard<'a, ()>> {
    loop {
        match turn.try_lock() {
            Ok(turn) => return Some(turn),
            Err(TryLockError::Poisoned(e)) => return Some(e.into_inner()),
            Err(TryLockError::WouldBlock) if stopped(stop) => return None,
            Err(TryLockError::WouldBlock) => std::thread::sleep(LOOK),
        }
    }
}

/// リポジトリ `top` の worktree を並べるフォルダ。`place` は、設定で決めた置き場所。
fn root(top: &Path, place: &str) -> PathBuf {
    let name = format!("{}{ROOT}", top.file_name().unwrap_or_default().to_string_lossy());
    let place = Path::new(place.trim());
    if place.as_os_str().is_empty() {
        top.with_file_name(name)
    } else if let Ok(rest) = place.strip_prefix("~") {
        std::env::home_dir().unwrap_or_default().join(rest).join(name)
    } else if place.is_absolute() {
        // ほかのプロジェクトのものと混ざらないように
        place.join(name)
    } else {
        top.join(place)
    }
}

/// リポジトリの中に置いた worktree を、まだ足していないファイルとして数えさせない（`git add -A` で、丸ごと足されてしまう）。
fn hide(top: &Path, root: &Path) -> Result<(), String> {
    let inside = root.strip_prefix(top).map(|inside| inside.display().to_string()).unwrap_or_default();
    let away = inside.is_empty() || inside.split('/').any(|part| part == "..");
    if away || git(top, &["check-ignore", "--quiet", "--", &inside]).is_ok() {
        return Ok(());
    }
    // 手元だけの決まり。コミットには入らない
    let path = PathBuf::from(git(top, &["rev-parse", "--path-format=absolute", "--git-path", "info/exclude"])?);
    let add = || {
        std::fs::create_dir_all(path.parent().unwrap_or(top))?;
        writeln!(File::options().create(true).append(true).open(&path)?, "\n/{inside}/")
    };
    add().map_err(|e: io::Error| e.to_string())
}

/// 本体か worktree が動いた後に、互いの場所を教え直す。
fn repair(repository: &Path, trees: &[PathBuf]) {
    let trees: Vec<_> = trees.iter().map(|tree| tree.display().to_string()).collect();
    let args: Vec<_> = ["worktree", "repair", "--"].into_iter().chain(trees.iter().map(String::as_str)).collect();
    if let Err(e) = git(repository, &args) {
        log::warn!("could not repair the worktrees of a moved project: {e}");
    }
}

impl GitWorktrees {
    /// リポジトリの中のフォルダで、worktree にもあるもの。
    fn is_single(project: &Path) -> bool {
        // 開発の道具を入れていない Mac で git を呼ぶと、入れるかを聞く画面が出る。要らないときは呼ばない
        project.ancestors().any(|folder| folder.join(".git").exists())
            // 管理していないフォルダ（無視されているものなど）は、worktree には無い
            && git_offline(project, &["rev-parse", "--verify", "--quiet", "HEAD:./"]).is_ok()
    }

    /// 起点のコミットと、それが最新でないか。
    fn base_of(&self, project: &Path, from: &str, stop: &AtomicBool) -> Result<(String, bool), WorktreeError> {
        let unknown = || WorktreeError::UnknownBase(from.into());
        // 同じ名前のタグより、ブランチを先に見る
        let local = Some(format!("refs/heads/{from}")).filter(|local| exists(project, local));
        let remote = match from {
            "" => default_branch(project).map(|branch| ("origin".to_owned(), branch)),
            from => split(project, from).filter(|_| local.is_none()),
        };
        let Some((remote, branch)) = remote else {
            let from = if from.is_empty() { "HEAD" } else { local.as_deref().unwrap_or(from) };
            return Ok((branch::commit(project, from).ok_or_else(unknown)?, false));
        };
        let turn = wait_for(&self.fetching, stop).ok_or(WorktreeError::Stopped)?;
        let stale = !fetch(project, &remote, &branch, stop);
        drop(turn);
        if stopped(stop) {
            return Err(WorktreeError::Stopped);
        }
        Ok((branch::commit(project, &tracked(&remote, &branch)).ok_or_else(unknown)?, stale))
    }

    /// `project` のリポジトリ（本体は `top`）の worktree を、空のフォルダ `folder` に作る。写せなかったものがあれば true。
    /// `branched` は、ブランチが決まったときに呼ぶ。失敗したら、何も残さない。
    fn put(
        project: &Path,
        top: &Path,
        commit: &str,
        target: &Target,
        folder: &Path,
        branched: impl FnOnce(),
        stop: &AtomicBool,
    ) -> Result<bool, WorktreeError> {
        if let Some(make) = &target.make {
            let make: Vec<_> = make.iter().map(String::as_str).collect();
            git(project, &make).map_err(WorktreeError::Failed).inspect_err(|_| {
                let _ = set_aside(folder).map(|aside| discard(&aside));
            })?;
        }
        branched();
        let fill = || {
            let shown = folder.display().to_string();
            let add = ["worktree", "add", "--quiet", &shown, &target.branch];
            if !git_until(project, &add, stop, None, |_| {}).map_err(WorktreeError::Failed)? {
                return Err(WorktreeError::Stopped);
            }
            let note = git(folder, &["rev-parse", "--path-format=absolute", "--git-path", BRANCH]);
            let start = if target.make.is_some() { commit } else { "" };
            let noted = std::fs::write(note.map_err(WorktreeError::Failed)?, start);
            noted.map_err(|e| WorktreeError::Failed(e.to_string()))?;
            let incomplete = !include::copy(top, folder, stop);
            if stopped(stop) { Err(WorktreeError::Stopped) } else { Ok(incomplete) }
        };
        fill().inspect_err(|_| Self::undo(project, folder, target))
    }

    /// `put` が作ったものを消す。
    fn undo(project: &Path, folder: &Path, target: &Target) {
        let _ = set_aside(folder).map(|aside| discard(&aside));
        let _ = git(project, &["worktree", "remove", "--force", "--force", &folder.display().to_string()]);
        if target.make.is_some() {
            let _ = git(project, &["branch", "-D", "--", &target.branch]);
        }
    }
}

impl Worktrees for GitWorktrees {
    fn available(&self, project: &Path) -> bool {
        Self::is_single(project) || !many::inside(project, &[]).is_empty()
    }

    fn branches(&self, project: &Path) -> Result<Vec<Known>, WorktreeError> {
        if !self.available(project) {
            return Err(WorktreeError::Unavailable);
        }
        let inside = many::inside(project, &[]);
        if inside.is_empty() {
            return branch::all(project).map_err(WorktreeError::Failed);
        }
        let mut all: Vec<Known> = vec![];
        for path in inside {
            let new = branch::all(&project.join(path)).map_err(WorktreeError::Failed)?;
            // どのリポジトリで使っているかは、選んだときに確かめる
            let new = new.into_iter().filter(|one| all.iter().all(|other| other.name != one.name));
            let new: Vec<_> = new.map(|one| Known { folder: None, ..one }).collect();
            all.extend(new);
        }
        Ok(all)
    }

    fn check_place(&self, project: &Path, place: &Place) -> Result<(), WorktreeError> {
        let (branch, base, only) = match place {
            Place::Project => return Ok(()),
            Place::New { branch, base, only } => (branch.trim(), base.trim(), only),
            Place::Existing { branch, only } => ("", branch.trim(), only),
        };
        let inside = many::inside(project, only);
        if !inside.is_empty() {
            return Self::check_many(project, &inside, place);
        }
        if !Self::is_single(project) {
            return Err(WorktreeError::Unavailable);
        }
        if !branch.is_empty() {
            branch::check_new(project, branch)?;
        }
        if let Place::Existing { .. } = place {
            return branch::existing(project, base).map(drop);
        }
        let known = base.is_empty() || branch::is_known(project, base);
        if known { Ok(()) } else { Err(WorktreeError::UnknownBase(base.into())) }
    }

    fn base(&self, project: &Path, from: &str, only: &[String], stop: &AtomicBool) -> Result<Base, WorktreeError> {
        let inside = many::inside(project, only);
        if !inside.is_empty() {
            return self.base_of_many(project, &inside, from, stop);
        }
        if !Self::is_single(project) {
            return Err(WorktreeError::Unavailable);
        }
        self.base_of(project, from, stop).map(|(commit, stale)| Base::one(commit, stale))
    }

    fn create(
        &self,
        project: &Path,
        base: &Base,
        branch: Branch,
        rules: &Rules,
        stop: &AtomicBool,
    ) -> Result<Made, WorktreeError> {
        let [(path, commit)] = &base.commits[..] else { return self.create_many(project, base, branch, rules, stop) };
        if !path.is_empty() {
            return self.create_many(project, base, branch, rules, stop);
        }
        let ask = |args: &[&str]| git(project, args).map_err(WorktreeError::Failed);
        let top = PathBuf::from(ask(&["rev-parse", "--show-toplevel"])?);
        // プロジェクトがリポジトリの中のフォルダなら、worktree でも同じ所で作業する
        let inside = ask(&["rev-parse", "--show-prefix"])?;
        let root = root(&top, &rules.place);
        let used = |name: &str| root.join(name).exists();
        let turn = wait_for(&self.turn, stop).ok_or(WorktreeError::Stopped)?;
        let target = Target::choose(project, commit, branch, &rules.prefix, used)?;
        let folder = root.join(&target.folder);
        let failed = |e: io::Error| WorktreeError::Failed(e.to_string());
        // 場所を取っておく。もうあれば、ここで終える。下の後始末は、今作ったものだけを消す
        std::fs::create_dir_all(&root).and_then(|()| std::fs::create_dir(&folder)).map_err(failed)?;
        if let Err(e) = hide(&top, &root) {
            log::warn!("could not keep the worktrees out of the list of new files: {e}");
        }
        // 名前と場所が決まったら、ファイルを取り出すのに時間がかかっても、ほかのものを待たせない
        let incomplete = Self::put(project, &top, commit, &target, &folder, || drop(turn), stop)?;
        // origin にまだ入っていないフォルダは、worktree には無い
        let place = folder.join(inside).canonicalize().map_err(|_| {
            Self::undo(project, &folder, &target);
            WorktreeError::NotCommitted(project.display().to_string())
        })?;
        Ok(Made { folder: place.display().to_string(), incomplete })
    }

    fn branch(&self, folder: &Path) -> Option<String> {
        current_branch(folder)
    }

    fn check(&self, project: &Path, folder: &Path, save: bool) -> Result<(), WorktreeError> {
        if many::inside(project, &[]).is_empty() {
            Self::look(project, folder, save).map(drop)
        } else {
            Self::check_held(project, folder, save)
        }
    }

    fn remove(&self, project: &Path, folder: &Path) -> Result<(), WorktreeError> {
        if !many::inside(project, &[]).is_empty() {
            return Self::remove_held(project, folder);
        }
        let Found { tree: Some(tree), here } = Self::look(project, folder, false)? else { return Ok(()) };
        Self::take_away(project, &tree, here, Path::new(&tree.path))
    }

    fn save(&self, project: &Path, folder: &Path) -> Result<(), WorktreeError> {
        if many::inside(project, &[]).is_empty() {
            listed::save(&Self::here(project, folder)?)
        } else {
            Self::save_held(project, folder)
        }
    }

    fn is_plain(&self, project: &Path, folder: &Path) -> bool {
        // リポジトリの中のプロジェクトなら、中に置いた worktree かもしれない
        folder.starts_with(project) && !Self::is_single(project) && !Self::made_held(project, folder)
    }

    fn list(&self, project: &Path) -> Result<Vec<Listed>, WorktreeError> {
        let inside = many::inside(project, &[]);
        if !inside.is_empty() {
            Self::list_many(project, &inside)
        } else if Self::is_single(project) {
            listed::all(project)
        } else {
            Ok(vec![])
        }
    }

    fn made(&self, project: &Path, folder: &Path) -> bool {
        if !many::inside(project, &[]).is_empty() {
            return Self::made_held(project, folder);
        }
        // 引き取ったものには、必ず覚え書きがある。無ければ、前の版で作ったもの
        let note = Self::here(project, folder).ok().and_then(|tree| Self::note(project, &tree));
        note.is_none_or(|note| note != ADOPTED)
    }

    fn is_whole(&self, project: &Path, folder: &Path) -> bool {
        let at = real(folder);
        if many::inside(project, &[]).is_empty() {
            Self::here(project, folder).is_ok_and(|tree| tree.real == at)
        } else {
            Self::is_whole_held(project, folder)
        }
    }

    fn mend(&self, before: &Path, project: &Path, folders: &[String]) -> Vec<Option<String>> {
        // プロジェクトの中か、隣にあったもの
        let bases = [Some((before, project)), before.parent().zip(project.parent())];
        let moved = |folder: &String| {
            let inside = |(from, to): (&Path, &Path)| Some(to.join(Path::new(folder).strip_prefix(from).ok()?));
            let new = bases.into_iter().flatten().find_map(inside).filter(|_| !Path::new(folder).exists());
            new.filter(|new| new.exists())
        };
        let found: Vec<_> = folders.iter().map(moved).collect();
        let now = found.iter().zip(folders).map(|(new, old)| new.clone().unwrap_or(old.into()));
        let now: Vec<_> = now.filter(|folder| folder.exists()).collect();
        let inside = many::inside(project, &[]);
        if inside.is_empty() {
            repair(project, &now);
        } else {
            Self::mend_many(before, project, &inside, &now);
        }
        found.into_iter().map(|new| Some(new?.display().to_string())).collect()
    }

    fn adopt(&self, project: &Path, folder: &Path) -> Result<String, WorktreeError> {
        let used = |_| WorktreeError::BranchInUse(folder.display().to_string());
        let tree = Self::here(project, folder).map_err(used)?;
        let failed = |e: String| WorktreeError::Failed(e);
        // プロジェクトがリポジトリの中のフォルダなら、worktree でも同じ所で作業する
        let inside = git(project, &["rev-parse", "--show-prefix"]).map_err(failed)?;
        let place = tree.real.join(inside).canonicalize();
        let place = place.map_err(|_| WorktreeError::NotCommitted(project.display().to_string()))?;
        // 前にこのアプリが作り、タスクだけを消して残してあったものも、頼まれなければ消さない
        if let Some(at) = registration(project, &tree) {
            std::fs::write(at.join(BRANCH), ADOPTED).map_err(|e| failed(e.to_string()))?;
        }
        Ok(place.display().to_string())
    }
}

#[cfg(test)]
mod tests;
