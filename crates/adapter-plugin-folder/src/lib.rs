//! プラグインのフォルダを見つけ、中のスクリプトを動かす。

use std::{
    collections::BTreeMap,
    io::Write,
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{Child, Command, Output, Stdio},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        mpsc::{RecvTimeoutError, channel},
    },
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

/// 画面に出すアイコン（`<name>.svg` など）。`<img>` に渡す URL にする（SVG の中のスクリプトは動かない）。大きすぎるものは使わない。
pub fn icon(folder: &Path, name: &str) -> Option<String> {
    [("svg", "svg+xml"), ("png", "png"), ("webp", "webp")].iter().find_map(|(extension, kind)| {
        let path = folder.join(name).with_extension(extension);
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

/// 動いているスクリプトを、途中でやめさせる口。写したものも、同じものを止める。1 回止めたら、続きも動かない。
#[derive(Debug, Clone, Default)]
pub struct Stop(Arc<Mutex<(bool, Option<u32>)>>);

impl Stop {
    /// やめるように頼まれたか、と、動いているもの
    fn state(&self) -> MutexGuard<'_, (bool, Option<u32>)> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// 中で動かしたものごと止める。
    pub fn stop(&self) {
        let mut state = self.state();
        state.0 = true;
        if let Some(script) = state.1 {
            stop(script);
        }
    }

    pub fn stopped(&self) -> bool {
        self.state().0
    }
}

/// `run` と同じ。`limit` で終わらなければ、中で動かしたものごと止める（決めた間隔で動かすものが、たまっていかないように）。
pub fn read_within(
    limit: Duration,
    program: &Path,
    cwd: &Path,
    env: &BTreeMap<String, String>,
) -> Result<String, String> {
    answer(limit, program, &[], "", cwd, env, &Stop::default())
}

/// シェルの 1 行を動かして、終わるまで待つ。ほかは `read_within` と同じ。
pub fn ask_within(limit: Duration, line: &str, cwd: &Path, env: &BTreeMap<String, String>) -> Result<String, String> {
    answer(limit, Path::new("/bin/sh"), &["-c".into(), line.into()], "", cwd, env, &Stop::default())
}

/// `read_within` と同じ。`input` を標準入力に渡し、`stopping` で頼まれたときも止める。
pub fn answer(
    limit: Duration,
    program: &Path,
    args: &[String],
    input: &str,
    cwd: &Path,
    env: &BTreeMap<String, String>,
    stopping: &Stop,
) -> Result<String, String> {
    let mut command = command(program, cwd, env);
    // 止めるときに、中で動かしたものを、まとめて指せるように
    command.args(args).process_group(0).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut state = stopping.state();
    if state.0 {
        return Err("stopped".into());
    }
    let mut script = match command.spawn() {
        Ok(script) => script,
        failed => return said(program, failed.and_then(Child::wait_with_output)),
    };
    state.1 = Some(script.id());
    drop(state);
    // 読まずに終わるスクリプトもあるので、書き終わるのを待たない
    let (input, stdin) = (input.to_owned(), script.stdin.take());
    thread::spawn(move || stdin.map(|mut stdin| stdin.write_all(input.as_bytes())));
    let (ended, end) = channel::<()>();
    let late = stopping.clone();
    thread::spawn(move || {
        if end.recv_timeout(limit) == Err(RecvTimeoutError::Timeout)
            && let Some(script) = late.state().1
        {
            stop(script);
        }
    });
    let output = script.wait_with_output();
    // 終わった後に、同じ番号の、ほかのものを止めないように
    stopping.state().1 = None;
    drop(ended);
    said(program, output)
}

fn said(program: &Path, output: std::io::Result<Output>) -> Result<String, String> {
    let output = output.map_err(|e| format!("{}: {e}", program.display()))?;
    if output.status.success() {
        return Ok(text(&output.stdout));
    }
    let said = text(&output.stderr);
    Err(if said.is_empty() { output.status.to_string() } else { said })
}

/// 誰も結果を待たないスクリプトを動かして、終わるまで待つ。`limit` で終わらなければ、中で動かしたものごと止める。
/// 失敗したら、その理由と、標準エラー出力の終わり。
// shortcut: アプリを終えた後は、止める人がいない。終わらないものが残って困ったら、見張りも別のプロセスにする
pub fn run_within(limit: Duration, program: &Path, cwd: &Path, env: &BTreeMap<String, String>) -> Result<(), String> {
    let unable = |e: std::io::Error| format!("{}: {e}", program.display());
    // 別のプロセスに読ませ、終わりだけをもらう。ここで読むと、アプリを終えた後に何かを書いたスクリプトは、そこで止まる
    let mut reader = Command::new("/usr/bin/tail");
    reader.args(["-c", REASON]).process_group(0).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    let mut reader = reader.spawn().map_err(unable)?;
    let said = reader.stdin.take().map_or_else(Stdio::null, Stdio::from);
    // グループを分けるのは、止めるときに、中で動かしたものを、まとめて指すため
    let script = command(program, cwd, env).process_group(0).stdout(Stdio::null()).stderr(said).spawn();
    let (tell, read) = channel();
    thread::spawn(move || tell.send(reader.wait_with_output()));
    let mut script = script.map_err(unable)?;
    let start = Instant::now();
    let why = loop {
        match script.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(()),
            Ok(Some(status)) => break status.to_string(),
            Ok(None) if start.elapsed() < limit => thread::sleep(Duration::from_millis(20)),
            _ => {
                stop(script.id());
                let _ = script.kill();
                let _ = script.wait();
                break format!("stopped because it did not end in {} seconds", limit.as_secs());
            }
        }
    };
    match read.recv_timeout(Duration::from_secs(3)) {
        Ok(Ok(output)) if !output.stdout.is_empty() => Err(format!("{why}: {}", text(&output.stdout))),
        Ok(_) => Err(why),
        // 裏に残したものが出力をつかんでいると、読み終わらない
        Err(_) => Err(format!("{why} (something it left running still holds its output)")),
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
        let found: Vec<_> = find(&places).into_iter().map(|(id, found)| (id, found.manifest.unwrap())).collect();
        assert_eq!(found, [("a".into(), "1".into()), ("b".into(), "3".into())]);
    }

    #[test]
    fn an_icon_beside_the_manifest_is_found_unless_it_is_too_large() {
        let root = tempfile::tempdir().unwrap();
        assert_eq!(icon(root.path(), "icon"), None);
        std::fs::write(root.path().join("icon.png"), "a").unwrap();
        assert_eq!(icon(root.path(), "icon").as_deref(), Some("data:image/png;base64,YQ=="));
        std::fs::write(root.path().join("icon.png"), vec![0; ICON as usize + 1]).unwrap();
        assert_eq!(icon(root.path(), "icon"), None);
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
    fn a_script_answers_what_it_was_told_and_can_be_stopped() {
        let root = tempfile::tempdir().unwrap();
        let env = [("PATH".to_owned(), "/usr/bin:/bin".to_owned())].into();
        let input = "あ\n".repeat(100_000);
        let go = |name: &str, body: &str, stop: &Stop| {
            let script = root.path().join(name);
            std::fs::write(&script, format!("#!/bin/sh\n{body}")).unwrap();
            std::fs::set_permissions(&script, PermissionsExt::from_mode(0o755)).unwrap();
            answer(Duration::from_secs(60), &script, &["a b".into()], &input, root.path(), &env, stop)
        };
        let stop = Stop::default();
        assert_eq!(go("count", "echo \"$1\" $(wc -l)", &stop), Ok("a b 100000".into()));
        assert_eq!(go("short", "echo why >&2; exit 1", &stop), Err("why".into()), "読まずに終わる");
        let start = Instant::now();
        thread::scope(|scope| {
            let slow = scope.spawn(|| go("slow", "touch started; sleep 300 & wait", &stop));
            while !root.path().join("started").exists() {
                thread::sleep(Duration::from_millis(10));
            }
            stop.clone().stop();
            assert!(slow.join().unwrap().is_err() && stop.stopped());
        });
        assert!(start.elapsed() < Duration::from_secs(50));
        assert!(go("again", "touch ran", &stop).is_err() && !root.path().join("ran").exists(), "やめた後は、動かない");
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
        assert!(long.starts_with("exit status: 3: ") && long.ends_with("\nwhy") && long.len() < 4096, "{long}");
        // 裏に残したものが、出力をつかんでいる
        let start = Instant::now();
        assert!(go("sleep 30 & exit 1", 20_000).unwrap_err().contains("left running"));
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
