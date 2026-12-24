//! ステージ・コミット・破棄。

use std::{
    os::unix::fs::{PermissionsExt, symlink},
    thread,
    time::Duration,
};

use changes::ChangeError;

use super::*;

#[test]
fn a_free_name_is_found_for_a_new_branch() {
    let place = Place::new();
    place.commit("first");
    place.publish();
    for name in ["fix/a", "Fix/A-2", "docs"] {
        place.git(&["branch", name]);
    }
    place.git(&["push", "-q", "origin", "main:feat/x"]);
    place.git(&["branch", "-D", "docs"]);
    place.git(&["branch", "docs/b"]);
    let repository = place.repository();
    let free = |name: &str| repository.free_branch(name).unwrap();
    assert_eq!(
        ["fix/b", "fix/a", "docs", "feat/x", "fix"].map(free),
        ["fix/b", "fix/a-3", "docs-2", "feat/x-2", "fix-2"]
    );
    assert_eq!(free("docs/b/c"), "docs-b-c", "docs/b があると、その下には作れない");
}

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
fn what_was_written_while_waiting_for_a_lock_is_kept_too() {
    let place = Place::new();
    place.write("a", "1\n");
    place.commit("first");
    place.write("a", "2\n");
    let (lock, a) = (place.at(".git/index.lock"), place.at("a"));
    fs::write(&lock, "").unwrap();
    let other = thread::spawn(move || {
        thread::sleep(Duration::from_millis(300));
        fs::write(a, "3\n").unwrap();
        fs::remove_file(lock).unwrap();
    });
    let kept = place.does(|hand| hand.discard(None)).unwrap();
    other.join().unwrap();
    assert_eq!((files(&place), place.repository().discarded().len()), (vec![], 1));
    place.does(|hand| hand.restore(&kept)).unwrap();
    assert_eq!(fs::read_to_string(place.at("a")).unwrap(), "3\n");
}

#[test]
fn what_is_written_while_discarding_is_never_lost() {
    let place = Place::new();
    // `b` を置くときに、エージェントが `a` を書く
    place.write(".gitattributes", "b filter=agent\n");
    for name in ["a", "b", "c"] {
        place.write(name, "1\n");
    }
    place.commit("first");
    let agent = format!("printf agent > '{}'; cat", place.at("c").display());
    place.git(&["config", "filter.agent.smudge", &agent]);
    for name in ["a", "b", "c"] {
        place.write(name, "2\n");
    }
    let read = |name: &str| fs::read_to_string(place.at(name)).unwrap();
    assert_eq!(place.does(|hand| hand.discard(None)), Err(ChangeError::Overlaps("c".into())));
    assert_eq!([read("a"), read("b"), read("c")], ["1\n", "1\n", "agent"], "後から書かれたものを、上書きしない");
    let kept = place.repository().discarded().remove(0);
    place.git(&["config", "--unset", "filter.agent.smudge"]);
    place.does(|hand| hand.restore(&kept.id)).unwrap();
    assert_eq!([read("a"), read("b"), read("c")], ["2\n", "2\n", "2\n"]);

    // 破棄のどの時点で書かれても、控えか、作業フォルダに残る
    for round in 0..10 {
        place.write("a", "mine\n");
        let written = format!("agent {round}\n");
        thread::scope(|scope| {
            scope.spawn(|| {
                thread::sleep(Duration::from_millis(round * 8));
                fs::write(place.at("a"), &written).unwrap();
            });
            let _ = place.does(|hand| hand.discard(Some(&paths(&["a"]))));
        });
        let kept = fs::read_dir(place.at(".git/discarded")).unwrap().flatten();
        let kept = kept.filter_map(|one| fs::read_to_string(one.path().join("0")).ok());
        assert!(kept.chain([read("a")]).any(|text| text == written), "{round} 回目に書かれたものが、どこにも無い");
        place.git(&["checkout", "-q", "--", "a"]);
    }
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

    // 人の用意したリポジトリに入っていた、外を指す控え
    fs::create_dir_all(place.at(".git/discarded/7")).unwrap();
    fs::write(place.at(".git/discarded/7/list.json"), r#"[{"path":"x","file":"/etc/hosts"}]"#).unwrap();
    for id in ["", "../..", "9", "7", kept.as_str()] {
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

#[test]
fn a_file_or_a_link_that_took_the_place_of_a_folder_is_not_lost() {
    let place = Place::new();
    place.write("d/a", "1\n");
    place.write("e/b", "1\n");
    place.write(".gitignore", "*.log\nd\n");
    place.git(&["add", "-f", "d/a"]);
    place.commit("first");
    fs::remove_dir_all(place.at("d")).unwrap();
    place.write("d", "secret");
    // 無視しているので、一覧には出ない
    assert_eq!(files(&place), ["U D d/a +0 -1"]);
    assert_eq!(place.does(|hand| hand.discard(None)), Err(ChangeError::Overlaps("d".into())));
    assert_eq!(fs::read_to_string(place.at("d")).unwrap(), "secret");
    fs::remove_file(place.at("d")).unwrap();
    place.does(|hand| hand.discard(None)).unwrap();

    // 一覧に出るものなら、控えに入れて戻す。リンクの先のフォルダ（リポジトリの中のこともある）は、触らない
    let elsewhere = place.at("d");
    fs::write(elsewhere.join("b"), "theirs").unwrap();
    fs::remove_dir_all(place.at("e")).unwrap();
    symlink(&elsewhere, place.at("e")).unwrap();
    symlink(&elsewhere, place.at("link")).unwrap();
    assert_eq!(files(&place), ["U D e/b +0 -1", "? A e +1 -0", "? A link +1 -0"]);
    let kept = place.does(|hand| hand.discard(None)).unwrap();
    assert_eq!((files(&place), fs::read_to_string(place.at("e/b")).unwrap().as_str()), (vec![], "1\n"));
    place.does(|hand| hand.restore(&kept)).unwrap();
    assert_eq!(fs::read_link(place.at("link")).unwrap(), elsewhere);
    assert_eq!(fs::read_link(place.at("e")).unwrap(), elsewhere);
    assert_eq!(fs::read_to_string(elsewhere.join("b")).unwrap(), "theirs");
    // 戻す先のフォルダが、その後にリンクに替わっていれば、断る
    fs::remove_file(place.at("e")).unwrap();
    place.write("e/b", "2\n");
    let kept = place.does(|hand| hand.discard(Some(&paths(&["e/b"])))).unwrap();
    fs::remove_dir_all(place.at("e")).unwrap();
    symlink(&elsewhere, place.at("e")).unwrap();
    assert_eq!(place.does(|hand| hand.restore(&kept)), Err(ChangeError::Overlaps("e".into())));
    assert_eq!(fs::read_to_string(elsewhere.join("b")).unwrap(), "theirs");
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

#[test]
fn a_new_name_that_is_only_noted_goes_back_to_the_old_one() {
    let place = Place::new();
    place.write("old", "1\n2\n3\n");
    place.commit("first");
    fs::rename(place.at("old"), place.at("new")).unwrap();
    place.git(&["add", "-N", "new"]);
    assert_eq!(files(&place), ["U R old → new +0 -0"]);
    let kept = place.does(|hand| hand.discard(None)).unwrap();
    assert_eq!((files(&place), place.at("new").exists()), (vec![], false));
    place.does(|hand| hand.restore(&kept)).unwrap();
    assert_eq!((place.at("old").exists(), fs::read_to_string(place.at("new")).unwrap().as_str()), (false, "1\n2\n3\n"));
}
