//! macOS に頼むこと。

mod keychain;
mod link;
pub mod notice;
pub mod ports;
mod preview;
mod reading;

pub use link::{Preview, link_preview};
pub use preview::preview;

use std::{ffi::OsStr, fs::File, io::Read, os::unix::fs::PermissionsExt, path::Path, process::Command};

pub use keychain::Keychain;
use objc2_app_kit::NSWorkspace;
use objc2_foundation::{NSArray, NSBundle, NSLocale, NSString, NSURL};
use open::{Kind, System};
pub use reading::readings;

/// 実行する印（x）が無くても、既定のアプリで開くと、何かを動かす・設定を変える・別の所へつなぐもの。
const RUNS: &[&str] = &[
    "action",
    "afploc",
    "app",
    "applescript",
    "asif",
    "atloc",
    "backupbundle",
    "caction",
    "cdr",
    "class",
    "command",
    "configprofile",
    "definition",
    "dmg",
    "dmgpart",
    "dvdr",
    "fileloc",
    "ftploc",
    "img",
    "inetloc",
    "internetconnect",
    "ipa",
    "iso",
    "jar",
    "jnlp",
    "mailloc",
    "mobileconfig",
    "mpkg",
    "networkconnect",
    "nslloc",
    "osax",
    "pkg",
    "prefpane",
    "provisionprofile",
    "pyc",
    "pyo",
    "rdp",
    "saver",
    "scpt",
    "scptd",
    "service",
    "shortcut",
    "sparsebundle",
    "sparseimage",
    "term",
    "terminal",
    "toast",
    "tool",
    "udif",
    "url",
    "vncloc",
    "webloc",
    "wflow",
    "workflow",
];

/// 既定のアプリが、動かすだけのもの（python.org の Python が入れる）か。`.py` は、ふだんはエディタで開く。
fn is_launched(path: &Path) -> bool {
    let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
    let app = NSWorkspace::sharedWorkspace().URLForApplicationToOpenURL(&url);
    app.and_then(|app| app.lastPathComponent()).is_some_and(|name| name.to_string().contains("Launcher"))
}

/// `offered`（用意した言語）のうち、利用者が macOS で選んだ言語に、いちばん合うもの。別の書き方（`en-GB` など）も、macOS が見分ける。
/// 1 つも合わないときは、macOS が 1 つ選ぶ。
pub fn language<'a>(offered: &[&'a str]) -> Option<&'a str> {
    let names: Vec<_> = offered.iter().map(|name| NSString::from_str(name)).collect();
    // 利用者の言語を渡す。渡さずに任せると、macOS が出す画面の言語まで、ここで決まって変えられなくなる
    let chosen = NSBundle::preferredLocalizationsFromArray_forPreferences(
        &NSArray::from_retained_slice(&names),
        Some(&NSLocale::preferredLanguages()),
    );
    let chosen = chosen.firstObject()?.to_string();
    offered.iter().copied().find(|name| *name == chosen)
}

/// 濁点などの分かれた文字（Finder で作ったフォルダの名前）を、キーボードで打った文字と同じ形にする。
pub fn composed(text: &str) -> String {
    NSString::from_str(text).precomposedStringWithCanonicalMapping().to_string()
}

pub struct MacOs;

impl System for MacOs {
    fn kind(&self, path: &Path) -> Option<Kind> {
        let path = path.canonicalize().ok()?;
        let info = path.metadata().ok()?;
        let extension = path.extension().map(|e| e.to_ascii_lowercase());
        let named = extension.is_some_and(|e| RUNS.iter().any(|r| e == *r));
        if info.is_dir() {
            // フォルダの形をしたアプリやプラグインは、拡張子が違っても中の作りが同じ
            return Some(if named || path.join("Contents/Info.plist").exists() { Kind::Program } else { Kind::Folder });
        }
        // パイプなどは、読むと終わらない
        if !info.is_file() {
            return None;
        }
        let runs = named || is_launched(&path) || is_alias(&path) || info.permissions().mode() & 0o111 != 0;
        Some(if !runs {
            Kind::File
        } else if is_text(&path) {
            Kind::Script
        } else {
            Kind::Program
        })
    }

    fn exists(&self, path: &Path) -> bool {
        path.metadata().is_ok_and(|info| info.is_dir() || info.is_file())
    }

    fn open(&self, what: &str) -> Result<(), String> {
        run([what])
    }

    fn edit(&self, path: &Path) -> Result<(), String> {
        run([OsStr::new("-t"), path.as_os_str()])
    }

    fn reveal(&self, path: &Path) -> Result<(), String> {
        run([OsStr::new("-R"), path.as_os_str()])
    }
}

