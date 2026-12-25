//! 本物の PTY でログインシェルを動かす。

mod environment;
mod name;
mod usage;

pub use environment::{answered, environment};
pub use name::command_name;
pub use usage::{Usage, usage};

use std::{
    collections::BTreeMap,
    fs::File,
    io::{Read, Write},
    os::fd::{AsRawFd, BorrowedFd},
    path::Path,
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, Sender, channel, sync_channel},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use portable_pty::{ChildKiller, CommandBuilder, MasterPty, PtySize, native_pty_system};
use terminal::{OnExit, OnOutput, Pty, PtyError, PtyProcess, Size, Start};

/// 出力をまとめる時間。PTY は速い出力でも 1 回に十数バイトしか読めず、そのまま画面に送ると詰まって固まる。
const BATCH: Duration = Duration::from_millis(8);
/// これだけたまったら、待たずに渡す。
const BATCH_MAX: usize = 256 * 1024;
/// 読んだまま渡していない塊の数の上限。越えたら読むのを待ち、出力しているプロセスの側を待たせる。
const UNREAD: usize = 4096;

/// 行の編集をしていない端末が、1 行に受け取る上限（MAX_CANON）。
const LINE: usize = 1024;
/// 起動したばかりのシェルが、行の編集を始めるのを待つ時間。
const READY: Duration = Duration::from_secs(10);

/// 端末が閉じたと知らせてから、終わるのを待つ時間。
const GRACE: Duration = Duration::from_secs(2);

/// アプリから受け継ぐ環境変数。ほかは渡さない: アプリを起動した元のツールが自分の子のために入れた変数が混ざると、
/// ターミナルの中のツールが、そのツールの中で動いていると思い込む。
pub const INHERITED: &[&str] =
    &["HOME", "USER", "LOGNAME", "PATH", "SHELL", "TMPDIR", "LANG", "LC_ALL", "LC_CTYPE", "SSH_AUTH_SOCK"];

/// 受け継ぐ環境変数と、その値。
pub fn inherited() -> BTreeMap<String, String> {
    let own = INHERITED.iter().filter_map(|name| Some((name.to_string(), std::env::var(name).ok()?)));
    // Finder から起動したアプリには LANG が無く、日本語が崩れる
    [("LANG".into(), "en_US.UTF-8".into())].into_iter().chain(own).collect()
}

#[derive(Default)]
pub struct LoginShell {
    closing: Closing,
}

/// 手放したシェルが終わるのを待っているスレッド。
type Closing = Arc<Mutex<Vec<JoinHandle<()>>>>;

impl Pty for LoginShell {
    fn spawn(
        &self,
        Start { folder, shell, args, env, .. }: &Start,
        size: Size,
        on_output: OnOutput,
        on_exit: OnExit,
    ) -> Result<Box<dyn PtyProcess>, PtyError> {
        // 無いフォルダを渡すと、portable-pty は黙ってホームで開く
        if !Path::new(folder).is_dir() {
            return Err(PtyError::FolderMissing(folder.clone()));
        }
        let mut command = command_for(shell);
        command.cwd(folder);
        command.env("TERM", "xterm-256color");
        command.env("COLORTERM", "truecolor");
        env.iter().for_each(|(name, value)| command.env(name, value));
        if !args.is_empty() {
            let shell = command.get_shell();
            command.get_argv_mut().extend(std::iter::once(&shell).chain(args).map(Into::into));
        }
        start(command, size, on_output, on_exit, self.closing.clone())
    }

    fn settle(&self) {
        let closing = std::mem::take(&mut *lock(&self.closing));
        closing.into_iter().for_each(|thread| drop(thread.join()));
    }
}

/// 環境変数を引き継いで、シェルを起動するもの。
fn command_for(shell: &str) -> CommandBuilder {
    let mut command = CommandBuilder::new_default_prog();
    command.env_clear();
    inherited().iter().for_each(|(name, value)| command.env(name, value));
    // portable-pty は、この変数のシェルを、ログインシェルとして起動する
    if !shell.is_empty() {
        command.env("SHELL", shell);
    }
    command
}

