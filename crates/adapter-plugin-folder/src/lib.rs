//! プラグインのフォルダを見つけ、中のスクリプトを動かす。

use std::{
    collections::BTreeMap,
    io::Read,
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{Arc, Mutex, PoisonError, mpsc::channel},
    thread,
    time::{Duration, Instant},
};

use base64::{Engine, engine::general_purpose::STANDARD};

/// アイコンの大きさの上限（バイト）。
const ICON: u64 = 256 * 1024;
/// 失敗の理由にする、標準エラー出力の終わりの長さ（バイト）。
const REASON: usize = 2048;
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

fn command(program: &Path, cwd: &Path, env: &BTreeMap<String, String>) -> Command {
    let mut command = Command::new(program);
    command.current_dir(cwd).env_clear().envs(env).stdin(Stdio::null());
    command
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).trim_end().to_owned()
}

/// スクリプトを動かして、終わるまで待つ。返すのは標準出力。失敗したら、標準エラー出力か、動かせなかった理由。
pub fn run(program: &Path, args: &[String], cwd: &Path, env: &BTreeMap<String, String>) -> Result<String, String> {
    let output = command(program, cwd, env).args(args).output().map_err(|e| format!("{}: {e}", program.display()))?;
    if output.status.success() {
        return Ok(text(&output.stdout));
    }
    let said = text(&output.stderr);
    Err(if said.is_empty() { output.status.to_string() } else { said })
}

/// 誰も結果を待たないスクリプトを動かして、終わるまで待つ。出力がいくら多くても、終わりだけを持つ。
/// `limit` で終わらなければ、中で動かしたものごと止める。失敗したら、その理由と、標準エラー出力の終わり。
pub fn run_within(limit: Duration, program: &Path, cwd: &Path, env: &BTreeMap<String, String>) -> Result<(), String> {
    let mut script = command(program, cwd, env);
    // 止めるときに、中で動かしたものを、まとめて指せるように
    script.process_group(0).stdout(Stdio::null()).stderr(Stdio::piped());
    let mut script = script.spawn().map_err(|e| format!("{}: {e}", program.display()))?;
    let said = Arc::new(Mutex::new(vec![]));
    let (reading, read) = channel::<()>();
    if let Some(mut stderr) = script.stderr.take() {
        let said = said.clone();
        thread::spawn(move || {
            let _reading = reading;
            let mut buffer = [0; REASON];
            while let Ok(n @ 1..) = stderr.read(&mut buffer) {
                let mut said = said.lock().unwrap_or_else(PoisonError::into_inner);
                said.extend(&buffer[..n]);
                let over = said.len().saturating_sub(REASON);
                said.drain(..over);
            }
        });
    }
    let start = Instant::now();
    let why = loop {
        match script.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(()),
            Ok(Some(status)) => break status.to_string(),
            Ok(None) if start.elapsed() < limit => thread::sleep(Duration::from_millis(20)),
            _ => {
                let group = format!("-{}", script.id());
                let _ = Command::new("/bin/kill").args(["-KILL", "--", &group]).output();
                let _ = script.kill();
                let _ = script.wait();
                break format!("stopped because it did not end in {} seconds", limit.as_secs());
            }
        }
    };
    // 終わりまで読めるのを待つ。裏に残したものが出力をつかんでいると、いつまでも終わらない
    let _ = read.recv_timeout(Duration::from_secs(1));
    let said = text(&said.lock().unwrap_or_else(PoisonError::into_inner));
    Err(if said.is_empty() { why } else { format!("{why}: {said}") })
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
    fn a_script_nobody_waits_for_is_stopped_with_what_it_started_and_leaves_a_short_reason() {
        let root = tempfile::tempdir().unwrap();
        let env = [("PATH".to_owned(), "/usr/bin:/bin".to_owned())].into();
        let go = |body: &str, limit| {
            let script = root.path().join("s.sh");
            std::fs::write(&script, format!("#!/bin/sh\n{body}")).unwrap();
            std::fs::set_permissions(&script, PermissionsExt::from_mode(0o755)).unwrap();
            run_within(Duration::from_millis(limit), &script, root.path(), &env)
        };
        assert_eq!(go("yes | head -c 9000000; pwd > ran", 20_000), Ok(()));
        assert!(root.path().join("ran").exists());
        // 出力が多くても、終わりだけが残る
        let long = go("yes x | head -c 9000000 >&2; echo 'why' >&2; exit 3", 20_000).unwrap_err();
        assert!(long.starts_with("exit status: 3: ") && long.ends_with("\nwhy") && long.len() < 2 * REASON, "{long}");
        // 裏に残したものが、出力をつかんでいる
        let start = Instant::now();
        assert!(go("sleep 30 & echo why >&2; exit 1", 20_000).unwrap_err().ends_with("why"));
        assert!(start.elapsed() < Duration::from_secs(25), "残したものを待った");
        let stopped = go("echo start >&2; sleep 600 & echo $! > pid; wait", 3000).unwrap_err();
        assert!(stopped.starts_with("stopped") && stopped.ends_with(": start"), "{stopped}");
        let pid = std::fs::read_to_string(root.path().join("pid")).unwrap();
        let alive = || Command::new("/bin/kill").args(["-0", pid.trim()]).output().unwrap().status.success();
        // 止めたものを、親が片付けるまでは、まだあるように見える
        let start = Instant::now();
        while alive() {
            assert!(start.elapsed() < Duration::from_secs(20), "中で動かしたものが残った");
            thread::sleep(Duration::from_millis(50));
        }
    }
}
