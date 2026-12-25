//! 会話の往復ごとの記録。残しても、戻しても、利用者のものには触れない。

use std::{
    fs::{self, File},
    os::unix::fs::{PermissionsExt, symlink},
    path::Path,
    thread,
    time::Duration,
};

use chat::{ChatId, Checkpoints, How, Snapshot};

use super::{Place, git};
use crate::GitCheckpoints;

const CHAT: ChatId = ChatId(7);

impl Place {
    fn folder(&self) -> String {
        self.at("").display().to_string()
    }

    fn keeper(&self) -> GitCheckpoints {
        GitCheckpoints::new(self.root.path())
    }

    fn take(&self) -> Snapshot {
        self.keeper().take(&self.folder(), CHAT).unwrap().unwrap()
    }

    /// `from` から `to` までに変わったもの。`種類 パス`
    fn between(&self, from: &str, to: &str) -> Vec<String> {
        let letter = |how| match how {
            How::Added => "A",
            How::Changed => "M",
            How::Deleted => "D",
            How::Unsaved => "?",
        };
        let all = self.keeper().compare(&self.folder(), from, to).unwrap();
        all.into_iter().map(|one| format!("{} {}", letter(one.how), one.path)).collect()
    }

    /// `files` だけを `to` に戻し、戻せなかったものを返す。
    fn back(&self, to: &Snapshot, files: &[&str]) -> Vec<String> {
        let files: Vec<_> = files.iter().map(|file| (*file).to_owned()).collect();
        self.keeper().restore(&self.folder(), &self.take().tree, &to.tree, &files).unwrap()
    }

    fn read(&self, path: &str) -> String {
        fs::read_to_string(self.at(path)).unwrap_or_else(|e| format!("{:?}", e.kind()))
    }

    /// 利用者のもの（ステージ、今の様子、ブランチ、見える履歴）
    fn own(&self) -> [String; 5] {
        [
            self.git(&["status", "--porcelain=v2", "--branch"]),
            self.git(&["ls-files", "--stage"]),
            self.git(&["log", "--all", "--oneline", "--decorate"]),
            self.git(&["branch", "-a"]),
            self.git(&["stash", "list"]),
        ]
    }
}

#[test]
fn taking_a_checkpoint_touches_nothing_of_the_user() {
    let place = Place::new();
    place.write(".gitignore", ".env\nout/\n");
    place.write("a", "1\n");
    place.write("dir/b", "1\n");
    place.commit("first");
    place.write("a", "2\n");
    place.git(&["add", "a"]);
    place.write("a", "3\n");
    place.write("新しい.txt", "x\n");
    for secret in [".env", "out/x"] {
        place.write(secret, "SECRET\n");
    }
    place.write("large.bin", vec![1; (5 << 20) + 1]);
    let before = place.own();
    let first = place.take();
    assert_eq!(place.own(), before);
    let listed = place.git(&["ls-tree", "-r", "--name-only", "-z", &first.tree]);
    let mut listed: Vec<_> = listed.split_terminator('\0').collect();
    listed.sort_unstable();
    assert_eq!(listed, [".gitignore", "a", "dir/b", "large.bin", "新しい.txt"], "無視しているものは残さない");
    assert_eq!(place.git(&["cat-file", "-p", &format!("{}:a", first.tree)]), "3", "ステージではなく、今の中身");
    assert_eq!(first.head.as_deref(), Some(place.git(&["rev-parse", "HEAD"]).as_str()));
    assert!(
        place
            .git(&["count-objects", "-v"])
            .lines()
            .any(|line| { line.strip_prefix("size: ").is_some_and(|size| size.parse::<u32>().unwrap() < 1000) }),
        "大きいファイルの中身は残さない"
    );

    // 変わったことは分かる。続けて取っても、同じなら同じ番号
    assert_eq!(place.take().tree, first.tree);
    place.write("large.bin", vec![2; (5 << 20) + 2]);
    fs::remove_file(place.at("dir/b")).unwrap();
    place.write("a", "4\n");
    let second = place.take();
    assert_eq!(place.between(&first.tree, &second.tree), ["M a", "D dir/b", "? large.bin"]);
    assert_eq!(place.git(&["fsck", "--no-dangling"]), "");
    // 片付けの後も残り、clone にも入らない
    place.git(&["gc", "-q", "--prune=now"]);
    assert_eq!(place.between(&first.tree, &second.tree).len(), 3);
    let copy = place.root.path().join("copy");
    git(place.root.path(), &["clone", "-q", &place.folder(), copy.to_str().unwrap()]);
    assert!(!git(&copy, &["for-each-ref"]).contains("checkpoint"));
}