/// 引数を付けて起動したシェルの、`ps` での見え方。付けていなければ None（ログインシェルは、名前が - で始まる）。
pub fn line_of(shell: &str, args: &[String]) -> Option<String> {
    (!args.is_empty()).then(|| [&[command_for(shell).get_shell()], args].concat().join(" "))
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn failed(e: impl std::fmt::Display) -> PtyError {
    PtyError::Failed(e.to_string())
}

fn pty_size(size: Size) -> PtySize {
    PtySize { cols: size.cols.max(1), rows: size.rows.max(1), pixel_width: size.width, pixel_height: size.height }
}

fn start(
    command: CommandBuilder,
    size: Size,
    on_output: OnOutput,
    on_exit: OnExit,
    closing: Closing,
) -> Result<Box<dyn PtyProcess>, PtyError> {
    let pair = native_pty_system().openpty(pty_size(size)).map_err(failed)?;
    let mut reader = pair.master.try_clone_reader().map_err(failed)?;
    let mut writer = writer(&*pair.master)?;
    erase_whole_characters(&writer);
    let mut child = pair.slave.spawn_command(command).map_err(failed)?;
    drop(pair.slave);
    let killer = child.clone_killer();
    let pid = child.process_id();
    let name = pid.and_then(|pid| first_name(pid as i32));
    let ended = Arc::new(AtomicBool::new(false));
    let end = ended.clone();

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
        end.store(true, Ordering::SeqCst);
        on_exit();
    });

    let (input, typed) = channel::<Vec<u8>>();
    thread::spawn(move || {
        let started = Instant::now();
        // SAFETY: 開いている端末から読むだけ
        let shell_in_front = |t: &File| pid == u32::try_from(unsafe { libc::tcgetpgrp(t.as_raw_fd()) }).ok();
        let mut ready = false;
        // Enter まで打った
        let mut entered = false;
        for data in typed {
            let begun = Instant::now();
            // 1 行が長すぎると、待たなければ必ず切れる
            let long = data.split_inclusive(|b| b"\r\n".contains(b)).any(|line| line.len() >= LINE);
            // 短いものを打つときにも見る。シェルが一度始めていれば、後で動かしたもの（cat など）に貼るときは待たない。
            // .zshrc の途中で動くもの（1 文字を聞く read -k、端末に問い合わせるもの）と、取り違えない
            // 始めてすぐに、先に打ってあった行のコマンドを動かすと、始めた所を見逃す。打った行がもう読まれていて、
            // シェルでないものが前面にいれば、始めた後
            let mut started_editing = || {
                let front = shell_in_front(&writer);
                ready = ready
                    || if front { without(&writer, libc::ICANON | libc::ECHO) } else { entered && all_read(&writer) };
                (ready, front)
            };
            started_editing();
            // 行の編集を始める前の端末は、1 行を 1024 バイトまでしか受け取らず、残りを捨てる（終わりの Enter も）。
            // 始めた後でも、シェルが exec で替わると、もう一度起きる
            while data.len() >= LINE
                && !without(&writer, libc::ICANON)
                && matches!(started_editing(), (false, _) | (_, true))
                && (started.elapsed() < READY || long && begun.elapsed() < READY)
            {
                thread::sleep(Duration::from_millis(20));
            }
            if writer.write_all(&data).and_then(|()| writer.flush()).is_err() {
                break;
            }
            entered |= data.ends_with(b"\r");
        }
    });
    Ok(Box::new(Shell { master: pair.master, input, killer, pid, name, ended, closing }))
}

/// 起動したシェルの名前。portable-pty は、シェルに置き換わる前（まだこちらの写しの間）に戻ることがあるので、少し待つ。
fn first_name(pid: i32) -> Option<String> {
    // libc に無い: PROC_FLAG_EXEC。置き換わった後のプロセスに立つ
    const REPLACED: u32 = 0x4000;
    let start = Instant::now();
    while info(pid).is_some_and(|i| i.pbi_flags & REPLACED == 0) && start.elapsed() < Duration::from_secs(1) {
        thread::sleep(Duration::from_millis(1));
    }
    name::command_name(pid)
}

/// 端末に書く口。portable-pty の `take_writer` は、閉じるときに改行を送るので使わない（打ちかけのコマンドが実行されてしまう）。
fn writer(master: &(dyn MasterPty + Send)) -> Result<File, PtyError> {
    let fd = master.as_raw_fd().ok_or_else(|| failed("no file descriptor"))?;
    // SAFETY: master は、この関数の間は開いている。複製したものを持ち帰る
    let fd = unsafe { BorrowedFd::borrow_raw(fd) }.try_clone_to_owned().map_err(failed)?;
    Ok(fd.into())
}

/// 行の編集をしないプログラム（cat など）での Backspace が、UTF-8 の 1 バイトではなく 1 文字を消すようにする。
fn erase_whole_characters(terminal: &File) {
    // SAFETY: 0 で埋めてよい型で、開いている端末を読み書きする
    let mut state: libc::termios = unsafe { std::mem::zeroed() };
    if unsafe { libc::tcgetattr(terminal.as_raw_fd(), &mut state) } == 0 {
        state.c_iflag |= libc::IUTF8;
        unsafe { libc::tcsetattr(terminal.as_raw_fd(), libc::TCSANOW, &state) };
    }
}

