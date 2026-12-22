//! 本物の PTY でログインシェルを動かす。

use std::{
    io::{Read, Write},
    path::Path,
    sync::mpsc::{Receiver, Sender, channel, sync_channel},
    thread,
    time::{Duration, Instant},
};

use portable_pty::{CommandBuilder, MasterPty, PtySize, native_pty_system};
use terminal::{OnExit, OnOutput, Pty, PtyError, PtyProcess, Size};

/// 出力をまとめる時間。PTY は速い出力でも 1 回に十数バイトしか読めず、そのまま画面に送ると詰まって固まる。
const BATCH: Duration = Duration::from_millis(8);
/// これだけたまったら、待たずに渡す。
const BATCH_MAX: usize = 256 * 1024;
/// 読んだまま渡していない塊の数の上限。越えたら読むのを待ち、出力しているプロセスの側を待たせる。
const UNREAD: usize = 4096;

/// アプリから受け継ぐ環境変数。ほかは渡さない: アプリを起動した元のツールが自分の子のために入れた変数が混ざると、
/// ターミナルの中のツールが、そのツールの中で動いていると思い込む。
const INHERITED: &[&str] =
    &["HOME", "USER", "LOGNAME", "PATH", "SHELL", "TMPDIR", "LANG", "LC_ALL", "LC_CTYPE", "SSH_AUTH_SOCK"];

pub struct LoginShell;

impl Pty for LoginShell {
    fn spawn(
        &self,
        folder: &Path,
        size: Size,
        on_output: OnOutput,
        on_exit: OnExit,
    ) -> Result<Box<dyn PtyProcess>, PtyError> {
        // 無いフォルダを渡すと、portable-pty は黙ってホームで開く
        if !folder.is_dir() {
            return Err(PtyError::FolderMissing(folder.display().to_string()));
        }
        let mut command = CommandBuilder::new_default_prog();
        command.cwd(folder);
        command.env_clear();
        // Finder から起動したアプリには LANG が無く、日本語が崩れる
        command.env("LANG", "en_US.UTF-8");
        for name in INHERITED {
            if let Some(value) = std::env::var_os(name) {
                command.env(name, value);
            }
        }
        command.env("TERM", "xterm-256color");
        command.env("COLORTERM", "truecolor");
        start(command, size, on_output, on_exit)
    }
}

fn failed(e: impl std::fmt::Display) -> PtyError {
    PtyError::Failed(e.to_string())
}

fn pty_size(size: Size) -> PtySize {
    PtySize { cols: size.cols.max(1), rows: size.rows.max(1), pixel_width: 0, pixel_height: 0 }
}

fn start(
    command: CommandBuilder,
    size: Size,
    on_output: OnOutput,
    on_exit: OnExit,
) -> Result<Box<dyn PtyProcess>, PtyError> {
    let pair = native_pty_system().openpty(pty_size(size)).map_err(failed)?;
    let mut reader = pair.master.try_clone_reader().map_err(failed)?;
    let mut writer = pair.master.take_writer().map_err(failed)?;
    let mut child = pair.slave.spawn_command(command).map_err(failed)?;
    drop(pair.slave);

    let (unread, received) = sync_channel(UNREAD);
    thread::spawn(move || {
        let mut buffer = vec![0; 64 * 1024];
        // macOS は、シェルが終わると端末を切り離す。裏に残った子が端末を持っていても、ここは終わる
        while let Ok(n @ 1..) = reader.read(&mut buffer) {
            if unread.send(buffer[..n].to_vec()).is_err() {
                break;
            }
        }
    });
    thread::spawn(move || {
        deliver(received, on_output);
        let _ = child.wait();
        on_exit();
    });

    let (input, typed) = channel::<Vec<u8>>();
    thread::spawn(move || {
        for data in typed {
            if writer.write_all(&data).and_then(|()| writer.flush()).is_err() {
                break;
            }
        }
    });
    Ok(Box::new(Shell { master: pair.master, input }))
}

