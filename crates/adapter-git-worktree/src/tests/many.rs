//! 中にいくつものリポジトリがあるプロジェクトと、動かしたプロジェクト。

use super::*;

#[test]
fn repositories_side_by_side_get_the_same_branch_in_one_folder() {
    let root = tempfile::tempdir().unwrap();
    let parent = root.path().canonicalize().unwrap().join("all");
    let paths = ["api", "tools/cli"];
    let [api, cli] = paths.map(|path| repository_at(parent.join(path)));
    for path in ["README", "tools/notes"] {
        std::fs::write(parent.join(path), "1").unwrap();
    }
    // ホームのような上のフォルダが、リポジトリのこともある
    run(root.path(), &["init", "-q"]);
    let trees = GitWorktrees::default();
    assert!(trees.available(&parent));
    let make = |from: &str, only: &[&str], branch| {
        let only: Vec<_> = only.iter().map(|one| one.to_string()).collect();
        let made = trees.create(&parent, &trees.base(&parent, from, &only, &GO)?, branch, &Rules::default(), &GO)?;
        Ok(PathBuf::from(made.folder))
    };
    let now = |folder: &Path| paths.map(|path| run(&folder.join(path), &["branch", "--show-current"]));
    // どれか 1 つにでもある名前は、避ける
    run(&api, &["branch", "fix"]);
    let folder = make("", &[], Branch::Near("fix")).unwrap();
    assert_eq!(folder, parent.with_file_name("all.worktrees").join("fix-2"));
    assert_eq!(now(&folder), ["fix-2", "fix-2"]);
    for path in ["README", "tools/notes"] {
        assert_eq!(std::fs::read_link(folder.join(path)).unwrap(), parent.join(path));
    }
    // どれか 1 つに変更があれば、全部残す。並べたフォルダに置いたものも、変更
    for (path, saveable) in [("tools/cli/new", true), ("memo", false), ("tools/memo", false)] {
        std::fs::write(folder.join(path), "1").unwrap();
        assert!(matches!(trees.remove(&parent, &folder), Err(WorktreeError::Changed(_))), "{path}");
        // リポジトリの外に置いたものは、stash に入らない
        assert_eq!(trees.check(&parent, &folder, true).is_ok(), saveable, "{path}");
        let listed = trees.list(&parent).unwrap();
        assert_eq!((listed.len(), listed[0].problem.is_some(), listed[0].saveable), (1, true, saveable), "{path}");
        std::fs::remove_file(folder.join(path)).unwrap();
    }
    let listed = trees.list(&parent).unwrap();
    let listed: Vec<_> = listed.iter().map(|one| (one.folder.as_str(), one.made, one.merged, &one.problem)).collect();
    assert_eq!(listed, [(folder.to_str().unwrap(), true, true, &None)]);
    assert!(
        trees.made(&parent, &folder) && !trees.is_plain(&parent, &folder) && trees.is_plain(&parent, &parent.join("x"))
    );
    trees.remove(&parent, &folder).unwrap();
    gone(&parent.with_file_name("all.worktrees"));
    assert!(!has(&api, "fix-2") && !has(&cli, "fix-2") && parent.join("README").is_file());
    let some = make("", &["api"], Branch::Exact("b")).unwrap();
    assert!(some.join("api/packages").is_dir() && !some.join("tools/cli").exists(), "選んだものだけ");
    assert_eq!(make("", &[], Branch::Exact("b")), Err(WorktreeError::BranchTaken("b".into())));
    assert!(!has(&cli, "b"), "途中で断られたら、何も残さない");
    // 続きの無いリポジトリでは、同じ名前で作る
    run(&api, &["branch", "dev"]);
    let dev = make("dev", &[], Branch::Existing("dev")).unwrap();
    assert_eq!(now(&dev), ["dev", "dev"]);
    assert!(trees.is_whole(&parent, &dev) && !trees.is_whole(&parent, &dev.join("api")));
    // 手で消したもの
    std::fs::remove_dir_all(&dev).unwrap();
    trees.remove(&parent, &dev).unwrap();
    assert_eq!(
        [&api, &cli].map(|one| git::trees(one).unwrap().iter().filter(|tree| tree.path.contains("dev")).count()),
        [0, 0]
    );
    // リモートにだけあるものは、そこから。ほかでは、手元のものの続きか、新しく作る
    let origin = parent.with_file_name("cli.git");
    run(&cli, &["clone", "-q", "--bare", ".", origin.to_str().unwrap()]);
    run(&cli, &["remote", "add", "origin", origin.to_str().unwrap()]);
    run(&cli, &["push", "-q", "origin", "main:theirs"]);
    run(&api, &["branch", "theirs"]);
    let theirs = make("origin/theirs", &[], Branch::Existing("origin/theirs")).unwrap();
    assert_eq!(now(&theirs), ["theirs", "theirs"]);
    assert_eq!(run(&theirs.join("tools/cli"), &["rev-parse", "--abbrev-ref", "@{upstream}"]), "origin/theirs");
    // ほかの道具で、1 つのリポジトリにだけ作ったもの。リポジトリには数えず、選べば消せる
    let alone = parent.join("api-alone");
    run(&api, &["worktree", "add", "-q", "-b", "alone", alone.to_str().unwrap()]);
    assert_eq!(repositories(&parent), [api.clone(), cli.clone()]);
    let listed = trees.list(&parent).unwrap();
    let one = listed.iter().find(|one| Path::new(&one.folder) == alone).unwrap();
    assert_eq!((one.made, &one.problem), (false, &None));
    assert!(trees.is_whole(&parent, &alone));
    trees.remove(&parent, &alone).unwrap();
    assert!(!alone.exists() && has(&api, "alone"));
    let gone = Err(WorktreeError::UnknownBase("typo".into()));
    assert_eq!(
        (trees.check_place(&parent, &Place::existing("typo")), make("typo", &[], Branch::Near("x")).map(drop)),
        (gone.clone(), gone)
    );
}

