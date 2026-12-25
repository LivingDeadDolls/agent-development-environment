//! ホスト側。シェルを持ち、つながってきたアプリに出力を渡す。

use std::{
    collections::{BTreeMap, HashMap},
    fs::{File, TryLockError},
    io,
    os::unix::net::UnixStream,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        mpsc::{Sender, channel},
    },
    thread,
    time::{Duration, Instant},
};

use terminal::{ListenerId, OpenError, Output, Pty, Reservation, Size, Start, TerminalId, Terminals};

use crate::{
    kept, launch, lock,
    wire::{self, Hello, Refusal, Reply, Request, ScreenId},
};

/// 使われていないか（つながっているアプリも、動いているシェルも無い）を見る間隔。
const IDLE: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 5 });
/// 前のホストが終わりかけているときに、入れ替わりを待つ時間。
const HANDOVER: Duration = Duration::from_secs(2);

/// 出力がこれだけ止まったら、画面の控えを残す。残すたびに、全部を描き直すので、急がない（ログアウトなどでは、終わる前に全部残す）。
const CALM: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 30 });
/// 出力が止まらないターミナルでも、控えをこの間隔では残す。
const LONGEST: Duration = Duration::from_secs(600);

/// 画面の控えを、どこまで残したか。数は、`Terminals::received`。
struct Progress {
    saved: usize,
    saved_at: Instant,
    /// 前に見たときの数と、それが変わった時刻
    seen: usize,
    seen_at: Instant,
}

struct Host {
    folder: PathBuf,
    /// 動いているターミナルの、画面の控え
    saving: Mutex<BTreeMap<TerminalId, Progress>>,
    terminals: Terminals,
    /// つながっているアプリの数。None は、終わると決めた後
    connections: Mutex<Option<usize>>,
}

/// アプリからの接続を受ける。使われなくなるか、止めるように言われたら戻る。
/// 同じ `folder` のホストがもう動いていたら、何もしないで戻る。
pub fn serve(folder: &Path, pty: Box<dyn Pty>) {
    // 登録を消すと、このプロセスも止められるので、先に書く
    if let Err(e) = run(folder, pty) {
        log::error!("terminal host failed: {e}");
    }
    launch::retire();
}

fn run(folder: &Path, pty: Box<dyn Pty>) -> io::Result<()> {
    // 持っている間だけ、ソケットを作ってよい。プロセスが終わると外れる
    let Some(_turn) = turn(&folder.join("lock"))? else { return Ok(()) };
    let terminals = Terminals::new(pty);
    let host =
        Arc::new(Host { folder: folder.into(), saving: Mutex::default(), terminals, connections: Mutex::new(Some(0)) });
    let (stop, stopped) = channel();
    hear_the_end(stop.clone());
    listen(folder, &host, &stop)?;
    let retire = |even_if_used| {
        let mut connections = lock(&host.connections);
        let retiring = even_if_used || (*connections == Some(0) && host.terminals.running().is_empty());
        if retiring {
            *connections = None;
        }
        retiring
    };
    // 止めるように言ってきた接続は、止め終わるまで持っておく。切れるのが、止め終わった合図
    let _asked = loop {
        let told = stopped.recv_timeout(IDLE);
        host.save(false);
        match told {
            // OS に終わるように言われた。シェルは、このプロセスと一緒に終わる。先に止めると、画面は、シェルが自分で終わったと
            // みなして、タブを閉じてしまう
            Ok(None) => {
                host.save(true);
                return Ok(());
            }
            Ok(stream) => {
                retire(true);
                break stream;
            }
            Err(_) if retire(false) => break None,
            // データごと消された。つながっているアプリがいなくなれば、もうどこからもつなげない
            Err(_) if !folder.exists() => {
                if *lock(&host.connections) == Some(0) {
                    retire(true);
                    break None;
                }
            }
            // ソケットだけが消されると、つなげず、次のホストも起動できず、中の作業が見えないまま残る
            Err(_) if !folder.join("socket").exists() => listen(folder, &host, &stop)?,
            Err(_) => {}
        }
    };
    host.save(true);
    host.terminals.close_all();
    Ok(())
}

/// OS に終わるように言われたこと（SIGTERM。ログアウトと再起動のとき）を、`stop` に届ける。画面の控えを残してから終わるため。
/// ほかのスレッドを始める前に呼ぶ（合図を止めておくことは、始めた側から引き継がれる。シェルには引き継がれない）。
fn hear_the_end(stop: Sender<Option<UnixStream>>) {
    // SAFETY: 0 で埋めてよい型で、渡した所にだけ書かれる
    let signals = unsafe {
        let mut signals: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&raw mut signals);
        libc::sigaddset(&raw mut signals, libc::SIGTERM);
        libc::pthread_sigmask(libc::SIG_BLOCK, &raw const signals, std::ptr::null_mut());
        signals
    };
    thread::spawn(move || {
        let mut signal = 0;
        // SAFETY: 渡した所にだけ書かれる
        unsafe { libc::sigwait(&raw const signals, &raw mut signal) };
        let _ = stop.send(None);
    });
}

