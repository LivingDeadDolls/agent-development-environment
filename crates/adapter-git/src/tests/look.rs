//! 読むほう（今の様子と、差分）。

use std::os::unix::fs::{PermissionsExt, symlink};

use changes::{Base, ChangeError, Next, Operation, Patch, Point, Scope, Side, Sides, Wanted};

fn wanted(path: &str, old: Option<&str>, fresh: bool) -> Wanted {
    Wanted { path: path.into(), old: old.map(Into::into), fresh }
}

use super::*;

#[test]
fn a_folder_without_git_is_told_and_a_repository_without_commits_works() {
    let folder = tempfile::tempdir().unwrap();
    assert_eq!(Repository::find(folder.path()).err(), Some(ChangeError::Unmanaged));
    let place = Place::new();
    place.write("a", "1\n2\n");
    place.write("b", "1");
    place.git(&["add", "a"]);
    let changes = place.changes();
    assert_eq!((changes.head, changes.branch.as_deref()), (None, Some("main")));
    assert_eq!(all(&changes.files), ["S A a +2 -0", "? A b +1 -0"]);
    assert_eq!((changes.next, changes.base, changes.upstream), (Some(Next::Commit), None, None));
    let listed = place.repository().files(&Scope::Uncommitted).unwrap();
    assert_eq!(all(&listed.files), ["U A a +2 -0", "? A b +1 -0"]);
}

#[test]
fn every_kind_of_change_is_told_where_it_is() {
    let place = Place::new();
    for name in ["same", "both", "gone", "old", "kind", "mode", "touched", "日本語 の名前", "sub/deep"] {
        place.write(name, format!("{name}\n").repeat(9));
    }
    place.write("same.png", b"\0\x01");
    place.commit("first");
    place.write("both", "1\n");
    place.git(&["add", "both"]);
    place.write("both", "1\n2\n");
    fs::remove_file(place.at("gone")).unwrap();
    place.git(&["mv", "old", "new"]);
    fs::remove_file(place.at("kind")).unwrap();
    symlink("same", place.at("kind")).unwrap();
    fs::set_permissions(place.at("mode"), PermissionsExt::from_mode(0o755)).unwrap();
    place.write("日本語 の名前", b"\0\x01");
    // 時刻だけが変わった
    place.write("touched", "touched\n".repeat(9));
    place.write("same.png", b"\0\x01");
    place.write("新しい/a b", "x\ny");
    symlink("/dev/zero", place.at("link")).unwrap();
    // 中にある別のリポジトリ。ステージすると、中身ではなく番号だけが入る
    place.write("inner/a", "");
    git(&place.at("inner"), &["init", "-q"]);
    let expected = [
        "S M both +1 -9",
        "S R old → new +0 -0",
        "U M both +1 -0",
        "U D gone +0 -9",
        "U T kind +1 -9",
        "U M mode +0 -0",
        "U M 日本語 の名前 +x -x",
        "? A link +1 -0",
        "? A 新しい/a b +2 -0",
    ];
    let changes = place.changes();
    assert_eq!(all(&changes.files), expected);
    // リポジトリの中のフォルダで作業していても、全部を見せる（コミットは、全部に効く）
    let below = Repository::find(&place.at("sub")).unwrap().changes(None).unwrap();
    assert_eq!(
        (below.prefix.as_str(), below.top.as_str()),
        ("sub/", place.at("").to_str().unwrap().trim_end_matches('/'))
    );
    assert_eq!(below.files, changes.files);

    let listed = |scope: Scope| all(&place.repository().files(&scope).unwrap().files);
    assert_eq!(listed(Scope::Staged), expected[..2]);
    assert_eq!(listed(Scope::Unstaged), expected[2..]);
    let whole = listed(Scope::Uncommitted);
    assert_eq!(whole[0], "U M both +2 -9");
    assert!(whole.contains(&"U R old → new +0 -0".into()) && !whole.iter().any(|one| one.contains("touched")));

    // 見た後に、ステージし直した
    place.git(&["add", "both"]);
    assert_ne!(place.changes().staged, changes.staged);
}

