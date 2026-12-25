//! ホストを起動する。

use std::{
    fs::{self, DirBuilder, OpenOptions, Permissions},
    io::{self, Write},
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicU32, Ordering},
        mpsc::channel,
    },
    thread,
    time::Duration,
};

/// 起動の仕方。
pub struct Launcher {
    /// ホストの実行ファイルの元と、引数（後ろに、ホストを置くフォルダが付く）
    pub program: PathBuf,
    pub argument: &'static str,
    /// ホストに渡す環境変数の名前
    pub environment: &'static [&'static str],
    /// アプリの ID。macOS は、ホストのローカルネットワークの許可を、このアプリのものとして扱う
    pub app: String,
}

const LABEL: &str = "terminal-host.";

impl Launcher {
    /// launchd に起動してもらう。アプリの子にすると、フォルダを読む許可がアプリの元の場所に結び付き、
    /// アプリを更新した後に読めなくなることがある（Orca #13921）。
    pub fn launch(&self, folder: &Path) -> io::Result<()> {
        DirBuilder::new().recursive(true).mode(0o700).create(folder)?;
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let unique = format!("{}.{}", std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed));

        // 写したものを動かす。アプリを置き換えたり消したりしても、ホストが困らないように。
        // 上書きすると、同じファイルから動いている前のホストが落ちるので、名前を付け替える
        let program = folder.join("terminal-host");
        let copy = folder.join(format!("terminal-host.{unique}"));
        // 中身だけを写す。fs::copy は、ダウンロードした印（隔離属性）も写し、macOS がホストの起動を止めることがある
        fs::write(&copy, fs::read(&self.program)?)?;
        fs::set_permissions(&copy, Permissions::from_mode(0o700))?;
        fs::rename(&copy, &program)?;

        let job = folder.join(format!("{unique}.plist"));
        // 環境変数が入るので、ほかの利用者に読ませない
        let mut file = OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&job)?;
        file.write_all(self.job(&format!("{LABEL}{unique}"), &program, folder).as_bytes())?;
        let domain = format!("gui/{}", fs::metadata(folder)?.uid());
        let result = Command::new("/bin/launchctl").arg("bootstrap").arg(domain).arg(&job).output();
        let _ = fs::remove_file(&job);
        let output = result?;
        if output.status.success() {
            return Ok(());
        }
        Err(io::Error::other(format!("launchctl: {}", String::from_utf8_lossy(&output.stderr).trim())))
    }

    /// `folder` のホストが、今の実行ファイルから起動したものか。
    pub fn current(&self, folder: &Path) -> io::Result<bool> {
        Ok(fs::read(folder.join("terminal-host"))? == fs::read(&self.program)?)
    }

    /// launchd に渡す設定。
    fn job(&self, label: &str, program: &Path, folder: &Path) -> String {
        let text = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
        let arguments: String = [&program.to_string_lossy(), self.argument, &folder.to_string_lossy()]
            .map(|a| format!("<string>{}</string>", text(a)))
            .concat();
        let environment: String = self
            .environment
            .iter()
            .filter_map(|name| Some(format!("<key>{name}</key><string>{}</string>", text(&std::env::var(name).ok()?))))
            .collect();
        let app = text(&self.app);
        // Interactive: 裏の仕事として遅くされないように
        // NumberOfFiles: launchd の既定は 256。シェル 1 つにファイルを 3 つ使うので、足さないと 82 個目から開けない
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>Label</key><string>{label}</string>
<key>AssociatedBundleIdentifiers</key><string>{app}</string>
<key>ProgramArguments</key><array>{arguments}</array>
<key>EnvironmentVariables</key><dict>{environment}</dict>
<key>RunAtLoad</key><true/>
<key>ProcessType</key><string>Interactive</string>
<key>SoftResourceLimits</key><dict><key>NumberOfFiles</key><integer>4096</integer></dict>
</dict></plist>
"#
        )
    }
}

/// `folder` のホストの `running` 個のシェルが、どれも何も動かしていないか。前の版のホストにも効くように、OS に聞く。
/// 裏に回したもの（`&`）も、動いているとみなす。数が合わないなど、確かめられなければ false。
pub fn idle(folder: &Path, running: usize) -> io::Result<bool> {
    let mut ps = Command::new("/bin/ps");
    ps.args(["-Awwo", "pid=,ppid=,tty=,command="]);
    // テストは、混んだ機械でも、返るまで待つ
    let limit = Duration::from_secs(if cfg!(test) { 60 } else { 2 });
    let Some(processes) = output_within(ps, limit)? else { return Ok(false) };
    Ok(all_idle(&processes, &folder.join("terminal-host"), running))
}

/// コマンドの出力。`limit` までに終わらなければ None。機械が混んでいると、ps は何分も返らないことがある。
/// 更新した直後は、これを待つ間、ターミナルを開けず、タブの状態も出ない。
fn output_within(mut command: Command, limit: Duration) -> io::Result<Option<String>> {
    let (done, output) = channel();
    thread::spawn(move || done.send(command.output()));
    let Ok(output) = output.recv_timeout(limit) else { return Ok(None) };
    Ok(Some(String::from_utf8_lossy(&output?.stdout).into_owned()))
}