#[test]
fn only_the_chosen_files_go_back() {
    let place = Place::new();
    for path in ["changed", "deleted", "own", "run.sh", "sub/inner"] {
        place.write(path, "1\n");
    }
    symlink("changed", place.at("link")).unwrap();
    place.commit("first");
    place.write("untracked", "1\n");
    let before = place.take();
    // エージェントの作業
    for path in ["changed", "untracked", "own"] {
        place.write(path, "2\n");
    }
    for path in ["deleted", "link", "sub/inner"] {
        fs::remove_file(place.at(path)).unwrap();
    }
    fs::remove_dir(place.at("sub")).unwrap();
    symlink("own", place.at("link")).unwrap();
    place.write("made/deep/file", "2\n");
    fs::set_permissions(place.at("run.sh"), PermissionsExt::from_mode(0o755)).unwrap();
    // 利用者がステージしたものは、そのまま残る
    place.git(&["add", "own"]);
    let staged = place.git(&["ls-files", "--stage"]);
    let head = place.git(&["rev-parse", "HEAD"]);

    let now = place.take();
    let all =
        ["M changed", "D deleted", "M link", "A made/deep/file", "M own", "M run.sh", "D sub/inner", "M untracked"];
    assert_eq!(place.between(&before.tree, &now.tree), all);
    let chosen = ["changed", "deleted", "link", "made/deep/file", "run.sh", "sub/inner", "untracked", "no/such"];
    assert_eq!(place.back(&before, &chosen), Vec::<String>::new());
    assert_eq!(place.between(&before.tree, &place.take().tree), ["M own"], "頼んでいないものは変わらない");
    assert!(!place.at("made").exists(), "空になったフォルダは残さない");
    assert_eq!(fs::read_link(place.at("link")).unwrap(), Path::new("changed"));
    assert_eq!(fs::metadata(place.at("run.sh")).unwrap().permissions().mode() & 0o111, 0);
    assert_eq!((place.git(&["ls-files", "--stage"]), place.git(&["rev-parse", "HEAD"])), (staged, head));

    // 戻す前にも、戻せる
    assert_eq!(place.back(&now, &chosen), Vec::<String>::new());
    assert_eq!(place.take().tree, now.tree);
}

#[test]
fn what_is_not_in_the_checkpoint_is_never_swept_away() {
    let place = Place::new();
    place.write(".gitignore", "*.secret\n");
    for path in ["file", "folder/a", "linked/a"] {
        place.write(path, "1\n");
    }
    place.commit("first");
    let outside = place.root.path().join("outside");
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("a"), "外のファイル\n").unwrap();
    let before = place.take();
    // ファイルがフォルダに、フォルダがファイルに、フォルダが外へのリンクに替わった
    fs::remove_file(place.at("file")).unwrap();
    place.write("file/new", "2\n");
    place.write("file/key.secret", "利用者のもの\n");
    fs::remove_dir_all(place.at("folder")).unwrap();
    place.write("folder", "2\n");
    fs::remove_dir_all(place.at("linked")).unwrap();
    symlink(&outside, place.at("linked")).unwrap();

    let every = ["file", "file/new", "folder", "folder/a", "linked", "linked/a"];
    let left = place.back(&before, &every);
    assert_eq!(left, ["file"], "無視しているファイルの残るフォルダは、消さずに知らせる");
    assert_eq!(place.read("file/key.secret"), "利用者のもの\n");
    assert_eq!((place.read("folder/a"), place.read("linked/a")), ("1\n".into(), "1\n".into()));
    assert_eq!(fs::read_to_string(outside.join("a")).unwrap(), "外のファイル\n");
    assert!(!place.at("linked").is_symlink());

    // 入れ替わったファイルを頼まれていなければ、その下には書かない
    fs::remove_dir_all(place.at("folder")).unwrap();
    place.write("folder", "利用者のファイル\n");
    assert_eq!(place.back(&before, &["folder/a"]), ["folder/a"]);
    assert_eq!(place.read("folder"), "利用者のファイル\n");
    // 大きいファイルは、中身が無いので戻せない
    let now = place.take();
    place.write("folder", vec![b'x'; (5 << 20) + 1]);
    assert_eq!(place.back(&now, &["folder"]), ["folder"]);
    assert_eq!(fs::metadata(place.at("folder")).unwrap().len(), (5 << 20) + 1);
}