/// アプリからの接続を受け始める。
fn listen(folder: &Path, host: &Arc<Host>, stop: &Sender<Option<UnixStream>>) -> io::Result<()> {
    let listener = unix_socket::listen(folder)?;
    let (accepting, stop) = (host.clone(), stop.clone());
    thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(stream) = stream else { continue };
            let (host, stop) = (accepting.clone(), stop.clone());
            match &mut *lock(&host.connections) {
                Some(count) => *count += 1,
                // 挨拶せずに切る。アプリは、次のホストを起動する
                None => continue,
            }
            thread::spawn(move || {
                // 切れたのは、アプリが終わっただけ
                let _ = host.talk(stream, &stop);
                if let Some(count) = &mut *lock(&host.connections) {
                    *count -= 1;
                }
            });
        }
    });
    Ok(())
}

fn turn(path: &Path) -> io::Result<Option<File>> {
    let file = File::create(path)?;
    let start = Instant::now();
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(Some(file)),
            Err(TryLockError::WouldBlock) if start.elapsed() < HANDOVER => thread::sleep(Duration::from_millis(20)),
            Err(TryLockError::WouldBlock) => return Ok(None),
            Err(TryLockError::Error(e)) => return Err(e),
        }
    }
}

/// 1 つの接続に付いている画面。None は、切れた後。
type Screens = Mutex<Option<HashMap<ScreenId, Screen>>>;

enum Screen {
    /// 開いている途中。中身は、フォルダが届くのを待つ間の席（その間に閉じられたら、この席で開いたシェルも止まる）
    Opening(Option<Reservation>),
    Open(TerminalId, ListenerId),
}

impl Host {
    /// 画面の控えを残す。`all` でなければ、出力が止まったものと、長く残していないものだけ。
    fn save(&self, all: bool) {
        if !kept::is_on(&self.folder) {
            return;
        }
        let running = self.terminals.running();
        let mut due = vec![];
        let mut saving = lock(&self.saving);
        saving.retain(|terminal, _| running.contains(terminal));
        for terminal in running {
            let now = Instant::now();
            let one = saving.entry(terminal).or_insert(Progress { saved: 0, saved_at: now, seen: 0, seen_at: now });
            let received = self.terminals.received(terminal).unwrap_or_default();
            if received != one.seen {
                (one.seen, one.seen_at) = (received, Instant::now());
            }
            if received != one.saved && (all || one.seen_at.elapsed() > CALM || one.saved_at.elapsed() > LONGEST) {
                due.push((terminal, received));
            }
        }
        drop(saving);
        for (terminal, received) in due {
            let Some(lines) = self.terminals.lines(terminal) else { continue };
            let mut saving = lock(&self.saving);
            // 待つ間に閉じられていたら、残さない
            let Some(progress) = saving.get_mut(&terminal) else { continue };
            // 書けなくても、同じものを繰り返し書こうとしない
            (progress.saved, progress.saved_at) = (received, Instant::now());
            if let Err(e) = kept::write(&self.folder, terminal, &lines) {
                log::error!("could not keep a screen: {e}");
            }
        }
    }

    fn talk(self: &Arc<Self>, mut stream: UnixStream, stop: &Sender<Option<UnixStream>>) -> io::Result<()> {
        Hello { protocol: wire::PROTOCOL, running: self.terminals.running().len() as u32 }.send(&mut stream)?;
        let mut answer = [0];
        io::Read::read_exact(&mut stream, &mut answer)?;
        if answer[0] == wire::STOP {
            let _ = stop.send(Some(stream));
            return Ok(());
        }
        let out = wire::outbox(stream.try_clone()?);
        let _ = out.send(wire::frame(&self.terminals.running(), &[]));
        let screens: Arc<Screens> = Arc::new(Mutex::new(Some(HashMap::new())));
        let mut stream = io::BufReader::new(stream);
        let end = loop {
            match wire::read(&mut stream) {
                Ok((request, body)) => self.act(request, body, &out, &screens),
                Err(e) => break e,
            }
        };
        // 何も言わずに切れた画面が、どこまで描いたかは分からない
        for screen in lock(&screens).take().into_iter().flat_map(HashMap::into_values) {
            if let Screen::Open(terminal, id) = screen {
                self.terminals.detach(terminal, id, usize::MAX);
            }
        }
        Err(end)
    }

