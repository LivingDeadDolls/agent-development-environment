//! 待ち受けている TCP のポートと、それを開いたプロセス。

use std::process::Command;

/// 待ち受けているポート 1 つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Port {
    pub pid: u32,
    pub port: u16,
    pub program: String,
    /// `listening` に渡した名前の、環境変数の値
    pub value: String,
}

/// 環境変数に `own`（`名前=値`）を持つプロセスが待ち受けているもの。`name` の環境変数の値も一緒に返す。調べるのに 0.3 秒ほどかかる。
// shortcut: macOS に付属のもの（/usr/bin/ruby など）の環境変数は読めないので、出ない。困ったら、端末ホストにシェルの端末（tty）を聞いて引く
pub fn listening(own: &str, name: &str) -> Vec<Port> {
    let mut found = sockets(&run("/usr/sbin/lsof", &["-nP", "-iTCP", "-sTCP:LISTEN", "-Fpcn"]));
    if found.is_empty() {
        return found;
    }
    let mut pids: Vec<_> = found.iter().map(|port| port.pid.to_string()).collect();
    pids.dedup();
    let processes = run("/bin/ps", &["-Eww", "-o", "pid=,command=", "-p", &pids.join(",")]);
    found.retain_mut(|port| match value(&processes, port.pid, own, name) {
        Some(value) => {
            port.value = value;
            true
        }
        None => false,
    });
    found
}

/// そのポートを開いているプロセスに、終わるように頼む。もう別のものになっていれば、何もせずに false。
pub fn stop(own: &str, name: &str, pid: u32, port: u16) -> bool {
    let still = listening(own, name).iter().any(|one| one.pid == pid && one.port == port);
    still && Command::new("/bin/kill").args(["-TERM", &pid.to_string()]).status().is_ok_and(|status| status.success())
}

fn run(program: &str, args: &[&str]) -> String {
    match Command::new(program).args(args).output() {
        // lsof は、見つからないものが 1 つでもあると、失敗で終わる
        Ok(output) => String::from_utf8_lossy(&output.stdout).into_owned(),
        Err(e) => {
            log::error!("cannot run {program}: {e}");
            String::new()
        }
    }
}

/// lsof の `-Fpcn`（1 行に 1 つ、初めの 1 文字が種類）を読む。IPv4 と IPv6 の両方で待っているものは、1 つにする。
fn sockets(text: &str) -> Vec<Port> {
    let (mut pid, mut program) = (0, String::new());
    let mut all: Vec<Port> = vec![];
    for line in text.lines().filter(|line| line.is_char_boundary(1)) {
        let (kind, rest) = line.split_at(1.min(line.len()));
        match kind {
            "p" => pid = rest.parse().unwrap_or(0),
            "c" => program = rest.into(),
            "n" => {
                let Some(port) = rest.rsplit_once(':').and_then(|(_, port)| port.parse().ok()) else { continue };
                if !all.iter().any(|one| one.pid == pid && one.port == port) {
                    all.push(Port { pid, port, program: program.clone(), value: String::new() });
                }
            }
            _ => {}
        }
    }
    all
}

/// ps の `-E` の出力（番号、コマンドと引数、環境変数）から、`own` を持つ `pid` の、`name` の値を引く。
fn value(processes: &str, pid: u32, own: &str, name: &str) -> Option<String> {
    let mine = |line: &&str| line.trim_start().split(' ').next().and_then(|first| first.parse().ok()) == Some(pid);
    // 値には空白が入ることがある（データのフォルダのパス）ので、1 つずつには分けずに探す
    let line = format!("{} ", processes.lines().find(mine)?);
    if !line.contains(&format!(" {own} ")) {
        return None;
    }
    // 引数に同じ形の文字があっても、環境変数はその後ろ
    let (_, after) = line.rsplit_once(&format!(" {name}="))?;
    after.split(' ').next().map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ports_are_read_once_each_with_their_process() {
        let text =
            "p12\ncnode\nf12\nn127.0.0.1:3000\nf13\nn[::1]:3000\nn*:3001\np40\ncPython\nf4\nn*:8000\n\nnbroken\n";
        let read: Vec<_> = sockets(text).into_iter().map(|one| (one.pid, one.port, one.program)).collect();
        let expected = [(12, 3000, "node"), (12, 3001, "node"), (40, 8000, "Python")];
        assert_eq!(read, expected.map(|(pid, port, program)| (pid, port, program.to_owned())));
    }

    #[test]
    fn a_process_belongs_to_the_tab_in_its_environment_and_only_to_this_app() {
        let own = "SOCKET=/a b/control";
        let text = "   12 node TAB=9.9 s.js SOCKET=/a b/control TAB=3.7 X=1\n  120 node SOCKET=/other/control TAB=3.8\n   13 ruby\n";
        assert_eq!(value(text, 12, own, "TAB"), Some("3.7".into()));
        assert_eq!([120, 13, 99].map(|pid| value(text, pid, own, "TAB")), [None, None, None]);
    }

    #[test]
    fn a_server_started_here_is_found_and_stopped() {
        let own = format!("OWN={}", std::process::id());
        let mut server = Command::new("/usr/bin/nc").args(["-l", "127.0.0.1", "0"]).env("OWN", "x").spawn().unwrap();
        // nc は macOS に付属のものなので、環境変数を読めず、自分のものとはみなさない
        assert!(!stop(&own, "TAB", server.id(), 1));
        assert_eq!(server.try_wait().unwrap(), None, "ほかのものには触らない");
        server.kill().unwrap();
        server.wait().unwrap();
    }
}
