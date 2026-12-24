//! プラグインのフォルダを見つけ、中のスクリプトを動かす。

use std::{
    collections::BTreeMap,
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    sync::mpsc::{RecvTimeoutError, channel},
    time::Duration,
};

use base64::{Engine, engine::general_purpose::STANDARD};

/// アイコンの大きさの上限（バイト）。
const ICON: u64 = 256 * 1024;
/// 宣言のファイル。
const MANIFEST: &str = "plugin.toml";

/// 見つけたプラグイン。
#[derive(Debug)]
pub struct Found {
    pub folder: PathBuf,
    /// 宣言の中身。読めなければ、開発者向けの説明
    pub manifest: Result<String, String>,
}

/// `places` の中のプラグイン（フォルダの名前 → 中身）。同じ名前なら、後の場所のものを使う。
pub fn find(places: &[PathBuf]) -> BTreeMap<String, Found> {
    let mut all = BTreeMap::new();
    for place in places {
        // まだ無い場所は、空とみなす
        for entry in std::fs::read_dir(place).into_iter().flatten().flatten() {
            let folder = entry.path();
            if folder.join(MANIFEST).exists() {
                let manifest = std::fs::read_to_string(folder.join(MANIFEST)).map_err(|e| e.to_string());
                all.insert(entry.file_name().to_string_lossy().into_owned(), Found { folder, manifest });
            }
        }
    }
    all
}

/// 画面に出すアイコン（`icon.svg` など）。`<img>` に渡す URL にする（SVG の中のスクリプトは動かない）。大きすぎるものは使わない。
pub fn icon(folder: &Path) -> Option<String> {
    [("svg", "svg+xml"), ("png", "png"), ("webp", "webp")].iter().find_map(|(extension, kind)| {
        let path = folder.join("icon").with_extension(extension);
        path.metadata().ok().filter(|info| info.is_file() && info.len() <= ICON)?;
        Some(format!("data:image/{kind};base64,{}", STANDARD.encode(std::fs::read(path).ok()?)))
    })
}

/// `folder` の中のファイルの中身。外へ出るもの（`..` や、外を指すリンク）と、ファイルでないものは、無いものとして扱う。
pub fn file(folder: &Path, path: &str) -> Option<Vec<u8>> {
    let folder = folder.canonicalize().ok()?;
    let found = folder.join(path.trim_start_matches('/')).canonicalize().ok()?;
    if !(found.starts_with(&folder) && found.is_file()) {
        return None;
    }
    std::fs::read(found).ok()
}

/// スクリプトを動かして、終わるまで待つ。返すのは標準出力。失敗したら、標準エラー出力か、動かせなかった理由。
pub fn run(program: &Path, args: &[String], cwd: &Path, env: &BTreeMap<String, String>) -> Result<String, String> {
    said(program, Command::new(program).args(args).current_dir(cwd).env_clear().envs(env).stdin(Stdio::null()).output())
}

/// `run` と同じ。`limit` で終わらなければ、中で動かしたものごと止める（決めた間隔で動かすものが、たまっていかないように）。
pub fn read_within(
    limit: Duration,
    program: &Path,
    cwd: &Path,
    env: &BTreeMap<String, String>,
) -> Result<String, String> {
    let mut command = Command::new(program);
    command.current_dir(cwd).env_clear().envs(env).stdin(Stdio::null());
    // 止めるときに、中で動かしたものを、まとめて指せるように
    command.process_group(0).stdout(Stdio::piped()).stderr(Stdio::piped());
    let output = command.spawn().and_then(|script| {
        let group = format!("-{}", script.id());
        let (ended, end) = channel::<()>();
        std::thread::spawn(move || {
            if end.recv_timeout(limit) == Err(RecvTimeoutError::Timeout) {
                let _ = Command::new("/bin/kill").args(["-KILL", "--", &group]).output();
            }
        });
        let output = script.wait_with_output();
        drop(ended);
        output
    });
    said(program, output)
}

