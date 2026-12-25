//! 中にいくつものリポジトリがあるフォルダ（自分はリポジトリではない）。リポジトリごとに、同じ名前のブランチの worktree を作り、
//! 元と同じ形で、1 つのフォルダに並べる。リポジトリでないものは、元のものへのリンクで見せる。

use std::{
    io,
    os::unix::fs::symlink,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};

use task::{Base, Branch, Listed, Made, Place, Rules, WorktreeError};

use crate::{
    GitWorktrees, ROOT,
    branch::{self, Target, check_new},
    discard,
    git::{Tree, exists, git, git_offline, real, split, trees},
    listed::{self, ADOPTED},
    repair, root, safe, set_aside,
    source::{is_managed, repositories},
    stopped, wait_for,
};

/// `project` の中のリポジトリ（`project` からのパス）のうち、`only` にあるもの（空なら全部）。まだコミットの無いものは除く。
/// `project` 自身を、リポジトリで管理していれば、空。
pub fn inside(project: &Path, only: &[String]) -> Vec<PathBuf> {
    if is_managed(project) {
        return vec![];
    }
    let named = |path: PathBuf| path.strip_prefix(project).map(Path::to_path_buf).ok();
    let chosen = |path: &PathBuf| only.is_empty() || only.iter().any(|one| Path::new(one) == path);
    let ready =
        |path: &PathBuf| git_offline(&project.join(path), &["rev-parse", "--verify", "--quiet", "HEAD"]).is_ok();
    repositories(project).into_iter().filter_map(named).filter(chosen).filter(ready).collect()
}

/// リポジトリ 1 つと、その中の、`folder` にある worktree。
struct Held {
    repository: PathBuf,
    all: Vec<Tree>,
    /// `all` の中の番号
    at: usize,
}

impl Held {
    fn tree(&self) -> &Tree {
        &self.all[self.at]
    }
}

/// `folder`（`create` が返したもの）に並んでいる worktree。
fn held(project: &Path, folder: &Path) -> Result<Vec<Held>, WorktreeError> {
    let stuck = |detail| WorktreeError::Stuck { folder: folder.display().to_string(), detail };
    let at = real(folder);
    let mut found = vec![];
    for repository in inside(project, &[]).into_iter().map(|path| project.join(path)) {
        let all = trees(&repository).map_err(stuck)?;
        if let Some(i) = (1..all.len()).find(|&i| all[i].real.starts_with(&at)) {
            found.push(Held { repository, all, at: i });
        }
    }
    Ok(found)
}

/// `folder` に、worktree とリンクのほかのものがあるか（利用者か、中で動いていたものが置いた）。
fn has_more(folder: &Path, trees: &[&Path]) -> bool {
    std::fs::read_dir(folder).into_iter().flatten().flatten().any(|entry| {
        let path = entry.path();
        if path.is_symlink() || trees.contains(&path.as_path()) || entry.file_name() == ".DS_Store" {
            return false;
        }
        // 途中のフォルダ
        !trees.iter().any(|tree| tree.starts_with(&path)) || has_more(&path, trees)
    })
}

/// 続きをするブランチと、手元に無ければ作る git の引数。
type Going = (String, Option<Vec<String>>);

/// `origin/dev` の、手元での名前（`dev`）。リモートのものでなければ、そのまま。
fn local_name(repositories: &[PathBuf], name: &str) -> String {
    repositories.iter().find_map(|one| split(one, name)).map_or_else(|| name.into(), |(_, branch)| branch)
}

/// `name`（`dev` か `origin/dev`。手元での名前は `local`）の続き。手元のもの、選んだリモートのもの、origin のものの順に探す。
fn going_on(repository: &Path, name: &str, local: &str) -> Result<Option<Going>, WorktreeError> {
    let there = |one: &&str| exists(repository, &format!("refs/heads/{one}"));
    let remote = |one: &&str| exists(repository, &format!("refs/remotes/{one}"));
    let usual = format!("origin/{local}");
    let found = Some(local).filter(there).or_else(|| [name, &usual].into_iter().find(remote));
    found.map(|one| branch::existing(repository, one)).transpose()
}

/// `from` の中のものを、`to` にリンクで見せる。`others` は、見せないもの（リポジトリなど）。ほかの worktree も見せない。
fn link(from: &Path, to: &Path, others: &[PathBuf]) -> io::Result<()> {
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let (path, place) = (entry.path(), to.join(entry.file_name()));
        let elsewhere = path.join(".git").exists() || entry.file_name().to_string_lossy().ends_with(ROOT);
        if others.contains(&path) || elsewhere || entry.file_name() == ".DS_Store" {
            continue;
        }
        if others.iter().any(|other| other.starts_with(&path)) {
            std::fs::create_dir_all(&place)?;
            link(&path, &place, others)?;
        } else {
            symlink(path, place)?;
        }
    }
    Ok(())
}

