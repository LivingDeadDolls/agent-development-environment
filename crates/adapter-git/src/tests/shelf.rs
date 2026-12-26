//! 破棄と、その控え。

use std::{
    os::unix::fs::{MetadataExt, PermissionsExt, symlink},
    thread,
    time::{Duration, Instant},
};

use changes::ChangeError;

use super::{
    act::{files, paths},
    *,
};
use crate::shelf::MINE;

#[test]
fn reading_the_shelf_distinguishes_failure_from_an_empty_list() {
    let place = Place::new();
    let repo = place.repository();
    assert!(repo.discarded().unwrap().is_empty());
    place.write(".git/discarded", "file");
    assert!(matches!(repo.discarded(), Err(ChangeError::Failed(_))));
    fs::remove_file(repo.shelf()).unwrap();

    place.write(".git/discarded/unrelated/list.json", "x");
    place.write(".git/discarded/1/list.json", "");
    assert!(repo.discarded().unwrap().is_empty(), "書き込み中の控えは並べない");
    place.write(".git/discarded/1/list.json", "{");
    assert!(matches!(repo.discarded(), Err(ChangeError::Failed(_))));
    place.write(".git/discarded/2/list.json", r#"[{"path":"a","file":null}]"#);
    let listed = repo.discarded().unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].paths, ["a"], "読める控えは引き続き戻せる");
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
    assert_eq!((files(&place), place.repository().discarded().unwrap().len()), (vec![], 1));
    place.does(|hand| hand.restore(&kept)).unwrap();
    assert_eq!(fs::read_to_string(place.at("a")).unwrap(), "3\n");
}

#[test]
fn what_is_written_while_discarding_is_never_lost() {
    let place = Place::new();
    // `b` を置くときに、エージェントが `c` を書き、全部をステージしようとする
    place.write(".gitattributes", "b filter=agent\n");
    for name in ["a", "b", "c"] {
        place.write(name, "1\n");
    }
    place.commit("first");
    let agent = format!("printf agent > '{}'; git add -A 2> /dev/null; cat", place.at("c").display());
    place.git(&["config", "filter.agent.smudge", &agent]);
    for name in ["a", "b", "c"] {
        place.write(name, "2\n");
    }
    let read = |name: &str| fs::read_to_string(place.at(name)).unwrap();
    assert_eq!(place.does(|hand| hand.discard(None)), Err(ChangeError::Overlaps("c".into())));
    assert_eq!([read("a"), read("b"), read("c")], ["1\n", "1\n", "agent"], "後から書かれたものを、上書きしない");
    assert_eq!(files(&place), ["U M c +1 -1"], "動かしている途中の様子は、ステージされない");
    let kept = place.repository().discarded().unwrap().remove(0);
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
        let left: Vec<_> = kept.chain([read("a")]).collect();
        assert!(left.contains(&written), "{round} 回目に書かれたものが、どこにも無い: {left:?}");
        place.git(&["checkout", "-q", "--", "a"]);
    }
}

#[test]
fn what_is_written_as_soon_as_the_old_content_appears_is_never_broken() {
    let place = Place::new();
    // git が書き終わるまでに、時間のかかる大きさ
    place.write("a", vec![0; 32 << 20]);
    place.commit("first");
    place.write("a", "mine\n");
    let a = place.at("a");
    let mine = a.metadata().unwrap().ino();
    thread::scope(|scope| {
        scope.spawn(|| {
            let end = Instant::now() + Duration::from_secs(30);
            while a.metadata().map_or(true, |info| info.ino() == mine) && Instant::now() < end {}
            fs::write(&a, "agent\n").unwrap();
        });
        place.does(|hand| hand.discard(None)).unwrap();
    });
    assert!(fs::read(&a).unwrap() == b"agent\n", "後から書かれたものに、git の中身が混ざった");
    let kept = place.repository().discarded().unwrap().remove(0);
    let left = fs::read_dir(place.at(".git/discarded").join(kept.id)).unwrap().count();
    assert_eq!(left, 2, "一覧と、破棄したものだけが残る");
}

#[test]
fn names_that_differ_only_in_case_do_not_stop_the_rest() {
    let place = Place::new();
    for name in ["README", "z"] {
        place.write(name, "1\n");
    }
    place.commit("first");
    let id = place.git(&["rev-parse", "HEAD:z"]);
    place.git(&["update-index", "--add", "--cacheinfo", &format!("100644,{id},readme")]);
    for name in ["README", "z"] {
        place.write(name, "mine\n");
    }
    assert_eq!(place.does(|hand| hand.discard(None)), Err(ChangeError::Overlaps("readme".into())));
    let read = |name: &str| fs::read_to_string(place.at(name)).unwrap();
    assert_eq!([read("README"), read("z")], ["1\n", "1\n"]);
}

