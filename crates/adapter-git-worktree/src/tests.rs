use std::{sync::atomic::Ordering, time::Duration};

use super::*;

static GO: AtomicBool = AtomicBool::new(false);

/// 1 回コミットしたリポジトリ。
fn repository(root: &Path) -> PathBuf {
    let folder = root.canonicalize().unwrap().join("web app");
    std::fs::create_dir_all(folder.join("packages/a")).unwrap();
    std::fs::write(folder.join("packages/a/x"), "1").unwrap();
    run(&folder, &["init", "-q", "-b", "main"]);
    for (key, value) in [("user.name", "t"), ("user.email", "t@example.com"), ("commit.gpgsign", "false")] {
        run(&folder, &["config", key, value]);
    }
    run(&folder, &["add", "."]);
    run(&folder, &["commit", "-qm", "first"]);
    folder
}

/// origin のあるリポジトリ。返すのは、手元のものと origin。
fn with_origin(root: &Path) -> (PathBuf, PathBuf) {
    let project = repository(root);
    let origin = root.canonicalize().unwrap().join("origin.git");
    run(&project, &["clone", "-q", "--bare", ".", origin.to_str().unwrap()]);
    run(&project, &["remote", "add", "origin", origin.to_str().unwrap()]);
    run(&project, &["fetch", "-q", "origin"]);
    (project, origin)
}

fn run(folder: &Path, args: &[&str]) -> String {
    git(folder, args).unwrap()
}

fn commit(folder: &Path) {
    run(folder, &["commit", "-q", "--allow-empty", "-m", "work"]);
}

fn make(project: &Path, branch: Branch) -> Result<PathBuf, WorktreeError> {
    make_from(project, "", branch)
}

fn make_from(project: &Path, from: &str, branch: Branch) -> Result<PathBuf, WorktreeError> {
    let trees = GitWorktrees::default();
    let made = trees.create(project, &trees.base(project, from, &GO)?, branch, "", &GO)?;
    assert!(!made.incomplete);
    Ok(made.folder.into())
}

