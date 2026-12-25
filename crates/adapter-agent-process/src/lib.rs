//! エージェントのプログラムを、子プロセスで動かす。標準入出力を、1 行ずつやりとりする。

use std::{
    io::{Read, Write, pipe},
    os::{fd::AsRawFd, unix::process::CommandExt},
    process::{Command, Stdio},
    sync::{
        Arc,
        mpsc::{Sender, channel},
    },
    thread,
    time::Duration,
};

use chat::{Agent, Agents, Exit, OnExit, OnLine, Start};

/// 終わるように頼んでから、止めるまでの時間。
const GRACE: Duration = Duration::from_secs(3);
/// パイプに入る量（バイト）。終わった後に残っている、終わる前に書かれたものは、多くてもこれだけ。
const PIPE: usize = 64 * 1024;
/// 覚えておく標準エラー出力の、終わりからの長さ（バイト）。
const SAID: usize = 4096;

pub struct Programs;

impl Agents for Programs {
    fn start(&self, start: &Start, on_line: OnLine, on_exit: OnExit) -> Result<Box<dyn Agent>, String> {
        let mut command = Command::new(&start.program);
        command.current_dir(&start.folder).env_clear().envs(&start.env);
        command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        // 中で動かしたもの（MCP サーバーなど）も、まとめて止められるように
        command.process_group(0);
        let (ended, mut end) = pipe().map_err(|e| e.to_string())?;
        let mut child = command.spawn().map_err(|e| format!("{}: {e}", start.program.display()))?;
        let missing = || "a pipe is missing".to_owned();
        let (mut stdin, stdout, stderr) = (
            child.stdin.take().ok_or_else(missing)?,
            child.stdout.take().ok_or_else(missing)?,
            child.stderr.take().ok_or_else(missing)?,
        );
        let group = child.id() as i32;

        let (input, lines) = channel::<String>();
        // 読まずに止まっているエージェントに、送る側が待たされないように、専用のスレッドで書く
        thread::spawn(move || {
            for line in lines {
                if stdin.write_all(format!("{line}\n").as_bytes()).and_then(|()| stdin.flush()).is_err() {
                    break;
                }
            }
        });
        let (tell, code) = channel();
        thread::spawn(move || {
            let _ = tell.send(child.wait().ok().and_then(|status| status.code()));
            // 残していったものも止める
            signal(group, libc::SIGTERM);
            let _ = end.write_all(&[0]);
        });
        let ended = Arc::new(ended);
        let errors = ended.clone();
        let said = thread::spawn(move || tail(stderr, &errors));
        // 読むのと、終わりを伝えるのは、同じスレッドで行う。別だと、読むのが遅れたときに、最後の行より先に、終わりが届く
        thread::spawn(move || {
            let mut line = vec![];
            let tell = |line: &mut Vec<u8>| {
                let text = String::from_utf8_lossy(line);
                if !text.trim().is_empty() {
                    on_line(text.trim_end());
                }
                line.clear();
            };
            read(stdout, &ended, |bytes| {
                for part in bytes.split_inclusive(|byte| *byte == b'\n') {
                    line.extend(part);
                    if part.ends_with(b"\n") {
                        tell(&mut line);
                    }
                }
            });
            tell(&mut line);
            on_exit(Exit { code: code.recv().ok().flatten(), said: said.join().unwrap_or_default() });
        });
        Ok(Box::new(Process { input, group }))
    }
}

/// 届いたものを、順に `take` に渡す。相手が閉じるか、プロセスが終わって（`ended` が読めるようになる）、それまでに書かれたものを
/// 読み終えたら戻る。中で動かしたものが出力を持ったまま残っていると、閉じたことは、いつまでも届かない。
fn read(mut from: impl Read + AsRawFd, ended: &impl AsRawFd, mut take: impl FnMut(&[u8])) {
    let mut buffer = vec![0; PIPE];
    // 終わった後に読む量の残り。まだ終わっていなければ None
    let mut left = None;
    loop {
        let known = left.is_some();
        let [some, end] = ready([from.as_raw_fd(), ended.as_raw_fd()]);
        if end {
            left.get_or_insert(PIPE);
        }
        if some && left != Some(0) {
            let Ok(n @ 1..) = from.read(&mut buffer) else { return };
            left = left.map(|left| left.saturating_sub(n));
            take(&buffer[..n]);
        } else if known {
            // 終わったと分かった後に見て、もう何も無い
            return;
        }
    }
}

/// どちらかが読めるようになるか、閉じるまで待つ。
fn ready(from: [i32; 2]) -> [bool; 2] {
    let mut all = from.map(|fd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 });
    // SAFETY: 2 つ分の場所を渡している。どちらの口も、呼ぶ側が持っている
    unsafe { libc::poll(all.as_mut_ptr(), 2, -1) };
    all.map(|one| one.revents != 0)
}

/// 終わりのほうの文字。
fn tail(from: impl Read + AsRawFd, ended: &impl AsRawFd) -> String {
    let mut kept = vec![];
    read(from, ended, |bytes| {
        kept.extend(bytes);
        kept.drain(..kept.len().saturating_sub(SAID));
    });
    // 文字の途中から始まることがある
    String::from_utf8_lossy(&kept).trim_start_matches('\u{fffd}').trim().to_owned()
}

/// まとまり（プロセスグループ）に合図を送る。まだ残っていたら true。
fn signal(group: i32, signal: i32) -> bool {
    // SAFETY: 合図を送るだけ
    unsafe { libc::killpg(group, signal) == 0 }
}

struct Process {
    input: Sender<String>,
    /// 子プロセスの番号。まとまりの番号でもある
    group: i32,
}