#[test]
fn files_that_change_size_on_the_way_out_do_not_look_changed_after_that() {
    let place = Place::new();
    place.write(".gitattributes", "*.bat text eol=crlf\n*.nb filter=strip\n");
    place.git(&["config", "filter.strip.clean", "sed /^out/d"]);
    // コミットしたときと、取り出したときで、大きさが違う
    place.write("a.bat", "1\n");
    place.write("計算.nb", "code\nout\n");
    place.write("plain", "1\n");
    place.commit("first");
    for name in ["a.bat", "計算.nb", "plain"] {
        place.write(name, "2\n");
    }
    place.write("other", "staged\n");
    place.git(&["add", "other"]);
    let chosen = paths(&["a.bat", "計算.nb", "plain"]);
    place.does(|hand| hand.discard(Some(&chosen))).unwrap();
    let read = |name: &str| fs::read_to_string(place.at(name)).unwrap();
    assert_eq!([read("a.bat"), read("計算.nb")], ["1\r\n", "code\n"]);
    assert_eq!(files(&place), ["S A other +1 -0"]);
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

    let listed = place.repository().discarded().unwrap();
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
    let newer = place.repository().discarded().unwrap().remove(0);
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
    assert!(!old.exists() && place.repository().discarded().unwrap().len() > 1);
}

#[test]
fn only_the_owning_worktree_can_restore_until_it_is_removed() {
    let place = Place::new();
    place.write("a", "base\n");
    place.commit("first");
    let linked = place.root.path().join("linked");
    let other = place.root.path().join("other");
    let add = |at: &Path| {
        place.git(&["worktree", "add", "-q", "--detach", at.to_str().unwrap()]);
        Repository::find(at).unwrap()
    };
    let mine = add(&linked);
    let sibling = add(&other);
    fs::write(linked.join("a"), "mine\n").unwrap();
    let kept = place.does(|hand| mine.by(None, hand.env, hand.stop).discard(None)).unwrap();
    let unseen = |repo: &Repository| {
        assert!(repo.discarded().unwrap().is_empty());
        assert_eq!(place.does(|hand| repo.by(None, hand.env, hand.stop).restore(&kept)), Err(ChangeError::Moved));
    };
    unseen(&place.repository());
    unseen(&sibling);
    assert_eq!(mine.discarded().unwrap()[0].id, kept);
    place.does(|hand| mine.by(None, hand.env, hand.stop).restore(&kept)).unwrap();
    assert_eq!(fs::read_to_string(linked.join("a")).unwrap(), "mine\n");
    let saved = mine.keep(&["a"]).unwrap();
    git(&linked, &["restore", "a"]);
    place.git(&["worktree", "remove", linked.to_str().unwrap()]);
    // 同じ名前で作り直しても、以前の別のタスクの控えを取り出せない
    let new = add(&linked);
    for repo in [&new, &sibling] {
        assert!(repo.discarded().unwrap().is_empty());
        assert!(matches!(repo.kept(&saved), Err(ChangeError::Moved)));
    }
    assert!(place.repository().discarded().unwrap().iter().any(|entry| entry.id == saved));
    place.does(|hand| hand.restore(&saved)).unwrap();
    assert_eq!(fs::read_to_string(place.at("a")).unwrap(), "mine\n");
    assert_eq!(fs::read_to_string(linked.join("a")).unwrap(), "base\n");
}