/// AppleScript の文の中に書く文字。
fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', r"\\").replace('"', r#"\""#))
}

/// 管理者として、シェルの文を動かす。macOS が、パスワードを聞く画面を出す。取りやめたら、何もせずに成功とする。
pub fn as_admin(script: &str) -> Result<(), String> {
    let line = format!("do shell script {} with administrator privileges", quoted(script));
    let output = Command::new("/usr/bin/osascript").args(["-e", &line]).output().map_err(|e| e.to_string())?;
    let problem = String::from_utf8_lossy(&output.stderr);
    // -128: 利用者が取りやめた
    if output.status.success() || problem.contains("(-128)") { Ok(()) } else { Err(problem.trim().into()) }
}

/// Finder のエイリアス。ふつうのファイルなので、リンクのようにはたどれず、開くと指す先（アプリかもしれない）が開く。
/// shortcut: 今の Finder が作る形（先頭が bookmark の印）だけを見る。古い形のものが問題になったら、Finder の属性を読む
fn is_alias(path: &Path) -> bool {
    let mut head = vec![];
    let read = File::open(path).and_then(|file| file.take(12).read_to_end(&mut head));
    read.is_ok() && head == *b"book\0\0\0\0mark"
}

fn is_text(path: &Path) -> bool {
    let mut head = vec![];
    let read = File::open(path).and_then(|file| file.take(4096).read_to_end(&mut head));
    read.is_ok() && !head.contains(&0)
}

fn run<S: AsRef<OsStr>>(args: impl IntoIterator<Item = S>) -> Result<(), String> {
    let output = Command::new("/usr/bin/open").args(args).output().map_err(|e| e.to_string())?;
    if output.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&output.stderr).trim().into()) }
}

#[cfg(test)]
mod tests {
    use std::fs::{Permissions, create_dir_all, set_permissions, write};

    use super::*;

    #[test]
    fn a_name_made_in_finder_is_the_same_as_the_typed_one() {
        assert_eq!(composed("フ\u{3099}ログ é"), "ブログ é");
    }

    #[test]
    fn a_script_reaches_the_shell_as_it_is() {
        let line = format!("do shell script {}", quoted(r#"printf %s 'a "b" \ $(id) 日本'"#));
        let output = Command::new("/usr/bin/osascript").args(["-e", &line]).output().unwrap();
        assert_eq!(String::from_utf8(output.stdout).unwrap().trim_end(), r#"a "b" \ $(id) 日本"#);
    }

    #[test]
    fn what_could_run_is_told_apart() {
        let root = tempfile::tempdir().unwrap();
        let at = |name: &str| root.path().join(name);
        for (name, text) in [
            ("a.rs", "x"),
            ("b.COMMAND", "x"),
            ("c.webloc", "x"),
            ("d.sh", "x"),
            ("e", "\0"),
            ("f.jar", "\0"),
            ("g.term", "x"),
            ("h.txt", "book\0\0\0\0mark\0\0\0\0"),
        ] {
            write(at(name), text).unwrap();
        }
        for name in ["d.sh", "e"] {
            set_permissions(at(name), Permissions::from_mode(0o755)).unwrap();
        }
        for name in ["folder", "X.app", "plug/Contents"] {
            create_dir_all(at(name)).unwrap();
        }
        write(at("plug/Contents/Info.plist"), "x").unwrap();
        // 安全な名前のリンクの先が、アプリ
        std::os::unix::fs::symlink(at("X.app"), at("readme.txt")).unwrap();
        let expected = [
            ("a.rs", Some(Kind::File)),
            ("b.COMMAND", Some(Kind::Script)),
            ("c.webloc", Some(Kind::Script)),
            ("d.sh", Some(Kind::Script)),
            ("e", Some(Kind::Program)),
            ("f.jar", Some(Kind::Program)),
            ("g.term", Some(Kind::Script)),
            // 安全な名前の、エイリアス
            ("h.txt", Some(Kind::Program)),
            ("folder", Some(Kind::Folder)),
            ("X.app", Some(Kind::Program)),
            ("plug", Some(Kind::Program)),
            ("readme.txt", Some(Kind::Program)),
            ("none", None),
        ];
        for (name, kind) in expected {
            assert_eq!(MacOs.kind(&at(name)), kind, "{name}");
            assert_eq!(MacOs.exists(&at(name)), kind.is_some(), "{name}");
        }
        assert_eq!(MacOs.kind(Path::new("/dev/null")), None);
        assert!(!MacOs.exists(Path::new("/dev/null")));
    }
}