/// 出力をまとめて渡す。読み取りが終わったら戻る。
fn deliver(unread: Receiver<Vec<u8>>, on_output: OnOutput) {
    while let Ok(mut batch) = unread.recv() {
        let flush_at = Instant::now() + BATCH;
        while batch.len() < BATCH_MAX
            && let Ok(more) = unread.recv_timeout(flush_at.saturating_duration_since(Instant::now()))
        {
            batch.extend(more);
        }
        on_output(&batch);
    }
}

struct Shell {
    master: Box<dyn MasterPty + Send>,
    /// 書くのは専用のスレッド（読まないプロセスに大量に貼ると、書き込みが止まるため）
    input: Sender<Vec<u8>>,
}

impl PtyProcess for Shell {
    fn write(&self, data: &[u8]) {
        let _ = self.input.send(data.to_vec());
    }

    fn resize(&self, size: Size) {
        let _ = self.master.resize(pty_size(size));
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    const SIZE: Size = Size { cols: 80, rows: 24 };

    /// 出力をためる受け口と、ためたものに文字が出るまで待つ口。
    #[derive(Clone, Default)]
    struct Seen(Arc<Mutex<Vec<u8>>>);

    impl Seen {
        fn on_output(&self) -> OnOutput {
            let seen = self.0.clone();
            Box::new(move |data| seen.lock().unwrap().extend(data))
        }

        fn text(&self) -> String {
            String::from_utf8_lossy(&self.0.lock().unwrap()).into_owned()
        }

        fn wait_for(&self, text: &str) {
            let start = Instant::now();
            while !self.text().contains(text) {
                assert!(start.elapsed() < Duration::from_secs(10), "{text:?} が出ない: {:?}", self.text());
                thread::sleep(Duration::from_millis(20));
            }
        }
    }

    /// 利用者のシェルの設定を読まない、素の sh。
    fn sh(script: &str) -> CommandBuilder {
        let mut command = CommandBuilder::new("/bin/sh");
        command.args(["-c", script]);
        command
    }

    #[test]
    fn typed_text_reaches_the_program_and_resizing_is_visible_to_it() {
        let seen = Seen::default();
        let shell = start(sh("read a; stty size; echo got-$a; read b"), SIZE, seen.on_output(), Box::new(|| {}));
        let shell = shell.unwrap();
        shell.resize(Size { cols: 100, rows: 40 });
        shell.write("日本語\r".as_bytes());
        seen.wait_for("got-日本語");
        seen.wait_for("40 100");
    }

    #[test]
    fn exit_comes_once_after_all_the_output_even_if_a_background_child_keeps_the_terminal() {
        let seen = Seen::default();
        let (exited, exit) = channel();
        let script = "trap '' HUP; sleep 20 & perl -e 'use POSIX; fork and exit; setsid; sleep 20' & seq 1 5000";
        let on_exit = Box::new(move || exited.send(()).unwrap());
        let _shell = start(sh(script), SIZE, seen.on_output(), on_exit).unwrap();
        exit.recv_timeout(Duration::from_secs(10)).unwrap();
        assert!(seen.text().trim_end().ends_with("5000"));
        assert!(exit.recv().is_err());
    }

    #[test]
    fn the_login_shell_starts_in_the_folder_without_variables_of_the_launching_tool() {
        let folder = tempfile::tempdir().unwrap();
        let seen = Seen::default();
        let shell = LoginShell.spawn(folder.path(), SIZE, seen.on_output(), Box::new(|| {})).unwrap();
        // CARGO_MANIFEST_DIR は cargo test がこのテストのために入れた変数
        shell.write(b"echo \"[$(pwd -P)][$CARGO_MANIFEST_DIR][$TERM]\"\r");
        let real = folder.path().canonicalize().unwrap();
        seen.wait_for(&format!("[{}][][xterm-256color]", real.display()));
    }

    #[test]
    fn a_missing_folder_is_reported_instead_of_opening_the_home_folder() {
        let gone = LoginShell.spawn(Path::new("/no/such"), SIZE, Box::new(|_| {}), Box::new(|| {}));
        assert_eq!(gone.err(), Some(PtyError::FolderMissing("/no/such".into())));
    }
}