/// `link` で作ったリンクを、動いた後の所に付け直す。
fn relink(folder: &Path, before: &Path, project: &Path) -> io::Result<()> {
    for entry in std::fs::read_dir(folder)? {
        let path = entry?.path();
        if let Ok(to) = std::fs::read_link(&path) {
            if let Ok(inside) = to.strip_prefix(before) {
                std::fs::remove_file(&path)?;
                symlink(project.join(inside), &path)?;
            }
        } else if path.is_dir() && !path.join(".git").exists() {
            relink(&path, before, project)?;
        }
    }
    Ok(())
}

impl GitWorktrees {
    pub(crate) fn check_many(project: &Path, inside: &[PathBuf], place: &Place) -> Result<(), WorktreeError> {
        let every = || inside.iter().map(|path| project.join(path));
        let unknown = |name: &str| WorktreeError::UnknownBase(name.into());
        match place {
            Place::Project => Ok(()),
            Place::New { branch, base, .. } => {
                let (branch, base) = (branch.trim(), base.trim());
                if !branch.is_empty() {
                    every().try_for_each(|repository| check_new(&repository, branch))?;
                }
                let known = base.is_empty() || every().any(|repository| branch::is_known(&repository, base));
                if known { Ok(()) } else { Err(unknown(base)) }
            }
            Place::Existing { branch, .. } => {
                let name = branch.trim();
                let local = local_name(&every().collect::<Vec<_>>(), name);
                let found = every().map(|repository| going_on(&repository, name, &local));
                let found = found.collect::<Result<Vec<_>, _>>()?;
                if found.iter().all(Option::is_none) { Err(unknown(name)) } else { Ok(()) }
            }
        }
    }

    /// `from` の無いリポジトリでは、既定のブランチを起点にする。
    pub(crate) fn base_of_many(
        &self,
        project: &Path,
        inside: &[PathBuf],
        from: &str,
        stop: &AtomicBool,
    ) -> Result<Base, WorktreeError> {
        let mut base = Base { commits: vec![], stale: false };
        let mut known = from.is_empty();
        for path in inside {
            let repository = project.join(path);
            let found = match self.base_of(&repository, from, stop) {
                Err(WorktreeError::UnknownBase(_)) => self.base_of(&repository, "", stop)?,
                found => {
                    known = true;
                    found?
                }
            };
            base.commits.push((path.display().to_string(), found.0));
            base.stale |= found.1;
        }
        if known { Ok(base) } else { Err(WorktreeError::UnknownBase(from.into())) }
    }

    pub(crate) fn create_many(
        &self,
        project: &Path,
        base: &Base,
        branch: Branch,
        rules: &Rules,
        stop: &AtomicBool,
    ) -> Result<Made, WorktreeError> {
        let failed = |e: io::Error| WorktreeError::Failed(e.to_string());
        let places: Vec<_> = base.commits.iter().map(|(path, _)| project.join(path)).collect();
        let root = root(project, &rules.place);
        let used = |name: &str| root.join(name).exists();
        let _turn = wait_for(&self.turn, stop).ok_or(WorktreeError::Stopped)?;
        let name = match branch {
            Branch::Exact(name) => name.to_owned(),
            Branch::Near(text) => branch::named(&places, text, &rules.prefix, used)?,
            Branch::Existing(name) => local_name(&places, name),
        };
        let mut targets = vec![];
        for (repository, (_, commit)) in places.iter().zip(&base.commits) {
            let new = || Target::new(name.clone(), String::new(), commit);
            targets.push(match branch {
                Branch::Existing(from) => match going_on(repository, from, &name)? {
                    Some((branch, make)) => Target { branch, folder: String::new(), make },
                    // 続きの無いリポジトリでは、同じ名前で作る
                    None => new(),
                },
                Branch::Exact(name) => {
                    check_new(repository, name)?;
                    new()
                }
                Branch::Near(_) => new(),
            });
        }
        let folder = root.join(branch::free(&branch::folder(&name), used));
        std::fs::create_dir_all(&root).and_then(|()| std::fs::create_dir(&folder)).map_err(failed)?;
        let mut made = vec![];
        let mut fill = || {
            let mut incomplete = false;
            for (((path, commit), repository), target) in base.commits.iter().zip(&places).zip(&targets) {
                let at = folder.join(path);
                std::fs::create_dir_all(&at).map_err(failed)?;
                incomplete |= Self::put(repository, repository, commit, target, &at, || {}, stop)?;
                made.push((repository, at, target));
            }
            // 置き場所が中にあれば、それは見せない
            link(project, &folder, &[repositories(project), vec![root.clone()]].concat()).map_err(failed)?;
            if stopped(stop) { Err(WorktreeError::Stopped) } else { Ok(incomplete) }
        };
        let incomplete = fill().inspect_err(|_| {
            for (repository, at, target) in made {
                Self::undo(repository, &at, target);
            }
            let _ = set_aside(&folder).map(|aside| discard(&aside));
        })?;
        Ok(Made { folder: folder.canonicalize().map_err(failed)?.display().to_string(), incomplete })
    }

