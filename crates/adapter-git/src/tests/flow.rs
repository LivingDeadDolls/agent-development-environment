//! 途中で止まることのある操作。

use changes::ChangeError;

use super::*;
use crate::{Step, Take};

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
    let update = |merge| place.does(|hand| hand.update(Some("main"), merge));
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
fn both_sides_can_be_kept_and_giving_up_brings_everything_back() {
    let place = clashing();
    let update = || place.does(|hand| hand.update(Some("main"), true));
    let resolve = |path: &str, take: Take| place.does(|hand| hand.resolve(path, take));
    assert_eq!(update(), Err(ChangeError::Conflicted));
    resolve("a", Take::Both).unwrap();
    assert_eq!(read(&place, "a"), "1\nfix\nmain\n3\n");
    assert!(matches!(resolve("b", Take::Both), Err(ChangeError::Failed(_))), "消した側には、中身が無い");
    // 手で直したものを、やめるときに控える
    place.write("a", "by hand\n");
    place.does(|hand| hand.step(Step::Abort)).unwrap();
    assert_eq!((read(&place, "a").as_str(), place.changes().doing), ("1\nfix\n3\n", None));
    let kept = place.repository().discarded().remove(0);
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
