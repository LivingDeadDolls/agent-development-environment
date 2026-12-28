//! リモートとブランチ。

use std::os::unix::fs::PermissionsExt;

use changes::{Act, ChangeError, Next, Upstream};

use super::*;

fn fork(place: &Place) -> PathBuf {
    let fork = place.root.path().canonicalize().unwrap().join("fork.git");
    git(place.root.path(), &["init", "-q", "--bare", "-b", "main", fork.to_str().unwrap()]);
    place.git(&["remote", "add", "fork", fork.to_str().unwrap()]);
    fork
}

fn replace(place: &Place, seen: &Upstream) -> Result<(), ChangeError> {
    let act = Act::Replace { tip: seen.tip.clone().unwrap(), lease: seen.lease.clone().unwrap() };
    place.does(|hand| hand.run(&act)).map(drop)
}

#[test]
fn local_and_remote_branches_can_have_the_same_short_name() {
    let place = Place::new();
    place.commit("before");
    place.publish();
    place.git(&["branch", "origin/fix"]);
    place.commit("after");
    place.git(&["push", "-q", "origin", "HEAD:fix"]);
    let repo = place.repository();
    let refs = repo.branches().unwrap();
    for (remote, subject) in [(false, "before"), (true, "after")] {
        let branch = refs.iter().find(|b| b.name == "origin/fix" && b.remote == remote).unwrap();
        assert_eq!(branch.subject, subject);
    }
    let local = "refs/heads/origin/fix";
    let remote = "refs/remotes/origin/fix";
    assert_eq!(repo.remote_of(local), None);
    assert_eq!(repo.remote_of(remote).as_deref(), Some("origin"));
    assert_eq!(repo.changes(Some(local)).unwrap().base.unwrap().ahead, 1);
    assert_eq!(repo.changes(Some(remote)).unwrap().base.unwrap().ahead, 0);
    // リモート自体が refs という名前でも、短い名前の一部を切り落とさない
    place.git(&["remote", "add", "refs", "."]);
    place.git(&["update-ref", "refs/remotes/refs/remotes/origin/fix", "HEAD"]);
    place.does(|hand| hand.switch("refs/remotes/origin/fix", true)).unwrap();
    assert_eq!(place.git(&["symbolic-ref", "HEAD"]), "refs/heads/remotes/origin/fix");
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
fn a_rewritten_branch_is_replaced_only_while_nobody_else_pushed() {
    let place = Place::new();
    place.write("a", "1\n");
    place.commit("first");
    let remote = place.publish();
    place.git(&["commit", "-q", "--amend", "-m", "again"]);
    let seen = place.changes().upstream.unwrap();
    assert!(seen.rewritten);
    // 置き換えると、リモートから外れるもの
    let tip = seen.tip.as_deref().unwrap();
    let lost = place.repository().commits(Some("HEAD"), tip, 10).unwrap();
    assert_eq!(lost, [changes::Commit { id: tip.into(), author: "t".into(), subject: "first".into() }]);
    assert_eq!(place.git(&["log", "-1", "--format=%P", &lost[0].id]), "", "最初のコミットに親は無い");
    assert_eq!(place.repository().commits(None, "HEAD", 10).unwrap()[0].author, "t");
    place.someone_pushes("main", "theirs");
    // 手元の記録が新しくなっても（裏で取ってきた）、見たものと違えば置き換えない
    assert_eq!(replace(&place, &seen), Err(ChangeError::Behind));
    place.does(|hand| hand.fetch()).unwrap();
    assert_eq!(replace(&place, &seen), Err(ChangeError::Behind));
    let theirs = place.changes().upstream.unwrap();
    assert!(!theirs.rewritten);
    assert_eq!(theirs.lease, None);
    assert_eq!(git(&remote, &["log", "-1", "--format=%s", "main"]), "theirs");

    git(&remote, &["update-ref", "refs/heads/main", seen.tip.as_deref().unwrap()]);
    assert_eq!(replace(&place, &seen), Err(ChangeError::Behind), "手元の記録も一致するまで待つ");
    place.does(|hand| hand.fetch()).unwrap();
    replace(&place, &seen).unwrap();
    assert_eq!(git(&remote, &["log", "-1", "--format=%s", "main"]), "again");
}

#[test]
fn publishing_a_new_branch_honors_its_push_remote_even_when_it_was_based_on_another_branch() {
    let place = Place::new();
    place.commit("shared");
    let origin = place.publish();
    let fork = fork(&place);
    place.git(&["config", "remote.pushDefault", "origin"]);
    for (branch, from) in [("topic", "main"), ("fix", "origin/main")] {
        place.git(&["switch", "-q", "-c", branch, from]);
        place.git(&["config", &format!("branch.{branch}.pushRemote"), "fork"]);
        place.commit(branch);
        assert_eq!(place.changes().next, Some(Next::Publish));
        place.does(|hand| hand.push()).unwrap();
        assert_eq!(place.changes().upstream.unwrap().name, format!("fork/{branch}"));
        assert_eq!(git(&fork, &["log", "-1", "--format=%s", branch]), branch);
    }
    assert_eq!(git(&origin, &["for-each-ref", "--format=%(refname)", "refs/heads"]), "refs/heads/main");
    assert_eq!(git(&origin, &["log", "-1", "--format=%s", "main"]), "shared");
}

#[test]
fn publishing_also_reads_the_push_remote_from_the_login_shell() {
    let place = Place::new();
    place.commit("shared");
    let origin = place.publish();
    let fork = fork(&place);
    place.git(&["switch", "-q", "-c", "topic", "origin/main"]);
    place.commit("new");
    let config = place.at("shell.config");
    fs::write(&config, "[branch \"topic\"]\n pushRemote = fork\n").unwrap();
    place
        .does(|hand| {
            let mut env = hand.env.clone();
            env.insert("GIT_CONFIG_GLOBAL".into(), config.to_str().unwrap().into());
            hand.at.by(None, &env, hand.stop).push()
        })
        .unwrap();
    assert_eq!(git(&fork, &["log", "-1", "--format=%s", "topic"]), "new");
    assert_eq!(git(&origin, &["branch", "--list", "topic"]), "");
}

#[test]
fn replacing_cannot_partially_overwrite_a_remote_with_two_push_urls() {
    let place = Place::new();
    place.commit("shared");
    let origin = place.publish();
    let fork = fork(&place);
    place.git(&["push", "-q", "fork", "main"]);
    place.git(&["config", "branch.main.pushRemote", "fork"]);
    place.git(&["commit", "-q", "--allow-empty", "--amend", "-m", "edited"]);
    let seen = place.changes().upstream.unwrap();
    for remote in [&fork, &origin] {
        place.git(&["remote", "set-url", "--add", "--push", "fork", remote.to_str().unwrap()]);
    }
    assert!(place.changes().upstream.unwrap().lease.is_none());
    assert_eq!(replace(&place, &seen), Err(ChangeError::Moved));
    for remote in [fork, origin] {
        assert_eq!(git(&remote, &["log", "-1", "--format=%s", "main"]), "shared");
    }
}

#[test]
fn only_the_displayed_push_remote_is_replaced_even_when_both_tips_match() {
    let place = Place::new();
    place.commit("shared");
    let origin = place.publish();
    let fork = fork(&place);
    place.git(&["push", "-q", "fork", "main"]);
    place.git(&["config", "branch.main.pushRemote", "fork"]);
    place.git(&["commit", "-q", "--allow-empty", "--amend", "-m", "edited"]);
    let seen = place.changes().upstream.unwrap();
    assert_eq!(seen.name, "fork/main");
    assert!(seen.rewritten);

    // 名前と URL のどちらが変わっても、同じ先端なら git の lease を通ってしまう。
    place.git(&["config", "branch.main.pushRemote", "origin"]);
    assert_eq!(replace(&place, &seen), Err(ChangeError::Moved));
    place.git(&["config", "branch.main.pushRemote", "fork"]);
    place.git(&["remote", "set-url", "--push", "fork", origin.to_str().unwrap()]);
    assert_eq!(replace(&place, &seen), Err(ChangeError::Moved));
    place.git(&["config", "--unset", "remote.fork.pushurl"]);
    replace(&place, &seen).unwrap();
    assert_eq!(git(&origin, &["log", "-1", "--format=%s", "main"]), "shared");
    assert_eq!(git(&fork, &["log", "-1", "--format=%s", "main"]), "edited");
    assert_eq!(place.git(&["config", "branch.main.remote"]), "origin");
    assert_eq!(place.changes().next, None);
}

#[test]
fn the_url_used_by_the_shell_must_match_even_after_waiting_for_a_lock() {
    let place = Place::new();
    place.commit("shared");
    let origin = place.publish();
    let fork = fork(&place);
    place.git(&["push", "-q", "fork", "main"]);
    place.git(&["commit", "-q", "--allow-empty", "--amend", "-m", "edited"]);
    let seen = place.changes().upstream.unwrap();
    let changed = place.does(|hand| {
        let mut env = hand.env.clone();
        env.insert("GIT_CONFIG_COUNT".into(), "1".into());
        env.insert("GIT_CONFIG_KEY_0".into(), "remote.origin.pushurl".into());
        env.insert("GIT_CONFIG_VALUE_0".into(), fork.to_str().unwrap().into());
        hand.at.by(None, &env, hand.stop).replace(seen.tip.as_deref().unwrap(), seen.lease.as_deref().unwrap())
    });
    assert_eq!(changed, Err(ChangeError::Moved));

    // 最初の試みだけ、別の git が送信先を変更し、ロックで失敗する。
    let hook = place.at(".git/hooks/pre-push");
    fs::write(&hook, "#!/bin/sh\nrm \"$0\"\ngit config remote.origin.pushurl \"$(git remote get-url fork)\"\necho index.lock >&2\nexit 1\n").unwrap();
    fs::set_permissions(&hook, PermissionsExt::from_mode(0o755)).unwrap();
    assert_eq!(replace(&place, &seen), Err(ChangeError::Moved));
    for remote in [origin, fork] {
        assert_eq!(git(&remote, &["log", "-1", "--format=%s", "main"]), "shared");
    }
}

#[test]
fn replacing_a_differently_named_upstream_requires_the_same_local_branch_and_commit() {
    let place = Place::new();
    place.commit("first");
    let origin = place.publish();
    place.git(&["config", "push.default", "upstream"]);
    // 手元では review/main としていても、見せるのも送るのも origin の main。
    place.git(&["config", "remote.origin.fetch", "+refs/heads/*:refs/remotes/review/*"]);
    place.git(&["fetch", "-q", "origin"]);
    place.git(&["switch", "-q", "-c", "fix", "review/main"]);
    place.git(&["commit", "-q", "--allow-empty", "--amend", "-m", "edited"]);
    let seen = place.changes().upstream.unwrap();
    assert_eq!(seen.name, "origin/main");
    place.git(&["switch", "-q", "-c", "other"]);
    place.git(&["branch", "--set-upstream-to=review/main"]);
    assert_eq!(replace(&place, &seen), Err(ChangeError::Moved), "同じコミットの別ブランチ");
    place.git(&["switch", "-q", "fix"]);
    place.commit("next");
    assert_eq!(replace(&place, &seen), Err(ChangeError::Moved), "同じブランチの別コミット");
    assert_eq!(git(&origin, &["log", "-1", "--format=%s", "main"]), "first");
    let now = place.changes().upstream.unwrap();
    replace(&place, &now).unwrap();
    assert_eq!(git(&origin, &["log", "-1", "--format=%s", "main"]), "next");
    assert_eq!(place.changes().upstream.unwrap().ahead, 0);
}

#[test]
fn a_new_remote_tip_that_was_also_ours_requires_new_confirmation() {
    let place = Place::new();
    place.commit("first");
    let origin = place.publish();
    place.git(&["commit", "-q", "--allow-empty", "--amend", "-m", "second"]);
    place.git(&["push", "-q", "origin", "main:backup"]);
    place.git(&["commit", "-q", "--allow-empty", "--amend", "-m", "edited"]);
    let seen = place.changes().upstream.unwrap();
    git(&origin, &["update-ref", "refs/heads/main", "backup"]);
    place.does(|hand| hand.fetch()).unwrap();
    let now = place.changes().upstream.unwrap();
    assert!(seen.rewritten && now.rewritten);
    assert_ne!(seen.lease, now.lease);
    assert_eq!(replace(&place, &seen), Err(ChangeError::Behind));
    let mixed = Upstream { tip: now.tip.clone(), ..seen };
    assert_eq!(replace(&place, &mixed), Err(ChangeError::Moved));
    assert_eq!(git(&origin, &["log", "-1", "--format=%s", "main"]), "second");
    // 見たときには自分が持っていた記録が、送る前に無くなっても断る。
    place.git(&["reflog", "expire", "--expire=all", "refs/heads/main"]);
    assert_eq!(replace(&place, &now), Err(ChangeError::Behind));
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
    assert_eq!(place.read("a"), "3\n");
    place.git(&["restore", "."]);
    assert!(matches!(switch("other", false), Err(ChangeError::Failed(_))), "ほかの作業ツリーで使っている");
    place.git(&["update-ref", "refs/heads/--detach", "HEAD"]);
    assert_eq!(switch("--detach", false), Err(ChangeError::BranchName("--detach".into())));
    assert_eq!(switch("none", false), Err(ChangeError::Unknown("refs/heads/none".into())));
    switch("origin/far", true).unwrap();
    assert_eq!(place.changes().upstream.unwrap().name, "origin/far");
    switch("origin/main", true).unwrap();
    assert_eq!(place.changes().branch.as_deref(), Some("main"));
    let first = place.git(&["rev-parse", "HEAD"]);
    assert_eq!(place.change(json!({ "do": "detach", "commit": first })), Ok(None));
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
    assert_eq!(place.change(json!({ "do": "detach", "commit": first })), Err(ChangeError::Alone(1)));
    assert_eq!(place.does(|hand| hand.branch("x", Some(&first), true)), Err(ChangeError::Alone(1)));
    // 新しいブランチを作れば、残る
    place.does(|hand| hand.branch("saved", None, true)).unwrap();
    switch().unwrap();
    assert_eq!(place.git(&["log", "-1", "--format=%s", "saved"]), "alone");
}

#[test]
fn a_local_branch_created_after_listing_is_checked_before_switching() {
    let place = Place::new();
    place.write(".gitignore", ".env\n");
    place.commit("first");
    place.publish();
    place.git(&["push", "-q", "origin", "main:feature"]);
    let remote = place.repository().branches().unwrap().into_iter().find(|b| b.name == "origin/feature").unwrap();
    // 一覧を開いてから、手元だけで .env を管理する同名のブランチができた
    place.git(&["switch", "-q", "-c", "feature"]);
    place.write(".env", "theirs\n");
    place.git(&["add", "-f", ".env"]);
    place.commit("track");
    place.git(&["switch", "-q", "main"]);
    place.write(".env", "mine\n");
    let switch = || place.does(|hand| hand.switch(&remote.name, remote.remote));
    assert_eq!(switch(), Err(ChangeError::Overlaps(".env".into())));
    assert_eq!(place.read(".env"), "mine\n");
    assert_eq!(place.git(&["branch", "--show-current"]), "main");
    fs::remove_file(place.at(".env")).unwrap();
    switch().unwrap();
    assert_eq!(place.read(".env"), "theirs\n");
}

#[test]
fn a_file_that_is_ignored_here_is_not_overwritten() {
    let place = Place::new();
    place.write("a", "1\n");
    place.commit("first");
    place.publish();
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
    assert_eq!(place.read(".env"), "mine\n");

    // こちらで管理をやめただけなら、取り込んでも触られない
    fs::remove_file(place.at(".env")).unwrap();
    place.does(|hand| hand.pull()).unwrap();
    place.git(&["rm", "-q", "--cached", ".env"]);
    place.commit("untrack");
    place.write(".env", "mine\n");
    place.someone_pushes("main", "b");
    place.does(|hand| hand.pull()).unwrap();
    assert_eq!((place.read(".env").as_str(), place.at("b").exists()), ("mine\n", true));
}

#[test]
fn what_is_pushed_goes_where_git_would_push() {
    let place = Place::new();
    place.write("a", "1\n");
    place.commit("first");
    place.publish();
    let fork = fork(&place);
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