fn all_idle(processes: &str, program: &Path, running: usize) -> bool {
    let program = format!("{} ", program.display());
    let read = |line: &str| {
        let (pid, rest) = line.trim_start().split_once(' ')?;
        let (parent, rest) = rest.trim_start().split_once(' ')?;
        let (terminal, command) = rest.trim_start().split_once(' ')?;
        let command = command.trim_start();
        // ログインシェルとして起動したものは、名前が - で始まる。exec で置き換わると、変わる
        let who = (pid.to_owned(), parent.to_owned(), terminal.to_owned());
        Some((who, command.starts_with(&program), command.starts_with('-')))
    };
    let all: Vec<_> = processes.lines().filter_map(read).collect();
    let children = |of: &str| all.iter().filter(|((_, parent, _), ..)| parent == of).collect::<Vec<_>>();
    let hosts: Vec<_> = all.iter().filter(|(_, host, _)| *host).collect();
    let [((host, ..), ..)] = hosts[..] else { return false };
    let shells = children(host);
    // 子かどうかでは見ない。スクリプトが裏に残して終わったもの（サーバーなど）は、launchd の子になる。
    // ただし、プロンプトの部品がずっと置いているものは除く。別の端末にいるもの（zsh-async など）と、launchd の子になった
    // シェルの写しと、その子（Powerlevel10k）。
    // shortcut: (…; done &) のように、写しの中で動かしているものは見落とす
    let copies: Vec<_> = children("1").into_iter().filter(|(.., login)| *login).map(|((pid, ..), ..)| pid).collect();
    let resident = |pid: &String, parent: &String| copies.contains(&pid) || copies.contains(&parent);
    let waiting = |shell: &str, at: &str| {
        all.iter().all(|((pid, parent, terminal), ..)| terminal != at || pid == shell || resident(pid, parent))
    };
    shells.len() == running && shells.iter().all(|((shell, _, at), _, login)| *login && waiting(shell, at))
}

/// 終わるホストが、launchd に残る自分の登録を消す。
pub fn retire() {
    if let Ok(label) = std::env::var("XPC_SERVICE_NAME")
        && label.starts_with(LABEL)
    {
        let quiet = || Stdio::null();
        // 待たずに終わると、launchd が一緒に止めてしまう。待つ間に、自分も止められる
        let _ = Command::new("/bin/launchctl").arg("remove").arg(label).stdout(quiet()).stderr(quiet()).status();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_that_does_not_answer_is_not_waited_for() {
        let run = |line: &str, limit| {
            let mut command = Command::new("/bin/sh");
            command.args(["-c", line]);
            output_within(command, limit).unwrap()
        };
        assert_eq!(run("echo ok", Duration::from_secs(60)).as_deref(), Some("ok\n"));
        assert_eq!(run("sleep 5", Duration::from_millis(50)), None);
    }

    #[test]
    fn shells_are_idle_only_when_nothing_else_is_on_their_terminals() {
        let host =
            "  10     1 ??       /a b/terminal-host terminal-host /a b\n   7     1 ??       /other/terminal-host x\n";
        let idle = |more: &str, running| all_idle(&format!("{host}{more}"), Path::new("/a b/terminal-host"), running);
        assert!(idle("", 0));
        assert!(idle("  11    10 ttys001  -zsh\n  12    10 ttys002  -zsh\n  13     7 ttys003  vim\n", 2));
        // 前面か、裏に回したもの
        assert!(!idle("  11    10 ttys001  -zsh\n  12    10 ttys002  -zsh\n  20    12 ttys002  claude --flag\n", 2));
        // スクリプトが、裏に残して終わったもの
        assert!(!idle("  11    10 ttys001  -zsh\n  30     1 ttys001  node server.js\n", 1));
        // Powerlevel10k が置き続けるもの
        let prompt = "  11    10 ttys001  -zsh\n  31     1 ttys001  -zsh\n  32     1 ttys001  -zsh\n  33    32 ttys001  /x/gitstatusd -G v1\n";
        assert!(idle(prompt, 1));
        assert!(!idle(&format!("{prompt}  30     1 ttys001  node server.js\n"), 1));
        // シェルと置き換わったもの（exec）
        assert!(!idle("  11    10 ttys001  -zsh\n  12    10 ttys002  claude\n", 2));
        // 起動の途中など、数が合わない
        assert!(!idle("  11    10 ttys001  -zsh\n", 2));
        // プロンプトの部品が、別の端末で動かしているもの
        assert!(idle("  11    10 ttys001  -zsh\n  21    11 ttys009  -zsh\n", 1));
        assert!(!all_idle("", Path::new("/a b/terminal-host"), 0), "ホストが見つからない");
    }
}