#[test]
fn a_file_that_came_to_be_ignored_is_not_written_over() {
    let place = Place::new();
    place.write("keys", "1\n");
    place.write("a", "1\n");
    let before = place.take();
    place.write(".gitignore", "keys\n");
    place.write("keys", "利用者が直した\n");
    place.write("a", "2\n");
    // 今の中身は、どこにも記録していない
    assert_eq!(place.back(&before, &["keys", "a", ".gitignore"]), ["keys"]);
    assert_eq!((place.read("keys"), place.read("a")), ("利用者が直した\n".into(), "1\n".into()));
}

#[test]
fn what_came_from_elsewhere_during_a_turn_is_not_its_work() {
    let place = Place::new();
    for path in ["agent", "theirs", "both"] {
        place.write(path, "1\n");
    }
    place.commit("first");
    place.publish();
    place.someone_pushes("main", "pulled");
    // コミットの時刻は 1 秒ごと。往復が始まる前のものと、見分けられるように
    thread::sleep(Duration::from_millis(2100));
    let before = place.take();
    place.git(&["pull", "-q", "--ff-only"]);
    place.write("agent", "2\n");
    place.git(&["commit", "-qam", "エージェントのコミット"]);
    place.write("new", "1\n2\n");
    let work = place.keeper().finish(&place.folder(), CHAT, &before).unwrap();
    assert_eq!(place.between(&before.tree, &work.to.tree), ["M agent", "A new", "A pulled"]);
    assert_eq!(place.between(&work.from, &work.to.tree), ["M agent", "A new"]);
    assert_eq!((work.files, work.added, work.deleted), (2, 3, 1));

    // ほかのブランチに移っただけなら、何も変えていない
    place.git(&["add", "-A"]);
    place.git(&["commit", "-qm", "second"]);
    thread::sleep(Duration::from_millis(2100));
    let before = place.take();
    place.git(&["checkout", "-q", "--detach", "HEAD~2"]);
    let work = place.keeper().finish(&place.folder(), CHAT, &before).unwrap();
    assert_eq!((work.files, work.from), (0, work.to.tree));
}

#[test]
fn old_checkpoints_are_let_go_and_a_removed_chat_leaves_nothing() {
    let place = Place::new();
    place.write("a", "1\n");
    place.commit("first");
    let refs = || place.git(&["for-each-ref", "--format=%(refname)", "refs/chat-checkpoints"]);
    let held = || place.git(&["ls-tree", "--name-only", &refs()]).lines().count();
    let first = place.take();
    for i in 0..3 {
        place.write("a", format!("{i}\n"));
        place.take();
    }
    assert_eq!((refs().lines().count(), held()), (1, 4));
    // 31 日前のものを混ぜる
    let old = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64
        - 31 * 24 * 60 * 60 * 1000;
    let entry = format!("040000 tree {}\t{old:015}\n", first.tree);
    let top = git_command::Look::at(&place.at("")).given(&["mktree"], entry.as_bytes()).unwrap();
    place.git(&["update-ref", &refs(), String::from_utf8(top).unwrap().trim()]);
    place.write("a", "x\n");
    place.take();
    assert_eq!(held(), 1);
    // 別のデータの、同じ番号の会話には触らない
    let other = GitCheckpoints::new(Path::new("/other"));
    other.take(&place.folder(), CHAT).unwrap();
    assert_eq!(refs().lines().count(), 2);
    place.keeper().sweep(&place.folder(), &|chat| chat == CHAT);
    assert_eq!(refs().lines().count(), 2);
    // 会話を消した後に残ったものは、後で片付ける
    place.keeper().sweep(&place.folder(), &|_| false);
    assert_eq!(refs().lines().count(), 1);
    other.forget(&place.folder(), CHAT);
    other.forget(&place.folder(), CHAT);
    assert_eq!(refs(), "");
}