    /// 並べたフォルダの一番上か、並べたものではない worktree の一番上か。
    pub(crate) fn is_whole_held(project: &Path, folder: &Path) -> bool {
        let (held, at) = (held(project, folder).unwrap_or_default(), real(folder));
        let whole = |one: &Held| {
            let inside = one.repository.strip_prefix(project).ok().filter(|_| Self::is_made(one));
            one.tree().real == inside.map_or_else(|| at.clone(), |inside| at.join(inside))
        };
        !held.is_empty() && held.iter().all(whole)
    }

    pub(crate) fn check_held(project: &Path, folder: &Path, save: bool) -> Result<(), WorktreeError> {
        let held = held(project, folder)?;
        // 手で消したものには、失うものも無い
        for one in held.iter().filter(|one| one.tree().real.exists()) {
            safe::to_remove(one.tree(), &one.all, save, &|args| git(&one.tree().real, args))?;
        }
        let trees: Vec<_> = held.iter().map(|one| one.tree().real.as_path()).collect();
        let at = real(folder);
        // 並べたフォルダに置いたものは、どのリポジトリの stash にも入らない
        let more = !trees.contains(&at.as_path()) && has_more(&at, &trees);
        if more { Err(WorktreeError::Changed(folder.display().to_string())) } else { Ok(()) }
    }

    pub(crate) fn remove_held(project: &Path, folder: &Path) -> Result<(), WorktreeError> {
        Self::check_held(project, folder, false)?;
        for one in held(project, folder)? {
            let here = one.tree().real.exists();
            Self::take_away(&one.repository, one.tree(), here, folder)?;
        }
        // 残っているのは、リンクと、途中のフォルダだけ
        match folder.exists().then(|| set_aside(folder)).transpose() {
            Ok(aside) => aside.as_deref().map(discard).unwrap_or_default(),
            Err(e) => log::warn!("could not clean up an emptied folder: {e}"),
        }
        Ok(())
    }

    pub(crate) fn save_held(project: &Path, folder: &Path) -> Result<(), WorktreeError> {
        held(project, folder)?.iter().try_for_each(|one| listed::save(one.tree()))
    }

    /// `create` が並べたものか。
    pub(crate) fn made_held(project: &Path, folder: &Path) -> bool {
        let held = held(project, folder).unwrap_or_default();
        !held.is_empty() && held.iter().all(Self::is_made)
    }

    fn is_made(one: &Held) -> bool {
        Self::note(&one.repository, one.tree()).is_some_and(|note| note != ADOPTED)
    }

    /// 並べたものは、1 つにまとめる。
    pub(crate) fn list_many(project: &Path, inside: &[PathBuf]) -> Result<Vec<Listed>, WorktreeError> {
        let mut all: Vec<Listed> = vec![];
        for path in inside {
            for mut one in listed::all(&project.join(path))? {
                let folder = Path::new(&one.folder);
                let place =
                    folder.ancestors().nth(path.components().count()).filter(|_| one.made && folder.ends_with(path));
                one.folder = place.unwrap_or(folder).display().to_string();
                match all.iter_mut().find(|other| other.folder == one.folder) {
                    Some(other) => {
                        other.merged &= one.merged;
                        other.used = other.used.max(one.used);
                        // 1 つでも移せないものがあれば、全部が残る
                        other.saveable = [&*other, &one].iter().all(|one| one.problem.is_none() || one.saveable);
                        other.problem = other.problem.take().or(one.problem);
                        other.saveable &= other.problem.is_some();
                    }
                    None => all.push(one),
                }
            }
        }
        for one in &mut all {
            let (held, at) = (held(project, Path::new(&one.folder))?, real(Path::new(&one.folder)));
            let trees: Vec<_> = held.iter().map(|one| one.tree().real.as_path()).collect();
            if !trees.contains(&at.as_path()) && has_more(&at, &trees) {
                (one.problem, one.saveable) = (Some(WorktreeError::Changed(one.folder.clone())), false);
            }
        }
        Ok(all)
    }

    /// `folders` は、並べたフォルダの、今ある所。
    pub(crate) fn mend_many(before: &Path, project: &Path, inside: &[PathBuf], folders: &[PathBuf]) {
        for path in inside {
            let trees = folders.iter().map(|folder| folder.join(path)).filter(|tree| tree.exists());
            repair(&project.join(path), &trees.collect::<Vec<_>>());
        }
        for folder in folders {
            if let Err(e) = relink(folder, before, project) {
                log::warn!("could not mend the links of a moved project: {e}");
            }
        }
    }
}
