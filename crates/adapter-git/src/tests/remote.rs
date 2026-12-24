//! リモートとブランチ。

use changes::{ChangeError, Next};

use super::*;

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
    let first = place.git(&["rev-parse", "HEAD"]);
    place.does(|hand| hand.detach(&first)).unwrap();
    assert_eq!((place.changes().branch, place.changes().head), (None, Some(first.clone())));
    place.does(|hand| hand.branch("again", Some(&first), true)).unwrap();
    assert_eq!(place.changes().branch.as_deref(), Some("again"));
}
