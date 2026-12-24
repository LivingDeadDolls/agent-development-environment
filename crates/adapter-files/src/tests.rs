//! `files` の決まりを、本物のファイルで確かめる。

use std::{
    fs::{self, Permissions},
    io,
    os::unix::fs::{MetadataExt, PermissionsExt, symlink},
    path::{Path, PathBuf},
    process::Command,
};

use files::{Contents, Disk, Document, FileError, Files, Format, Locked, Moved};

use crate::LocalDisk;

/// ごみ箱だけが、試験用のフォルダのもの。本物に、試験のものを残さないため。
struct Bin(PathBuf);

impl Disk for Bin {
    fn unused(&self, top: &Path, made: &Path) -> bool {
        LocalDisk.unused(top, made)
    }
    fn trash(&self, path: &Path) -> io::Result<PathBuf> {
        let kept = self.0.join(format!("{}", fs::read_dir(&self.0)?.count()));
        fs::rename(path, &kept).map(|()| kept)
    }
    fn real(&self, path: &Path) -> io::Result<PathBuf> {
        LocalDisk.real(path)
    }
    fn read(&self, file: &Path, most: u64) -> io::Result<Contents> {
        LocalDisk.read(file, most)
    }
    fn replace(&self, file: &Path, bytes: &[u8]) -> io::Result<()> {
        LocalDisk.replace(file, bytes)
    }
    fn create(&self, file: &Path, bytes: &[u8]) -> io::Result<()> {
        LocalDisk.create(file, bytes)
    }
    fn create_folder(&self, folder: &Path) -> io::Result<()> {
        LocalDisk.create_folder(folder)
    }
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        LocalDisk.rename(from, to)
    }
    fn copy(&self, from: &Path, to: &Path) -> io::Result<()> {
        LocalDisk.copy(from, to)
    }
}

struct Place {
    _temp: tempfile::TempDir,
    root: PathBuf,
    files: Files,
}

impl Place {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        // 途中がリンクの場所にあっても、同じに動く
        let (real, root) = (temp.path().join("real/web"), temp.path().join("link/web"));
        fs::create_dir_all(real).unwrap();
        symlink(temp.path().join("real"), temp.path().join("link")).unwrap();
        let bin = temp.path().join("bin");
        fs::create_dir(&bin).unwrap();
        Self { _temp: temp, root, files: Files::new(Box::new(Bin(bin))) }
    }
    fn at(&self, path: &str) -> PathBuf {
        self.root.join(path)
    }
    fn write(&self, path: &str, bytes: impl AsRef<[u8]>) {
        fs::create_dir_all(self.at(path).parent().unwrap()).unwrap();
        fs::write(self.at(path), bytes).unwrap();
    }
    fn text(&self, path: &str) -> String {
        fs::read_to_string(self.at(path)).unwrap()
    }
    fn open(&self, path: &str) -> Document {
        self.files.read(&self.root, path).unwrap()
    }
    /// 開いて、`edit` で直して、保存する。
    fn edit(&self, path: &str, edit: impl Fn(&str) -> String) -> Result<String, FileError> {
        let Document { text, format, version, .. } = self.open(path);
        self.files.save(&self.root, path, &edit(&text.unwrap()), &format.unwrap(), Some(&version))
    }
    /// 中にあるもの全部。
    fn all(&self) -> Vec<String> {
        let out =
            Command::new("find").arg(self.root.canonicalize().unwrap()).args(["-mindepth", "1"]).output().unwrap();
        let top = format!("{}/", self.root.canonicalize().unwrap().display());
        let mut all: Vec<_> =
            String::from_utf8(out.stdout).unwrap().lines().map(|line| line.replace(&top, "")).collect();
        all.sort();
        all
    }
}

fn utf8() -> Format {
    Format { encoding: "UTF-8".into(), bom: false, crlf: false }
}

