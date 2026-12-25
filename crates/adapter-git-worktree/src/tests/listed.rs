//! 今ある worktree の見分け方と、消す前に移すもの。

use super::*;

#[test]
fn what_was_made_elsewhere_or_by_an_older_version_is_told_apart() {
    let root = tempfile::tempdir().unwrap();
    let project = repository(root.path());
    let trees = GitWorktrees::default();
    // 前の版で作ったものには、覚え書きが無い
    let old = near(&project, "old");
    std::fs::remove_file(project.join(".git/worktrees/old").join(BRANCH)).unwrap();
    assert!(trees.made(&project, &old));
    remove(&project, &old).unwrap();
    assert!(!has(&project, "old"));
    // ほかの道具で作ったもの
    let theirs = project.with_file_name("theirs");
    let add = || run(&project, &["worktree", "add", "-q", "-B", "theirs", theirs.to_str().unwrap()]);
    add();
    remove(&project, &theirs).unwrap();
    assert!(has(&project, "theirs"), "取り込み済みでも、ブランチは残す");
    add();
    trees.adopt(&project, &theirs).unwrap();
    assert!(!trees.made(&project, &theirs));
}

#[test]
fn only_what_can_be_put_aside_is_not_counted_when_saving() {
    let root = tempfile::tempdir().unwrap();
    let project = repository(root.path());
    let trees = GitWorktrees::default();
    let tree = near(&project, "a");
    std::fs::write(tree.join("new"), "").unwrap();
    run(&tree, &["checkout", "-q", "--detach"]);
    commit(&tree);
    assert_eq!(trees.check(&project, &tree, true), Ok(()));
    std::fs::write(project.join(".git/info/exclude"), "/inner\n").unwrap();
    run(&tree, &["worktree", "add", "-q", "-b", "inner", "inner", "main"]);
    assert!(matches!(trees.check(&project, &tree, true), Err(WorktreeError::Nested(_))), "移す前に分かる");
    run(&tree, &["worktree", "remove", "inner"]);
    trees.save(&project, &tree).unwrap();
    trees.remove(&project, &tree).unwrap();
    assert!(run(&project, &["stash", "list"]).contains("a (worktree)") && has(&project, "kept/a"));
}

#[test]
fn what_only_looks_merged_keeps_its_branch() {
    let root = tempfile::tempdir().unwrap();
    let project = repository(root.path());
    let trees = GitWorktrees::default();
    let merged =
        |folder: &Path| trees.list(&project).unwrap().iter().any(|one| Path::new(&one.folder) == folder && one.merged);
    // 1 つにまとめて取り込まれたもの
    let squashed = near(&project, "squashed");
    for text in ["2", "3"] {
        std::fs::write(squashed.join("packages/a/x"), text).unwrap();
        run(&squashed, &["commit", "-qam", text]);
    }
    assert!(!merged(&squashed));
    run(&project, &["merge", "-q", "--squash", "squashed"]);
    run(&project, &["commit", "-qm", "all"]);
    assert!(merged(&squashed));
    remove(&project, &squashed).unwrap();
    assert!(has(&project, "squashed"), "見分けを誤っても、コミットは残るように");
    // 本体で、試しに取り出しただけのもの
    let tried = near(&project, "tried");
    commit(&tried);
    run(&project, &["checkout", "-q", "--detach", "tried"]);
    assert!(!merged(&tried));
    remove(&project, &tried).unwrap();
    assert!(has(&project, "tried"));
}

#[test]
fn looking_at_a_project_never_runs_a_program_it_names() {
    let root = tempfile::tempdir().unwrap();
    let project = repository(root.path());
    let ran = root.path().join("ran");
    let program = format!("touch '{}'; false", ran.display());
    // 変更を見るだけで動くもの
    let tree = near(&project, "tree");
    std::fs::write(project.join(".git/info/attributes"), "* filter=x\n").unwrap();
    run(&project, &["config", "filter.x.clean", &program]);
    std::fs::write(tree.join("packages/a/x"), "2").unwrap();
    let listed = GitWorktrees::default().list(&project).unwrap();
    assert!(listed[0].problem.is_some() && !ran.exists());
    let _ = git(&tree, &["status", "--porcelain"]);
    assert!(std::fs::remove_file(&ran).is_ok(), "止めなければ、動くもの");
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
