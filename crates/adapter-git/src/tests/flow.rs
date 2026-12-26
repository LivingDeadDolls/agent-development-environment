//! 途中で止まることのある操作。

use std::os::unix::fs::{PermissionsExt, symlink};

use changes::{ChangeError, Side, Step, Take};

use super::*;

/// `main` と `fix` が、`a` の同じ行を変えている。
fn clashing() -> Place {
    let place = Place::new();
    place.write("a", "1\n2\n3\n");
    place.write("b", "1\n");
    place.commit("first");
    place.git(&["switch", "-q", "-c", "fix"]);
    place.write("a", "1\nfix\n3\n");
    fs::remove_file(place.at("b")).unwrap();
    place.commit("fix");
    place.git(&["switch", "-q", "main"]);
    place.write("a", "1\nmain\n3\n");
    place.write("b", "main\n");
    place.commit("main");
    place.git(&["switch", "-q", "fix"]);
    place
}

fn read(place: &Place, path: &str) -> String {
    fs::read_to_string(place.at(path)).unwrap()
}

#[test]
fn the_new_commits_of_the_base_are_taken_in_and_a_clash_is_settled_file_by_file() {
    let place = clashing();
    place.write("c", "x");
    place.git(&["add", "c"]);
    let update = |merge| place.does(|hand| hand.update(merge));
    assert_eq!(update(false), Err(ChangeError::Dirty));
    place.git(&["restore", "--staged", "c"]);
    // 通信する先が無くても、手元のブランチからなら取り込める
    assert_eq!(update(false), Err(ChangeError::Conflicted));
    let step = |step: Step| place.does(|hand| hand.step(step));
    let resolve = |path: &str, take: Take| place.does(|hand| hand.resolve(path, take));
    assert_eq!(all(&place.changes().files)[..2], ["! M a +x -x", "! M b +x -x"]);
    assert_eq!(step(Step::Continue), Err(ChangeError::Conflicted));
    assert_eq!(place.does(|hand| hand.switch("main", false)), Err(ChangeError::Doing));
    // 全部をステージしても、ぶつかったものを、直したことにはしない
    place.does(|hand| hand.stage(None)).unwrap();
    assert_eq!(resolve("a", Take::Now), Err(ChangeError::Conflicted), "印が残っている");
    // リベースでは、ours が取り込む先
    resolve("a", Take::Ours).unwrap();
    assert_eq!(read(&place, "a"), "1\nmain\n3\n");
    resolve("b", Take::Theirs).unwrap();
    assert!(!place.at("b").exists(), "消したほうを選ぶと、消える");
    step(Step::Continue).unwrap();
    let changes = place.changes();
    assert_eq!((changes.doing, changes.branch.as_deref()), (None, Some("fix")));
    assert_eq!(place.git(&["log", "--format=%s"]), "fix\nmain\nfirst");
}

#[test]
fn resolving_checks_for_markers_even_beyond_the_preview_limit() {
    let place = clashing();
    assert_eq!(place.does(|hand| hand.update(true)), Err(ChangeError::Conflicted));
    let large = "x".repeat((2 << 20) + 1);
    place.write("a", format!("{large}\n{}", read(&place, "a")));
    let resolve = || place.does(|hand| hand.resolve("a", Take::Now));
    assert_eq!(resolve(), Err(ChangeError::Conflicted));
    assert!(!place.git(&["ls-files", "-u", "--", "a"]).is_empty());
    fs::remove_file(place.at("a")).unwrap();
    fs::create_dir(place.at("a")).unwrap();
    assert!(resolve().is_err(), "読めなかったものをステージしない");
    fs::remove_dir(place.at("a")).unwrap();
    place.write("a", format!("{large}\nresolved\n"));
    resolve().unwrap();
    assert!(place.git(&["ls-files", "-u", "--", "a"]).is_empty());
    fs::remove_file(place.at("b")).unwrap();
    place.does(|hand| hand.resolve("b", Take::Now)).unwrap();
    assert!(place.git(&["ls-files", "-u", "--", "b"]).is_empty(), "手で消して直せる");
}