#[test]
fn saving_changes_only_what_was_edited() {
    let place = Place::new();
    let (sjis, _, _) = encoding_rs::SHIFT_JIS.encode("名前\r\n値\r\n最後に改行が無い");
    place.write("sjis.txt", &sjis);
    place.edit("sjis.txt", |text| text.replace('値', "新しい値")).unwrap();
    let (expected, _, _) = encoding_rs::SHIFT_JIS.encode("名前\r\n新しい値\r\n最後に改行が無い");
    assert_eq!(fs::read(place.at("sjis.txt")).unwrap(), *expected);

    // 権限・拡張属性・作った日
    place.write("run.sh", "#!/bin/sh\n");
    fs::set_permissions(place.at("run.sh"), Permissions::from_mode(0o750)).unwrap();
    let tag = |args: &[&str]| {
        let out = Command::new("xattr").args(args).arg(place.at("run.sh")).output().unwrap();
        String::from_utf8(out.stdout).unwrap()
    };
    tag(&["-w", "local.test", "kept"]);
    let before = place.at("run.sh").metadata().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(1100));
    place.edit("run.sh", |text| format!("{text}echo\n")).unwrap();
    let after = place.at("run.sh").metadata().unwrap();
    assert_eq!((place.text("run.sh").as_str(), after.mode()), ("#!/bin/sh\necho\n", before.mode()));
    assert_eq!((after.created().unwrap(), tag(&["-p", "local.test"]).trim()), (before.created().unwrap(), "kept"));
    assert_ne!(after.modified().unwrap(), before.modified().unwrap());

    // リンクは残し、指す先を書き換える。ハードリンクも切れない
    symlink(place.at("run.sh"), place.at("link.sh")).unwrap();
    fs::hard_link(place.at("run.sh"), place.at("hard.sh")).unwrap();
    place.edit("link.sh", |_| "a\n".into()).unwrap();
    assert!(place.at("link.sh").is_symlink());
    assert_eq!([place.text("run.sh"), place.text("hard.sh")], ["a\n", "a\n"]);
    assert_eq!(place.at("run.sh").metadata().unwrap().nlink(), 2);
    assert_eq!(place.all(), ["hard.sh", "link.sh", "run.sh", "sjis.txt"], "書きかけを残さない");
}

#[test]
fn a_file_written_by_someone_else_is_not_overwritten() {
    let place = Place::new();
    place.write("a.rs", "one\n");
    let Document { format, version, .. } = place.open("a.rs");
    let format = format.unwrap();
    let save = |text: &str, base: Option<&str>| place.files.save(&place.root, "a.rs", text, &format, base);
    place.write("a.rs", "agent\n");
    assert_eq!(save("mine\n", Some(&version)), Err(FileError::Changed("a.rs".into())));
    assert_eq!(place.text("a.rs"), "agent\n");
    // 同じ直しなら、ぶつかっていない
    let same = save("agent\n", Some(&version)).unwrap();
    assert_eq!(same, place.open("a.rs").version);
    // 見比べた後なら、書ける
    save("mine\n", Some(&same)).unwrap();
    assert_eq!(place.text("a.rs"), "mine\n");
    // 消されていたら、黙って作り直さない
    fs::remove_file(place.at("a.rs")).unwrap();
    assert_eq!(save("mine\n", Some(&version)), Err(FileError::Missing("a.rs".into())));
    save("mine\n", None).unwrap();
    assert_eq!(save("other\n", None), Err(FileError::Taken("a.rs".into())));
    assert_eq!(place.text("a.rs"), "mine\n");
}

#[test]
fn what_cannot_be_edited_says_why() {
    let place = Place::new();
    let outside = place.root.with_file_name("outside.txt");
    fs::write(&outside, "secret").unwrap();
    symlink(&outside, place.at("link.txt")).unwrap();
    symlink(place.root.parent().unwrap(), place.at("up")).unwrap();
    place.write("read-only.txt", "a");
    fs::set_permissions(place.at("read-only.txt"), Permissions::from_mode(0o444)).unwrap();
    place.write("image.png", b"\x89PNG\0");
    place.write("mixed.txt", b"\xe3\x81\x82\n\x82\xa0\xff\xff\n");
    let locked = |path: &str| place.open(path).locked;
    assert_eq!([locked("link.txt"), locked("up/outside.txt")], [Some(Locked::Outside); 2]);
    assert_eq!(locked(outside.to_str().unwrap()), Some(Locked::Outside));
    assert_eq!([locked("read-only.txt"), locked("image.png")], [Some(Locked::Denied), Some(Locked::Binary)]);
    // 画面が間違えて頼んでも、書かない
    for path in ["link.txt", "up/outside.txt"] {
        let version = place.open(path).version;
        let saved = place.files.save(&place.root, path, "x", &utf8(), Some(&version));
        assert_eq!(saved, Err(FileError::Outside(path.into())));
    }
    let version = place.open("read-only.txt").version;
    let saved = place.files.save(&place.root, "read-only.txt", "x", &utf8(), Some(&version));
    assert_eq!(saved, Err(FileError::Denied("read-only.txt".into())));
    assert_eq!((fs::read_to_string(&outside).unwrap(), place.text("read-only.txt")), ("secret".into(), "a".into()));
    for path in ["../outside.txt", "none"] {
        assert!(place.files.read(&place.root, path).is_err(), "{path}");
    }
    Command::new("mkfifo").arg(place.at("pipe")).status().unwrap();
    assert!(matches!(place.files.read(&place.root, "pipe"), Err(FileError::Failed { .. })), "読むと終わらないもの");
}