    fn act(self: &Arc<Self>, request: Request, body: Vec<u8>, out: &Sender<Vec<u8>>, screens: &Arc<Screens>) {
        let opened = |screen| match lock(screens).as_ref()?.get(&screen)? {
            Screen::Open(terminal, id) => Some((*terminal, *id)),
            Screen::Opening(_) => None,
        };
        match request {
            // 終わると決めた後は、答えない。アプリは、切れたらつなぎ直す
            Request::Open { .. } if lock(&self.connections).is_none() => {}
            Request::Open { screen, terminal, folder, shell, args, env, before, keep, since, size, restart } => {
                let seat = {
                    let mut screens = lock(screens);
                    let Some(screens) = &mut *screens else { return };
                    match screens.insert(screen, Screen::Opening(None)) {
                        Some(Screen::Opening(Some(seat))) => seat,
                        _ => self.terminals.reserve(terminal),
                    }
                };
                let (host, out, screens) = (self.clone(), out.clone(), screens.clone());
                // 起動は長く待つことがある（つながらないネットワーク上のフォルダなど）
                let start = folder.map(|folder| Start { folder, shell, args, env, before });
                let glance = keep.then_some(since);
                thread::spawn(move || host.open(seat, terminal, screen, start, size, glance, restart, &out, &screens));
            }
            Request::Detach { screen, drawn } => {
                // 開いている途中なら、開き終わったところで外れる
                let removed = lock(screens).as_mut().and_then(|s| s.remove(&screen));
                if let Some(Screen::Open(terminal, id)) = removed {
                    self.terminals.detach(terminal, id, drawn);
                }
            }
            Request::Drawn { screen, drawn } => {
                if let Some((terminal, id)) = opened(screen) {
                    self.terminals.drawn(terminal, id, drawn);
                }
            }
            Request::Write { screen, reply } => {
                if let Some((terminal, id)) = opened(screen) {
                    self.terminals.write(terminal, id, &body, reply);
                }
            }
            Request::Resize { screen, size } => {
                if let Some((terminal, id)) = opened(screen) {
                    self.terminals.resize(terminal, id, size);
                }
            }
            Request::Close { terminal } => {
                self.terminals.close(terminal);
                lock(&self.saving).remove(&terminal);
                kept::remove(&self.folder, terminal);
            }
            Request::CloseTask { task } => {
                self.terminals.close_task(task);
                lock(&self.saving).retain(|terminal, _| terminal.task != task);
                kept::remove_task(&self.folder, task);
            }
            Request::Busy { terminal, seen, label, show } => {
                if let Some(label) = label {
                    self.terminals.label(terminal, &label);
                }
                if let Some(output) = show {
                    self.terminals.show(terminal, output.as_bytes());
                }
                let front = self.terminals.front(terminal, seen);
                let _ = out.send(wire::frame(&Reply::Busy { terminal, shows: true, front }, &[]));
            }
        }
    }

    #[expect(clippy::too_many_arguments, reason = "Request::Open の中身と、返す先")]
    fn open(
        &self,
        seat: Reservation,
        terminal: TerminalId,
        screen: ScreenId,
        start: Option<Start>,
        size: Size,
        glance: Option<Option<usize>>,
        restart: bool,
        out: &Sender<Vec<u8>>,
        screens: &Screens,
    ) {
        let to_app = out.clone();
        let listener = move |output: Output| {
            // 送れないのは、アプリが終わったとき
            let _ = to_app.send(match output {
                Output::Redraw { seen, unseen } => {
                    wire::frame(&Reply::Redraw { screen, seen: seen.len() }, &[seen, unseen])
                }
                Output::Data(data) => wire::frame(&Reply::Data { screen }, &[data]),
                Output::Exit => wire::frame(&Reply::Exit { screen }, &[]),
                // つながりが切れたことで、アプリが自分で気づくもの
                Output::Stopped | Output::Lost => return,
            });
        };
        let start = || start.ok_or(());
        let result = match glance {
            Some(since) => self.terminals.glance(&seat, start, size, since, Box::new(listener)),
            None => self.terminals.open(&seat, start, size, restart, Box::new(listener)),
        };
        let mut screens = lock(screens);
        let entry = screens.as_mut().and_then(|s| s.get_mut(&screen));
        let result = match (result, entry) {
            (Ok(id), Some(entry)) => {
                *entry = Screen::Open(terminal, id);
                Ok(())
            }
            // 開いている間に、外されたか、切れた
            (Ok(id), None) => return self.terminals.detach(terminal, id, usize::MAX),
            (Err(OpenError::Folder(())), entry) => {
                if let Some(entry) = entry {
                    *entry = Screen::Opening(Some(seat));
                }
                Err(Refusal::NoFolder)
            }
            (Err(OpenError::Pty(e)), _) => Err(Refusal::Pty(e)),
        };
        let _ = out.send(wire::frame(&Reply::Opened { screen, result, size: self.terminals.size(terminal) }, &[]));
    }
}