#[test]
fn a_conflict_can_be_resolved_by_deleting_the_whole_folder_but_not_through_a_link() {
    let place = Place::new();
    place.write("dir/a", "first");
    place.commit("first");
    place.git(&["switch", "-q", "-c", "fix"]);
    place.write("dir/a", "fix");
    place.commit("fix");
    place.git(&["switch", "-q", "main"]);
    place.write("dir/a", "main");
    place.commit("main");
    place.git(&["switch", "-q", "fix"]);
    assert_eq!(place.does(|hand| hand.update(true)), Err(ChangeError::Conflicted));
    fs::remove_dir_all(place.at("dir")).unwrap();
    symlink("missing", place.at("dir")).unwrap();
    let resolve = || place.does(|hand| hand.resolve("dir/a", Take::Now));
    assert_eq!(resolve(), Err(ChangeError::Moved));
    fs::remove_file(place.at("dir")).unwrap();
    resolve().unwrap();
    assert!(place.git(&["ls-files", "-u", "--", "dir/a"]).is_empty());
}

#[test]
fn simultaneous_merges_of_the_same_path_do_not_share_inputs() {
    let places = ["left", "right"].map(|name| {
        let place = clashing();
        place.write("a", format!("1\n{name}\n3\n"));
        place.commit(name);
        assert_eq!(place.does(|hand| hand.update(true)), Err(ChangeError::Conflicted));
        (place, name)
    });
    let start = &std::sync::Barrier::new(places.len());
    std::thread::scope(|scope| {
        for (place, name) in &places {
            scope.spawn(move || {
                start.wait();
                place.does(|hand| hand.resolve("a", Take::Both)).unwrap();
                assert_eq!(place.git(&["show", ":a"]), format!("1\n{name}\nmain\n3"));
            });
        }
    });
}

#[test]
fn both_sides_can_be_kept_and_giving_up_brings_everything_back() {
    let place = clashing();
    let update = || place.does(|hand| hand.update(true));
    let resolve = |path: &str, take: Take| place.does(|hand| hand.resolve(path, take));
    assert_eq!(update(), Err(ChangeError::Conflicted));
    fs::set_permissions(place.at("a"), PermissionsExt::from_mode(0o755)).unwrap();
    resolve("a", Take::Both).unwrap();
    assert_eq!(read(&place, "a"), "1\nfix\nmain\n3\n");
    assert_eq!(place.at("a").metadata().unwrap().permissions().mode() & 0o777, 0o755);
    assert_eq!(resolve("b", Take::Both), Err(ChangeError::Binary), "消した側には、中身が無い");
    // 手で直したものを、やめるときに控える
    place.write("a", "by hand\n");
    place.does(|hand| hand.step(Step::Abort)).unwrap();
    assert_eq!((read(&place, "a").as_str(), place.changes().doing), ("1\nfix\n3\n", None));
    let kept = place.repository().discarded().unwrap().remove(0);
    place.does(|hand| hand.restore(&kept.id)).unwrap();
    assert_eq!(read(&place, "a"), "by hand\n");

    place.git(&["restore", "."]);
    place.git(&["clean", "-fdq"]);
    assert_eq!(update(), Err(ChangeError::Conflicted));
    place.write("a", "by hand\n");
    resolve("a", Take::Now).unwrap();
    resolve("b", Take::Theirs).unwrap();
    place.does(|hand| hand.step(Step::Continue)).unwrap();
    assert_eq!(place.git(&["log", "-1", "--format=%s"]), "Merge branch 'main' into fix");
    assert_eq!((read(&place, "a").as_str(), read(&place, "b").as_str()), ("by hand\n", "main\n"));
}

#[test]
fn a_commit_is_added_from_elsewhere_undone_or_skipped() {
    let place = clashing();
    let pick = |name: &str, undo| place.does(|hand| hand.pick_commit(name, undo));
    assert_eq!(pick("main", false), Err(ChangeError::Conflicted));
    place.does(|hand| hand.step(Step::Skip)).unwrap();
    assert_eq!((place.changes().doing, all(&place.changes().files)), (None, vec![]));
    pick("HEAD", true).unwrap();
    assert_eq!((read(&place, "a").as_str(), read(&place, "b").as_str()), ("1\n2\n3\n", "1\n"));
    assert_eq!(place.git(&["log", "-1", "--format=%s"]), "Revert \"fix\"");
    pick("main", false).unwrap();
    assert_eq!(read(&place, "a"), "1\nmain\n3\n");
    // マージしたコミットも打ち消せる
    place.git(&["switch", "-q", "-c", "side", "HEAD~1"]);
    place.write("side", "x");
    place.commit("side");
    place.git(&["merge", "-q", "--no-edit", "fix"]);
    pick("HEAD", true).unwrap();
    assert_eq!(read(&place, "a"), "1\n2\n3\n");
    assert_eq!(pick("none", false), Err(ChangeError::Unknown("none".into())));
    assert_eq!(place.does(|hand| hand.step(Step::Abort)), Err(ChangeError::Moved));
}

