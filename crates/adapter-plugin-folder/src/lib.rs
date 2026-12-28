//! プラグインのフォルダを見つけ、中のスクリプトを動かす。

use std::{
    collections::BTreeMap,
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    sync::mpsc::{RecvTimeoutError, channel},
    thread,
    time::{Duration, Instant},
};

use base64::{Engine, engine::general_purpose::STANDARD};

/// アイコンの大きさの上限（バイト）。
const ICON: u64 = 256 * 1024;
/// 失敗の理由にする、標準エラー出力の終わりの長さ（バイト）。
const REASON: &str = "2048";
/// 宣言のファイル。
const MANIFEST: &str = "plugin.toml";

/// 見つけたプラグイン。
#[derive(Debug)]
pub struct Found {
    pub folder: PathBuf,
    /// 宣言の中身。読めなければ、開発者向けの説明
    pub manifest: Result<String, String>,
}

/// `places` の中のプラグイン（フォルダの名前 → 中身）。`only` があれば、その名前のものだけを読む。
/// 同じ名前なら、後の場所のものを使う。
pub fn find(places: &[PathBuf], only: Option<&str>) -> BTreeMap<String, Found> {
    let mut all = BTreeMap::new();
    for place in places {
        // まだ無い場所は、空とみなす
        for entry in std::fs::read_dir(place).into_iter().flatten().flatten() {
            // 外から来た名前はパスにせず、一覧にある名前と大文字・小文字まで比べる。
            let name = entry.file_name();
            let id = name.to_string_lossy();
            if only.is_some_and(|wanted| wanted != id) {
                continue;
            }
            let folder = entry.path();
            let path = folder.join(MANIFEST);
            if path.exists() {
                let manifest = std::fs::read_to_string(path).map_err(|e| e.to_string());
                all.insert(id.into_owned(), Found { folder, manifest });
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

/// グループを分けて動かしたものを、中で動かしたものごと止める。
fn stop(script: u32) {
    let _ = Command::new("/bin/kill").args(["-KILL", "--", &format!("-{script}")]).output();
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).trim_end().to_owned()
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
    said(program, command(program, cwd, env).args(args).output())
}

/// `run` と同じ。出力を読み終える前に `limit` を過ぎたら、中で動かしたものごと止め、途中の出力は返さない（None）。
pub fn read_within(
    limit: Duration,
    program: &Path,
    args: &[&str],
    cwd: &Path,
    env: &BTreeMap<String, String>,
) -> Result<Option<String>, String> {
    let mut command = command(program, cwd, env);
    // 止めるときに、中で動かしたものを、まとめて指せるように
    command.args(args).process_group(0).stdout(Stdio::piped()).stderr(Stdio::piped());
    let script = command.spawn().map_err(|e| format!("{}: {e}", program.display()))?;
    let id = script.id();
    let (done, output) = channel();
    thread::spawn(move || done.send(script.wait_with_output()));
    match output.recv_timeout(limit) {
        Ok(output) => said(program, output).map(Some),
        Err(RecvTimeoutError::Timeout) => {
            stop(id);
            Ok(None)
        }
        Err(e) => Err(format!("{}: {e}", program.display())),
    }
}

fn said(program: &Path, output: std::io::Result<Output>) -> Result<String, String> {
    let output = output.map_err(|e| format!("{}: {e}", program.display()))?;
    if output.status.success() {
        return Ok(text(&output.stdout));
    }
    let said = text(&output.stderr);
    Err(if said.is_empty() { output.status.to_string() } else { said })
}

/// `run_within` の失敗。
#[derive(Debug, PartialEq)]
pub struct Failure {
    /// 時間内に終わらなかった
    pub late: bool,
    pub why: String,
    /// 標準エラー出力の終わり
    pub said: String,
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let Self { why, said, .. } = self;
        if said.is_empty() { f.write_str(why) } else { write!(f, "{why}: {said}") }
    }
}

/// 出力を使わないものを動かして、終わるまで待つ。`limit` で終わらなければ、中で動かしたものごと止める。
// shortcut: アプリを終えた後は、止める人がいない。終わらないものが残って困ったら、見張りも別のプロセスにする
pub fn run_within(
    limit: Duration,
    program: &Path,
    args: &[&str],
    cwd: &Path,
    env: &BTreeMap<String, String>,
) -> Result<(), Failure> {
    let unable =
        |e: std::io::Error| Failure { late: false, why: format!("{}: {e}", program.display()), said: String::new() };
    // 別のプロセスに読ませ、終わりだけをもらう。ここで読むと、アプリを終えた後に何かを書いたスクリプトは、そこで止まる
    let mut reader = Command::new("/usr/bin/tail");
    reader.args(["-c", REASON]).process_group(0).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    let mut reader = reader.spawn().map_err(unable)?;
    let said = reader.stdin.take().map_or_else(Stdio::null, Stdio::from);
    // グループを分けるのは、止めるときに、中で動かしたものを、まとめて指すため
    let script = command(program, cwd, env).args(args).process_group(0).stdout(Stdio::null()).stderr(said).spawn();
    let (tell, read) = channel();
    thread::spawn(move || tell.send(reader.wait_with_output()));
    let mut script = script.map_err(unable)?;
    let start = Instant::now();
    let mut late = false;
    let why = loop {
        match script.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(()),
            Ok(Some(status)) => break status.to_string(),
            Ok(None) if start.elapsed() < limit => thread::sleep(Duration::from_millis(20)),
            _ => {
                stop(script.id());
                let _ = script.kill();
                let _ = script.wait();
                late = true;
                break format!("stopped because it did not end in {} seconds", limit.as_secs());
            }
        }
    };
    match read.recv_timeout(Duration::from_secs(3)) {
        Ok(output) => Err(Failure { late, why, said: output.map(|o| text(&o.stdout)).unwrap_or_default() }),
        // 裏に残したものが出力をつかんでいると、読み終わらない
        Err(_) => {
            let why = format!("{why} (something it left running still holds its output)");
            Err(Failure { late, why, said: String::new() })
        }
    }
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
        let found: Vec<_> = find(&places, None).into_iter().map(|(id, found)| (id, found.manifest.unwrap())).collect();
        assert_eq!(found, [("a".into(), "1".into()), ("b".into(), "3".into())]);
        let one = find(&places, Some("b"));
        assert_eq!(one.len(), 1);
        assert_eq!(one["b"].folder, places[1].join("b"));
        for id in ["B", "./b", "b/", "../own/b", "not-a-plugin", ""] {
            assert!(find(&places, Some(id)).is_empty(), "{id}");
        }
    }

    #[test]
    fn a_missing_manifest_allows_the_bundled_plugin_but_an_unreadable_one_hides_it() {
        let root = tempfile::tempdir().unwrap();
        let places = ["bundled", "own"].map(|name| root.path().join(name));
        let bundled = places[0].join("sample");
        let linked = root.path().join("work");
        std::fs::create_dir_all(&bundled).unwrap();
        std::fs::write(bundled.join(MANIFEST), "1").unwrap();
        std::fs::create_dir(&places[1]).unwrap();
        std::fs::create_dir(&linked).unwrap();
        std::os::unix::fs::symlink(&linked, places[1].join("sample")).unwrap();

        let sample = || find(&places, Some("sample")).remove("sample").unwrap();
        assert_eq!(sample().folder, bundled);
        std::fs::write(linked.join(MANIFEST), [0xff]).unwrap();
        assert!(sample().manifest.is_err());
        std::fs::write(linked.join(MANIFEST), "2").unwrap();
        assert_eq!(sample().manifest.unwrap(), "2");
        std::fs::remove_file(linked.join(MANIFEST)).unwrap();
        assert_eq!(sample().folder, bundled);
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
        let go = |arg: &str, timed: bool| {
            if timed {
                read_within(Duration::from_secs(60), &script, &[arg], root.path(), &env).map(Option::unwrap)
            } else {
                run(&script, &[arg.into()], root.path(), &env)
            }
        };
        for timed in [false, true] {
            assert!(go("a", timed).unwrap_err().contains("s.sh"), "実行する印が無い");
        }
        std::fs::set_permissions(&script, PermissionsExt::from_mode(0o755)).unwrap();
        for timed in [false, true] {
            assert_eq!(go("a b", timed), Ok(format!("a b|y||{}", root.path().canonicalize().unwrap().display())));
            assert_eq!(go("bad", timed), Err("no".into()));
            assert!(go("quiet", timed).unwrap_err().contains('3'));
        }
    }

    #[test]
    fn a_script_nobody_waits_for_is_stopped_with_what_it_started_and_leaves_a_short_reason() {
        let root = tempfile::tempdir().unwrap();
        let env = [("PATH".to_owned(), "/usr/bin:/bin".to_owned())].into();
        let go = |body: &str, limit| {
            let script = root.path().join("s.sh");
            std::fs::write(&script, format!("#!/bin/sh\n{body}")).unwrap();
            std::fs::set_permissions(&script, PermissionsExt::from_mode(0o755)).unwrap();
            run_within(Duration::from_millis(limit), &script, &[], root.path(), &env)
        };
        assert_eq!(go("yes | head -c 9000000; pwd > ran", 20_000), Ok(()));
        assert!(root.path().join("ran").exists());
        // 出力が多くても、終わりだけが残る
        let long = go("yes x | head -c 9000000 >&2; echo 'why' >&2; exit 3", 20_000).unwrap_err().to_string();
        assert!(long.starts_with("exit status: 3: ") && long.ends_with("\nwhy") && long.len() < 4096, "{long}");
        // 裏に残したものが、出力をつかんでいる
        let start = Instant::now();
        assert!(go("sleep 30 & exit 1", 20_000).unwrap_err().why.contains("left running"));
        assert!(start.elapsed() < Duration::from_secs(25), "残したものを待った");
        let stopped = go("echo start >&2; sleep 600 & echo $! > pid; wait", 3000).unwrap_err();
        assert!(stopped.late && stopped.to_string().ends_with(": start"), "{stopped}");
        assert_stopped(root.path());
    }

    fn assert_stopped(folder: &Path) {
        let pid = std::fs::read_to_string(folder.join("pid")).unwrap();
        let alive = || Command::new("/bin/kill").args(["-0", pid.trim()]).output().unwrap().status.success();
        // 止めたものを、親が片付けるまでは、まだあるように見える
        let start = Instant::now();
        while alive() {
            assert!(start.elapsed() < Duration::from_secs(20), "中で動かしたものが残った");
            thread::sleep(Duration::from_millis(50));
        }
    }

    #[test]
    fn a_script_that_takes_too_long_is_stopped_with_what_it_started() {
        let root = tempfile::tempdir().unwrap();
        let script = root.path().join("s.sh");
        let env = [("PATH".to_owned(), "/usr/bin:/bin".to_owned())].into();
        let go = |body: &str, limit| {
            std::fs::write(&script, format!("#!/bin/sh\n{body}")).unwrap();
            std::fs::set_permissions(&script, PermissionsExt::from_mode(0o755)).unwrap();
            read_within(Duration::from_secs(limit), &script, &[], root.path(), &env)
        };
        assert_eq!(go("exit 0", 60), Ok(Some(String::new())));
        // 先に親が成功しても、子が出力をつかんだままなら途中の返事を使わない
        assert_eq!(go("sleep 60 & echo $! > pid; echo partial", 1), Ok(None));
        assert_stopped(root.path());
        assert_eq!(go("echo $$ > pid; exec sleep 60", 1), Ok(None));
        assert_stopped(root.path());
    }
}