fn said(program: &Path, output: std::io::Result<Output>) -> Result<String, String> {
    let output = output.map_err(|e| format!("{}: {e}", program.display()))?;
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).trim_end().to_owned();
    if output.status.success() {
        return Ok(text(&output.stdout));
    }
    let said = text(&output.stderr);
    Err(if said.is_empty() { output.status.to_string() } else { said })
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    #[test]
    fn the_users_own_folder_wins_over_the_bundled_one() {
        let root = tempfile::tempdir().unwrap();
        let places = ["bundled", "own", "missing"].map(|name| root.path().join(name));
        for (place, id, text) in [(0, "a", "1"), (0, "b", "2"), (1, "b", "3")] {
            let folder = places[place].join(id);
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(folder.join(MANIFEST), text).unwrap();
        }
        std::fs::create_dir_all(places[1].join("not-a-plugin")).unwrap();
        let found: Vec<_> = find(&places).into_iter().map(|(id, found)| (id, found.manifest.unwrap())).collect();
        assert_eq!(found, [("a".into(), "1".into()), ("b".into(), "3".into())]);
    }

    #[test]
    fn an_icon_beside_the_manifest_is_found_unless_it_is_too_large() {
        let root = tempfile::tempdir().unwrap();
        assert_eq!(icon(root.path()), None);
        std::fs::write(root.path().join("icon.png"), "a").unwrap();
        assert_eq!(icon(root.path()).as_deref(), Some("data:image/png;base64,YQ=="));
        std::fs::write(root.path().join("icon.png"), vec![0; ICON as usize + 1]).unwrap();
        assert_eq!(icon(root.path()), None);
    }

    #[test]
    fn only_files_inside_the_folder_are_read() {
        let root = tempfile::tempdir().unwrap();
        let [own, other] = ["own", "own-2"].map(|name| root.path().join(name));
        std::fs::create_dir_all(own.join("日本語")).unwrap();
        std::fs::create_dir(&other).unwrap();
        std::fs::write(own.join("日本語/a.html"), "a").unwrap();
        std::fs::write(other.join("secret"), "s").unwrap();
        for (target, link) in
            [(other.join("secret"), "link"), (other.clone(), "folder"), (own.join("日本語"), "inside")]
        {
            std::os::unix::fs::symlink(target, own.join(link)).unwrap();
        }
        // 置き場所そのものは、ほかの所へのリンクでもよい（開発中のものを指すなど）
        let linked = root.path().join("linked");
        std::os::unix::fs::symlink(&own, &linked).unwrap();
        for folder in [&own, &linked] {
            for path in ["/日本語/a.html", "日本語/../日本語/a.html", "//日本語/a.html", "/inside/a.html"] {
                assert_eq!(file(folder, path).as_deref(), Some(&b"a"[..]), "{path}");
            }
            let secret = other.join("secret");
            for path in [
                "../own-2/secret",
                "/../own-2/secret",
                "link",
                "folder/secret",
                "/日本語",
                "",
                "none",
                secret.to_str().unwrap(),
            ] {
                assert_eq!(file(folder, path), None, "{path}");
            }
        }
    }

    #[test]
    fn a_script_gets_its_arguments_and_only_the_given_variables() {
        let root = tempfile::tempdir().unwrap();
        let script = root.path().join("s.sh");
        let body = "#!/bin/sh\n[ \"$1\" = bad ] && { echo no >&2; exit 3; }\n[ \"$1\" = quiet ] && exit 3\necho \"$1|$X|$CARGO_MANIFEST_DIR|$(pwd -P)\"\n";
        std::fs::write(&script, body).unwrap();
        let env = [("X".to_owned(), "y".to_owned()), ("PATH".into(), "/usr/bin:/bin".into())].into();
        let go = |arg: &str| run(&script, &[arg.into()], root.path(), &env);
        assert!(go("a").unwrap_err().contains("s.sh"), "実行する印が無い");
        std::fs::set_permissions(&script, PermissionsExt::from_mode(0o755)).unwrap();
        assert_eq!(go("a b"), Ok(format!("a b|y||{}", root.path().canonicalize().unwrap().display())));
        assert_eq!(go("bad"), Err("no".into()));
        assert!(go("quiet").unwrap_err().contains('3'));
    }

    #[test]
    fn a_script_that_takes_too_long_is_stopped_with_what_it_started() {
        let root = tempfile::tempdir().unwrap();
        let script = root.path().join("s.sh");
        let env = [("PATH".to_owned(), "/usr/bin:/bin".to_owned())].into();
        let go = |body: &str, limit| {
            std::fs::write(&script, format!("#!/bin/sh\n{body}")).unwrap();
            std::fs::set_permissions(&script, PermissionsExt::from_mode(0o755)).unwrap();
            read_within(Duration::from_secs(limit), &script, root.path(), &env)
        };
        assert_eq!(go("echo a", 60), Ok("a".into()));
        assert_eq!(go("echo why >&2; exit 1", 60), Err("why".into()));
        // 中で動かしたものが出力をつかんでいるので、一緒に止めないと、終わらない
        let start = std::time::Instant::now();
        assert!(go("sleep 300", 1).is_err());
        assert!(start.elapsed() < Duration::from_secs(60));
    }
}