#[test]
fn why_it_could_not_go_on_is_told_when_nothing_clashes_any_more() {
    let place = clashing();
    assert_eq!(place.does(|hand| hand.update(true)), Err(ChangeError::Conflicted));
    for path in ["a", "b"] {
        place.does(|hand| hand.resolve(path, Take::Ours)).unwrap();
    }
    let hook = place.at(".git/hooks/pre-commit");
    fs::write(&hook, "#!/bin/sh\necho \"lint: a が違う\"; exit 1\n").unwrap();
    fs::set_permissions(&hook, PermissionsExt::from_mode(0o755)).unwrap();
    let Err(ChangeError::Failed(said)) = place.does(|hand| hand.step(Step::Continue)) else { panic!() };
    assert!(said.contains("lint: a が違う"), "{said}");
}

/// `ours` と `theirs` を、別々のブランチでコミットし、`theirs` を取り込もうとして、ぶつかった所。
fn clashed(place: &Place, ours: impl Fn(), theirs: impl Fn()) {
    place.commit("first");
    place.git(&["switch", "-q", "-c", "theirs"]);
    theirs();
    place.commit("theirs");
    place.git(&["switch", "-q", "main"]);
    ours();
    place.commit("ours");
    let merged = Command::new("git").arg("-C").arg(place.at("")).args(["merge", "theirs"]).output().unwrap();
    assert!(!merged.status.success());
}

#[test]
fn links_are_not_written_through_and_a_name_only_one_side_has_is_settled() {
    let place = Place::new();
    place.write("target", "keep\n");
    place.write("same", "1\n2\n3\n");
    symlink("target", place.at("link")).unwrap();
    let change = |to: &str, name: &str| {
        fs::remove_file(place.at("link")).unwrap();
        symlink(to, place.at("link")).unwrap();
        place.git(&["mv", "same", name]);
    };
    clashed(&place, || change("target2", "ours"), || change("target3", "theirs"));
    let resolve = |path: &str, take: Take| place.does(|hand| hand.resolve(path, take));
    assert_eq!(resolve("link", Take::Both), Err(ChangeError::Binary));
    assert_eq!(read(&place, "target"), "keep\n");
    resolve("link", Take::Theirs).unwrap();
    assert_eq!(fs::read_link(place.at("link")).unwrap(), Path::new("target3"));

    let sides = |name: &str| {
        let files = place.changes().files;
        files.into_iter().find(|file| file.path == name).unwrap().sides.map(|sides| (sides.ours, sides.theirs))
    };
    assert_eq!(sides("ours"), Some((Side::Added, Side::Deleted)));
    assert_eq!(sides("theirs"), Some((Side::Deleted, Side::Added)));
    // 相手の側の名前にする
    for path in ["ours", "theirs", "same"] {
        resolve(path, Take::Theirs).unwrap();
    }
    assert_eq!((place.at("ours").exists(), read(&place, "theirs").as_str()), (false, "1\n2\n3\n"));
    assert!(place.changes().files.iter().all(|file| file.area == Area::Staged));
}

#[test]
fn the_commit_of_a_submodule_is_taken_from_the_chosen_side() {
    let place = Place::new();
    let inner = place.at("inner");
    git(place.root.path(), &["init", "-q", "-b", "main", inner.to_str().unwrap()]);
    let who = ["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false"];
    let commit = |message: &str| git(&inner, &[&who[..], &["commit", "-q", "--allow-empty", "-m", message]].concat());
    commit("0");
    place.git(&["-c", "advice.addEmbeddedRepo=false", "add", "inner"]);
    clashed(
        &place,
        || {
            // 別の枝に進める。続きなら、git が新しいほうに決める
            git(&inner, &["reset", "-q", "--hard", "kept~1"]);
            commit("ours");
        },
        || {
            commit("theirs");
            git(&inner, &["branch", "kept"]);
        },
    );
    let theirs = git(&inner, &["rev-parse", "kept"]);
    place.does(|hand| hand.resolve("inner", Take::Theirs)).unwrap();
    assert!(place.git(&["ls-files", "--stage", "inner"]).contains(&theirs));
    assert_eq!(all(&place.changes().files)[0], "S M inner +1 -1 (sub)");
}
