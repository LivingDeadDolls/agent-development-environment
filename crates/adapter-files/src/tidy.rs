//! 保存したファイルを、プロジェクトで決めた道具（prettier など）で整える。

use std::{
    collections::BTreeMap,
    io::Read,
    os::unix::process::CommandExt,
    path::Path,
    process::{Command, Stdio},
    sync::mpsc::channel,
    thread::{self, sleep},
    time::{Duration, Instant},
};

use files::globs;

use crate::search::{SearchError, set};

/// これより長くかかるものは、止める
const LIMIT: Duration = Duration::from_secs(15);
/// 失敗したときに見せる、道具が出した文の長さ（バイト）
const SAID: usize = 2000;

/// `path` を整えるコマンド。`rules` は、1 行に 1 つの「対象: コマンド」（`*.ts, *.tsx: prettier --write`）。先に書いたものを使う。
pub fn formatter(rules: &str, path: &str) -> Result<Option<String>, SearchError> {
    for line in rules.lines().map(str::trim).filter(|line| !line.is_empty()) {
        let (names, command) = line.split_once(": ").ok_or_else(|| SearchError::Glob(line.into()))?;
        if set(&globs(names))?.is_match(path) {
            return Ok(Some(command.trim().into()));
        }
    }
    Ok(None)
}

/// `command` の最後に、ファイルのパスを付けて動かす。失敗したら、道具が出した文。
pub fn tidy(command: &str, folder: &Path, file: &Path, env: &BTreeMap<String, String>) -> Result<(), String> {
    // "$@" で渡すと、空白や記号の入った名前でも、1 つの引数になる
    let script = format!("{command} \"$@\"");
    let mut tool = Command::new("/bin/sh");
    tool.args(["-c", &script, "sh"]).arg(file).current_dir(folder).env_clear().envs(env);
    // 途中で止めるとき、道具が起動したものも一緒に止められるように
    tool.process_group(0).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
    let mut tool = tool.spawn().map_err(|e| e.to_string())?;
    let (tell, said) = channel();
    let mut stderr = tool.stderr.take();
    thread::spawn(move || {
        let mut part = [0; SAID];
        // 読み捨ててでも、終わりまで読む。いっぱいになると、道具が止まる
        while let Some(size @ 1..) = stderr.as_mut().and_then(|stderr| stderr.read(&mut part).ok()) {
            let _ = tell.send(part[..size].to_vec());
        }
    });
    let start = Instant::now();
    loop {
        match tool.try_wait().map_err(|e| e.to_string())? {
            Some(done) if done.success() => return Ok(()),
            Some(done) => {
                let mut text = vec![];
                // 裏で動き続けるもの（prettierd など）を起動する道具では、出力が閉じない。終わりを待ち続けない
                while let Ok(part) = said.recv_timeout(Duration::from_millis(200)) {
                    text.extend(part);
                    if text.len() >= SAID {
                        break;
                    }
                }
                text.truncate(SAID);
                let text = String::from_utf8_lossy(&text).trim().to_owned();
                return Err(if text.is_empty() { done.to_string() } else { text });
            }
            None if start.elapsed() > LIMIT => {
                // SAFETY: 自分が起動したものの番号（まだ wait していないので、使い回されていない）
                unsafe { libc::kill(-(tool.id() as i32), libc::SIGKILL) };
                let _ = tool.wait();
                return Err(format!("{} s", LIMIT.as_secs()));
            }
            None => sleep(Duration::from_millis(10)),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn the_first_rule_that_fits_is_used() {
        let rules = "\n*.ts, *.tsx: prettier --write\n./src: tool a: b\n*: other\n";
        let found = |path: &str| formatter(rules, path).unwrap().unwrap();
        assert_eq!(found("deep/a.ts"), "prettier --write");
        assert_eq!(found("src/a.rs"), "tool a: b");
        assert_eq!(found("lib/src/a.rs"), "other");
        assert_eq!(formatter("*.ts: a", "a.rs"), Ok(None));
        assert_eq!(formatter("*.ts", "a.rs"), Err(SearchError::Glob("*.ts".into())));
    }

    #[test]
    fn a_tool_gets_the_file_and_what_it_says_is_told_when_it_fails() {
        let folder = tempfile::tempdir().unwrap();
        let at = folder.path().join("a 'b' $c.txt");
        fs::write(&at, "one").unwrap();
        let env = std::env::vars().collect();
        let run = |command: &str| tidy(command, folder.path(), &at, &env);
        assert_eq!(run("f() { printf ' two' >> \"$1\"; }; f"), Ok(()));
        assert_eq!(fs::read_to_string(&at).unwrap(), "one two");
        assert_eq!(run("echo 'line 3: bad' >&2; exit 2;"), Err("line 3: bad".into()));
        assert!(run("no-such-tool --write").unwrap_err().contains("no-such-tool"));
    }
}
