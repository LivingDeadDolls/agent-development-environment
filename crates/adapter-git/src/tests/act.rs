//! ステージ・コミット・破棄。

use std::{
    os::unix::fs::{PermissionsExt, symlink},
    thread,
    time::Duration,
};

use changes::ChangeError;

use super::*;

fn files(place: &Place) -> Vec<String> {
    all(&place.changes().files)
}

fn paths(names: &[&str]) -> Vec<String> {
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
    let head = commit("first\n\n# 12 を直す", None, false).unwrap();
    assert_eq!((head, subject().as_str()), (place.git(&["rev-parse", "HEAD"]), "first\n\n# 12 を直す"));
    assert_eq!(place.repository().message("HEAD").unwrap(), "first\n\n# 12 を直す");
    assert_eq!(commit("x", None, false), Err(ChangeError::Nothing));

    place.write("a", "2\n");
    place.write("b", "1\n");
    place.git(&["add", "a"]);
    let seen = place.changes().staged;
    // 見た後に、エージェントがほかのものをステージした
    place.git(&["add", "b"]);
    assert_eq!(commit("x", Some(&seen), false), Err(ChangeError::Moved));
    place.git(&["restore", "--staged", "b"]);
    commit("second", Some(&seen), false).unwrap();
    assert_eq!(files(&place), ["? A b +1 -0"]);
    commit("again", Some(&place.changes().staged), true).unwrap();
    assert_eq!((subject().as_str(), place.git(&["rev-list", "--count", "HEAD"]).as_str()), ("again", "2"));

    let hook = place.at(".git/hooks/pre-commit");
    fs::write(&hook, "#!/bin/sh\necho \"lint: b が違う\"; exit 1\n").unwrap();
    fs::set_permissions(&hook, PermissionsExt::from_mode(0o755)).unwrap();
    assert_eq!(commit("x", None, false), Err(ChangeError::Failed("lint: b が違う".into())));
    assert_eq!(files(&place), ["S A b +1 -0"]);
    fs::remove_file(hook).unwrap();
    place.git(&["config", "--unset", "user.email"]);
    place.git(&["config", "user.useConfigOnly", "true"]);
    assert_eq!(commit("x", None, false), Err(ChangeError::Nameless));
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
fn discarded_changes_can_be_brought_back() {
    let place = Place::new();
    for name in ["edited", "gone", "kind", "part"] {
        place.write(name, "1\n");
    }
    place.commit("first");
    place.write("part", "2\n");
    place.git(&["add", "part"]);
    let change = || {
        place.write("part", "3\n");
        place.write("edited", b"\0\xff\n");
        fs::set_permissions(place.at("edited"), PermissionsExt::from_mode(0o755)).unwrap();
        fs::remove_file(place.at("gone")).unwrap();
        fs::remove_file(place.at("kind")).unwrap();
        symlink("edited", place.at("kind")).unwrap();
        place.write("新しい/x/y", "new\n");
        place.write("later", "later\n");
        place.git(&["add", "-N", "later"]);
    };
    change();
    let before = files(&place);
    let kept = place.does(|hand| hand.discard(None)).unwrap();
    assert_eq!(files(&place), ["S M part +1 -1"], "ステージした分は残る");
    assert_eq!(fs::read_to_string(place.at("part")).unwrap(), "2\n");
    assert!(!place.at("新しい").exists(), "空になったフォルダも残さない");

    let listed = place.repository().discarded();
    assert_eq!((listed.len(), &listed[0].id, listed[0].paths.len()), (1, &kept, 6));
    // その後に変えたものも、失わない
    place.write("edited", "newer\n");
    place.does(|hand| hand.restore(&kept)).unwrap();
    let after = files(&place);
    // `git add -N` した印は残らないが、中身は残る
    assert_eq!(after.len(), before.len());
    assert!(after.contains(&"? A later +1 -0".into()) && after.contains(&"U M edited +x -x".into()), "{after:?}");
    assert_eq!(fs::read(place.at("edited")).unwrap(), b"\0\xff\n");
    assert_eq!(fs::read_link(place.at("kind")).unwrap(), Path::new("edited"));
    assert!(!place.at("gone").exists());
    assert_eq!(place.git(&["stash", "list"]), "");
    let newer = place.repository().discarded().remove(0);
    place.does(|hand| hand.restore(&newer.id)).unwrap();
    assert_eq!(fs::read_to_string(place.at("edited")).unwrap(), "newer\n");

    for id in ["", "../..", "9", kept.as_str()] {
        assert_eq!(place.does(|hand| hand.restore(id)), Err(ChangeError::Moved), "{id}");
    }
    // 古い控えは、次に破棄したときに片付く
    let old = place.at(".git/discarded/1000");
    fs::create_dir(&old).unwrap();
    fs::write(old.join("list.json"), "[]").unwrap();
    place.does(|hand| hand.discard(Some(&paths(&["edited"])))).unwrap();
    assert!(!old.exists() && place.repository().discarded().len() > 1);
}

#[test]
fn a_folder_that_took_the_place_of_a_file_is_not_lost() {
    let place = Place::new();
    place.write("a", "1\n");
    place.write("b", "1\n");
    place.write(".gitignore", "*.log\n");
    place.commit("first");
    place.write("a", "2\n");
    fs::remove_file(place.at("b")).unwrap();
    place.write("b/c", "");
    place.write("b/x.log", "");
    // git に戻させると、フォルダの中身が、無視しているものまで消える
    for names in [Some(paths(&["b"])), None] {
        let refused = place.does(|hand| hand.discard(names.as_deref()));
        assert_eq!(refused, Err(ChangeError::Overlaps("b/".into())));
    }
    assert!(place.at("b/c").exists() && place.at("b/x.log").exists());
    assert_eq!(fs::read_to_string(place.at("a")).unwrap(), "2\n");
}