impl Agent for Process {
    fn write(&self, line: String) {
        // 送れないのは、もう終わっているとき。`on_exit` が知らせる
        let _ = self.input.send(line);
    }
}

impl Drop for Process {
    /// 標準入力が閉じ、終わるように頼む。頼んでも終わらなければ、止める。
    fn drop(&mut self) {
        let group = self.group;
        if signal(group, libc::SIGTERM) {
            thread::spawn(move || {
                thread::sleep(GRACE);
                signal(group, libc::SIGKILL);
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{
        os::unix::fs::PermissionsExt,
        path::Path,
        sync::mpsc::Receiver,
        time::{Duration, Instant},
    };

    use super::*;

    #[derive(Debug, PartialEq)]
    enum Heard {
        Line(String),
        Exit(Exit),
    }

    fn start(folder: &Path, body: &str) -> (Box<dyn Agent>, Receiver<Heard>) {
        start_slowly(folder, body, Duration::ZERO)
    }

    /// 1 行を受け取るのに、`pause` だけかかる。
    fn start_slowly(folder: &Path, body: &str, pause: Duration) -> (Box<dyn Agent>, Receiver<Heard>) {
        let program = folder.join("agent.sh");
        std::fs::write(&program, format!("#!/bin/sh\n{body}")).unwrap();
        std::fs::set_permissions(&program, PermissionsExt::from_mode(0o755)).unwrap();
        let env = [("PATH".to_owned(), "/usr/bin:/bin".to_owned()), ("X".into(), "y".into())].into();
        let start = Start { program, folder: folder.display().to_string(), env, ..Start::default() };
        let (tell, heard) = channel();
        let ended = tell.clone();
        let on_line = move |line: &str| {
            thread::sleep(pause);
            let _ = tell.send(Heard::Line(line.into()));
        };
        let on_exit = move |exit| drop(ended.send(Heard::Exit(exit)));
        (Programs.start(&start, Box::new(on_line), Box::new(on_exit)).unwrap(), heard)
    }

    const PATIENCE: Duration = Duration::from_secs(20);

    #[test]
    fn lines_go_both_ways_and_the_reason_of_an_exit_is_told_last() {
        let folder = tempfile::tempdir().unwrap();
        let body = "echo \"$X|$HOME|\"\nread line\necho \"got $line\"\necho\nprintf '日本語のとても長い理由 %s' \"$line\" >&2\nprintf last\nexit 3";
        let (agent, heard) = start(folder.path(), body);
        agent.write("a b".into());
        let next = || heard.recv_timeout(PATIENCE).unwrap();
        assert_eq!(next(), Heard::Line("y||".into()), "渡していない変数は無い");
        assert_eq!([next(), next()], [Heard::Line("got a b".into()), Heard::Line("last".into())]);
        assert_eq!(next(), Heard::Exit(Exit { code: Some(3), said: "日本語のとても長い理由 a b".into() }));
        agent.write("late".into());
    }

    #[test]
    fn everything_written_before_the_end_comes_first_however_slow_the_reader_is() {
        let folder = tempfile::tempdir().unwrap();
        // 出力を持ったまま残るものがいると、閉じたことは、いつまでも届かない
        let body = "trap '' TERM\nsleep 60 &\necho $!\nseq 15\necho why >&2\nprintf end";
        let (_agent, heard) = start_slowly(folder.path(), body, Duration::from_millis(100));
        let next = || heard.recv_timeout(PATIENCE).unwrap();
        let Heard::Line(inside) = next() else { panic!() };
        for n in 1..=15 {
            assert_eq!(next(), Heard::Line(n.to_string()));
        }
        assert_eq!(next(), Heard::Line("end".into()));
        assert_eq!(next(), Heard::Exit(Exit { code: Some(0), said: "why".into() }));
        // SAFETY: この試験が動かしたもの
        unsafe { libc::kill(inside.parse().unwrap(), libc::SIGKILL) };
    }

    #[test]
    fn only_the_end_of_a_long_complaint_is_kept() {
        let folder = tempfile::tempdir().unwrap();
        let (_agent, heard) = start(folder.path(), "for i in $(seq 3000); do echo あ$i; done >&2");
        let Heard::Exit(Exit { said, .. }) = heard.recv_timeout(PATIENCE).unwrap() else { panic!() };
        assert!(said.len() <= SAID && said.ends_with("あ3000") && !said.contains('\u{fffd}'));
    }

    #[test]
    fn letting_go_stops_what_was_started_inside_too_even_when_it_does_not_listen() {
        let folder = tempfile::tempdir().unwrap();
        // 合図を無視するものと、その子
        let (agent, heard) = start(folder.path(), "trap '' TERM\nsleep 300 &\necho $!\nwhile :; do sleep 300; done");
        let Heard::Line(inside) = heard.recv_timeout(PATIENCE).unwrap() else { panic!() };
        let inside: i32 = inside.parse().unwrap();
        let alive = || unsafe { libc::kill(inside, 0) == 0 };
        assert!(alive());
        let begun = Instant::now();
        drop(agent);
        assert!(begun.elapsed() < Duration::from_secs(1), "待たない");
        let Heard::Exit(Exit { code, .. }) = heard.recv_timeout(PATIENCE).unwrap() else { panic!() };
        assert_eq!(code, None);
        while alive() && begun.elapsed() < PATIENCE {
            thread::sleep(Duration::from_millis(50));
        }
        assert!(!alive());
    }

    #[test]
    fn what_cannot_be_started_says_why() {
        let start = Start { program: "/no/such".into(), folder: "/".into(), ..Start::default() };
        let refused = Programs.start(&start, Box::new(|_| {}), Box::new(|_| {}));
        assert!(refused.err().unwrap().contains("/no/such"));
    }
}