#[test]
fn files_that_git_rewrites_on_the_way_come_back_as_they_were() {
    let place = Place::new();
    // リポジトリの設定で入れた、元に戻せる filter
    place.git(&["config", "filter.lfs.clean", "tr a-y b-z"]);
    place.git(&["config", "filter.lfs.smudge", "tr b-z a-y"]);
    place.git(&["config", "filter.lfs.required", "true"]);
    // 中身を削る filter（ノートブックの出力など）と、名前だけが書いてあって、入れていない filter
    place.git(&["config", "filter.strip.clean", "grep -v 出力"]);
    place.write(".gitattributes", "*.key filter=lfs\n*.book filter=strip\n*.none filter=none\n");
    place.write("a.key", "abc\n");
    place.write("a.book", "式 1\n出力 1\n");
    place.write("a.none", "1\n");
    place.commit("first");
    let before = place.take();
    place.write("a.key", "xyx\n");
    place.write("a.book", "式 2\n出力 2\n");
    place.write("a.none", "2\n");
    let changed = place.take();
    assert_eq!(place.git(&["cat-file", "-p", &format!("{}:a.key", changed.tree)]), "yzy", "平文のまま残さない");
    assert_eq!(place.between(&before.tree, &changed.tree), ["? a.book", "M a.key", "M a.none"]);
    assert_eq!(place.back(&before, &["a.key", "a.book", "a.none"]), ["a.book"]);
    assert_eq!((place.read("a.key").as_str(), place.read("a.none").as_str()), ("abc\n", "1\n"));
    assert_eq!(place.read("a.book"), "式 2\n出力 2\n", "削った後のものを書かない");
    // フックは動かさない
    let hook = place.at(".git/hooks/post-index-change");
    fs::create_dir_all(hook.parent().unwrap()).unwrap();
    fs::write(&hook, "#!/bin/sh\ntouch ran\n").unwrap();
    fs::set_permissions(&hook, PermissionsExt::from_mode(0o755)).unwrap();
    place.write("a.key", "abd\n");
    place.take();
    assert!(!place.at("ran").exists());
}

#[test]
fn folders_without_a_repository_or_a_commit_and_repositories_inside() {
    let plain = tempfile::tempdir().unwrap();
    let keeper = GitCheckpoints::new(plain.path());
    assert_eq!(keeper.take(plain.path().to_str().unwrap(), CHAT), Ok(None));
    keeper.forget(plain.path().to_str().unwrap(), CHAT);

    let place = Place::new();
    let empty = place.take();
    assert_eq!(empty.head, None);
    place.write("a", "1\n");
    // 中にある別のリポジトリには、触らない
    place.write("inner/file", "1\n");
    git(&place.at("inner"), &["init", "-q"]);
    let now = place.take();
    assert_eq!(place.between(&empty.tree, &now.tree), ["A a"]);
    // 作業フォルダが、リポジトリの中のフォルダでも、全体を残す
    fs::create_dir(place.at("sub")).unwrap();
    let inside = place.at("sub").display().to_string();
    assert_eq!(place.keeper().take(&inside, CHAT).unwrap().unwrap().tree, now.tree);
    place.back(&empty, &["a"]);
    assert!(!place.at("a").exists() && place.at("inner/file").exists());
}

#[test]
fn a_change_within_the_same_moment_is_not_missed() {
    let place = Place::new();
    place.write("a", "1\n");
    place.commit("first");
    let time = fs::metadata(place.at("a")).unwrap().modified().unwrap();
    place.git(&["update-index", "--refresh"]);
    let before = place.take();
    // 同じ長さ、同じ時刻
    place.write("a", "2\n");
    File::options().write(true).open(place.at("a")).unwrap().set_modified(time).unwrap();
    let index = place.at(".git/index");
    File::options().write(true).open(&index).unwrap().set_modified(time).unwrap();
    assert_eq!(place.between(&before.tree, &place.take().tree), ["M a"]);
}
