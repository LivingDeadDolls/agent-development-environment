//! リモートとブランチ。

use changes::{Act, ChangeError, Next};

use super::*;

#[test]
fn fetching_behind_runs_nothing_the_repository_brought() {
    let place = Place::new();
    place.commit("first");
    place.publish();
    place.someone_pushes("main", "a");
    let behind = || place.changes().upstream.unwrap().behind;
    let fetch = || place.does(|hand| hand.fetch_behind());
    let ran = place.root.path().join("ran");
    let program = format!("touch {}; false", ran.display());
    // フックは、動かさずに取ってくる
    let hook = place.at(".git/hooks/reference-transaction");
    fs::write(&hook, format!("#!/bin/sh\n{program}\n")).unwrap();
    fs::set_permissions(&hook, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    fetch().unwrap();
    assert_eq!((behind(), ran.exists()), (1, false));
    assert!(!place.at(".git/FETCH_HEAD").exists(), "エージェントの `git pull` が使うものは、書き換えない");
    // 通信のときに動くものか、よそを読み書きするものがあれば、取ってこない
    place.someone_pushes("main", "b");
    for key in [
        "core.sshCommand",
        "credential.helper",
        "credential.https://example.com.helper",
        "remote.origin.uploadpack",
        "remote.origin.proxy",
        "hook.x.command",
        "http.cookieFile",
        "http.https://example.com.proxy",
        "unknown.x",
    ] {
        place.git(&["config", key, &program]);
        assert!(matches!(fetch(), Err(ChangeError::Failed(_))), "{key}");
        place.git(&["config", "--unset", key]);
    }
    place.git(&["config", "protocol.ext.allow", "always"]);
    let url = place.git(&["config", "remote.origin.url"]);
    place.git(&["config", "remote.origin.url", &format!("ext::sh -c {}", program.replace(' ', "% "))]);
    assert!(fetch().is_err());
    place.git(&["config", "remote.origin.url", &url]);
    // git の指定として読まれる名前のリモートと、手元のブランチに直に取り込むもの
    let odd = format!("--upload-pack={program}");
    place.git(&["config", &format!("remote.{odd}.url"), "."]);
    place.git(&["config", "branch.main.remote", &odd]);
    assert_eq!(fetch(), Err(ChangeError::Failed(odd)));
    place.git(&["config", "branch.main.remote", "origin"]);
    place.git(&["config", "--add", "remote.origin.fetch", "+refs/heads/*:refs/heads/*"]);
    assert_eq!(fetch(), Err(ChangeError::Failed("origin".into())));
    assert_eq!((behind(), ran.exists()), (1, false));
    place.git(&["config", "--unset", "remote.origin.fetch", "heads/\\*:refs/heads"]);
    // ふだん使われる設定は、そのままでよい
    for key in ["user.signingkey", "branch.main.description", "remote.origin.gh-resolved", "http.postBuffer", "lfs.url"]
    {
        place.git(&["config", key, "1"]);
    }
    fetch().unwrap();
    assert_eq!(behind(), 2);
}

#[test]
fn a_tag_with_the_same_name_is_not_taken_for_the_branch() {
    let place = Place::new();
    place.commit("first");
    let remote = place.publish();
    place.git(&["tag", "main"]);
    assert_eq!(place.repository().branch().as_deref(), Ok("main"));
    assert!(place.changes().direct);
    place.write("a", "1\n");
    let act = |act: Act| place.does(|hand| hand.run(&act));
    act(Act::Commit { message: "second".into(), staged: None, amend: None, on: Some("main".into()) }).unwrap();
    act(Act::Push { on: Some("main".into()) }).unwrap();
    assert_eq!(git(&remote, &["log", "-1", "--format=%s", "refs/heads/main"]), "second");
}

#[test]
fn a_branch_is_published_pushed_and_pulled() {
    let place = Place::new();
    place.write("a", "1\n");
    place.commit("first");
    assert_eq!(place.does(|hand| hand.push()), Err(ChangeError::NoRemote));
    let remote = place.publish();
    place.git(&["switch", "-q", "-c", "fix", "origin/main"]);
    place.commit("fix");
    // main を追いかけていても、main には push しない
    place.does(|hand| hand.push()).unwrap();
    assert_eq!(git(&remote, &["log", "-1", "--format=%s", "fix"]), "fix");
    assert_eq!(git(&remote, &["log", "-1", "--format=%s", "main"]), "first");
    assert_eq!((place.changes().upstream.unwrap().name.as_str(), place.changes().next), ("origin/fix", None));

    place.someone_pushes("fix", "b");
    assert_eq!(place.changes().next, None);
    place.does(|hand| hand.fetch()).unwrap();
    assert_eq!(place.changes().next, Some(Next::Pull));
    place.does(|hand| hand.pull()).unwrap();
    assert!(place.at("b").exists());

    // 両方が進んだ。決めていなくても、マージする
    place.someone_pushes("fix", "c");
    place.commit("mine");
    assert_eq!(place.does(|hand| hand.push()), Err(ChangeError::Behind));
    place.does(|hand| hand.pull()).unwrap();
    place.does(|hand| hand.push()).unwrap();
    assert_eq!(place.git(&["rev-list", "--merges", "--count", "HEAD"]), "1");
    assert_eq!(place.changes().next, None);

    place.git(&["switch", "-q", "--detach"]);
    assert_eq!(place.does(|hand| hand.push()), Err(ChangeError::Detached));
}

#[test]
fn a_push_that_goes_straight_into_the_base_is_told() {
    let place = Place::new();
    place.commit("first");
    let direct = |base: Option<&str>| place.repository().changes(base).unwrap().direct;
    assert!(!direct(None), "push する先が無い");
    place.publish();
    assert!(direct(None) && direct(Some("main")), "手元のものを起点に選んでも、同じブランチ");
    place.git(&["branch", "--unset-upstream"]);
    assert!(direct(None), "追いかけていなくても、同じ名前の所に入る");
    place.git(&["switch", "-q", "-c", "fix"]);
    assert!(!direct(None) && !direct(Some("main")));
    place.git(&["switch", "-q", "-c", "develop"]);
    assert!(!direct(None) && direct(Some("develop")));
    // フォークの元を追いかけている
    place.git(&["switch", "-q", "main"]);
    let remote = place.root.path().canonicalize().unwrap().join("remote.git");
    place.git(&["remote", "add", "upstream", remote.to_str().unwrap()]);
    place.git(&["fetch", "-q", "upstream"]);
    place.git(&["branch", "-q", "--set-upstream-to", "upstream/main"]);
    assert!(direct(None));
    // リモートの名前も、既定のブランチの名前も、よくあるものではない
    place.git(&["remote", "remove", "origin"]);
    place.git(&["switch", "-q", "-c", "trunk"]);
    assert!(!direct(Some("main")));
    place.git(&["push", "-q", "upstream", "trunk"]);
    place.git(&["symbolic-ref", "refs/remotes/upstream/HEAD", "refs/remotes/upstream/trunk"]);
    assert!(direct(Some("main")));
}

#[test]
fn nothing_goes_into_a_branch_that_was_switched_to_meanwhile() {
    let place = Place::new();
    place.commit("first");
    let remote = place.publish();
    place.git(&["switch", "-q", "-c", "fix"]);
    place.write("a", "1");
    let does = |act: Act| place.does(|hand| hand.run(&act));
    let on = |name: &str| Some(name.to_owned());
    let commit = |on| does(Act::Commit { message: "x".into(), staged: None, amend: None, on });
    place.git(&["switch", "-q", "main"]);
    assert_eq!(commit(on("fix")), Err(ChangeError::Moved));
    assert!(commit(on("main")).is_ok());
    assert_eq!(does(Act::Push { on: on("fix") }), Err(ChangeError::Moved));
    assert_eq!(git(&remote, &["log", "-1", "--format=%s", "main"]), "first");
    does(Act::Push { on: on("main") }).unwrap();
    assert_eq!(git(&remote, &["log", "-1", "--format=%s", "main"]), "x");
}

#[test]
fn a_rewritten_branch_is_replaced_only_while_nobody_else_pushed() {
    let place = Place::new();
    place.write("a", "1\n");
    place.commit("first");
    let remote = place.publish();
    place.git(&["commit", "-q", "--amend", "-m", "again"]);
    let seen = place.changes().upstream.unwrap();
    assert!(seen.rewritten);
    // 置き換えると、リモートから外れるもの
    let lost = place.repository().commits(Some("HEAD"), seen.tip.as_deref().unwrap(), 10).unwrap();
    assert_eq!(lost.iter().map(|one| (one.subject.as_str(), one.parents.len())).collect::<Vec<_>>(), [("first", 0)]);
    assert_eq!(place.repository().commits(None, "HEAD", 10).unwrap()[0].author, "t");
    let replace = || place.does(|hand| hand.replace(seen.tip.as_deref().unwrap()));
    place.someone_pushes("main", "theirs");
    // 手元の記録が新しくなっても（裏で取ってきた）、見たものと違えば置き換えない
    assert_eq!(replace(), Err(ChangeError::Behind));
    place.does(|hand| hand.fetch()).unwrap();
    assert_eq!(replace(), Err(ChangeError::Behind));
    let theirs = place.changes().upstream.unwrap();
    assert!(!theirs.rewritten);
    assert_eq!(place.does(|hand| hand.replace(theirs.tip.as_deref().unwrap())), Err(ChangeError::Behind));
    assert_eq!(git(&remote, &["log", "-1", "--format=%s", "main"]), "theirs");

    git(&remote, &["update-ref", "refs/heads/main", seen.tip.as_deref().unwrap()]);
    replace().unwrap();
    assert_eq!(git(&remote, &["log", "-1", "--format=%s", "main"]), "again");
}

#[test]
fn branches_are_listed_made_and_switched_to_with_the_changes_carried_along() {
    let place = Place::new();
    place.write("a", "1\n");
    place.write("b", "1\n");
    place.commit("first");
    place.publish();
    let make = |name: &str, switch| place.does(|hand| hand.branch(name, None, switch));
    make("fix/a", true).unwrap();
    place.write("a", "2\n");
    place.commit("second");
    for (name, wrong) in [
        ("Fix/A", ChangeError::BranchTaken("Fix/A".into())),
        ("a b", ChangeError::BranchName("a b".into())),
        ("-d", ChangeError::BranchName("-d".into())),
    ] {
        assert_eq!(make(name, false), Err(wrong));
    }
    make("other", false).unwrap();
    place.git(&["push", "-q", "origin", "main:far"]);
    assert_eq!(make("far", true), Err(ChangeError::BranchTaken("far".into())), "リモートにだけあるもの");
    let tree = place.root.path().canonicalize().unwrap().join("tree");
    place.git(&["worktree", "add", "-q", tree.to_str().unwrap(), "other"]);
    let shown = |branch: &changes::Branch| {
        let marks = [(branch.current, "*"), (branch.remote, "↑"), (branch.elsewhere.is_some(), "+")];
        branch.name.clone() + &marks.iter().filter(|(on, _)| *on).map(|(_, mark)| *mark).collect::<String>()
    };
    let mut listed: Vec<_> = place.repository().branches().unwrap().iter().map(shown).collect();
    listed.sort();
    assert_eq!(listed, ["fix/a*", "main", "origin/far↑", "origin/main↑", "other+"]);

    let switch = |name: &str, remote| place.does(|hand| hand.switch(name, remote));
    place.write("b", "2\n");
    switch("main", false).unwrap();
    assert_eq!(
        (place.changes().branch.as_deref(), all(&place.changes().files)),
        (Some("main"), vec!["U M b +1 -1".into()])
    );
    // 重なる変更があれば、何も変えずに断る
    place.write("a", "3\n");
    assert_eq!(switch("fix/a", false), Err(ChangeError::Overlaps("a".into())));
    assert_eq!(fs::read_to_string(place.at("a")).unwrap(), "3\n");
    place.git(&["restore", "."]);
    assert!(matches!(switch("other", false), Err(ChangeError::Failed(_))), "ほかの作業ツリーで使っている");
    place.git(&["update-ref", "refs/heads/--detach", "HEAD"]);
    assert_eq!(switch("--detach", false), Err(ChangeError::BranchName("--detach".into())));
    assert_eq!(switch("none", false), Err(ChangeError::Unknown("refs/heads/none".into())));
    switch("origin/far", true).unwrap();
    assert_eq!(place.changes().upstream.unwrap().name, "origin/far");
    switch("origin/main", true).unwrap();
    assert_eq!(place.changes().branch.as_deref(), Some("main"));
    // 手元の同じ名前のものは、古いまま。選んだものとは違う所に、黙って移らない
    place.someone_pushes("main", "new");
    place.does(|hand| hand.fetch()).unwrap();
    assert_eq!(switch("origin/main", true), Err(ChangeError::BranchTaken("main".into())));
    let first = place.git(&["rev-parse", "HEAD"]);
    place.does(|hand| hand.detach(&first)).unwrap();
    assert_eq!((place.changes().branch, place.changes().head), (None, Some(first.clone())));
    place.does(|hand| hand.branch("again", Some(&first), true)).unwrap();
    assert_eq!(place.changes().branch.as_deref(), Some("again"));
}

#[test]
fn commits_that_no_branch_has_are_not_left_behind() {
    let place = Place::new();
    place.write("a", "1\n");
    place.commit("first");
    let first = place.git(&["rev-parse", "HEAD"]);
    place.git(&["switch", "-q", "--detach"]);
    let switch = || place.does(|hand| hand.switch("main", false));
    switch().unwrap();
    place.git(&["switch", "-q", "--detach"]);
    place.commit("alone");
    assert_eq!(switch(), Err(ChangeError::Alone(1)));
    assert_eq!(place.does(|hand| hand.detach(&first)), Err(ChangeError::Alone(1)));
    assert_eq!(place.does(|hand| hand.branch("x", Some(&first), true)), Err(ChangeError::Alone(1)));
    // 新しいブランチを作れば、残る
    place.does(|hand| hand.branch("saved", None, true)).unwrap();
    switch().unwrap();
    assert_eq!(place.git(&["log", "-1", "--format=%s", "saved"]), "alone");
}

#[test]
fn a_file_that_is_ignored_here_is_not_overwritten() {
    let place = Place::new();
    place.write("a", "1\n");
    place.commit("first");
    place.publish();
    let own = || fs::read_to_string(place.at(".env")).unwrap();
    // 相手のブランチでは、管理している
    place.git(&["switch", "-q", "-c", "theirs"]);
    place.write(".env", "theirs\n");
    place.commit("env");
    place.git(&["push", "-q", "origin", "theirs:main"]);
    place.git(&["switch", "-q", "main"]);
    place.write(".gitignore", ".env\n");
    place.commit("ignore");
    place.write(".env", "mine\n");
    let refused = Err(ChangeError::Overlaps(".env".into()));
    assert_eq!(place.does(|hand| hand.switch("theirs", false)), refused);
    for merge in [true, false] {
        assert_eq!(place.does(|hand| hand.update(merge)), refused);
    }
    assert_eq!(place.does(|hand| hand.pull()), refused);
    assert_eq!(own(), "mine\n");

    // こちらで管理をやめただけなら、取り込んでも触られない
    fs::remove_file(place.at(".env")).unwrap();
    place.does(|hand| hand.pull()).unwrap();
    place.git(&["rm", "-q", "--cached", ".env"]);
    place.commit("untrack");
    place.write(".env", "mine\n");
    place.someone_pushes("main", "b");
    place.does(|hand| hand.pull()).unwrap();
    assert_eq!((own().as_str(), place.at("b").exists()), ("mine\n", true));

    // 管理をやめたコミットを打ち消すと、昔の中身に戻る。足したコミットと、書き換えたコミットを足しても、置き換わる
    let named = |subject: &str| place.git(&["log", "--all", "-1", "--format=%H", "--grep", subject]);
    place.git(&["switch", "-q", "theirs"]);
    place.write(".env", "newer\n");
    place.git(&["commit", "-qam", "edited"]);
    place.git(&["switch", "-q", "main"]);
    place.write(".env", "mine\n");
    for (subject, undo) in [("untrack", true), ("^env", false), ("edited", false)] {
        assert_eq!(place.does(|hand| hand.pick_commit(&named(subject), undo)), refused, "{subject}");
        assert_eq!((own().as_str(), place.changes().doing), ("mine\n", None));
    }
}

#[test]
fn what_is_pushed_goes_where_git_would_push() {
    let place = Place::new();
    place.write("a", "1\n");
    place.commit("first");
    place.publish();
    let fork = place.root.path().canonicalize().unwrap().join("fork.git");
    git(place.root.path(), &["init", "-q", "--bare", "-b", "main", fork.to_str().unwrap()]);
    place.git(&["remote", "add", "fork", fork.to_str().unwrap()]);
    place.git(&["config", "remote.pushDefault", "fork"]);
    place.commit("second");
    assert_eq!(place.changes().next, Some(Next::Publish), "まだ、そこには無い");
    place.does(|hand| hand.push()).unwrap();
    assert_eq!(git(&fork, &["log", "-1", "--format=%s", "main"]), "second");
    assert_eq!(place.git(&["log", "-1", "--format=%s", "origin/main"]), "first");
    let changes = place.changes();
    assert_eq!((changes.upstream.unwrap().name.as_str(), changes.next), ("fork/main", None));

    // フォークのプルリクエストを取り出したものは、行き先が URL で書かれている
    place.git(&["config", "--unset", "remote.pushDefault"]);
    place.git(&["switch", "-q", "-c", "theirs"]);
    place.git(&["config", "branch.theirs.remote", fork.to_str().unwrap()]);
    place.git(&["config", "branch.theirs.merge", "refs/heads/theirs"]);
    place.commit("third");
    let changes = place.changes();
    assert_eq!((changes.upstream.unwrap().tip, changes.next), (None, None), "どこまで進んだかは、分からない");
    place.does(|hand| hand.push()).unwrap();
    assert_eq!(git(&fork, &["log", "-1", "--format=%s", "theirs"]), "third");
}
