//! 作業フォルダの変化の知らせ。

use std::{
    collections::BTreeSet,
    fs::read_to_string,
    path::{Path, PathBuf},
    sync::mpsc::{RecvTimeoutError, channel},
    time::{Duration, Instant},
};

use notify::{
    Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher,
    event::{CreateKind, ModifyKind},
    recommended_watcher,
};

/// 続けて起きるものを、まとめて待つ時間。
const GATHER: Duration = Duration::from_millis(150);
/// 別々のフォルダの変更を 1 つずつ知らせる上限。
const MOST: usize = 500;
/// 変更が 1 か所に集まっていても、画面に送る件数とパスの合計バイト数を抑える。
const ONE_FOLDER: usize = 2048;
const PATH_BYTES: usize = 64 * 1024;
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
        while let Ok(first) = receive.recv() {
            let mut found = Found::default();
            found.read(&root, git.as_ref(), first);
            let end = Instant::now() + GATHER;
            loop {
                match receive.recv_timeout(end.saturating_duration_since(Instant::now())) {
                    Ok(event) => found.read(&root, git.as_ref(), event),
                    Err(RecvTimeoutError::Timeout) => break,
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
            found.tell(&tell);
        }
    });
    Ok(Watch(watcher))
}

#[derive(Default)]
struct Found {
    paths: BTreeSet<String>,
    bytes: usize,
    may_shrink: bool,
    all: bool,
}

impl Found {
    fn read(&mut self, root: &Path, git: Option<&Git>, event: notify::Result<Event>) {
        if self.all {
            return;
        }
        let Some(event) = event.ok().filter(|event| !event.need_rescan() && !event.paths.is_empty()) else {
            self.all = true;
            return;
        };
        // 削除や移動で子がフォルダ 1 つになると、親とつながって 1 行になる。大量なら親から読み直す。
        self.may_shrink |= !matches!(
            event.kind,
            EventKind::Create(CreateKind::File) | EventKind::Modify(ModifyKind::Data(_) | ModifyKind::Metadata(_))
        );
        for path in event.paths.iter().filter_map(|path| name(root, git, path)) {
            // 無視の規則が変わると、どのフォルダの見え方も変わる
            let bytes = path.len();
            if path.ends_with(".gitignore") {
                self.all = true;
                break;
            }
            if self.paths.insert(path) {
                self.bytes += bytes;
                if self.paths.len() > ONE_FOLDER || self.bytes > PATH_BYTES {
                    self.all = true;
                    break;
                }
            }
        }
    }

    fn tell(mut self, tell: impl FnOnce(Option<Vec<String>>)) {
        if self.all {
            return tell(None);
        }
        let Some(first) = self.paths.first() else { return };
        if self.paths.len() > MOST {
            // ビルドの出力など、一番上の 1 フォルダの直下だけなら、開いているかを画面で判断できる。
            let Some((folder, _)) = first.split_once('/') else { return tell(None) };
            if self.may_shrink
                || !self.paths.iter().all(|path| path.rsplit_once('/').is_some_and(|(parent, _)| parent == folder))
            {
                return tell(None);
            }
            // 無視するフォルダの中にも追跡中のファイルがありうる。印は従来どおり聞き直し、差分には全パスを渡す。
            self.paths.insert(GIT.into());
        }
        tell(Some(self.paths.into_iter().collect()));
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

    fn outputs(n: usize) -> Event {
        let paths = (0..n).map(|i| PathBuf::from(format!("/w/build/{i:04}.js"))).collect();
        Event { paths, ..Event::new(EventKind::Create(CreateKind::File)) }
    }

    fn batch(events: impl IntoIterator<Item = notify::Result<Event>>) -> Option<Vec<String>> {
        let mut found = Found::default();
        let git = Git { top: "/w".into(), own: "/w/.git".into(), shared: "/w/.git".into() };
        for event in events {
            found.read(&git.top, Some(&git), event);
        }
        let mut notified = None;
        found.tell(|paths| notified = Some(paths));
        notified.expect("個別か全件のどちらかが届く")
    }

    #[test]
    fn a_large_build_keeps_every_path_and_refreshes_git_even_for_tracked_outputs() {
        let files = outputs(800).add_path("/w/build/tracked".into());
        let paths = batch([Ok(files.clone()), Ok(files)]).unwrap();
        let mut expected = vec![GIT.to_owned()];
        expected.extend((0..800).map(|i| format!("build/{i:04}.js")));
        expected.push("build/tracked".into());
        assert_eq!(paths, expected);
        assert_eq!(batch([Ok(outputs(MOST))]).unwrap().len(), MOST);
        assert_eq!(batch([Ok(outputs(ONE_FOLDER))]).unwrap().len(), ONE_FOLDER + 1);
    }

    #[test]
    fn mixed_changes_and_incomplete_events_force_a_full_refresh() {
        for extra in ["/w/lib.rs", "/w/build2/a", "/w/build/sub/a", "/w/.git/index", "/w/build/.gitignore"] {
            assert_eq!(batch([Ok(outputs(800).add_path(extra.into()))]), None, "{extra}");
        }
        for event in [
            Ok(outputs(1).set_kind(EventKind::Remove(notify::event::RemoveKind::File))),
            Ok(outputs(1).set_kind(EventKind::Modify(ModifyKind::Name(notify::event::RenameMode::Any)))),
            Ok(outputs(1).set_flag(notify::event::Flag::Rescan)),
            Ok(Event::default()),
            Err(notify::Error::generic("watch")),
        ] {
            assert_eq!(batch([Ok(outputs(800)), event, Ok(outputs(1))]), None);
        }
    }

    #[test]
    fn oversized_batches_fall_back_without_sending_a_partial_list() {
        assert_eq!(batch([Ok(outputs(ONE_FOLDER + 1))]), None);
        assert_eq!(batch([Ok(outputs(30_000))]), None);
        let paths = (0..400).map(|i| PathBuf::from(format!("/w/build/{}-{i}", "x".repeat(200)))).collect();
        let long = Event { paths, ..Event::default() };
        assert_eq!(batch([Ok(long)]), None);
    }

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
        let end = Instant::now() + Duration::from_secs(5);
        while let Some(wait) = end.checked_duration_since(Instant::now())
            && told.recv_timeout(wait).is_ok()
        {}
        assert_eq!(told.try_recv(), Err(std::sync::mpsc::TryRecvError::Disconnected));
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
        let mut files = Event::new(EventKind::Create(CreateKind::File));
        for n in 0..MOST {
            files.paths.push(PathBuf::from(format!("/w/{n}")));
        }
        assert_eq!(batch([Ok(files.clone())]).unwrap().len(), MOST);
        files.paths.push("/w/0".into());
        assert_eq!(batch([Ok(files.clone())]).unwrap().len(), MOST);
        files.paths.push(PathBuf::from(format!("/w/{MOST}")));
        assert_eq!(batch([Ok(files)]), None);
    }

    #[test]
    fn changes_to_ignore_rules_in_ancestors_refresh_every_open_folder() {
        let git = Git { top: "/w/web".into(), own: "/w/web/.git".into(), shared: "/w/web/.git".into() };
        let root = Path::new("/w/web/apps/api");
        for path in [".gitignore", "apps/.gitignore", "apps/api/.gitignore"] {
            let mut found = Found::default();
            found.read(root, Some(&git), Ok(Event::default().add_path(git.top.join(path))));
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