#[test]
fn a_huge_number_of_files_is_cut_and_the_rest_is_counted() {
    let place = Place::new();
    place.write("a", "");
    place.commit("first");
    place.write("a", "x");
    for n in 0..crate::status::MOST + 5 {
        place.write(&format!("many/{n}"), "");
    }
    let changes = place.changes();
    assert_eq!((changes.files.len(), changes.more), (crate::status::MOST, 6));
    assert_eq!(shown(&changes.files[0]), "U M a +1 -0", "管理しているものが先");
}

#[test]
fn commits_ahead_and_behind_are_counted_and_a_rewritten_branch_is_told_apart() {
    let place = Place::new();
    place.write("a", "1\n");
    place.commit("first");
    assert!(!place.changes().remote);
    place.publish();
    let changes = place.changes();
    let upstream = changes.upstream.unwrap();
    assert_eq!((upstream.name.as_str(), upstream.ahead, upstream.behind), ("origin/main", 0, 0));
    assert_eq!((changes.next, changes.remote), (None, true));

    // push したものを直した。ほかの人のものは、無くならない
    place.git(&["commit", "-q", "--amend", "-m", "again"]);
    let changes = place.changes();
    let upstream = changes.upstream.unwrap();
    assert_eq!((upstream.ahead, upstream.behind, upstream.rewritten, changes.next), (1, 1, true, None));

    // ほかの人のものが来ていたら、違う
    place.git(&["reset", "-q", "--hard", "origin/main"]);
    place.commit("mine");
    place.someone_pushes("main", "b");
    place.git(&["fetch", "-q"]);
    let changes = place.changes();
    let upstream = changes.upstream.unwrap();
    assert_eq!((upstream.ahead, upstream.behind, upstream.rewritten, changes.next), (1, 1, false, Some(Next::Sync)));

    // 始めた所を追いかけているだけのブランチは、push する先ではない
    place.git(&["switch", "-q", "-c", "fix", "origin/main"]);
    let changes = place.changes();
    let base = Some(Base { name: "origin/main".into(), ahead: 0, behind: 0 });
    assert_eq!((changes.upstream, changes.base, changes.next), (None, base, None));
    place.commit("fix");
    assert_eq!(place.changes().next, Some(Next::Publish));
    place.git(&["push", "-q", "-u", "origin", "fix"]);
    assert_eq!(place.changes().upstream.unwrap().name, "origin/fix");
    place.git(&["push", "-q", "origin", ":fix"]);
    let upstream = place.changes().upstream.unwrap();
    assert_eq!((upstream.name.as_str(), upstream.tip), ("origin/fix", None), "リモートから消えた");

    let chosen = place.repository().changes(Some("main")).unwrap().base.unwrap();
    assert_eq!((chosen.name.as_str(), chosen.ahead, chosen.behind), ("main", 2, 1));
    let gone = place.repository().changes(Some("--all")).unwrap().base.unwrap();
    assert_eq!(gone.name, "origin/main", "選んだ起点が、マージした後に消されたなど");
}