#[test]
fn old_worktree_shelves_remain_readable_and_a_failed_link_prevents_discarding() {
    let place = Place::new();
    place.write("a", "base\n");
    place.commit("first");
    let linked = place.root.path().join("linked");
    place.git(&["worktree", "add", "-q", "--detach", linked.to_str().unwrap()]);
    let mine = Repository::find(&linked).unwrap();
    let shelf = mine.git.join("discarded");
    fs::write(&shelf, "busy").unwrap();
    fs::write(linked.join("a"), "mine\n").unwrap();
    assert!(place.does(|hand| mine.by(None, hand.env, hand.stop).discard(None)).is_err());
    assert_eq!(fs::read_to_string(linked.join("a")).unwrap(), "mine\n");
    fs::remove_file(&shelf).unwrap();
    for (folder, content) in [(shelf.join("7"), "linked"), (place.at(".git/discarded/7"), "main")] {
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("list.json"), r#"[{"path":"a","file":"0"}]"#).unwrap();
        fs::write(folder.join("0"), content).unwrap();
    }
    assert_eq!(mine.discarded().unwrap()[0].id, "7");
    place.does(|hand| mine.by(None, hand.env, hand.stop).restore("7")).unwrap();
    assert_eq!(fs::read_to_string(linked.join("a")).unwrap(), "linked");
    assert!(!shelf.join("7").exists());
    assert_eq!(fs::read_to_string(place.at(".git/discarded/7/0")).unwrap(), "main");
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

#[test]
fn nothing_is_lost_when_bringing_back_is_refused_halfway() {
    let place = Place::new();
    place.write("a", "1\n");
    place.write("d/b", "1\n");
    symlink("d", place.at("modules")).unwrap();
    place.commit("first");
    let read = |name: &str| fs::read_to_string(place.at(name)).unwrap();
    place.write("a", "2\n");
    place.write("d/b", "2\n");
    fs::remove_file(place.at("modules")).unwrap();
    symlink("elsewhere", place.at("modules")).unwrap();
    let kept = place.does(|hand| hand.discard(None)).unwrap();

    // リンクだったものが、中身のあるフォルダになった
    place.write("a", "3\n");
    fs::remove_file(place.at("modules")).unwrap();
    place.write("modules/x", "x");
    let restore = || place.does(|hand| hand.restore(&kept));
    assert_eq!(restore(), Err(ChangeError::Overlaps("modules/".into())));
    assert_eq!([read("a"), read("d/b"), read("modules/x")], ["3\n", "1\n", "x"]);
    assert_eq!(place.repository().discarded().unwrap().len(), 1, "動かす前に断る");

    // 途中のもの（`d/b`）を、動かせなかった
    fs::remove_dir_all(place.at("modules")).unwrap();
    fs::set_permissions(place.at("d"), PermissionsExt::from_mode(0o555)).unwrap();
    assert!(restore().is_err());
    assert_eq!([read("a"), read("d/b")], ["3\n", "1\n"]);
    assert_eq!(place.repository().discarded().unwrap().len(), 1);
    fs::set_permissions(place.at("d"), PermissionsExt::from_mode(0o755)).unwrap();

    // 30 日より前の控えを戻すときに、それを先に片付けてしまわない
    let old = place.at(".git/discarded/1000");
    fs::rename(place.at(".git/discarded").join(&kept), &old).unwrap();
    place.does(|hand| hand.restore("1000")).unwrap();
    assert_eq!([read("a"), read("d/b")], ["2\n", "2\n"]);
    assert_eq!(fs::read_link(place.at("modules")).unwrap(), Path::new("elsewhere"));
    assert!(!old.exists());
    let newer = place.repository().discarded().unwrap().remove(0);
    place.does(|hand| hand.restore(&newer.id)).unwrap();
    assert_eq!(read("a"), "3\n");
}

#[test]
fn a_lock_left_by_an_app_that_ended_is_let_go() {
    let place = Place::new();
    place.write("a", "1\n");
    place.commit("first");
    place.write("a", "2\n");
    let mut ended = Command::new("true").spawn().unwrap();
    ended.wait().unwrap();
    let lock = place.at(".git/index.lock");
    fs::write(&lock, format!("{MINE}{}", ended.id())).unwrap();
    place.does(|hand| hand.stage(None)).unwrap();
    assert_eq!(files(&place), ["S M a +1 -1"]);
    // 動いているものの分は、外さない
    fs::write(&lock, format!("{MINE}{}", std::process::id())).unwrap();
    assert!(!place.repository().let_go() && lock.exists());
}

#[test]
fn a_file_outside_of_a_sparse_checkout_is_put_back_too() {
    let place = Place::new();
    place.write("in/a", "1\n");
    place.write("out/b", "1\n");
    place.commit("first");
    place.git(&["sparse-checkout", "set", "in"]);
    assert!(!place.at("out/b").exists());
    place.write("out/b", "2\n");
    assert_eq!(files(&place), ["U M out/b +1 -1"]);
    place.does(|hand| hand.discard(None)).unwrap();
    assert_eq!((files(&place), fs::read_to_string(place.at("out/b")).unwrap().as_str()), (vec![], "1\n"));
}

#[test]
fn refreshing_after_discard_never_stages_what_was_just_written() {
    let place = Place::new();
    place.write(".gitattributes", "*.nb filter=strip\n");
    place.git(&["config", "filter.strip.clean", "sed /^out/d"]);
    for path in ["a.nb", "計算\n表.nb"] {
        place.write(path, "code\nout\n");
    }
    place.commit("最初");
    for path in ["a.nb", "計算\n表.nb"] {
        place.write(path, "changed\n");
    }
    // git が中身を読んだ後で、エージェントが同じファイルを書き換える
    place.git(&["config", "filter.strip.clean", "cat; printf agent > a.nb"]);
    let staged = place.git(&["ls-files", "--stage", "-z"]);
    place.does(|hand| hand.discard(None)).unwrap();
    assert_eq!(place.git(&["ls-files", "--stage", "-z"]), staged);
    assert_eq!(fs::read_to_string(place.at("a.nb")).unwrap(), "agent");
    assert_eq!(files(&place), ["U M a.nb +1 -1"]);
}

#[test]
fn releasing_a_lock_does_not_remove_its_replacement() {
    let place = Place::new();
    let held = place.repository().hold().unwrap();
    let lock = place.at(".git/index.lock");
    fs::remove_file(&lock).unwrap();
    fs::write(&lock, "git").unwrap();
    drop(held);
    assert_eq!(fs::read_to_string(lock).unwrap(), "git");
}