#[test]
fn a_project_that_was_moved_finds_its_worktrees_again() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path().canonicalize().unwrap();
    let trees = GitWorktrees::default();
    // 隣にあるもの、中にあるもの、別の所にあるもの
    let project = repository(&{
        std::fs::create_dir(root.join("old")).unwrap();
        root.join("old")
    });
    let make = |place: &str, name| {
        let rules = Rules { place: place.into(), ..Rules::default() };
        trees.create(&project, &trees.base(&project, "", &[], &GO).unwrap(), Branch::Exact(name), &rules, &GO).unwrap()
    };
    let away = root.join("away");
    let made = [make("", "a"), make(".trees", "b"), make(away.to_str().unwrap(), "c")].map(|made| made.folder);
    std::fs::rename(root.join("old"), root.join("new")).unwrap();
    let now = root.join("new/web app");
    let place = |path: &str| Some(root.join("new").join(path).display().to_string());
    assert_eq!(trees.mend(&project, &now, &made), [place("web app.worktrees/a"), place("web app/.trees/b"), None]);
    for (folder, branch) in
        [(place("web app.worktrees/a"), "a"), (place("web app/.trees/b"), "b"), (Some(made[2].clone()), "c")]
    {
        assert_eq!(run(Path::new(&folder.unwrap()), &["branch", "--show-current"]), branch);
    }
    // いくつものリポジトリを並べたもの。元へのリンクも付け直す
    let parent = root.join("all");
    repository_at(parent.join("api"));
    std::fs::write(parent.join("README"), "1").unwrap();
    let base = trees.base(&parent, "", &[], &GO).unwrap();
    let made = trees.create(&parent, &base, Branch::Exact("x"), &Rules::default(), &GO).unwrap().folder;
    let moved = root.join("every");
    std::fs::rename(&parent, &moved).unwrap();
    assert_eq!(trees.mend(&parent, &moved, std::slice::from_ref(&made)), [None], "並べたほうは、動いていない");
    assert_eq!(std::fs::read_link(Path::new(&made).join("README")).unwrap(), moved.join("README"));
    assert_eq!(run(&Path::new(&made).join("api"), &["branch", "--show-current"]), "x");
}

#[test]
fn one_repository_that_fails_takes_the_others_back() {
    let root = tempfile::tempdir().unwrap();
    let parent = root.path().canonicalize().unwrap().join("all");
    let [a, b] = ["a", "b"].map(|path| repository_at(parent.join(path)));
    hook(&b, "exit 1");
    let trees = GitWorktrees::default();
    let made =
        trees.create(&parent, &trees.base(&parent, "", &[], &GO).unwrap(), Branch::Near("x"), &Rules::default(), &GO);
    assert!(matches!(made, Err(WorktreeError::Failed(_))), "{made:?}");
    gone(&parent.with_file_name("all.worktrees"));
    for repository in [&a, &b] {
        assert!(!has(repository, "x") && git::trees(repository).unwrap().len() == 1);
    }
}
