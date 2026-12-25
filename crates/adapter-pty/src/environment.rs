//! シェルで打ったときと同じ環境変数。

use std::{
    collections::BTreeMap,
    io::Read,
    os::unix::process::CommandExt,
    path::Path,
    process::{Command, Stdio},
    sync::mpsc::channel,
    thread,
    time::Duration,
};

use portable_pty::CommandBuilder;

use crate::inherited;

/// シェルが答えるのを待つ時間。
const PATIENCE: Duration = Duration::from_secs(10);
/// 答えの始まりと終わり。`.zshrc` などが出すものと分ける。
const MARK: &str = "\u{1}environment\u{1}";

/// `folder` で開いたログインシェルの環境変数。利用者が `.zshrc` などで足した PATH や、入れた道具（mise・nvm など）のものが入る。
/// `shell` は、シェルの絶対パス（空なら、利用者のログインシェル）。答えなければ、アプリが受け継いだもの。
pub fn environment(folder: &Path, shell: &str) -> BTreeMap<String, String> {
    answered(folder, shell).unwrap_or_else(|| {
        let own = inherited();
        // Finder から開いたアプリの PATH には、Homebrew が無い
        let path = own.get("PATH").map_or("/usr/bin:/bin", String::as_str);
        let path = format!("{path}:/opt/homebrew/bin:/usr/local/bin");
        own.into_iter().chain([("PATH".into(), path)]).collect()
    })
}

/// `environment` と同じ。シェルが答えなければ None。
pub fn answered(folder: &Path, shell: &str) -> Option<BTreeMap<String, String>> {
    let shell = if shell.is_empty() { CommandBuilder::new_default_prog().get_shell() } else { shell.into() };
    let found = ask(folder, &shell, &inherited());
    let mut env = found.inspect_err(|e| log::warn!("could not ask {shell} for the environment: {e}")).ok()?;
    // そのシェルだけのもの
    for name in ["_", "PWD", "OLDPWD", "SHLVL"] {
        env.remove(name);
    }
    Some(env)
}

fn ask(folder: &Path, shell: &str, own: &BTreeMap<String, String>) -> Result<BTreeMap<String, String>, String> {
    let mut command = Command::new(shell);
    // -i: .zshrc は、対話のシェルだけが読む。sh・bash・zsh・fish のどれでも通る書き方にする
    command.args(["-l", "-i", "-c", &format!("printf '{MARK}'; /usr/bin/env -0; printf '{MARK}'")]);
    command.current_dir(folder).env_clear().envs(own).env("TERM", "xterm-256color");
    command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    // 端末から切り離す（起動の途中で何かを聞かれても、待たない）
    // SAFETY: fork の後に呼んでよいもの（async-signal-safe）だけを呼ぶ
    unsafe {
        command.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    let mut child = command.spawn().map_err(|e| e.to_string())?;
    let (tell, told) = channel();
    let mut out = child.stdout.take().ok_or("no output")?;
    thread::spawn(move || {
        let (mut all, mut buffer) = (vec![], [0; 8192]);
        while let Ok(n @ 1..) = out.read(&mut buffer) {
            all.extend_from_slice(&buffer[..n]);
            // 途中で動かしたものが、出力を持ったまま残ることがある。閉じるのを待たずに、答えが届いたら終える
            if let [_, env, _] = String::from_utf8_lossy(&all).split(MARK).collect::<Vec<_>>()[..] {
                return drop(tell.send(env.to_owned()));
            }
        }
    });
    let said = told.recv_timeout(PATIENCE);
    // SAFETY: 合図を送るだけ。シェルと、その中で動かしたものを止める
    unsafe { libc::killpg(child.id() as i32, libc::SIGKILL) };
    let _ = child.wait();
    let env = said.map_err(|_| "no answer")?;
    Ok(env.split_terminator('\0').filter_map(|one| one.split_once('=')).map(|(k, v)| (k.into(), v.into())).collect())
}

#[cfg(test)]
mod tests {
    use std::{fs, os::unix::fs::PermissionsExt, time::Instant};

    use super::*;

    #[test]
    fn what_the_user_adds_in_the_shell_is_found() {
        let home = tempfile::tempdir().unwrap();
        fs::write(home.path().join(".zshrc"), "echo hello\nexport TOOL='a\nb' PATH=$PATH:/own/bin\ncd /\n").unwrap();
        let own = [("HOME".to_owned(), home.path().display().to_string()), ("PATH".into(), "/usr/bin:/bin".into())];
        let env = ask(home.path(), "/bin/zsh", &own.clone().into()).unwrap();
        assert_eq!((env["TOOL"].as_str(), env["PATH"].ends_with(":/own/bin")), ("a\nb", true), "{env:?}");
        for shell in ["/bin/bash", "/bin/sh"] {
            assert_eq!(ask(home.path(), shell, &own.clone().into()).unwrap()["HOME"], own[0].1, "{shell}");
        }
    }

    #[test]
    fn a_shell_that_does_not_answer_is_not_waited_for_longer_than_needed() {
        let root = tempfile::tempdir().unwrap();
        let script = |name: &str, body: &str| {
            let at = root.path().join(name);
            fs::write(&at, format!("#!/bin/sh\n{body}\n")).unwrap();
            fs::set_permissions(&at, PermissionsExt::from_mode(0o755)).unwrap();
            at.display().to_string()
        };
        assert!(ask(root.path(), &script("quits", "exit 0"), &BTreeMap::new()).is_err());
        assert!(environment(root.path(), "/no/such/shell").contains_key("LANG"), "聞けなければ、受け継いだもの");
        assert_eq!(answered(root.path(), "/no/such/shell"), None);
        // 裏に残したものが、出力を持ったまま
        let own = [("PATH".to_owned(), "/usr/bin:/bin".to_owned())].into();
        let start = Instant::now();
        let leaves = script("leaves", "sleep 60 &\nexec /bin/sh -c \"$4\"");
        assert_eq!(ask(root.path(), &leaves, &own).unwrap()["PATH"], "/usr/bin:/bin");
        assert!(start.elapsed() < PATIENCE);
    }
}