#[test]
fn what_was_stopped_halfway_is_told() {
    let place = Place::new();
    place.write("a", "0\n");
    place.commit("first");
    for (branch, text) in [("one", "1\n"), ("two", "2\n")] {
        place.git(&["switch", "-q", "-c", branch, "main"]);
        place.write("a", text);
        place.commit(branch);
    }
    let halfway = |args: &[&str]| {
        let done = Command::new("git").arg("-C").arg(place.at("")).args(args).output().unwrap();
        assert!(!done.status.success(), "{args:?}");
        let changes = place.changes();
        let doing = changes.doing.unwrap();
        let sides = Some(Sides { ours: Side::Changed, theirs: Side::Changed });
        assert_eq!((changes.files.len(), changes.files[0].sides, changes.next), (1, sides, None), "{args:?}");
        (doing.operation, doing.branch, doing.step)
    };
    assert_eq!(halfway(&["merge", "one"]), (Operation::Merge, None, None));
    let listed = |scope: Scope| all(&place.repository().files(&scope).unwrap().files);
    let branch = Scope::Branch { base: Some("main".into()) };
    for scope in [Scope::Unstaged, Scope::Uncommitted, branch] {
        assert_eq!(listed(scope.clone())[0][..6], *"! M a ", "{scope:?}");
    }
    place.git(&["merge", "--abort"]);
    assert_eq!(halfway(&["cherry-pick", "one"]), (Operation::CherryPick, None, None));
    place.git(&["cherry-pick", "--abort"]);
    assert_eq!(halfway(&["rebase", "one"]), (Operation::Rebase, Some("two".into()), Some((1, 1))));
    place.git(&["rebase", "--abort"]);
    assert_eq!(place.changes().doing, None);
}

#[test]
fn a_conflicted_file_is_compared_with_our_side() {
    let place = Place::new();
    for name in ["both", "ours", "theirs"] {
        place.write(name, "0\n");
    }
    place.commit("first");
    place.git(&["switch", "-q", "-c", "other"]);
    place.write("both", "2\n");
    place.write("theirs", "2\n");
    fs::remove_file(place.at("ours")).unwrap();
    place.commit("other");
    place.git(&["switch", "-q", "main"]);
    place.write("both", "1\n");
    place.write("ours", "1\n");
    fs::remove_file(place.at("theirs")).unwrap();
    place.commit("main");
    let merged = Command::new("git").arg("-C").arg(place.at("")).args(["merge", "other"]).output().unwrap();
    assert!(!merged.status.success());

    let repository = place.repository();
    let listed = repository.files(&Scope::Unstaged).unwrap();
    assert_eq!(all(&listed.files), ["! M both +4 -0", "! M ours +0 -0", "! M theirs +0 -0"]);
    let patch =
        |path: &str| lines(&repository.patch((&listed.from, &listed.to), &wanted(path, None, false), true).unwrap());
    assert_eq!(patch("both"), "@1 1 \n+<<<<<<< HEAD\n 1\n+=======\n+2\n+>>>>>>> other\n");
    assert_eq!(patch("ours"), "", "残っているのは、こちらの側のもの");
    assert_eq!(patch("theirs"), "@0 1 \n+2\n", "こちらの側では消していた");
    assert_eq!(all(&repository.files(&Scope::Staged).unwrap().files), Vec::<String>::new());
}

/// 差分を、git の書き方で。
fn lines(patch: &Patch) -> String {
    let one = |hunk: &changes::Hunk| format!("@{} {} {}\n{}\n", hunk.old, hunk.new, hunk.title, hunk.lines.join("\n"));
    patch.hunks.iter().map(one).collect()
}

