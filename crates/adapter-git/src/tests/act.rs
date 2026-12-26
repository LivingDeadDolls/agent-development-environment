//! ステージ・コミット。

use std::{
    os::unix::fs::{PermissionsExt, symlink},
    thread,
    time::Duration,
};

use changes::ChangeError;

use super::*;

pub(super) fn files(place: &Place) -> Vec<String> {
    all(&place.changes().files)
}

pub(super) fn paths(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

#[test]
fn files_are_staged_and_unstaged_by_name_by_folder_and_all_at_once() {
    let place = Place::new();
    for name in ["a", "*", "src/b", "src/deep/c", "srcs"] {
        place.write(name, "1\n");
    }
    // まだコミットが無い。中にある、コミットの無いリポジトリは、git add -A を失敗させる
    place.write("inner/x", "");
    git(&place.at("inner"), &["init", "-q"]);
    let stage = |names: &[&str]| place.does(|hand| hand.stage(Some(&paths(names))));
    stage(&["*"]).unwrap();
    assert_eq!(
        files(&place),
        ["S A * +1 -0", "? A a +1 -0", "? A src/b +1 -0", "? A src/deep/c +1 -0", "? A srcs +1 -0"]
    );
    place.does(|hand| hand.unstage(None)).unwrap();
    assert_eq!(place.changes().next, Some(changes::Next::CommitAll));
    stage(&["src/"]).unwrap();
    assert_eq!(files(&place)[..2], ["S A src/b +1 -0", "S A src/deep/c +1 -0"]);
    assert_eq!(stage(&["src/b"]), Err(ChangeError::Moved), "もうステージしてある");
    place.does(|hand| hand.stage(None)).unwrap();
    assert_eq!(files(&place).len(), 5);
    place.git(&["commit", "-qm", "first"]);

    place.git(&["mv", "a", "moved"]);
    fs::remove_file(place.at("srcs")).unwrap();
    place.write("src/b", "2\n");
    place.does(|hand| hand.stage(None)).unwrap();
    assert_eq!(files(&place), ["S R a → moved +0 -0", "S M src/b +1 -1", "S D srcs +0 -1"]);
    // 名前を変えたものを外すと、前の名前のほうも戻る
    place.does(|hand| hand.unstage(Some(&paths(&["moved"])))).unwrap();
    let left = ["S M src/b +1 -1", "S D srcs +0 -1", "U D a +0 -1", "? A moved +1 -0"];
    assert_eq!(files(&place), left);
}

#[test]
fn a_commit_takes_what_was_seen_and_tells_what_a_hook_said() {
    let place = Place::new();
    let commit = |message: &str, seen: Option<&str>, amend| place.does(|hand| hand.commit(message, seen, amend));
    let subject = || place.git(&["log", "-1", "--format=%B"]);
    place.write("a", "1\n");
    let head = commit("first\n\n# 12 を直す", None, None).unwrap();
    assert_eq!((head, subject().as_str()), (place.git(&["rev-parse", "HEAD"]), "first\n\n# 12 を直す"));
    assert_eq!(place.repository().message("HEAD").unwrap(), "first\n\n# 12 を直す");
    assert_eq!(commit("x", None, None), Err(ChangeError::Nothing));

    place.write("a", "2\n");
    place.write("b", "1\n");
    place.git(&["add", "a"]);
    let seen = place.changes().staged;
    // 見た後に、エージェントがほかのものをステージした
    place.git(&["add", "b"]);
    assert_eq!(commit("x", Some(&seen), None), Err(ChangeError::Moved));
    place.git(&["restore", "--staged", "b"]);
    commit("second", Some(&seen), None).unwrap();
    assert_eq!(files(&place), ["? A b +1 -0"]);
    let seen = place.changes().head;
    commit("again", Some(&place.changes().staged), seen.as_deref()).unwrap();
    assert_eq!((subject().as_str(), place.git(&["rev-list", "--count", "HEAD"]).as_str()), ("again", "2"));
    // 直し始めた後に、エージェントがコミットしていた
    assert_eq!(commit("x", Some(&place.changes().staged), seen.as_deref()), Err(ChangeError::Moved));

    let hook = place.at(".git/hooks/pre-commit");
    fs::write(&hook, "#!/bin/sh\necho \"lint: b が違う\"; exit 1\n").unwrap();
    fs::set_permissions(&hook, PermissionsExt::from_mode(0o755)).unwrap();
    assert_eq!(commit("x", None, None), Err(ChangeError::Failed("lint: b が違う".into())));
    assert_eq!(files(&place), ["S A b +1 -0"]);
    fs::remove_file(hook).unwrap();
    place.git(&["config", "--unset", "user.email"]);
    place.git(&["config", "user.useConfigOnly", "true"]);
    assert_eq!(commit("x", None, None), Err(ChangeError::Nameless));
}

#[test]
fn retrying_a_commit_rechecks_the_index_and_the_commit_to_amend() {
    let place = Place::new();
    place.write("a", "base\n");
    place.commit("first");
    place.commit("second");
    let head = place.git(&["rev-parse", "HEAD"]);
    place.write("a", "seen\n");
    place.git(&["add", "a"]);
    let seen = place.changes().staged;
    place.write("a", "unseen\n");

    // 別の git が新しいステージを書き終え、ロックを外すまでは、前のステージが見える
    let (index, lock) = (place.at(".git/index"), place.at(".git/index.lock"));
    let old = fs::read(&index).unwrap();
    place.git(&["add", "a"]);
    fs::rename(&index, &lock).unwrap();
    fs::write(&index, old).unwrap();
    let other = thread::spawn(move || {
        thread::sleep(Duration::from_millis(250));
        fs::rename(lock, index).unwrap();
    });
    assert_eq!(place.does(|hand| hand.commit("x", Some(&seen), None)), Err(ChangeError::Moved));
    other.join().unwrap();
    assert_eq!(place.git(&["rev-parse", "HEAD"]), head);
    assert_eq!(place.git(&["show", ":a"]), "unseen");
    place.write("a", "seen\n");
    place.git(&["add", "a"]);
    // 最初の検査を終えてからロックに当たり、ステージが同じまま先端だけが変わる
    let hook = place.at(".git/hooks/pre-commit");
    fs::write(&hook, "#!/bin/sh\nrm \"$0\"\ngit update-ref HEAD HEAD~1\necho index.lock >&2\nexit 1\n").unwrap();
    fs::set_permissions(hook, PermissionsExt::from_mode(0o755)).unwrap();
    assert_eq!(place.does(|hand| hand.commit("x", Some(&seen), Some(&head))), Err(ChangeError::Moved));
    assert_eq!(place.git(&["log", "-1", "--format=%s"]), "first");
}

#[test]
fn a_lock_held_by_another_git_is_waited_for() {
    let place = Place::new();
    place.write("a", "1\n");
    place.commit("first");
    place.write("a", "2\n");
    place.write("new", "x");
    let lock = place.at(".git/index.lock");
    fs::write(&lock, "").unwrap();
    let locked = Err(ChangeError::Locked(lock.display().to_string()));
    assert_eq!(place.does(|hand| hand.stage(None)), locked);
    assert_eq!(place.does(|hand| hand.discard(None)).map(drop), locked);
    assert_eq!(files(&place), ["U M a +1 -1", "? A new +1 -0"], "破棄できなければ、何も変わらない");
    let other = thread::spawn(move || {
        thread::sleep(Duration::from_millis(300));
        fs::remove_file(lock).unwrap();
    });
    place.does(|hand| hand.stage(None)).unwrap();
    other.join().unwrap();
    assert_eq!(files(&place), ["S M a +1 -1", "S A new +1 -0"]);
}

#[test]
fn a_folder_replaced_with_a_link_can_be_staged() {
    let place = Place::new();
    place.write("d/a", "1\n");
    place.write("x", "1\n");
    place.commit("first");
    fs::remove_dir_all(place.at("d")).unwrap();
    symlink("/etc", place.at("d")).unwrap();
    place.write("x", "2\n");
    place.does(|hand| hand.stage(None)).unwrap();
    assert_eq!(files(&place), ["S A d +1 -0", "S D d/a +0 -1", "S M x +1 -1"]);
}
