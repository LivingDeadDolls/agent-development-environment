//! ホスト側。シェルを持ち、つながってきたアプリに出力を渡す。

use std::{
    collections::HashMap,
    fs::{File, TryLockError},
    io,
    os::unix::net::{UnixListener, UnixStream},
    path::Path,
    sync::{
        Arc, Mutex,
        mpsc::{Sender, channel},
    },
    thread,
    time::{Duration, Instant},
};

use kernel::TaskId;
use terminal::{ListenerId, OpenError, Output, Pty, Terminals};

use crate::{
    launch, lock,
    wire::{self, Hello, Refusal, Reply, Request, ScreenId},
};

/// 使われていないか（つながっているアプリも、動いているシェルも無い）を見る間隔。
const IDLE: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 5 });
/// 前のホストが終わりかけているときに、入れ替わりを待つ時間。
const HANDOVER: Duration = Duration::from_secs(2);

struct Host {
    terminals: Terminals,
    /// つながっているアプリの数。None は、終わると決めた後
    connections: Mutex<Option<usize>>,
}

/// アプリからの接続を受ける。使われなくなるか、止めるように言われたら戻る。
/// 同じ `folder` のホストがもう動いていたら、何もしないで戻る。
pub fn serve(folder: &Path, pty: Box<dyn Pty>) -> io::Result<()> {
    // 持っている間だけ、ソケットを作ってよい。プロセスが終わると外れる
    let Some(_turn) = turn(&folder.join("lock"))? else { return Ok(()) };
    let _ = std::fs::remove_file(folder.join("socket"));
    let listener = wire::through_short_path(folder, |path| UnixListener::bind(path))?;
    let host = Arc::new(Host { terminals: Terminals::new(pty), connections: Mutex::new(Some(0)) });
    let (stop, stopped) = channel();
    let accepting = host.clone();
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
    let retire = |even_if_used| {
        let mut connections = lock(&host.connections);
        let retiring = even_if_used || (*connections == Some(0) && host.terminals.running() == 0);
        if retiring {
            *connections = None;
        }
        retiring
    };
    // 止めるように言ってきた接続は、止め終わるまで持っておく。切れるのが、止め終わった合図
    let _asked = loop {
        match stopped.recv_timeout(IDLE) {
            Ok(stream) => {
                retire(true);
                break Some(stream);
            }
            Err(_) if retire(false) => break None,
            Err(_) => {}
        }
    };
    host.terminals.close_all();
    launch::retire();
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
type Screens = Mutex<Option<HashMap<ScreenId, (TaskId, ListenerId)>>>;

impl Host {
    fn talk(self: &Arc<Self>, mut stream: UnixStream, stop: &Sender<UnixStream>) -> io::Result<()> {
        Hello { protocol: wire::PROTOCOL, running: self.terminals.running() as u32 }.send(&mut stream)?;
        let mut answer = [0];
        io::Read::read_exact(&mut stream, &mut answer)?;
        if answer[0] == wire::STOP {
            let _ = stop.send(stream);
            return Ok(());
        }
        let out = wire::outbox(stream.try_clone()?);
        let screens: Arc<Screens> = Arc::new(Mutex::new(Some(HashMap::new())));
        let mut stream = io::BufReader::new(stream);
        let end = loop {
            match wire::read(&mut stream) {
                Ok((request, body)) => self.act(request, body, &out, &screens),
                Err(e) => break e,
            }
        };
        // 何も言わずに切れた画面が、どこまで描いたかは分からない
        for (task, listener) in lock(&screens).take().into_iter().flat_map(HashMap::into_values) {
            self.terminals.detach(task, listener, usize::MAX);
        }
        Err(end)
    }

    fn act(self: &Arc<Self>, request: Request, body: Vec<u8>, out: &Sender<Vec<u8>>, screens: &Arc<Screens>) {
        let screen_of = |screen| lock(screens).as_ref().and_then(|s| s.get(&screen).copied());
        match request {
            Request::Open { screen, task, folder, size, restart } => {
                let (host, out, screens) = (self.clone(), out.clone(), screens.clone());
                // 続けて Close が来たら、これで開くシェルも止まるように、受け取った順に席を取る
                let reserved = self.terminals.reserve(task);
                // 起動は長く待つことがある（つながらないネットワーク上のフォルダなど）
                thread::spawn(move || {
                    let to_app = out.clone();
                    let listener = move |output: Output| {
                        // 送れないのは、アプリが終わったとき
                        let _ = to_app.send(match output {
                            Output::Redraw { seen, unseen } => {
                                wire::frame(&Reply::Redraw { screen, seen: seen.len() }, &[seen, unseen])
                            }
                            Output::Data(data) => wire::frame(&Reply::Data { screen }, &[data]),
                            Output::Exit => wire::frame(&Reply::Exit { screen }, &[]),
                        });
                    };
                    let folder = || folder.ok_or(());
                    let result = match host.terminals.open(reserved, folder, size, restart, Box::new(listener)) {
                        Ok(id) => {
                            let mut screens = lock(&screens);
                            let Some(screens) = &mut *screens else {
                                return host.terminals.detach(task, id, usize::MAX);
                            };
                            screens.insert(screen, (task, id));
                            Ok(())
                        }
                        Err(OpenError::Folder(())) => Err(Refusal::NoFolder),
                        Err(OpenError::Pty(e)) => Err(Refusal::Pty(e)),
                    };
                    let _ = out.send(wire::frame(&Reply::Opened { screen, result }, &[]));
                });
            }
            Request::Detach { screen, drawn } => {
                let removed = lock(screens).as_mut().and_then(|s| s.remove(&screen));
                if let Some((task, id)) = removed {
                    self.terminals.detach(task, id, drawn);
                }
            }
            Request::Drawn { screen, drawn } => {
                if let Some((task, id)) = screen_of(screen) {
                    self.terminals.drawn(task, id, drawn);
                }
            }
            Request::Write { task } => self.terminals.write(task, &body),
            Request::Resize { task, size } => self.terminals.resize(task, size),
            Request::Close { task } => self.terminals.close(task),
        }
    }
}