/// 消すのは待たないので、消えるまで待つ。
fn gone(folder: &Path) {
    let start = std::time::Instant::now();
    while folder.exists() {
        assert!(start.elapsed().as_secs() < 20, "{:?}", std::fs::read_dir(folder).map(Iterator::collect::<Vec<_>>));
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn hook(project: &Path, body: &str) {
    let hook = project.join(".git/hooks/post-checkout");
    std::fs::create_dir_all(hook.parent().unwrap()).unwrap();
    std::fs::write(&hook, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&hook, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
}

fn near(project: &Path, title: &str) -> PathBuf {
    make(project, Branch::Near(title)).unwrap()
}

fn check(project: &Path, folder: &Path) -> Result<(), WorktreeError> {
    GitWorktrees::default().check(project, folder)
}

fn remove(project: &Path, folder: &Path) -> Result<(), WorktreeError> {
    GitWorktrees::default().remove(project, folder)
}

fn has(project: &Path, branch: &str) -> bool {
    exists(project, &format!("refs/heads/{branch}"))
}

fn text(path: &Path) -> String {
    path.display().to_string()
}

#[test]
fn a_task_gets_its_own_branch_and_folder_that_go_away_only_when_nothing_is_lost() {
    let root = tempfile::tempdir().unwrap();
    let project = repository(root.path());
    let first = near(&project, "Fix the login!");
    assert!(first.ends_with("web app.worktrees/fix-the-login"), "{first:?}");
    assert_eq!(run(&first, &["branch", "--show-current"]), "fix-the-login");
    let second = near(&project, "fix the login");
    assert!(second.ends_with("fix-the-login-2"));
    let third = near(&project, "ログインを直す");
    assert!(third.ends_with("task"));

    std::fs::write(first.join("new"), "").unwrap();
    assert_eq!(remove(&project, &first), Err(WorktreeError::Changed(text(&first))));
    assert!(first.join("new").exists());
    run(&first, &["add", "."]);
    run(&first, &["commit", "-qm", "work"]);
    remove(&project, &first).unwrap();
    assert!(!first.exists() && has(&project, "fix-the-login"), "取り込んでいないブランチは残す");

    // 手で消したもの
    std::fs::remove_dir_all(&third).unwrap();
    remove(&project, &third).unwrap();
    remove(&project, &second).unwrap();
    assert!(!has(&project, "fix-the-login-2") && !has(&project, "task"));
    assert_eq!(trees(&project).unwrap().len(), 1);
    // もう無いものを、もう一度
    remove(&project, &second).unwrap();
}

#[test]
fn what_was_set_aside_and_the_empty_place_are_cleaned_up() {
    let root = tempfile::tempdir().unwrap();
    let project = repository(root.path());
    let tree = near(&project, "a");
    std::fs::write(project.join(".git/info/exclude"), "/cache\n").unwrap();
    // 書き込めないフォルダ（Go のモジュールの写しなど）
    std::fs::create_dir(tree.join("cache")).unwrap();
    std::fs::write(tree.join("cache/x"), "").unwrap();
    std::fs::set_permissions(tree.join("cache"), std::os::unix::fs::PermissionsExt::from_mode(0o555)).unwrap();
    remove(&project, &tree).unwrap();
    gone(tree.parent().unwrap());
}

#[test]
fn a_chosen_name_is_used_as_it_is_or_refused() {
    let root = tempfile::tempdir().unwrap();
    let (project, _) = with_origin(root.path());
    let exact = |name| make(&project, Branch::Exact(name));
    let tree = exact("fix/ログイン").unwrap();
    assert!(tree.ends_with("fix-ログイン"), "{tree:?}");
    assert_eq!(run(&tree, &["branch", "--show-current"]), "fix/ログイン");
    for bad in ["a b", "-x", "a..b", "x.lock", "", "@{-1}"] {
        assert_eq!(exact(bad), Err(WorktreeError::BranchName(bad.into())), "{bad}");
    }
    // main は手元にも origin にもある。fix/ログイン があるので、fix も、fix/ログイン/x も作れない
    run(&project, &["update-ref", "refs/remotes/origin/theirs", "HEAD"]);
    for old in ["main", "theirs", "fix", "fix/ログイン/x"] {
        assert_eq!(exact(old), Err(WorktreeError::BranchTaken(old.into())), "{old}");
    }
    // フォルダの名前だけが重なる
    assert!(exact("fix-ログイン").unwrap().ends_with("fix-ログイン-2"));
}

#[test]
fn a_suggested_name_is_made_usable() {
    let root = tempfile::tempdir().unwrap();
    let project = repository(root.path());
    let name = |text: &str| run(&near(&project, text), &["branch", "--show-current"]);
    assert_eq!(name("feat/Add project name\n"), "feat/add-project-name");
    assert_eq!(name("feat/add-project-name"), "feat/add-project-name-2");
    run(&project, &["branch", "docs"]);
    assert_eq!(name("docs/readme"), "docs-readme", "docs があると、その下には作れない");
    assert_eq!(branch::slug("  A--b/../c  "), "a-b/c");
    assert_eq!(branch::slug(&"long ".repeat(20)).len(), 39);
}

#[test]
fn worktrees_are_kept_apart_by_repository_in_the_chosen_place_and_older_ones_stay_where_they_are() {
    let root = tempfile::tempdir().unwrap();
    let place = root.path().canonicalize().unwrap();
    let project = repository(&place);
    let before = near(&project, "a");
    let chosen = project.join("../trees");
    let trees = GitWorktrees::new(move |_| Some(chosen.clone()));
    let make = |trees: &GitWorktrees| {
        let base = trees.base(&project, "", &GO)?;
        trees.create(&project, &base, Branch::Near("b"), "", &GO).map(|made| PathBuf::from(made.folder))
    };
    let made = make(&trees).unwrap();
    assert_eq!(made, place.join("trees").join(project.file_name().unwrap()).join("b"));
    // 使っている名前は、新しい場所で見る
    let names = Names { worktree: "b".into(), branch: "c".into() };
    assert_eq!(trees.usable(&project, names).unwrap().worktree, "b-2");
    // 場所を変える前のものも、後のものも消せる
    for folder in [&before, &made] {
        trees.remove(&project, folder).unwrap();
        assert!(!folder.exists());
    }
    let file = place.join("file");
    std::fs::write(&file, "").unwrap();
    let refused = make(&GitWorktrees::new(move |_| Some(file.clone())));
    assert!(matches!(refused, Err(WorktreeError::Place(..))), "{refused:?}");
}

#[test]
fn work_starts_from_the_newest_default_branch_of_origin() {
    let root = tempfile::tempdir().unwrap();
    let (project, origin) = with_origin(root.path());
    let trees = GitWorktrees::default();
    // ほかの人が push した
    let other = root.path().join("other");
    run(&project, &["clone", "-q", origin.to_str().unwrap(), other.to_str().unwrap()]);
    run(&other, &["-c", "user.name=t", "-c", "user.email=t@example.com", "commit", "-q", "--allow-empty", "-m", "new"]);
    run(&other, &["push", "-q", "origin", "HEAD"]);
    // 手元は、別のブランチで作業中
    run(&project, &["checkout", "-q", "-b", "mine"]);
    commit(&project);
    let newest = run(&other, &["rev-parse", "HEAD"]);
    assert_eq!(trees.base(&project, "", &GO), Ok(Base { commit: newest.clone(), stale: false }));
    let named = trees.default_base(&project).unwrap();
    assert!(named.starts_with("origin/"), "{named}");
    assert_eq!(trees.base(&project, &named, &GO).unwrap().commit, newest);
    assert_eq!(run(&near(&project, "a"), &["rev-parse", "HEAD"]), newest);
    // つながらない
    std::fs::rename(&origin, root.path().join("moved")).unwrap();
    let again = trees.base(&project, "", &GO);
    assert_eq!(again, Ok(Base { commit: newest.clone(), stale: false }), "取ったばかりなら、取り直さない");
    trees.fetched.lock().unwrap().clear();
    assert_eq!(trees.base(&project, "", &GO), Ok(Base { commit: newest, stale: true }));
    // origin が無い
    let alone = root.path().join("alone");
    std::fs::create_dir(&alone).unwrap();
    let alone = repository(&alone);
    assert_eq!(trees.base(&alone, "", &GO), Ok(Base { commit: run(&alone, &["rev-parse", "HEAD"]), stale: false }));
    assert_eq!(trees.default_base(&alone), Some(run(&alone, &["branch", "--show-current"])));
    run(&alone, &["checkout", "-q", "--detach"]);
    assert_eq!(trees.default_base(&alone), None);
}

#[test]
fn work_can_start_from_a_chosen_branch_or_commit() {
    let root = tempfile::tempdir().unwrap();
    let (project, origin) = with_origin(root.path());
    let first = run(&project, &["rev-parse", "HEAD"]);
    run(&project, &["checkout", "-q", "-b", "dev"]);
    commit(&project);
    let dev = run(&project, &["rev-parse", "HEAD"]);
    // 同じ名前のタグがあっても、ブランチのほう
    run(&project, &["tag", "dev", &first]);
    let trees = GitWorktrees::default();
    let base = |from: &str| trees.base(&project, from, &GO);
    let fresh = |commit: &String| Ok(Base { commit: commit.clone(), stale: false });
    assert_eq!([base("dev"), base(&first[..8])], [fresh(&dev), fresh(&first)]);
    let folder = make_from(&project, "dev", Branch::Near("from dev")).unwrap();
    assert_eq!(run(&folder, &["rev-parse", "HEAD"]), dev);
    // 起点には追わせない。うっかり、起点に push しないように
    assert!(git(&folder, &["rev-parse", "--verify", "@{upstream}"]).is_err());
    // ほかの人が push して、まだ手元に無いもの
    run(&project, &["push", "-q", origin.to_str().unwrap(), "refs/heads/dev:refs/heads/theirs/new"]);
    assert!(!exists(&project, &tracked("origin", "theirs/new")));
    assert_eq!(base("origin/theirs/new"), fresh(&dev));
    for wrong in ["typo", "origin/typo", "-x", "--all"] {
        assert_eq!(base(wrong), Err(WorktreeError::UnknownBase(wrong.into())), "{wrong}");
    }
    // 何もしていなければ、ブランチも消す。進んでいれば、残す
    let unused = make_from(&project, "dev", Branch::Near("unused")).unwrap();
    commit(&folder);
    for folder in [&folder, &unused] {
        remove(&project, folder).unwrap();
    }
    assert_eq!([has(&project, "from-dev"), has(&project, "unused")], [true, false]);
}

#[test]
fn work_goes_on_in_a_branch_that_exists_and_the_branch_stays() {
    let root = tempfile::tempdir().unwrap();
    let (project, origin) = with_origin(root.path());
    let existing = |name| make_from(&project, name, Branch::Existing(name));
    run(&project, &["branch", "fix/a"]);
    let here = existing("fix/a").unwrap();
    assert!(here.ends_with("web app.worktrees/fix-a"), "{here:?}");
    assert_eq!(run(&here, &["branch", "--show-current"]), "fix/a");
    // もう使っているもの。本体で使っているものも
    assert_eq!(existing("fix/a"), Err(WorktreeError::BranchInUse(text(&here))));
    assert_eq!(existing("main"), Err(WorktreeError::BranchInUse(text(&project))));
    // 取り込み済みと同じ所を指していても、初めからあったブランチは消さない
    remove(&project, &here).unwrap();
    assert!(!here.exists() && has(&project, "fix/a"));
    // origin にだけあるものは、手元にも作り、そこへ push できるようにする
    run(&project, &["push", "-q", origin.to_str().unwrap(), "main:refs/heads/theirs"]);
    let theirs = existing("origin/theirs").unwrap();
    let upstream = ["rev-parse", "--abbrev-ref", "@{upstream}"];
    assert_eq!([run(&theirs, &["branch", "--show-current"]), run(&theirs, &upstream)], ["theirs", "origin/theirs"]);
    commit(&theirs);
    remove(&project, &theirs).unwrap();
    assert!(has(&project, "theirs"), "取り込んでいない");
    assert_eq!(
        existing("origin/theirs"),
        Err(WorktreeError::BranchTaken("theirs".into())),
        "手元のものは、別に進んでいる"
    );
    assert_eq!(existing("typo"), Err(WorktreeError::UnknownBase("typo".into())));
}

#[test]
fn the_folder_can_have_a_name_of_its_own() {
    let root = tempfile::tempdir().unwrap();
    let (project, _) = with_origin(root.path());
    let trees = GitWorktrees::default();
    let base = trees.base(&project, "", &GO).unwrap();
    let create = |branch, name: &str| trees.create(&project, &base, branch, name, &GO);
    let made = |branch, name: &str| PathBuf::from(create(branch, name).unwrap().folder);
    let [own, near] = [made(Branch::Exact("fix/a"), "検索"), made(Branch::Near("n"), "b c")];
    let name = |folder: &Path| text(Path::new(folder.file_name().unwrap()));
    assert_eq!([&own, &near].map(|folder| name(folder)), ["検索", "b c"]);
    assert_eq!([&own, &near].map(|folder| run(folder, &["branch", "--show-current"])), ["fix/a", "n"]);
    for odd in ["a/b", ".a", "-a", "a:b", "a\nb"] {
        assert_eq!(create(Branch::Near("x"), odd), Err(WorktreeError::FolderName(odd.into())));
    }
    let place = |folder: &str| Place::New { branch: String::new(), base: String::new(), folder: folder.into() };
    let taken = WorktreeError::FolderTaken("検索".into());
    assert_eq!(trees.check_place(&project, &place(" 検索 ")), Err(taken.clone()));
    assert_eq!(trees.check_place(&project, &place("新しい")), Ok(()));
    assert_eq!(create(Branch::Near("x"), "検索"), Err(taken));
    assert!(!has(&project, "x"), "断ったときは、ブランチも作らない");
    let usable = |worktree: &str, branch: &str| {
        let names = Names { worktree: worktree.into(), branch: branch.into() };
        trees.usable(&project, names).map(|names| [names.worktree, names.branch])
    };
    assert_eq!(usable("B/ C!", "Fix A!"), Ok(["b-c".into(), "fix-a".into()]));
    assert_eq!(usable("ABC_1", "PROJ-1/New_Page"), Ok(["ABC_1".into(), "PROJ-1/New_Page".into()]));
    assert_eq!(usable("x", "fix/a"), Ok(["x".into(), "fix/a-2".into()]));
    std::fs::create_dir(own.with_file_name("b-c")).unwrap();
    assert_eq!(usable("b c", "feat/z"), Ok(["b-c-2".into(), "feat/z".into()]));
    // フォルダの名前が違っても、作ったブランチは一緒に消える
    remove(&project, &own).unwrap();
    assert!(!has(&project, "fix/a"));
    // 途中で切り替えたブランチは、このタスクのために作ったものではない
    run(&near, &["switch", "-q", "-c", "other"]);
    remove(&project, &near).unwrap();
    assert!(has(&project, "other") && has(&project, "n"));
}

#[test]
fn branches_made_on_the_remote_are_found_after_asking_for_them() {
    let root = tempfile::tempdir().unwrap();
    let (project, _) = with_origin(root.path());
    let trees = GitWorktrees::default();
    let has = |name: &str| trees.branches(&project).unwrap().iter().any(|branch| branch.name == name);
    // ほかの人が、origin にだけ作った
    let origin = PathBuf::from(run(&project, &["remote", "get-url", "origin"]));
    run(&origin, &["branch", "theirs-new", "main"]);
    assert!(!has("origin/theirs-new"));
    assert!(trees.refresh(&project) && has("origin/theirs-new"));
    run(&project, &["remote", "set-url", "origin", "/no/such/place"]);
    assert!(!trees.refresh(&project) && has("origin/theirs-new"), "取れなくても、手元にあるものは残る");
    run(&project, &["remote", "remove", "origin"]);
    assert!(trees.refresh(&project), "リモートが無ければ、することが無い");
}

#[test]
fn mistakes_that_can_be_seen_at_once_are_told_before_anything_is_made() {
    let root = tempfile::tempdir().unwrap();
    let (project, _) = with_origin(root.path());
    let trees = GitWorktrees::default();
    let check = |place: Place| trees.check_place(&project, &place);
    let new = |branch: &str, base: &str| Place::New { branch: branch.into(), base: base.into(), folder: String::new() };
    let existing = |branch: &str| Place::Existing { branch: branch.into(), folder: String::new() };
    for fine in [Place::Project, new("", ""), new(" x ", " main "), new("", "HEAD"), new("", "origin/not-yet")] {
        assert_eq!(check(fine.clone()), Ok(()), "{fine:?}");
    }
    assert_eq!(check(new("a b", "")), Err(WorktreeError::BranchName("a b".into())));
    assert_eq!(check(new("main", "")), Err(WorktreeError::BranchTaken("main".into())));
    assert_eq!(check(new("", "typo")), Err(WorktreeError::UnknownBase("typo".into())));
    assert_eq!(check(existing("main")), Err(WorktreeError::BranchInUse(text(&project))));
    assert_eq!(check(existing("typo")), Err(WorktreeError::UnknownBase("typo".into())));
    let plain = root.path().join("plain");
    std::fs::create_dir(&plain).unwrap();
    assert_eq!(trees.check_place(&plain, &Place::Project), Ok(()));
    assert_eq!(trees.check_place(&plain, &new("", "")), Err(WorktreeError::Unavailable));
}

#[test]
fn branches_are_listed_newest_first_with_where_they_are_used() {
    let root = tempfile::tempdir().unwrap();
    let (project, _) = with_origin(root.path());
    run(&project, &["remote", "set-head", "origin", "main"]);
    let later = ["-c", "user.name=t", "-c", "user.email=t@example.com", "commit", "-q", "--allow-empty", "-m", "new"];
    let folder = near(&project, "fix/a");
    std::thread::sleep(Duration::from_millis(1100));
    run(&folder, &later);
    let known =
        |name: &str, remote, folder: Option<&Path>| Known { name: name.into(), remote, folder: folder.map(text) };
    let all = GitWorktrees::default().branches(&project).unwrap();
    let expected =
        [known("fix/a", false, Some(&folder)), known("main", false, Some(&project)), known("origin/main", true, None)];
    assert_eq!(all, expected, "origin/HEAD は、origin/main の別名");
}

#[test]
fn making_can_be_stopped_and_leaves_nothing_behind() {
    let root = tempfile::tempdir().unwrap();
    let (project, _) = with_origin(root.path());
    let trees = GitWorktrees::default();
    let base = trees.base(&project, "", &GO).unwrap();
    let started = root.path().join("started");
    // 長くかかるフック。中で動かしたものも、一緒に止まる
    hook(&project, &format!("echo $$ > '{}'; echo x > left; sleep 600", started.display()));
    let stop = AtomicBool::new(false);
    let start = std::time::Instant::now();
    let made = std::thread::scope(|scope| {
        let making = scope.spawn(|| trees.create(&project, &base, Branch::Near("x"), "", &stop));
        while std::fs::read_to_string(&started).unwrap_or_default().is_empty() {
            std::thread::sleep(Duration::from_millis(10));
        }
        // 待っている間のものも、やめられる
        let waiting = scope.spawn(|| trees.base(&project, "", &stop));
        stop.store(true, Ordering::Relaxed);
        assert!(matches!(waiting.join().unwrap(), Err(WorktreeError::Stopped) | Ok(_)));
        making.join().unwrap()
    });
    assert_eq!(made, Err(WorktreeError::Stopped));
    assert!(start.elapsed() < Duration::from_secs(30));
    let pid = std::fs::read_to_string(&started).unwrap();
    let alive = || Command::new("/bin/kill").args(["-0", pid.trim()]).output().unwrap().status.success();
    let end = std::time::Instant::now();
    while alive() {
        assert!(end.elapsed().as_secs() < 20, "フックが残った");
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(!has(&project, "x") && git::trees(&project).unwrap().len() == 1);
    gone(&project.with_file_name("web app.worktrees"));
    // 同じ名前で、やり直せる
    std::fs::remove_file(project.join(".git/hooks/post-checkout")).unwrap();
    assert!(near(&project, "x").ends_with("x"));
}

#[test]
fn ignored_files_that_are_listed_are_copied_and_nothing_else() {
    let root = tempfile::tempdir().unwrap();
    let project = repository(root.path());
    let write = |path: &str, text: &str| {
        let path = project.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write(".git/info/exclude", ".env*\nnode_modules\nsecrets\nconfig\n*.pem\nlink\n");
    for path in [
        ".env",
        ".env.sample",
        "packages/a/.env",
        "packages/b/.env",
        "日本語 フォルダ/.env",
        "secrets/deep/a",
        "config/one.json",
        "config/two.json",
        "node_modules/x/.env",
        "a.pem",
        "new",
    ] {
        write(path, path);
    }
    std::os::unix::fs::symlink("/nowhere", project.join("link")).unwrap();
    // 書いていなければ、何も写さない
    assert!(!near(&project, "none").join(".env").exists());
    // new は、git が無視していない。写すと、差分になる
    write(".worktreeinclude", "# 写すもの\n.env\nlink\nnew\nsecrets/\nconfig/one.json\n!packages/b/.env\n");
    let tree = near(&project, "some");
    let has = |path: &str| tree.join(path).symlink_metadata().is_ok();
    for path in [".env", "packages/a/.env", "日本語 フォルダ/.env", "secrets/deep/a", "config/one.json"] {
        assert_eq!(std::fs::read_to_string(tree.join(path)).unwrap(), path);
    }
    assert_eq!(std::fs::read_link(tree.join("link")).unwrap(), Path::new("/nowhere"));
    for path in [".env.sample", "packages/b/.env", "config/two.json", "node_modules", "a.pem", "new"] {
        assert!(!has(path), "{path}");
    }
    remove(&project, &tree).unwrap();
    assert!(!tree.exists(), "写したものは、変更に数えない");
}

#[test]
fn what_cannot_be_copied_is_told_and_nothing_is_overwritten() {
    let root = tempfile::tempdir().unwrap();
    let (project, _) = with_origin(root.path());
    // 起点では、local は管理しているファイルで、away は外へのリンク
    let outside = root.path().canonicalize().unwrap().join("outside");
    std::fs::create_dir(&outside).unwrap();
    std::fs::write(project.join("local"), "tracked").unwrap();
    std::os::unix::fs::symlink(&outside, project.join("away")).unwrap();
    run(&project, &["add", "."]);
    run(&project, &["commit", "-qm", "both"]);
    run(&project, &["push", "-q", "origin", "HEAD"]);
    run(&project, &["checkout", "-q", "HEAD~1"]);
    std::fs::write(project.join(".git/info/exclude"), "/local\n/away\n/.env\n/.worktreeinclude\n").unwrap();
    std::fs::create_dir(project.join("away")).unwrap();
    for path in ["local", "away/x", ".env"] {
        std::fs::write(project.join(path), "mine").unwrap();
    }
    let trees = GitWorktrees::default();
    let make = |listed: &str| {
        std::fs::write(project.join(".worktreeinclude"), listed).unwrap();
        trees.create(&project, &trees.base(&project, "", &GO).unwrap(), Branch::Near("x"), "", &GO).unwrap()
    };
    let kept = make("local\n");
    assert_eq!(
        (std::fs::read_to_string(Path::new(&kept.folder).join("local")).unwrap().as_str(), kept.incomplete),
        ("tracked", false)
    );
    let partly = make("away/x\n.env\n");
    assert!(partly.incomplete && Path::new(&partly.folder).join(".env").exists());
    assert!(!outside.join("x").exists());
}

#[test]
fn a_branch_goes_away_only_after_it_is_merged() {
    let root = tempfile::tempdir().unwrap();
    let (project, _) = with_origin(root.path());
    let pushed = near(&project, "pushed");
    commit(&pushed);
    run(&pushed, &["push", "-q", "-u", "origin", "HEAD"]);
    remove(&project, &pushed).unwrap();
    assert!(has(&project, "pushed"), "push しただけのブランチ");
    let here = near(&project, "here");
    commit(&here);
    run(&project, &["merge", "-q", "here"]);
    remove(&project, &here).unwrap();
    assert!(!has(&project, "here"), "手元に取り込んだ");
    // 手元の main に含まれない、origin だけに取り込むコミット
    let there = near(&project, "there");
    run(&there, &["commit", "-q", "--allow-empty", "-m", "remote only"]);
    run(&there, &["push", "-q", "origin", "HEAD:main"]);
    assert_eq!(run(&project, &["rev-list", "--count", "HEAD..there"]), "1");
    remove(&project, &there).unwrap();
    assert!(!has(&project, "there"), "origin に取り込んだ");
    let other = near(&project, "other");
    run(&other, &["checkout", "-q", "-b", "develop"]);
    remove(&project, &other).unwrap();
    assert!(has(&project, "develop") && has(&project, "other"), "途中で切り替えたブランチ");
}

#[test]
fn a_project_inside_a_repository_stays_inside_and_other_folders_are_left_alone() {
    let root = tempfile::tempdir().unwrap();
    let project = repository(root.path());
    let inner = near(&project.join("packages/a"), "x");
    assert!(inner.ends_with("web app.worktrees/x/packages/a") && inner.join("x").exists(), "{inner:?}");
    remove(&project, &inner).unwrap();
    assert!(!inner.exists());
    let trees = GitWorktrees::default();
    assert!(trees.available(&project) && !trees.available(root.path()));
    assert_eq!(make(root.path(), Branch::Near("x")), Err(WorktreeError::Unavailable));
    let empty = root.path().join("empty");
    std::fs::create_dir(&empty).unwrap();
    run(&empty, &["init", "-q"]);
    assert!(!trees.available(&empty), "まだコミットが無い");
}

#[test]
fn nothing_is_lost_without_being_told() {
    let root = tempfile::tempdir().unwrap();
    let project = repository(root.path());
    // まだ足していないファイルを見せない設定
    run(&project, &["config", "status.showUntrackedFiles", "no"]);
    let hidden = near(&project, "hidden");
    std::fs::write(hidden.join("new"), "").unwrap();
    assert_eq!(remove(&project, &hidden), Err(WorktreeError::Changed(text(&hidden))));
    // どのブランチにも無いコミット
    let detached = near(&project, "detached");
    run(&detached, &["checkout", "-q", "--detach"]);
    commit(&detached);
    assert_eq!(remove(&project, &detached), Err(WorktreeError::Detached(text(&detached))));
    run(&detached, &["branch", "kept"]);
    remove(&project, &detached).unwrap();
    // 中の、無視されたフォルダにある worktree
    let outer = near(&project, "outer");
    std::fs::write(project.join(".git/info/exclude"), "/inner\n").unwrap();
    run(&outer, &["worktree", "add", "-q", "-b", "inner", "inner"]);
    assert_eq!(remove(&project, &outer), Err(WorktreeError::Nested(text(&outer.join("inner")))));
    assert!(hidden.exists() && outer.exists());
    // もう無いものは、数えない
    std::fs::remove_dir_all(outer.join("inner")).unwrap();
    assert_eq!(check(&project, &outer), Ok(()));
    let locked = near(&project, "locked");
    run(&project, &["worktree", "lock", locked.to_str().unwrap()]);
    assert_eq!(remove(&project, &locked), Err(WorktreeError::Pinned(text(&locked))));
    // 見えないようにしたファイルの変更
    let marked = near(&project, "marked");
    run(&marked, &["update-index", "--skip-worktree", "packages/a/x"]);
    assert_eq!(check(&project, &marked), Ok(()));
    std::fs::write(marked.join("packages/a/x"), "mine").unwrap();
    assert_eq!(remove(&project, &marked), Err(WorktreeError::Changed(text(&marked))));
}

#[test]
fn marked_files_cannot_hide_a_change_of_mode_kind_or_link_target() {
    use std::{
        fs,
        os::unix::fs::{PermissionsExt, symlink},
    };

    let root = tempfile::tempdir().unwrap();
    let project = repository(root.path());
    let file = "packages/a/x";
    let link = "packages/a/link";
    symlink("missing", project.join(link)).unwrap();
    run(&project, &["add", link]);
    commit(&project);

    let tree = near(&project, "marked");
    run(&tree, &["update-index", "--assume-unchanged", file, link]);
    assert_eq!(check(&project, &tree), Ok(()), "元から切れたリンクは、そのままならよい");
    let refused = || assert_eq!(remove(&project, &tree), Err(WorktreeError::Changed(text(&tree))));
    fs::set_permissions(tree.join(file), PermissionsExt::from_mode(0o755)).unwrap();
    refused();
    fs::remove_file(tree.join(file)).unwrap();
    symlink("missing", tree.join(file)).unwrap();
    refused();
    assert_eq!(fs::read_link(tree.join(file)).unwrap(), Path::new("missing"));
    fs::remove_file(tree.join(file)).unwrap();
    refused();
    fs::write(tree.join(file), "1").unwrap();
    fs::remove_file(tree.join(link)).unwrap();
    symlink("missing\n", tree.join(link)).unwrap();
    refused();

    let sparse = near(&project, "sparse");
    run(&sparse, &["sparse-checkout", "set", "elsewhere"]);
    assert!(!sparse.join(file).exists());
    remove(&project, &sparse).unwrap();
}

#[test]
fn a_submodule_is_kept_only_when_it_was_fetched() {
    let root = tempfile::tempdir().unwrap();
    let project = repository(root.path());
    let library = root.path().join("library");
    std::fs::create_dir(&library).unwrap();
    let library = repository(&library);
    let allow = ["-c", "protocol.file.allow=always"];
    run(&project, &[&allow[..], &["submodule", "add", "-q", library.to_str().unwrap(), "lib"]].concat());
    run(&project, &["commit", "-qm", "sub"]);
    let [plain, fetched] = ["plain", "fetched"].map(|title| near(&project, title));
    remove(&project, &plain).unwrap();
    assert!(!plain.exists());
    run(&fetched, &[&allow[..], &["submodule", "update", "-q", "--init"]].concat());
    assert_eq!(remove(&project, &fetched), Err(WorktreeError::Submodule(text(&fetched))));
}

#[test]
fn old_discarded_changes_survive_removal_even_if_their_numbers_collide() {
    use std::{fs, os::unix::fs::MetadataExt};

    for linked in [false, true] {
        let root = tempfile::tempdir().unwrap();
        let main = repository(root.path());
        let project = if linked { near(&main, "parent") } else { main.clone() };
        let child = near(&project, "child");
        let shelf = |tree: &Path| PathBuf::from(run(tree, &["rev-parse", "--absolute-git-dir"])).join("discarded");
        let (shared, owner, mine) = (shelf(&main), shelf(&project), shelf(&child));
        for (folder, text) in [(&shared, "main"), (&mine, "task")] {
            fs::create_dir_all(folder.join("1")).unwrap();
            fs::write(folder.join("1/list.json"), "[]").unwrap();
            fs::write(folder.join("1/0"), text).unwrap();
        }
        let registered = trees(&project).unwrap().into_iter().find(|tree| tree.real == child).unwrap();
        // 登録を外せなければ、一覧も元に戻る
        assert!(shelf::pass_on(&project, &registered, || Err("busy".into())).is_err());
        assert!(!shared.join("2").exists() && !owner.join("2").exists());
        assert_eq!(fs::read_to_string(mine.join("1/0")).unwrap(), "task");
        if linked {
            // 引き継ぎ先にリンクを作れなければ、登録も作業フォルダも消さない
            fs::remove_dir(&owner).unwrap();
            fs::write(&owner, "busy").unwrap();
            assert!(matches!(remove(&project, &child), Err(WorktreeError::Stuck { .. })));
            assert!(child.exists() && mine.join("1/0").exists());
            fs::remove_file(&owner).unwrap();
        } else {
            // 作業フォルダだけは先に消してある
            fs::remove_dir_all(&child).unwrap();
        }
        remove(&project, &child).unwrap();
        assert_eq!(fs::read_to_string(shared.join("1/0")).unwrap(), "main");
        assert_eq!(fs::read_to_string(shared.join("2/0")).unwrap(), "task");
        if linked {
            assert_eq!(
                fs::metadata(owner.join("2")).unwrap().ino(),
                fs::metadata(shared.join("2/list.json")).unwrap().ino()
            );
        }
    }
}

#[test]
fn a_shelf_link_must_be_releasable_before_git_starts_deleting_the_registration() {
    use std::{
        fs,
        os::unix::fs::{MetadataExt, PermissionsExt},
    };
    let root = tempfile::tempdir().unwrap();
    let main = repository(root.path());
    let child = near(&main, "child");
    let record = PathBuf::from(run(&child, &["rev-parse", "--absolute-git-dir"]));
    let mine = record.join("discarded");
    let shared = main.join(".git/discarded/1");
    fs::create_dir_all(&shared).unwrap();
    let list = shared.join("list.json");
    fs::write(&list, "[]").unwrap();
    fs::create_dir_all(&mine).unwrap();
    fs::hard_link(&list, mine.join("1")).unwrap();
    fs::set_permissions(&mine, PermissionsExt::from_mode(0o555)).unwrap();
    assert!(matches!(remove(&main, &child), Err(WorktreeError::Stuck { .. })));
    fs::set_permissions(&mine, PermissionsExt::from_mode(0o755)).unwrap();
    assert!(child.exists() && record.join("HEAD").exists() && record.join("index").exists());
    let registered = trees(&main).unwrap().into_iter().find(|tree| tree.real == child).unwrap();
    assert!(shelf::pass_on(&main, &registered, || Err("busy".into())).is_err());
    assert_eq!(fs::metadata(&list).unwrap().nlink(), 2);
    // git が登録を壊してから失敗しても、本体からは戻せる
    let broken = || {
        fs::remove_file(record.join("HEAD")).unwrap();
        Err("broken".into())
    };
    assert!(shelf::pass_on(&main, &registered, broken).is_err());
    assert_eq!(fs::metadata(&list).unwrap().nlink(), 1);
}

#[test]
fn an_unrelated_shelf_with_the_same_number_cannot_be_claimed() {
    use std::fs;
    let root = tempfile::tempdir().unwrap();
    let main = repository(root.path());
    let project = near(&main, "parent");
    let child = near(&project, "child");
    let shelf = |tree: &Path| PathBuf::from(run(tree, &["rev-parse", "--absolute-git-dir"])).join("discarded");
    let (shared, owner, mine) = (shelf(&main), shelf(&project), shelf(&child));
    fs::create_dir_all(shared.join("1")).unwrap();
    fs::write(shared.join("1/list.json"), "[]").unwrap();
    fs::create_dir_all(&mine).unwrap();
    fs::write(mine.join("1"), "[]").unwrap();
    assert!(matches!(remove(&project, &child), Err(WorktreeError::Stuck { .. })));
    assert!(child.exists() && mine.join("1").exists() && !owner.join("1").exists());
    assert!(shared.join("1/list.json").exists());
}

#[test]
fn only_the_registration_of_this_task_goes_away() {
    let root = tempfile::tempdir().unwrap();
    let project = repository(root.path());
    let [gone, away] = ["gone", "away"].map(|title| near(&project, title));
    std::fs::remove_dir_all(&gone).unwrap();
    let elsewhere = root.path().join("unplugged");
    std::fs::rename(&away, &elsewhere).unwrap();
    remove(&project, &gone).unwrap();
    std::fs::rename(&elsewhere, &away).unwrap();
    git(&away, &["status"]).expect("見えていなかった worktree の登録は残る");
    // 置き場所ごと見えない
    let disk = root.path().canonicalize().unwrap().join("disk/trees/x");
    run(&project, &["worktree", "add", "-q", "-b", "x", disk.to_str().unwrap()]);
    std::fs::rename(root.path().join("disk"), &elsewhere).unwrap();
    assert_eq!(remove(&project, &disk), Err(WorktreeError::Away(text(&disk))));
}

#[test]
fn the_worktree_the_project_itself_lives_in_is_never_removed() {
    let root = tempfile::tempdir().unwrap();
    let main = repository(root.path());
    let project = root.path().canonicalize().unwrap().join("feature");
    run(&main, &["worktree", "add", "-q", "-b", "feature", project.to_str().unwrap()]);
    std::fs::write(main.join(".git/info/exclude"), "/.trees\n").unwrap();
    // プロジェクトの中に置いた worktree
    let inside = project.join(".trees/x");
    run(&project, &["worktree", "add", "-q", "-b", "x", inside.to_str().unwrap()]);
    run(&project, &["worktree", "remove", inside.to_str().unwrap()]);
    remove(&project, &inside).unwrap();
    assert!(matches!(remove(&project, &project), Err(WorktreeError::Stuck { .. })));
    assert!(matches!(remove(&main, &main), Err(WorktreeError::Stuck { .. })));
    assert!(project.join("packages").exists() && main.join("packages").exists());
}

#[test]
fn a_folder_name_with_separated_accents_is_recognized() {
    let root = tempfile::tempdir().unwrap();
    // Finder や一部の道具が作る、濁点を分けた形
    let parent = root.path().join("フ\u{309a}ロシ\u{3099}ェクト");
    std::fs::create_dir(&parent).unwrap();
    let project = repository(&parent);
    let folder = near(&project, "x");
    remove(&project, &folder).unwrap();
    assert!(!folder.exists());
}

#[test]
fn what_cannot_be_made_is_refused_and_leaves_nothing_behind() {
    let root = tempfile::tempdir().unwrap();
    let (project, _) = with_origin(root.path());
    let left = || (trees(&project).unwrap().len(), run(&project, &["branch"]).lines().count());
    let fresh = project.join("packages/new");
    std::fs::create_dir(&fresh).unwrap();
    std::fs::write(fresh.join("x"), "").unwrap();
    assert_eq!(make(&fresh, Branch::Near("x")), Err(WorktreeError::Unavailable));
    run(&project, &["add", "."]);
    run(&project, &["commit", "-qm", "not pushed"]);
    assert_eq!(make(&fresh, Branch::Near("x")), Err(WorktreeError::NotCommitted(text(&fresh))));
    assert_eq!(left(), (1, 1));
    hook(&project, "echo why >&2; exit 1");
    let failed = make(&project, Branch::Near("x")).unwrap_err();
    assert!(matches!(&failed, WorktreeError::Failed(why) if why.contains("why")), "{failed:?}");
    assert_eq!(left(), (1, 1));
    gone(&project.with_file_name("web app.worktrees"));
}

#[test]
fn a_branch_that_differs_only_in_case_is_never_lost() {
    for packed in [false, true] {
        let root = tempfile::tempdir().unwrap();
        let project = repository(root.path());
        run(&project, &["checkout", "-q", "-b", "PROJ-1"]);
        commit(&project);
        let work = run(&project, &["rev-parse", "HEAD"]);
        run(&project, &["checkout", "-q", "-"]);
        if packed {
            run(&project, &["pack-refs", "--all"]);
        }
        assert_eq!(make(&project, Branch::Exact("proj-1")), Err(WorktreeError::BranchTaken("proj-1".into())));
        let folder = near(&project, "PROJ-1");
        assert!(folder.ends_with("proj-1-2"), "{}", folder.display());
        assert_eq!(run(&project, &["rev-parse", "PROJ-1"]), work);
    }
}

#[test]
fn a_branch_the_disk_takes_for_the_same_one_is_never_lost() {
    let root = tempfile::tempdir().unwrap();
    let project = repository(root.path());
    // git は区別するが、macOS のディスクは区別しない。コミットの無いうちは、起点と同じ所を指す
    run(&project, &["checkout", "-q", "-b", "Élan"]);
    let _ = make(&project, Branch::Exact("élan"));
    assert_eq!(run(&project, &["branch", "--show-current"]), "Élan");
    run(&project, &["rev-parse", "--verify", "HEAD"]);
}

#[test]
fn a_task_keeps_its_work_beside_a_group_that_differs_only_in_case() {
    let root = tempfile::tempdir().unwrap();
    let project = repository(root.path());
    run(&project, &["branch", "Fix/a"]);
    let folder = near(&project, "fix/b");
    commit(&folder);
    let work = run(&folder, &["rev-parse", "HEAD"]);
    run(&project, &["pack-refs", "--all", "--prune"]);
    assert_eq!(run(&folder, &["rev-parse", "HEAD"]), work);
    assert_eq!(run(&folder, &["branch", "--show-current"]), "fix-b");
    assert_eq!(make(&project, Branch::Exact("fix/c")), Err(WorktreeError::BranchTaken("fix/c".into())));
    // 下にブランチがある名前も、使えない
    assert!(near(&project, "fix").ends_with("fix-2"));
}

#[test]
fn two_apps_that_make_the_same_task_at_once_do_not_break_each_other() {
    let root = tempfile::tempdir().unwrap();
    let project = repository(root.path());
    for n in 0..6 {
        let title = format!("same-{n}");
        // `make` は毎回別の GitWorktrees を使うので、別のアプリと同じく、順番を待たない
        let made = std::thread::scope(|scope| {
            let both = [(); 2].map(|()| scope.spawn(|| make(&project, Branch::Near(&title))));
            both.map(|one| one.join().unwrap())
        });
        assert!(made.iter().any(Result::is_ok), "{title}: {made:?}");
        for folder in made.into_iter().flatten() {
            run(&folder, &["rev-parse", "--verify", "HEAD"]);
        }
    }
}

#[test]
fn a_copied_secret_never_shows_up_as_something_to_commit() {
    let root = tempfile::tempdir().unwrap();
    let project = repository(root.path());
    let write = |path: &str, text: &str| std::fs::write(project.join(path), text).unwrap();
    write(".gitignore", ".env\n");
    run(&project, &["add", "."]);
    run(&project, &["commit", "-qm", "ignore"]);
    // 無視の決まりを足したが、まだコミットしていない
    write(".gitignore", ".env\nkey.json\nmade\nsecrets/\n");
    write(".git/info/exclude", ".worktreeinclude\n");
    write(".worktreeinclude", ".env\nkey.json\nmade\nsecrets/\n.venv/\n");
    // 中の .gitignore が隠しているもの。それ自身も隠していれば残り、いなければ、一緒に取り除く
    for (name, rule) in [("secrets", "*\n!.gitignore\n"), (".venv", "*\n")] {
        std::fs::create_dir(project.join(name)).unwrap();
        write(&format!("{name}/.gitignore"), rule);
        write(&format!("{name}/a.key"), "secret");
    }
    for name in [".env", "key.json", "made"] {
        write(name, "secret");
    }
    // 自分で写したものではないものは、消さない
    hook(&project, "echo hook > made");
    let trees = GitWorktrees::default();
    let made = trees.create(&project, &trees.base(&project, "", &GO).unwrap(), Branch::Near("a"), "", &GO).unwrap();
    let folder = PathBuf::from(made.folder);
    assert_eq!(run(&folder, &["status", "--porcelain"]), "?? made");
    assert_eq!(std::fs::read_to_string(folder.join(".env")).unwrap(), "secret");
    assert_eq!(std::fs::read_to_string(folder.join("made")).unwrap(), "hook\n");
    assert!(folder.join(".venv/a.key").exists() && !folder.join("secrets").exists());
    assert!(made.incomplete);
}

#[test]
fn looking_at_a_project_never_runs_a_program_it_names() {
    let root = tempfile::tempdir().unwrap();
    let project = repository(root.path());
    let ran = root.path().join("ran");
    let program = format!("touch '{}'; false", ran.display());
    // 足りないものを、書かれたプログラムで取りに行かせる
    for (key, value) in [
        ("core.repositoryformatversion", "1"),
        ("extensions.partialClone", "origin"),
        ("remote.origin.url", "ssh://localhost/x"),
        ("remote.origin.promisor", "true"),
        ("core.sshCommand", &program),
    ] {
        run(&project, &["config", key, value]);
    }
    let tree = run(&project, &["rev-parse", "HEAD^{tree}"]);
    std::fs::remove_file(project.join(".git/objects").join(&tree[..2]).join(&tree[2..])).unwrap();
    assert!(!GitWorktrees::default().available(&project));
    assert!(!ran.exists());
}

/// 用意してあるもの。
fn prepared(project: &Path) -> Vec<PathBuf> {
    let root = project.with_file_name("web app.worktrees");
    let all = std::fs::read_dir(root).into_iter().flatten().flatten().map(|entry| entry.path());
    all.filter(|path| path.file_name().unwrap().to_str().unwrap().starts_with(".preparing-")).collect()
}

#[test]
fn what_was_prepared_becomes_the_same_as_one_made_from_scratch() {
    let root = tempfile::tempdir().unwrap();
    let (project, _) = with_origin(root.path());
    hook(
        &project,
        "echo \"$1 $2 $3 $(pwd -P) $(git branch --show-current)\" >> \"$(git rev-parse --git-common-dir)/ran\"",
    );
    let ran = || std::fs::read_to_string(project.join(".git/ran")).unwrap_or_default();
    let trees = GitWorktrees::default();
    let make = |from: &str, branch| {
        let made = trees.create(&project, &trees.base(&project, from, &GO).unwrap(), branch, "", &GO).unwrap();
        PathBuf::from(made.folder)
    };
    let scratch = make("", Branch::Exact("a"));
    let line = ran();
    std::fs::remove_file(project.join(".git/ran")).unwrap();

    trees.prepare(&project, "").unwrap();
    let ready = prepared(&project);
    assert_eq!((ready.len(), ran().as_str()), (1, ""), "フックは、使うときまで動かさない");
    trees.prepare(&project, "origin/main").unwrap();
    assert_eq!(prepared(&project), ready, "同じものを使い回す");
    let taken = make("", Branch::Exact("b"));
    assert_eq!(prepared(&project), Vec::<PathBuf>::new());
    assert_eq!(ran(), line.replace("/a b\n", "/b b\n").replace("/a a\n", "/b b\n"));
    for tree in [&scratch, &taken] {
        assert_eq!(run(tree, &["status", "--porcelain"]), "");
        assert_eq!(std::fs::read_to_string(tree.join("packages/a/x")).unwrap(), "1");
    }
    check(&project, &taken).unwrap();
    trees.remove(&project, &taken).unwrap();
    assert!(!exists(&project, "refs/heads/b"), "作ったブランチとして、一緒に消える");
}

#[test]
fn what_was_prepared_is_brought_to_the_commit_it_is_made_from() {
    let root = tempfile::tempdir().unwrap();
    let (project, origin) = with_origin(root.path());
    run(&project, &["checkout", "-q", "-b", "dev"]);
    std::fs::write(project.join("packages/a/x"), "2").unwrap();
    std::fs::write(project.join("new"), "n").unwrap();
    run(&project, &["add", "."]);
    run(&project, &["commit", "-qm", "second"]);
    let trees = GitWorktrees::default();
    trees.prepare(&project, "").unwrap();
    // 別のブランチの続きをする
    run(&project, &["checkout", "-q", "main"]);
    let base = trees.base(&project, "dev", &GO).unwrap();
    let made = PathBuf::from(trees.create(&project, &base, Branch::Existing("dev"), "", &GO).unwrap().folder);
    let read = |name: &str| std::fs::read_to_string(made.join(name)).unwrap();
    assert_eq!(
        (read("packages/a/x"), read("new"), run(&made, &["status", "--porcelain"])),
        ("2".into(), "n".into(), String::new())
    );
    assert_eq!(run(&made, &["branch", "--show-current"]), "dev");
    // 用意した後で origin が進んだ。取ってから時間がたっていれば、取り直して、そこに合わせる
    trees.prepare(&project, "").unwrap();
    run(&project, &["push", "-q", origin.to_str().unwrap(), "dev:main"]);
    trees.fetched.lock().unwrap().clear();
    let made = trees.create(&project, &trees.base(&project, "", &GO).unwrap(), Branch::Exact("late"), "", &GO);
    assert_eq!(std::fs::read_to_string(PathBuf::from(made.unwrap().folder).join("new")).unwrap(), "n");
}

#[test]
fn what_was_prepared_and_not_used_leaves_nothing() {
    let root = tempfile::tempdir().unwrap();
    let project = repository(root.path());
    let trees = GitWorktrees::default();
    trees.prepare(&project, "").unwrap();
    let left = prepared(&project).remove(0);
    // 落ちたアプリが残したもの（使われていないプロセスの番号）
    let old = left.with_file_name(".preparing-999999-1");
    run(&project, &["worktree", "add", "-q", "--detach", old.to_str().unwrap()]);
    trees.create(&project, &trees.base(&project, "", &GO).unwrap(), Branch::Exact("a"), "", &GO).unwrap();
    trees.prepare(&project, "").unwrap();
    assert_eq!(prepared(&project).len(), 1, "落ちたアプリのものは、次に用意するときに消す");
    trees.end();
    assert_eq!(prepared(&project), Vec::<PathBuf>::new());
    let registered = run(&project, &["worktree", "list"]);
    assert_eq!(registered.lines().count(), 2, "{registered}");
    // 終えた後は、もう用意しない
    trees.prepare(&project, "").unwrap();
    assert_eq!(prepared(&project), Vec::<PathBuf>::new());
}