/// 端末の設定で、`flags` のどれも立っていない。ICANON が無ければ、打たれたものを 1 文字ずつ受け取っている
/// （シェルなら、行の編集をしている。そのときは ECHO も無い）。
fn without(terminal: &File, flags: libc::tcflag_t) -> bool {
    // SAFETY: 0 で埋めてよい型で、開いている端末から読む
    let mut state: libc::termios = unsafe { std::mem::zeroed() };
    let read = unsafe { libc::tcgetattr(terminal.as_raw_fd(), &mut state) };
    read == 0 && state.c_lflag & flags == 0
}

/// 打ち込んだ行が、全部読まれた。
fn all_read(terminal: &File) -> bool {
    let mut left: libc::c_int = 0;
    // SAFETY: 開いている端末に、残りのバイト数を聞くだけ
    unsafe { libc::ioctl(terminal.as_raw_fd(), libc::FIONREAD, &raw mut left) == 0 && left == 0 }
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

/// `exec` で替わっても、打つのを待つもの。tmux と screen は、閉じても中のものが残る。
// shortcut: シェルのスクリプト（exec ./job.sh）も、シェルの名前になるので、待っているとみなす
const SHELLS: &[&str] = &[
    "zsh", "bash", "fish", "sh", "dash", "ksh", "tcsh", "csh", "nu", "elvish", "xonsh", "pwsh", "login", "tmux",
    "screen",
];

struct Shell {
    master: Box<dyn MasterPty + Send>,
    /// 書くのは専用のスレッド（読まないプロセスに大量に貼ると、書き込みが止まるため）
    input: Sender<Vec<u8>>,
    killer: Box<dyn ChildKiller + Send + Sync>,
    pid: Option<u32>,
    /// 起動したときの名前
    name: Option<String>,
    /// シェルが終わった。番号がほかのプロセスに使い回されうるので、もう止めない
    ended: Arc<AtomicBool>,
    closing: Closing,
}

/// プロセスの番号を、OS に聞く。`ask` は、渡した所に、渡した大きさ（バイト）まで書く。
fn listed(ask: impl Fn(*mut libc::c_void, i32)) -> Vec<i32> {
    let mut pids = vec![0i32; if cfg!(test) { 1 } else { 256 }];
    loop {
        ask(pids.as_mut_ptr().cast(), size_of_val(&*pids) as i32);
        // 書かれなかった所は 0 のまま。最後まで埋まったら、入り切っていないかもしれない
        if pids.last() == Some(&0) {
            break;
        }
        pids = vec![0; pids.len() * 2];
    }
    pids.retain(|&pid| pid > 0);
    pids
}

/// プロセスグループの中の、（番号, 親の番号）。
fn members(group: i32) -> Vec<(i32, i32)> {
    let pids = listed(|to, size| {
        // SAFETY: 渡した大きさまでしか書かれない
        unsafe { libc::proc_listpgrppids(group, to, size) };
    });
    pids.into_iter().filter_map(|pid| Some((pid, info(pid)?.pbi_ppid as i32))).collect()
}

fn info(pid: i32) -> Option<libc::proc_bsdinfo> {
    // SAFETY: 0 で埋めてよい型で、渡した大きさまでしか書かれない
    let mut info: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
    let size = size_of_val(&info) as i32;
    let read = unsafe { libc::proc_pidinfo(pid, libc::PROC_PIDTBSDINFO, 0, (&raw mut info).cast(), size) };
    (read == size).then_some(info)
}

/// プロセスグループの中の、シェルが直に動かしたもの（パイプでつないだものは全部）。
/// その子は含まない。スクリプトの中から、残すつもりで動かしたもの（nohup）がいるため。
fn commands_in(group: i32) -> Vec<i32> {
    let members = members(group);
    // 親が 1 なら、もう切り離されている
    let direct = |parent: i32| parent > 1 && members.iter().all(|&(pid, _)| pid != parent);
    members.iter().filter(|&&(_, parent)| direct(parent)).map(|&(pid, _)| pid).collect()
}

/// `pids` と、同じプロセスグループにいるその子孫。
fn with_descendants(group: i32, mut pids: Vec<i32>) -> Vec<i32> {
    let members = members(group);
    let mut next = 0;
    while let Some(&parent) = pids.get(next) {
        pids.extend(members.iter().filter(|&&(_, p)| p == parent).map(|&(pid, _)| pid));
        next += 1;
    }
    pids
}

impl Shell {
    /// 前面のコマンドのプロセスグループ。シェルが待っているときは None。
    fn front(&self) -> Option<i32> {
        let front = self.foreground()?;
        (Some(front) != self.pid.map(|pid| pid as i32) || self.replaced(front)).then_some(front)
    }

    /// シェルが、ほかのプログラムに置き換わった（`exec claude` など）。別のシェルに替わっただけなら false。
    fn replaced(&self, shell: i32) -> bool {
        let now = name::command_name(shell);
        now.is_some() && now != self.name && !now.is_some_and(|name| SHELLS.contains(&&*name))
    }
}

impl Drop for Shell {
    /// 端末が閉じたことを知らせる（SIGHUP）。前面のコマンドにも知らせ、無視するものは、少し待ってから止める。
    /// 裏に回して残すつもりのもの（nohup・disown）には触らない。& だけのものは、シェルが自分で止める。
    /// シェルが終われば、読み書きのスレッドも終わる。
    fn drop(&mut self) {
        if self.ended.load(Ordering::SeqCst) {
            return;
        }
        // 前面のコマンド。シェルとは別のまとまり（プロセスグループ）で動いている。合図の前に調べる（親が終わると、つながりが消える）
        let front = self.master.process_group_leader();
        let commands = front.map(commands_in).unwrap_or_default();
        let _ = self.killer.kill();
        // SAFETY: 合図を送るだけ
        front.map(|group| unsafe { libc::killpg(group, libc::SIGHUP) });
        // SAFETY: 残っているかを見るだけ
        let left =
            move || commands.iter().copied().filter(|&pid| unsafe { libc::kill(pid, 0) } == 0).collect::<Vec<_>>();
        let (ended, pid) = (self.ended.clone(), self.pid);
        let waiting = thread::spawn(move || {
            let start = Instant::now();
            while !ended.load(Ordering::SeqCst) || !left().is_empty() {
                if start.elapsed() > GRACE {
                    // 合図の無視は子に引き継がれるので、子も止める。合図で終わったスクリプトが残した nohup は、もう子ではない
                    for pid in front.map(|group| with_descendants(group, left())).unwrap_or_default() {
                        // SAFETY: 合図を送るだけ。待つのは短い間なので、番号が使い回されることはない
                        unsafe { libc::kill(pid, libc::SIGKILL) };
                    }
                    if let Some(pid) = pid.filter(|_| !ended.load(Ordering::SeqCst)) {
                        // SAFETY: 合図を送るだけ。まだ終わっていないので、番号は使い回されていない
                        unsafe { libc::kill(pid as i32, libc::SIGKILL) };
                    }
                    return;
                }
                thread::sleep(Duration::from_millis(20));
            }
        });
        let mut closing = lock(&self.closing);
        closing.retain(|thread| !thread.is_finished());
        closing.push(waiting);
    }
}

impl PtyProcess for Shell {
    fn write(&self, data: &[u8]) {
        let _ = self.input.send(data.to_vec());
    }

    fn resize(&self, size: Size) {
        let _ = self.master.resize(pty_size(size));
    }

    fn busy(&self) -> bool {
        self.front().is_some()
    }

    // shortcut: 裏で動いているもの（&）は数えない。プロンプトの部品が残す子と見分けられず、閉じるたびに確かめることになる
    fn stopped(&self) -> bool {
        let Some(shell) = self.pid.filter(|_| !self.ended.load(Ordering::SeqCst)) else { return false };
        let mut pids = [0i32; 256];
        // SAFETY: 渡した大きさまでしか書かれない。書かれなかった所は 0 のまま
        unsafe { libc::proc_listchildpids(shell as i32, pids.as_mut_ptr().cast(), size_of_val(&pids) as i32) };
        pids.iter().take_while(|&&pid| pid > 0).any(|&pid| info(pid).is_some_and(|i| i.pbi_status == libc::SSTOP))
    }

    fn command(&self) -> Option<String> {
        first_known(self.front()?, name::command_name)
    }

    fn group(&self) -> Option<i32> {
        self.front()
    }

    fn foreground(&self) -> Option<i32> {
        self.master.process_group_leader().filter(|_| !self.ended.load(Ordering::SeqCst))
    }
}

/// プロセスグループ（`Front::foreground`）が今いるフォルダ。つながらないネットワークのフォルダにいると、いつまでも待つことがある。
/// ほかの利用者のプロセス（sudo など）のものは分からない。
pub fn folder(group: i32) -> Option<String> {
    first_known(group, folder_of)
}

/// プロセス（かプロセスグループ）のいる端末の番号。端末から離れたもの（自分のセッションで動くサーバーなど）は、親のいる端末。
pub fn terminal_of(pid: i32) -> Option<u32> {
    first_known(pid, |mut pid| {
        // 親が 1 なら、もう切り離されている
        while pid > 1 {
            let info = info(pid)?;
            if info.e_tdev != u32::MAX {
                return Some(info.e_tdev);
            }
            pid = info.pbi_ppid as i32;
        }
        None
    })
}

/// `folder` の中で動いているプログラムが、待ち受けているポート（開発サーバーなど）と、その名前。ポートの順。
pub fn servers(folder: &str) -> Vec<(u16, String)> {
    let look = std::process::Command::new("/usr/sbin/lsof").args(["-nP", "-iTCP", "-sTCP:LISTEN", "-Fpcn"]).output();
    let text = look.map(|output| String::from_utf8_lossy(&output.stdout).into_owned()).unwrap_or_default();
    let inside = |pid: i32| folder_of(pid).is_some_and(|here| Path::new(&here).starts_with(folder));
    let mut found: Vec<_> = listening(&text).into_iter().filter(|(pid, ..)| inside(*pid)).collect();
    found.sort_by_key(|(_, port, _)| *port);
    found.dedup_by_key(|(_, port, _)| *port);
    found.into_iter().map(|(_, port, command)| (port, command)).collect()
}

/// `lsof -F` の出力（1 行に 1 項目。p: プロセス、c: 名前、n: 待ち受けている所）。
fn listening(text: &str) -> Vec<(i32, u16, String)> {
    let (mut pid, mut command, mut all) = (0, "", vec![]);
    for line in text.lines() {
        match line.split_at_checked(1) {
            Some(("p", id)) => pid = id.parse().unwrap_or_default(),
            Some(("c", name)) => command = name,
            Some(("n", place)) => {
                all.extend(
                    place.rsplit_once(':').and_then(|(_, port)| Some((pid, port.parse().ok()?, command.into()))),
                );
            }
            _ => {}
        }
    }
    all
}

/// プロセスグループの先頭から順に聞いて、初めに分かったもの。パイプの先頭は、先に終わっていることがある。
fn first_known<T>(group: i32, ask: impl FnMut(i32) -> Option<T>) -> Option<T> {
    let members = members(group).into_iter().map(|(pid, _)| pid);
    std::iter::once(group).chain(members).find_map(ask)
}

fn folder_of(pid: i32) -> Option<String> {
    // SAFETY: 0 で埋めてよい型で、渡した大きさまでしか書かれない
    let mut info: libc::proc_vnodepathinfo = unsafe { std::mem::zeroed() };
    let size = size_of_val(&info) as i32;
    let read = unsafe { libc::proc_pidinfo(pid, libc::PROC_PIDVNODEPATHINFO, 0, (&raw mut info).cast(), size) };
    let path = info.pvi_cdir.vip_path.as_flattened().iter().take_while(|&&c| c != 0).map(|&c| c as u8).collect();
    String::from_utf8(path).ok().filter(|path| read == size && !path.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: Size = Size::new(80, 24);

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
                // 混んだ Mac では、シェルの起動だけで何秒もかかる
                assert!(start.elapsed() < Duration::from_secs(30), "{text:?} が出ない: {:?}", self.text());
                thread::sleep(Duration::from_millis(20));
            }
        }
    }

    fn at(folder: &Path) -> Start {
        Start { folder: folder.to_str().unwrap().into(), ..Start::default() }
    }

    #[test]
    fn a_server_running_in_the_folder_is_found_by_its_port() {
        let text = "p12\ncnode\nf20\nn127.0.0.1:3000\nf21\nn[::1]:3000\np40\ncpython3\nf3\nn*:8000\nn*:*\n";
        let node = || "node".to_owned();
        assert_eq!(listening(text), [(12, 3000, node()), (12, 3000, node()), (40, 8000, "python3".into())]);
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        let here = std::env::current_dir().unwrap();
        assert!(servers(here.to_str().unwrap()).iter().any(|(found, _)| *found == port));
        assert!(!servers("/no/such/folder").iter().any(|(found, _)| *found == port));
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
        let shell = start(
            sh("read a; stty size; echo got-$a; read b"),
            SIZE,
            seen.on_output(),
            Box::new(|| {}),
            Closing::default(),
        );
        let shell = shell.unwrap();
        shell.resize(Size::new(100, 40));
        shell.write("日本語\r".as_bytes());
        seen.wait_for("got-日本語");
        seen.wait_for("40 100");
    }

    #[test]
    fn erasing_removes_a_whole_character_even_without_line_editing() {
        let seen = Seen::default();
        let script = sh("read a; printf %s \"$a\" | wc -c");
        let shell = start(script, SIZE, seen.on_output(), Box::new(|| {}), Closing::default()).unwrap();
        shell.write("aあ\x7fb\r".as_bytes());
        seen.wait_for(" 2\r\n");
    }

    #[test]
    fn exit_comes_once_after_all_the_output_even_if_a_background_child_keeps_the_terminal() {
        let seen = Seen::default();
        let (exited, exit) = channel();
        let script = "trap '' HUP; sleep 20 & perl -e 'use POSIX; fork and exit; setsid; sleep 20' & seq 1 5000";
        let on_exit = Box::new(move || exited.send(()).unwrap());
        let _shell = start(sh(script), SIZE, seen.on_output(), on_exit, Closing::default()).unwrap();
        exit.recv_timeout(Duration::from_secs(10)).unwrap();
        assert!(seen.text().trim_end().ends_with("5000"));
        assert!(exit.recv().is_err());
    }

    #[test]
    fn letting_go_ends_the_shell_without_running_what_was_half_typed() {
        let folder = tempfile::tempdir().unwrap();
        let marker = folder.path().join("marker");
        let seen = Seen::default();
        let (exited, exit) = channel();
        let on_exit = Box::new(move || exited.send(()).unwrap());
        let shell = LoginShell::default().spawn(&at(folder.path()), SIZE, seen.on_output(), on_exit).unwrap();
        shell.write(b"echo ready-$((40+2))\r");
        seen.wait_for("ready-42");
        shell.write(b"touch marker");
        seen.wait_for("touch marker");
        drop(shell);
        exit.recv_timeout(Duration::from_secs(10)).unwrap();
        assert!(!marker.exists());
    }

    #[test]
    fn the_login_shell_starts_in_the_folder_without_variables_of_the_launching_tool() {
        let folder = tempfile::tempdir().unwrap();
        let seen = Seen::default();
        let shell = LoginShell::default().spawn(&at(folder.path()), SIZE, seen.on_output(), Box::new(|| {})).unwrap();
        // CARGO_MANIFEST_DIR は cargo test がこのテストのために入れた変数
        shell.write(b"echo \"[$(pwd -P)][$CARGO_MANIFEST_DIR][$TERM]\"\r");
        let real = folder.path().canonicalize().unwrap();
        seen.wait_for(&format!("[{}][][xterm-256color]", real.display()));
    }

    #[test]
    fn the_chosen_shell_starts_as_a_login_shell() {
        let folder = tempfile::tempdir().unwrap();
        let seen = Seen::default();
        let env = [("TASK_X".into(), "a b".into())].into();
        let start = Start { shell: "/bin/ksh".into(), env, ..at(folder.path()) };
        let shell = LoginShell::default().spawn(&start, SIZE, seen.on_output(), Box::new(|| {})).unwrap();
        shell.write(b"echo \"[$0][$SHELL][$TASK_X]\"\r");
        seen.wait_for("[-ksh][/bin/ksh][a b]");
        // シェルと、その中で動くものの合計
        let used = || usage(shell.foreground().unwrap());
        let before = used();
        assert!(before.memory > 100_000, "{before:?}");
        shell.write(b"while :; do :; done\r");
        let start = Instant::now();
        while used().cpu < before.cpu + Duration::from_millis(50) {
            assert!(start.elapsed() < Duration::from_secs(30), "{:?}", used());
            thread::sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn programs_that_draw_images_can_know_the_size_in_pixels() {
        let folder = tempfile::tempdir().unwrap();
        let seen = Seen::default();
        // TIOCGWINSZ
        let ask = "ioctl(STDIN, 0x40087468, my $size = ''); print join('x', unpack('S4', $size)), '.'; sleep 9";
        let start = Start { shell: "/usr/bin/perl".into(), args: vec!["-e".into(), ask.into()], ..at(folder.path()) };
        let size = Size { width: 640, height: 400, ..SIZE };
        let _shell = LoginShell::default().spawn(&start, size, seen.on_output(), Box::new(|| {})).unwrap();
        seen.wait_for("24x80x640x400.");
    }

    #[test]
    fn the_shell_can_be_given_arguments() {
        let folder = tempfile::tempdir().unwrap();
        let seen = Seen::default();
        let args = ["-c", "echo \"[$0][$1]\"; sleep 9", "me", "a b"].map(Into::into).into();
        let start = Start { shell: "/bin/sh".into(), args, ..at(folder.path()) };
        let _shell = LoginShell::default().spawn(&start, SIZE, seen.on_output(), Box::new(|| {})).unwrap();
        seen.wait_for("[me][a b]");
        assert_eq!(line_of("/bin/sh", &["-l".into(), "x".into()]).as_deref(), Some("/bin/sh -l x"));
        assert_eq!(line_of("/bin/sh", &[]), None);
    }

    #[test]
    fn it_is_busy_only_while_a_command_is_in_front() {
        let folder = tempfile::tempdir().unwrap();
        let seen = Seen::default();
        let shell = LoginShell::default().spawn(&at(folder.path()), SIZE, seen.on_output(), Box::new(|| {})).unwrap();
        let wait = |done: &dyn Fn() -> bool, what: &str| {
            let start = Instant::now();
            while !done() {
                let now = (shell.command(), shell.busy(), shell.group(), shell.stopped());
                assert!(start.elapsed() < Duration::from_secs(30), "{what} にならない: {now:?} {:?}", seen.text());
                thread::sleep(Duration::from_millis(20));
            }
        };
        // 前面のものは、名前で見分ける。シェルがプロンプトの前後に動かすもの（$(…) など）も、少しの間、前面に来る。
        // 名前が付くのは、シェルの写しから置き換わった後。その前に打った Ctrl-Z は、無くなることがある
        let until = |name: Option<&str>| {
            let front = || (shell.busy(), shell.group().is_some()) == (name.is_some(), name.is_some());
            wait(&|| shell.command().as_deref() == name && front(), name.unwrap_or("プロンプト"));
        };
        shell.write(b"echo ready-$((40+2))\r");
        seen.wait_for("ready-42");
        until(None);
        // Ctrl-Z で止めると、前面ではなくなる
        shell.write(b"sleep 30\r");
        until(Some("sleep"));
        assert!(!shell.stopped());
        let group = shell.group();
        shell.write(b"\x1a");
        until(None);
        assert!(shell.stopped());
        // 戻っても、同じ番号
        shell.write(b"fg\r");
        until(Some("sleep"));
        assert_eq!(shell.group(), group);
        // 前面に戻ってから、続きが動き始める。その間に打った Ctrl-Z も、無くなる
        wait(&|| !shell.stopped(), "続き");
        shell.write(b"\x1a");
        until(None);
        shell.write(b"kill -KILL %1; echo gone-$((40+2))\r");
        seen.wait_for("gone-42");
        until(None);
        shell.write(b"cat\r");
        until(Some("cat"));
        shell.write(b"\x03");
        until(None);
        // 別のシェルに替わっても、打つのを待っている
        shell.write(b"exec /bin/bash\r");
        shell.write(b"echo bash-$((40+2))\r");
        seen.wait_for("bash-42");
        until(None);
        // ほかのプログラムに置き換わったら、動いている
        shell.write(b"exec cat\r");
        until(Some("cat"));
    }

    #[test]
    fn the_folder_is_that_of_the_command_in_front_or_of_the_waiting_shell() {
        let root = tempfile::tempdir().unwrap();
        let root = root.path().canonicalize().unwrap();
        let [inner, other] = ["日本語 フォルダ", "other"].map(|name| root.join(name));
        std::fs::create_dir(&inner).unwrap();
        std::fs::create_dir(&other).unwrap();
        let mut command = CommandBuilder::new("/bin/sh");
        command.arg("-i");
        command.cwd(&root);
        let shell = start(command, SIZE, Box::new(|_| {}), Box::new(|| {}), Closing::default()).unwrap();
        let now = || shell.foreground().and_then(folder);
        let until = |expected: &Path| {
            let start = Instant::now();
            while now().as_deref() != expected.to_str() {
                assert!(start.elapsed() < Duration::from_secs(10), "{:?}", now());
                thread::sleep(Duration::from_millis(20));
            }
        };
        until(&root);
        shell.write("cd 日*\r".as_bytes());
        until(&inner);
        // シェルは動かずに、中のコマンドだけが別の所で動く。先頭はすぐに終わる
        shell.write(b"(cd ../other; exec true) | (cd ../other; exec cat /dev/tty)\r");
        until(&other);
        shell.write(b"\x03");
        until(&inner);
    }

    #[test]
    fn a_missing_folder_is_reported_instead_of_opening_the_home_folder() {
        let gone = LoginShell::default().spawn(&at(Path::new("/no/such")), SIZE, Box::new(|_| {}), Box::new(|| {}));
        assert_eq!(gone.err(), Some(PtyError::FolderMissing("/no/such".into())));
    }

    #[test]
    fn a_program_that_ignores_the_closing_of_its_terminal_is_ended_too() {
        let shells = LoginShell::default();
        let seen = Seen::default();
        let (exited, exit) = channel();
        let on_exit = Box::new(move || exited.send(()).unwrap());
        let script = "trap '' HUP; echo ready; while :; do sleep 1; done";
        let shell = start(sh(script), SIZE, seen.on_output(), on_exit, shells.closing.clone()).unwrap();
        seen.wait_for("ready");
        drop(shell);
        shells.settle();
        exit.recv_timeout(Duration::from_secs(5)).unwrap();
    }

    #[test]
    fn a_command_in_front_that_ignores_the_closing_is_ended_with_the_shell() {
        let shells = LoginShell::default();
        let seen = Seen::default();
        // set -m: 対話シェルと同じように、前面のコマンドを別のプロセスグループで動かす
        let script = r#"set -m; sh -c 'trap "" HUP; echo "[$$]"; while :; do sleep 1; done'"#;
        let shell = start(sh(script), SIZE, seen.on_output(), Box::new(|| {}), shells.closing.clone()).unwrap();
        seen.wait_for("]");
        let text = seen.text();
        let command: i32 = text[text.find('[').unwrap() + 1..text.find(']').unwrap()].parse().unwrap();
        drop(shell);
        shells.settle();
        let start = Instant::now();
        // SAFETY: 残っているかを見るだけ
        while unsafe { libc::kill(command, 0) } == 0 {
            assert!(start.elapsed() < Duration::from_secs(5), "残っている");
            thread::sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn what_a_command_ignoring_the_closing_waits_for_is_ended_too() {
        let shells = LoginShell::default();
        let seen = Seen::default();
        // 子は、合図の無視を引き継ぐ
        let script = r#"set -m; sh -c 'trap "" HUP; sleep 20 & echo "[$!]"; wait; echo done'"#;
        let shell = start(sh(script), SIZE, seen.on_output(), Box::new(|| {}), shells.closing.clone()).unwrap();
        seen.wait_for("]");
        let text = seen.text();
        let child: i32 = text[text.find('[').unwrap() + 1..text.find(']').unwrap()].parse().unwrap();
        drop(shell);
        shells.settle();
        let start = Instant::now();
        // SAFETY: 残っているかを見るだけ
        while unsafe { libc::kill(child, 0) } == 0 {
            assert!(start.elapsed() < Duration::from_secs(5), "残っている");
            thread::sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn what_was_left_running_with_nohup_survives() {
        let shells = LoginShell::default();
        let seen = Seen::default();
        // 前面のスクリプトの子なので、同じプロセスグループにいる
        let script = r#"set -m; sh -c 'nohup sleep 20 </dev/null >/dev/null 2>&1 & sleep 0.5; echo "[$!]"; wait'"#;
        let shell = start(sh(script), SIZE, seen.on_output(), Box::new(|| {}), shells.closing.clone()).unwrap();
        seen.wait_for("]");
        let text = seen.text();
        let left: i32 = text[text.find('[').unwrap() + 1..text.find(']').unwrap()].parse().unwrap();
        drop(shell);
        shells.settle();
        thread::sleep(Duration::from_millis(100));
        // SAFETY: このテストが動かしたものに、残っているかを聞いて、止める
        assert_eq!(unsafe { libc::kill(left, libc::SIGKILL) }, 0, "止まっている");
    }

    #[test]
    fn every_part_of_a_pipeline_in_front_is_ended() {
        let shells = LoginShell::default();
        let seen = Seen::default();
        // 先頭（sleep）は合図で終わり、後ろだけが無視する
        let script = r#"set -m; sleep 20 | sh -c 'trap "" HUP; echo "[$$]"; while :; do sleep 1; done'"#;
        let shell = start(sh(script), SIZE, seen.on_output(), Box::new(|| {}), shells.closing.clone()).unwrap();
        seen.wait_for("]");
        let text = seen.text();
        let last: i32 = text[text.find('[').unwrap() + 1..text.find(']').unwrap()].parse().unwrap();
        drop(shell);
        shells.settle();
        let start = Instant::now();
        // SAFETY: 残っているかを見るだけ
        while unsafe { libc::kill(last, 0) } == 0 {
            assert!(start.elapsed() < Duration::from_secs(5), "残っている");
            thread::sleep(Duration::from_millis(20));
        }
    }
}