#[test]
fn a_file_is_kept_when_there_is_no_room_to_make_another_beside_it() {
    let place = Place::new();
    place.write("locked/a.txt", "a long line before\n");
    fs::set_permissions(place.at("locked"), Permissions::from_mode(0o555)).unwrap();
    place.edit("locked/a.txt", |_| "b\n".into()).unwrap();
    assert_eq!(place.text("locked/a.txt"), "b\n", "その場で書き換える");
    fs::set_permissions(place.at("locked"), Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn files_are_made_moved_and_copied_without_overwriting_and_can_be_put_back() {
    let place = Place::new();
    let (files, root) = (&place.files, &place.root);
    let texts = |paths: &[&str]| paths.iter().map(|path| (*path).to_owned()).collect::<Vec<_>>();
    let shift = |paths: &[&str], folder: &str| {
        let Moved { moved, failed } = files.shift(root, &texts(paths), folder);
        failed.map_or_else(|| Ok(moved.into_iter().map(|(_, to)| to).collect::<Vec<_>>()), Err)
    };
    files.create(root, "new/deep/a.txt", false).unwrap();
    files.create(root, "b", true).unwrap();
    assert_eq!(files.create(root, "b", true), Err(FileError::Taken("b".into())));
    place.write("b/a.txt", "other");
    // 動かす先に同じ名前があれば、どちらも変えない
    assert_eq!(shift(&["new/deep/a.txt"], "b"), Err(FileError::Taken("b/a.txt".into())));
    assert_eq!(files.rename(root, "new/deep/a.txt", "b/a.txt"), Err(FileError::Taken("b/a.txt".into())));
    assert_eq!(place.text("b/a.txt"), "other");
    files.rename(root, "b/a.txt", "b/A.txt").unwrap();
    assert!(place.all().contains(&"b/A.txt".into()), "大文字と小文字だけも変えられる");
    assert_eq!(shift(&["new", "b"], ""), Ok(vec![]), "同じ所なら、何もしない");
    assert_eq!(shift(&["new"], "b"), Ok(texts(&["b/new"])));
    assert!(shift(&["b"], "b/new").is_err(), "自分の中へは動かせない");
    assert_eq!(files.copy(root, &texts(&["b/A.txt"]), "b"), Ok(texts(&["b/A copy.txt"])));
    assert_eq!(files.copy(root, &texts(&["b"]), ""), Ok(texts(&["b copy"])));
    assert!(files.copy(root, &texts(&["b"]), "b").is_err(), "自分の中へは写せない");
    let expected =
        ["b", "b copy", "b copy/A copy.txt", "b copy/A.txt", "b copy/new", "b copy/new/deep", "b copy/new/deep/a.txt"];
    assert_eq!(place.all()[..7], expected);
    // 新しいものから順に戻る
    for left in [6, 5, 5, 5] {
        assert_eq!(files.undo(root).unwrap().failed, None);
        assert_eq!(place.all().len(), left, "{:?}", place.all());
    }
    // b を作った後に、a.txt を入れてある
    assert_eq!(files.undo(root).unwrap().failed, Some(FileError::Used("b".into())), "後から入れたものは、消さない");
    assert_eq!(files.undo(root).unwrap().failed, None);
    assert_eq!(place.all(), ["b", "b/a.txt"], "空のままのものは、途中のフォルダごと消える");
}

#[test]
fn what_was_moved_before_a_failure_is_told_and_undoing_can_be_tried_again() {
    let place = Place::new();
    let (files, root) = (&place.files, &place.root);
    for (path, text) in [("a", "1"), ("b", "2"), ("to/b", "other")] {
        place.write(path, text);
    }
    let Moved { moved, failed } = files.shift(root, &["a".into(), "b".into()], "to");
    assert_eq!((moved, failed), (vec![("a".into(), "to/a".into())], Some(FileError::Taken("to/b".into()))));
    // 元の所に、別のものが置かれた
    place.write("a", "new");
    assert_eq!(files.undo(root).unwrap().failed, Some(FileError::Taken("a".into())));
    fs::remove_file(place.at("a")).unwrap();
    let Moved { moved, failed } = files.undo(root).unwrap();
    assert_eq!((moved, failed, place.text("a")), (vec![("to/a".into(), "a".into())], None, "1".into()));
    // 作った後に書いた中身も、途中のフォルダに足されたものも、消さない
    for (made, more) in [("new/x.txt", "new/x.txt"), ("other/y.txt", "other/z.txt")] {
        files.create(root, made, false).unwrap();
        place.write(more, "agent");
        assert_eq!(files.undo(root).unwrap().failed, Some(FileError::Used(made.into())));
        assert_eq!(place.text(more), "agent");
    }
}

#[test]
fn what_is_put_in_the_trash_comes_back_and_nothing_outside_is_touched() {
    let place = Place::new();
    let (files, root) = (&place.files, &place.root);
    let outside = root.with_file_name("outside");
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("a"), "secret").unwrap();
    symlink(&outside, place.at("link")).unwrap();
    place.write("src/a.rs", "a");
    let path = |path: &str| vec![path.to_owned()];
    for (path, why) in [("link/a", "リンクの先"), ("../outside", "外"), ("", "作業フォルダそのもの")] {
        assert_eq!(files.trash(root, &[path.into()]), Err(FileError::Outside(path.into())), "{why}");
        assert!(files.rename(root, path, "x").is_err(), "{why}");
    }
    assert!(files.create(root, "link/new", false).is_err());
    assert!(files.shift(root, &path("src/a.rs"), "link").failed.is_some());
    assert!(files.copy(root, &path("src/a.rs"), "../outside").is_err());
    assert_eq!(fs::read_dir(&outside).unwrap().count(), 1);

    files.trash(root, &["src".into(), "link".into()]).unwrap();
    assert_eq!(place.all(), Vec::<String>::new());
    assert!(outside.join("a").exists(), "消すのは、リンクだけ");
    assert_eq!(files.undo(root), Some(Moved { moved: vec![], failed: None }), "ごみ箱の中のことは、伝えない");
    assert_eq!(
        (place.all(), place.text("src/a.rs").as_str()),
        (path("link").into_iter().chain(["src".into(), "src/a.rs".into()]).collect(), "a")
    );
    assert_eq!(files.undo(root), None);
    files.rename(root, "src/a.rs", "b.rs").unwrap();
    assert_eq!(files.undo(root).unwrap().moved, [("b.rs".into(), "src/a.rs".into())]);

    // 外のものを、写して入れる
    let from = outside.to_str().unwrap().to_owned();
    assert_eq!(files.copy(root, &[from], "src"), Ok(path("src/outside")));
    assert_eq!(place.text("src/outside/a"), "secret");
    assert_eq!(files.undo(Path::new("/other")), None, "ほかの作業フォルダの操作は戻さない");
}

#[test]
fn the_real_trash_gives_back_what_it_was_given() {
    let place = Place::new();
    place.write("folder/a.txt", "a");
    let kept = LocalDisk.trash(&place.at("folder")).unwrap();
    assert!(!place.at("folder").exists());
    LocalDisk.rename(&kept, &place.at("folder")).unwrap();
    assert_eq!(place.text("folder/a.txt"), "a");
    assert_eq!(LocalDisk.trash(&place.at("none")).unwrap_err().kind(), io::ErrorKind::NotFound);
}
