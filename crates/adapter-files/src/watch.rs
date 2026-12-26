//! 作業フォルダの変化の知らせ。

use std::{
    collections::BTreeSet,
    fs::read_to_string,
    path::{Path, PathBuf},
    sync::mpsc::{RecvTimeoutError, channel},
    time::{Duration, Instant},
};

use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher, recommended_watcher};

/// 続けて起きるものを、まとめて待つ時間。
const GATHER: Duration = Duration::from_millis(150);
/// これより多ければ、1 つずつは知らせない（ブランチの切り替え、依存のインストールなど）
const MOST: usize = 500;
/// git の状態が変わったことを知らせる名前。
const GIT: &str = ".git";

/// 見張っている間、持つもの。手放すと止まる。
pub struct Watch(#[allow(dead_code, reason = "手放すまで動かすために持つ")] RecommendedWatcher);

/// `root` の中で変わったもののパス（`root` から見たもの。git の状態が変わったら `.git`）を、まとめて `tell` に渡し続ける。
/// 多すぎて分けられないときは None。
pub fn watch(root: &Path, tell: impl Fn(Option<Vec<String>>) + Send + 'static) -> notify::Result<Watch> {
    // 知らせは、リンクをたどった先のパスで届く
    let root = root.canonicalize()?;
    let (send, receive) = channel();
    let mut watcher = recommended_watcher(move |event| drop(send.send(event)))?;
    let git = Git::of(&root);
    // リポジトリの中のフォルダなら、その外の変更も、git の状態の変化になる
    let top = git.as_ref().map_or(&root, |git| &git.top);
    watcher.watch(top, RecursiveMode::Recursive)?;
    // worktree では、git の記録が外にある
    let records = git.iter().flat_map(|git| [git.own.clone(), git.shared.join("refs"), git.shared.clone()]);
    for record in records.filter(|record| !record.starts_with(top)) {
        let deep = !git.as_ref().is_some_and(|git| git.shared == record);
        let mode = if deep { RecursiveMode::Recursive } else { RecursiveMode::NonRecursive };
        if let Err(e) = watcher.watch(&record, mode) {
            log::warn!("could not watch {}: {e}", record.display());
        }
    }
    std::thread::spawn(move || {
        let read = |event: notify::Result<Event>, found: &mut Found| match event {
            Ok(event) if !event.need_rescan() => {
                event.paths.iter().for_each(|path| found.add(name(&root, git.as_ref(), path)));
            }
            _ => found.all = true,
        };
        while let Ok(first) = receive.recv() {
            let mut found = Found::default();
            read(first, &mut found);
            let end = Instant::now() + GATHER;
            loop {
                match receive.recv_timeout(end.saturating_duration_since(Instant::now())) {
                    Ok(event) => read(event, &mut found),
                    Err(RecvTimeoutError::Timeout) => break,
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
            if found.all {
                tell(None);
            } else if !found.paths.is_empty() {
                tell(Some(found.paths.into_iter().collect()));
            }
        }
    });
    Ok(Watch(watcher))
}

#[derive(Default)]
struct Found {
    paths: BTreeSet<String>,
    all: bool,
}

impl Found {
    fn add(&mut self, path: Option<String>) {
        // 無視の規則が変わると、どのフォルダの見え方も変わる
        self.all |= path.as_ref().is_some_and(|path| path.ends_with(".gitignore"));
        self.paths.extend(path.filter(|_| !self.all));
        self.all |= self.paths.len() > MOST;
    }
}

/// 知らせる名前。知らせないものなら None。
fn name(root: &Path, git: Option<&Git>, path: &Path) -> Option<String> {
    // コミット・切り替え・ステージ・push・fetch。ほか（取り寄せたもの、ロックなど）は、何度も書き換わる
    const OWN: &[&str] =
        &["HEAD", "index", "logs/HEAD", "refs/heads", "refs/remotes", "packed-refs", "MERGE_HEAD", "rebase-merge"];
    // ほかの worktree のコミットでは、知らせない。自分のものは、own の logs/HEAD に出る
    const SHARED: &[&str] = &["refs/remotes", "packed-refs"];
    if let Some(git) = git {
        for (record, state) in [(&git.own, OWN), (&git.shared, SHARED)] {
            if let Ok(within) = path.strip_prefix(record) {
                return state.iter().any(|name| within.starts_with(name)).then(|| GIT.into());
            }
        }
        if !path.starts_with(root) && path.starts_with(&git.top) {
            // 親の規則は作業フォルダの中にも効く
            if path.ends_with(".gitignore") && path.parent().is_some_and(|parent| root.starts_with(parent)) {
                return Some(".gitignore".into());
            }
            return Some(GIT.into());
        }
    }
    path.strip_prefix(root).ok().map(|within| within.to_string_lossy().into_owned())
}

/// リポジトリの場所。
#[derive(Debug, PartialEq)]
struct Git {
    /// 作業ツリーの一番上
    top: PathBuf,
    /// この作業ツリーの記録（worktree なら `.git/worktrees/<名前>`）
    own: PathBuf,
    /// どの作業ツリーでも同じ記録（リモートのブランチなど）
    shared: PathBuf,
}

impl Git {
    /// `root` の入っているリポジトリ。
    fn of(root: &Path) -> Option<Self> {
        let (top, git) = root.ancestors().map(|above| (above, above.join(GIT))).find(|(_, git)| git.exists())?;
        if git.is_dir() {
            return Some(Self { top: top.into(), shared: git.clone(), own: git });
        }
        // worktree では、場所を書いたファイル
        let place = read_to_string(git).ok()?;
        let own = top.join(place.strip_prefix("gitdir:")?.trim()).canonicalize().ok()?;
        let shared = read_to_string(own.join("commondir")).ok();
        let shared = shared.and_then(|shared| own.join(shared.trim()).canonicalize().ok());
        Some(Self { top: top.into(), shared: shared.unwrap_or_else(|| own.clone()), own })
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, sync::mpsc::Receiver};

    use super::*;

    fn next(told: &Receiver<Option<Vec<String>>>, wanted: &str) {
        let end = Instant::now() + Duration::from_secs(10);
        let mut seen = vec![];
        while let Ok(paths) = told.recv_timeout(end.saturating_duration_since(Instant::now())) {
            if paths.iter().flatten().any(|path| path == wanted) {
                return;
            }
            seen.push(paths);
        }
        panic!("{wanted} が届かない: {seen:?}");
    }

    #[test]
    fn changes_are_told_as_seen_from_the_folder_and_stop_when_let_go() {
        let place = tempfile::tempdir().unwrap();
        // 途中がリンクの場所
        let (real, root) = (place.path().join("real"), place.path().join("link"));
        fs::create_dir_all(real.join("src")).unwrap();
        fs::create_dir_all(real.join(".git/objects")).unwrap();
        std::os::unix::fs::symlink(&real, &root).unwrap();
        let (send, told) = channel();
        let watching = watch(&root, move |paths| drop(send.send(paths))).unwrap();
        fs::write(root.join("src/日本語.rs"), "a").unwrap();
        next(&told, "src/日本語.rs");
        fs::write(root.join(".git/HEAD"), "a").unwrap();
        next(&told, ".git");
        drop(watching);
        while told.recv_timeout(Duration::from_secs(5)).is_ok() {}
        assert!(told.recv().is_err(), "手放したら、止まる");
    }

    #[test]
    fn what_git_writes_while_only_being_asked_is_not_told() {
        let git = |top: &str, own: &str| Git { top: top.into(), own: own.into(), shared: "/w/web/.git".into() };
        let (root, tree) = (Path::new("/w/web.worktrees/a"), git("/w/web.worktrees/a", "/w/web/.git/worktrees/a"));
        let told = |path: &str| name(root, Some(&tree), Path::new(path));
        assert_eq!(told("/w/web.worktrees/a/src/b.rs").as_deref(), Some("src/b.rs"));
        for path in ["worktrees/a/index", "worktrees/a/logs/HEAD", "refs/remotes/origin/main", "packed-refs"] {
            assert_eq!(told(&format!("/w/web/.git/{path}")).as_deref(), Some(".git"), "{path}");
        }
        for path in ["worktrees/a/index.lock", "worktrees/b/index", "index", "refs/heads/other", "objects/00/a"] {
            assert_eq!(told(&format!("/w/web/.git/{path}")), None, "{path}");
        }
        assert_eq!(told("/elsewhere"), None);
        let main = |path: &str| name(Path::new("/w/web"), Some(&git("/w/web", "/w/web/.git")), Path::new(path));
        assert_eq!(main("/w/web/.git/refs/heads/x").as_deref(), Some(".git"));
        assert_eq!(main("/w/web/.git/refs/remotes/origin/x").as_deref(), Some(".git"));
        assert_eq!(main("/w/web/.git/objects/00/a"), None);
        assert_eq!(main("/w/web/.gitignore").as_deref(), Some(".gitignore"));
        assert_eq!(main("/w/web").as_deref(), Some(""));
        // リポジトリの中のフォルダでは、外の変更は、git の状態の変化として届く
        let part = |path: &str| name(Path::new("/w/web/api"), Some(&git("/w/web", "/w/web/.git")), Path::new(path));
        assert_eq!(part("/w/web/api/a.rs").as_deref(), Some("a.rs"));
        assert_eq!(part("/w/web/ui/a.ts").as_deref(), Some(".git"));
        assert_eq!(name(Path::new("/w/plain"), None, Path::new("/w/plain/a")).as_deref(), Some("a"));
    }

    #[test]
    fn the_first_path_over_the_limit_refreshes_everything() {
        let mut found = Found::default();
        for n in 0..MOST {
            found.add(Some(n.to_string()));
        }
        assert!(!found.all);
        found.add(Some("0".into()));
        assert!(!found.all);
        found.add(Some(MOST.to_string()));
        assert!(found.all);
    }

    #[test]
    fn changes_to_ignore_rules_in_ancestors_refresh_every_open_folder() {
        let git = Git { top: "/w/web".into(), own: "/w/web/.git".into(), shared: "/w/web/.git".into() };
        let root = Path::new("/w/web/apps/api");
        for path in [".gitignore", "apps/.gitignore", "apps/api/.gitignore"] {
            let mut found = Found::default();
            found.add(name(root, Some(&git), &git.top.join(path)));
            assert!(found.all, "{path}");
        }
        assert_eq!(name(root, Some(&git), &git.top.join("apps/ui/.gitignore")).as_deref(), Some(".git"));
    }

    #[test]
    fn a_push_from_a_worktree_is_told() {
        let place = tempfile::tempdir().unwrap();
        let place = place.path().canonicalize().unwrap();
        let (record, tree) = (place.join("web/.git/worktrees/a"), place.join("a"));
        for folder in [&record, &tree, &place.join("web/.git/refs/remotes/origin")] {
            fs::create_dir_all(folder).unwrap();
        }
        fs::write(record.join("commondir"), "../..\n").unwrap();
        fs::write(tree.join(".git"), format!("gitdir: {}\n", record.display())).unwrap();
        let (send, told) = channel();
        let _watching = watch(&tree, move |paths| drop(send.send(paths))).unwrap();
        fs::write(place.join("web/.git/refs/remotes/origin/main"), "1").unwrap();
        next(&told, ".git");
    }

    #[test]
    fn the_record_of_a_worktree_is_found_outside_of_it() {
        let place = tempfile::tempdir().unwrap();
        let place = place.path().canonicalize().unwrap();
        let (record, tree) = (place.join("web/.git/worktrees/a"), place.join("a"));
        fs::create_dir_all(&record).unwrap();
        fs::create_dir_all(tree.join("apps")).unwrap();
        fs::write(tree.join(".git"), format!("gitdir: {}\n", record.display())).unwrap();
        fs::write(record.join("commondir"), "../..\n").unwrap();
        let shared = place.join("web/.git");
        let own = Git { top: tree.clone(), own: record, shared: shared.clone() };
        assert_eq!(Git::of(&tree.join("apps")), Some(own));
        assert_eq!(Git::of(&place.join("web")), Some(Git { top: place.join("web"), own: shared.clone(), shared }));
    }
}