#[test]
fn the_difference_of_a_file_is_read_from_every_side() {
    let place = Place::new();
    place.write("a", "fn x() {\n1\n2\n3\n4\n5\n}\n");
    place.commit("first");
    place.write("a", "fn x() {\n1\n2\n3\n4\n5 \n}\n");
    place.git(&["add", "a"]);
    place.write("a", "fn x() {\n1\n2\n3\n4\n6\n}");
    let repository = place.repository();
    let patch = |scope: Scope, spaces| {
        let listed = repository.files(&scope).unwrap();
        repository.patch((&listed.from, &listed.to), &wanted("a", None, false), spaces).unwrap()
    };
    assert_eq!(lines(&patch(Scope::Staged, true)), "@3 3 fn x() {\n 2\n 3\n 4\n-5\n+5 \n }\n");
    assert_eq!(lines(&patch(Scope::Staged, false)), "", "空白だけの違い");
    assert_eq!(lines(&patch(Scope::Unstaged, true)), "@3 3 fn x() {\n 2\n 3\n 4\n-5 \n-}\n+6\n+}\n\\\n");
    let whole = patch(Scope::Uncommitted, true);
    assert_eq!(whole, patch(Scope::Uncommitted, true));
    assert_ne!(whole.version, patch(Scope::Staged, true).version);

    // 起点と分かれてからの全部と、1 つのコミット
    place.publish();
    place.git(&["switch", "-q", "-c", "fix"]);
    place.commit("second");
    place.write("new", "x\n");
    let branch = repository.files(&Scope::Branch { base: None }).unwrap();
    assert_eq!(all(&branch.files), ["C M a +2 -2", "? A new +1 -0"]);
    let committed = repository.files(&Scope::Committed { base: None }).unwrap();
    assert_eq!((all(&committed.files), committed.from), (vec!["C M a +2 -2".to_owned()], branch.from));
    let one = repository.files(&Scope::Commit { id: "HEAD".into() }).unwrap();
    assert_eq!(all(&one.files), ["C M a +2 -2"]);
    assert_eq!(repository.text(&one.from, "a").unwrap().unwrap(), "fn x() {\n1\n2\n3\n4\n5\n}\n");
    assert_eq!(repository.text(&one.to, "a").unwrap().unwrap(), "fn x() {\n1\n2\n3\n4\n6\n}");
    let first = repository.files(&Scope::Commit { id: "main".into() }).unwrap();
    assert_eq!(all(&first.files), ["C A a +7 -0"], "親の無いコミット");
    let wrong = |scope: Scope| repository.files(&scope).unwrap_err();
    assert_eq!(wrong(Scope::Commit { id: "none".into() }), ChangeError::Unknown("none".into()));
    assert_eq!(wrong(Scope::Branch { base: Some("--x".into()) }), ChangeError::Unknown("--x".into()));
}

#[test]
fn the_history_has_the_names_and_the_children_first() {
    let place = Place::new();
    let empty = place.repository().history(None, true, 9).unwrap();
    assert_eq!((empty.head, empty.branch.as_deref(), empty.commits.len(), empty.more), (None, Some("main"), 0, false));
    assert_eq!(place.repository().history(None, false, 9).unwrap().commits, []);
    place.commit("one");
    place.git(&["tag", "-a", "v1", "-m", "x"]);
    place.publish();
    place.git(&["switch", "-q", "-c", "fix"]);
    place.commit("two");
    place.git(&["switch", "-q", "main"]);
    place.commit("three");
    place.git(&["merge", "-q", "--no-edit", "fix"]);
    place.git(&["switch", "-q", "-c", "other", "v1"]);
    place.commit("elsewhere");
    place.git(&["switch", "-q", "main"]);
    let read = |all, most| place.repository().history(None, all, most).unwrap();
    // 「題 (名前…)」
    let one = |logged: &changes::Logged| {
        let names: Vec<_> = logged.refs.iter().map(|one| format!("{:?} {}", one.kind, one.name)).collect();
        format!("{} ({})", logged.commit.subject, names.join(", "))
    };
    let near = read(false, 9);
    let mut shown: Vec<_> = near.commits.iter().map(one).collect();
    assert_eq!((shown.remove(0).as_str(), near.more), ("Merge branch 'fix' (Branch main)", false));
    assert_eq!(shown.pop().unwrap(), "one (Tag v1, Remote origin/main)");
    shown.sort();
    assert_eq!(shown, ["three ()", "two (Branch fix)"]);
    assert_eq!((near.head.as_ref(), near.branch.as_deref()), (Some(&near.commits[0].commit.id), Some("main")));
    assert_eq!(near.commits[0].commit.parents.len(), 2);

    let whole = read(true, 9);
    assert!(whole.commits.iter().map(one).any(|one| one == "elsewhere (Branch other)"));
    let part = read(true, 2);
    assert_eq!((part.commits.len(), part.more), (2, true));
    place.git(&["switch", "-q", "--detach", "v1"]);
    let detached = read(false, 9);
    assert_eq!((detached.commits.len(), detached.branch), (1, None), "origin/main も、同じコミット");
}

