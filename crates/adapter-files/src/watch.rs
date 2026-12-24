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
    watcher.watch(&root, RecursiveMode::Recursive)?;
    // git の記録が外にあるもの（worktree や、リポジトリの中のフォルダ）
    let git = git_folder(&root).filter(|git| !git.starts_with(&root));
    if let Some(git) = &git
        && let Err(e) = watcher.watch(git, RecursiveMode::NonRecursive)
    {
        log::warn!("could not watch {}: {e}", git.display());
    }
    std::thread::spawn(move || {
        let read = |event: notify::Result<Event>, found: &mut Found| match event {
            Ok(event) if !event.need_rescan() => {
                event.paths.iter().for_each(|path| found.add(name(&root, git.as_deref(), path)));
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
        self.all |= self.paths.len() > MOST || path.as_ref().is_some_and(|path| path.ends_with(".gitignore"));
        self.paths.extend(path.filter(|_| !self.all));
    }
}

/// 知らせる名前。知らせないものなら None。
fn name(root: &Path, git: Option<&Path>, path: &Path) -> Option<String> {
    let (within, inside_git) = match (git.and_then(|git| path.strip_prefix(git).ok()), path.strip_prefix(root)) {
        (Some(within), _) => (within, true),
        (None, Ok(within)) => (within.strip_prefix(GIT).unwrap_or(within), within.starts_with(GIT)),
        _ => return None,
    };
    if !inside_git {
        return Some(within.to_string_lossy().into_owned());
    }
    // コミット・切り替え・ステージ。ほか（取り寄せたもの、ロックなど）は、何度も書き換わる
    let state = ["HEAD", "index", "refs/heads", "packed-refs", "MERGE_HEAD"];
    let known = state.iter().any(|name| within.starts_with(name));
    known.then(|| GIT.into())
}

/// `root` の入っているリポジトリの、記録のフォルダ。
fn git_folder(root: &Path) -> Option<PathBuf> {
    let (top, git) = root.ancestors().map(|above| (above, above.join(GIT))).find(|(_, git)| git.exists())?;
    if git.is_dir() {
        return Some(git);
    }
    // worktree では、場所を書いたファイル
    let place = read_to_string(git).ok()?;
    top.join(place.strip_prefix("gitdir:")?.trim()).canonicalize().ok()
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
        let (root, git) = (Path::new("/w/web.worktrees/a"), Path::new("/w/web/.git/worktrees/a"));
        let told = |path: &str| name(root, Some(git), Path::new(path));
        assert_eq!(told("/w/web.worktrees/a/src/b.rs").as_deref(), Some("src/b.rs"));
        assert_eq!(told("/w/web/.git/worktrees/a/index").as_deref(), Some(".git"));
        assert_eq!(told("/w/web/.git/worktrees/a/index.lock"), None);
        assert_eq!(told("/elsewhere"), None);
        let main = |path: &str| name(Path::new("/w/web"), None, Path::new(path));
        assert_eq!(main("/w/web/.git/refs/heads/x").as_deref(), Some(".git"));
        assert_eq!(main("/w/web/.git/objects/00/a"), None);
        assert_eq!(main("/w/web/.gitignore").as_deref(), Some(".gitignore"));
        assert_eq!(main("/w/web").as_deref(), Some(""));
    }

    #[test]
    fn the_record_of_a_worktree_is_found_outside_of_it() {
        let place = tempfile::tempdir().unwrap();
        let place = place.path().canonicalize().unwrap();
        let (record, tree) = (place.join("web/.git/worktrees/a"), place.join("a"));
        fs::create_dir_all(&record).unwrap();
        fs::create_dir_all(tree.join("apps")).unwrap();
        fs::write(tree.join(".git"), format!("gitdir: {}\n", record.display())).unwrap();
        assert_eq!(git_folder(&tree.join("apps")), Some(record));
        assert_eq!(git_folder(&place.join("web")), Some(place.join("web/.git")));
    }
}