#[test]
fn staging_a_file_does_not_make_it_another_difference() {
    let place = Place::new();
    place.commit("first");
    for (path, text) in [("a", "1\n2\n"), ("b", "1\n2"), ("c", "1\n2\n")] {
        place.write(path, text);
    }
    let repository = place.repository();
    let marks = || {
        let listed = repository.files(&Scope::Uncommitted).unwrap();
        let wanted = listed.files.iter().map(|file| wanted(&file.path, None, file.area == Area::Untracked));
        let patches = repository.patches((&listed.from, &listed.to), &wanted.collect::<Vec<_>>(), true);
        patches.into_iter().map(|patch| patch.unwrap().version).collect::<Vec<_>>()
    };
    let before = marks();
    assert_ne!(before[0], before[2], "同じ中身でも、別のファイル");
    place.git(&["add", "."]);
    assert_eq!(marks(), before);
    place.write("a", "1\n3\n");
    assert_ne!(marks()[0], before[0]);
}

#[test]
fn a_file_in_another_encoding_is_readable() {
    let place = Place::new();
    let write = |text: &str| {
        place.write("utf8", text);
        let file = std::fs::File::create(place.at("sjis")).unwrap();
        let mut iconv = std::process::Command::new("iconv");
        iconv.args(["-f", "UTF-8", "-t", "SHIFT_JIS"]).arg(place.at("utf8")).stdout(file);
        assert!(iconv.status().unwrap().success());
        fs::remove_file(place.at("utf8")).unwrap();
    };
    write("設定ファイルの説明です。\n名前 = 値\n終わり\n");
    let repository = place.repository();
    let lines = || {
        let listed = repository.files(&Scope::Uncommitted).unwrap();
        let fresh = listed.files[0].area == Area::Untracked;
        let patch = repository.patch((&listed.from, &listed.to), &wanted("sjis", None, fresh), true).unwrap();
        patch.hunks[0].lines.join("\n")
    };
    assert_eq!(lines(), "+設定ファイルの説明です。\n+名前 = 値\n+終わり");
    place.commit("first");
    write("設定ファイルの説明です。\n名前 = 表\n終わり\n");
    assert_eq!(lines(), " 設定ファイルの説明です。\n-名前 = 値\n+名前 = 表\n 終わり");
    assert_eq!(repository.text(&Point::Work, "sjis").unwrap().unwrap().lines().nth(1), Some("名前 = 表"));
}

#[test]
fn unusual_files_have_a_difference_too() {
    let place = Place::new();
    for name in ["kind", "mode", "binary", "old name"] {
        place.write(name, format!("{name}\n@@ -1 +1 @@\n--- a\n\n").repeat(3));
    }
    place.commit("first");
    fs::remove_file(place.at("kind")).unwrap();
    symlink("mode", place.at("kind")).unwrap();
    fs::set_permissions(place.at("mode"), PermissionsExt::from_mode(0o755)).unwrap();
    place.write("binary", b"\0");
    place.git(&["mv", "old name", "new \"name\"\t"]);
    place.write("*", "star");
    place.write("empty", "");
    let repository = place.repository();
    let listed = repository.files(&Scope::Uncommitted).unwrap();
    let sides = (&listed.from, &listed.to);
    let patch = |path: &str, old| repository.patch(sides, &wanted(path, old, false), true).unwrap();
    let modes = |from: &str, to: &str| Some((from.to_owned(), to.to_owned()));
    let kind = patch("kind", None);
    assert_eq!((kind.hunks.len(), kind.hunks[0].lines.len(), kind.modes), (2, 12, modes("100644", "120000")));
    let mode = patch("mode", None);
    assert_eq!((mode.hunks.len(), mode.modes), (0, modes("100644", "100755")));
    assert!(patch("binary", None).binary);
    assert_eq!(patch("new \"name\"\t", Some("old name")).hunks, []);
    let fresh = |path: &str| repository.patch(sides, &wanted(path, None, true), true).unwrap();
    let all = [wanted("mode", None, false), wanted("none", None, true), wanted("*", None, true)];
    let read: Vec<_> =
        repository.patches(sides, &all, true).into_iter().map(|patch| patch.map(|p| p.hunks.len())).collect();
    assert_eq!(read, [Some(0), None, Some(1)]);
    assert_eq!(lines(&fresh("*")), "@0 1 \n+star\n\\\n", "* は、ほかのファイルには当たらない");
    assert_eq!(fresh("empty").hunks, []);
    // 画面から来るものは、作業フォルダの外を指していても、読まない
    symlink("/etc", place.at("etc")).unwrap();
    for path in ["../remote.git/HEAD", "/etc/hosts", "etc/hosts", "none"] {
        assert_eq!(repository.text(&Point::Work, path), Err(ChangeError::Moved), "{path}");
    }
    let wrong = Point::Tree("--output=x".into());
    assert_eq!(repository.text(&wrong, "a"), Err(ChangeError::Unknown("--output=x".into())));
    assert_eq!(
        repository.patch((&wrong, &Point::Work), &wanted("a", None, false), true).unwrap_err(),
        ChangeError::Unknown("--output=x".into())
    );
}

#[test]
fn a_file_that_is_too_large_is_cut() {
    let place = Place::new();
    place.write("large", "0123456789\n".repeat(300_000));
    let repository = place.repository();
    assert_eq!(repository.text(&Point::Work, "large"), Ok(None));
    assert_eq!(repository.content(&Point::Work, "large", 11), Ok((b"0123456789\n".to_vec(), true)));
    let changes = place.changes();
    assert_eq!(all(&changes.files), ["? A large +x -x"]);
}

#[test]
fn a_submodule_is_told_without_running_git_inside_it() {
    let place = Place::new();
    place.write("a", "");
    place.commit("first");
    let inner = place.at("inner");
    git(place.root.path(), &["init", "-q", "-b", "main", inner.to_str().unwrap()]);
    let commit = |text: &str| {
        fs::write(inner.join("x"), text).unwrap();
        git(&inner, &["add", "."]);
        git(
            &inner,
            &[
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@example.com",
                "-c",
                "commit.gpgsign=false",
                "commit",
                "-qm",
                text,
            ],
        );
    };
    commit("1");
    place.git(&["-c", "advice.addEmbeddedRepo=false", "add", "inner"]);
    place.git(&["commit", "-qm", "module"]);
    commit("2");
    fs::write(inner.join("x"), "3").unwrap();
    // 中の設定に書かれたプログラムも、動かさない
    let ran = place.root.path().join("ran");
    git(&inner, &["config", "filter.x.clean", &format!("touch '{}'; cat", ran.display())]);
    fs::write(inner.join(".git/info/attributes"), "* filter=x\n").unwrap();
    let repository = place.repository();
    for scope in [Scope::Uncommitted, Scope::Unstaged] {
        assert_eq!(all(&repository.files(&scope).unwrap().files), ["U M inner +1 -1 (sub)"]);
    }
    let changes = place.changes();
    assert_eq!(all(&changes.files), ["U M inner +1 -1 (sub)"]);
    let patch = repository.patch((&Point::Index, &Point::Work), &wanted("inner", None, false), true).unwrap();
    assert!(patch.hunks[0].lines.iter().all(|line| line[1..].starts_with("Subproject commit ")), "{patch:?}");
    // 使うコミットが同じなら、中のファイルが変わっていても、並べない
    place.git(&["add", "inner"]);
    fs::write(inner.join("x"), "4").unwrap();
    assert_eq!(all(&repository.files(&Scope::Unstaged).unwrap().files), Vec::<String>::new());
    assert!(!ran.exists());
}
