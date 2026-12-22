//! アプリ側。ホストにつなぎ、いなければ起動する。

use std::{
    collections::HashMap,
    io,
    net::Shutdown,
    os::unix::net::UnixStream,
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
        mpsc::{Sender, channel},
    },
    thread,
    time::{Duration, Instant},
};

use kernel::TaskId;
use terminal::{Listener, ListenerId, Output, PtyError, Size};

use crate::{
    Launcher, lock,
    wire::{self, Hello, Refusal, Reply, Request, ScreenId},
};

/// ホストが起動するか、終わるのを待つ時間。
const PATIENCE: Duration = Duration::from_secs(5);

/// 開けなかった理由。`E` は、フォルダを引けなかった理由。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostError<E> {
    Folder(E),
    Pty(PtyError),
    /// 前の版のホストで、シェルが動いている。止めないと、この版では開けない
    OtherVersion {
        running: usize,
    },
    /// ホストが起動しない・途中で終わった。中身は開発者向けの説明
    Lost(String),
}

struct Screen {
    listener: Listener,
    /// 開けたかの返事を待っている相手
    waiting: Option<Sender<Result<(), Refusal>>>,
}

/// 1 つの接続に付いている画面。None は、切れた後。
type Screens = Mutex<Option<HashMap<ScreenId, Screen>>>;

/// 1 つの接続。手放すと切れる。
struct Link {
    out: Sender<Vec<u8>>,
    screens: Arc<Screens>,
}

pub struct Client {
    /// ソケットなどを置く所。ほかの利用者は入れない
    folder: PathBuf,
    launcher: Launcher,
    link: Mutex<Option<Arc<Link>>>,
    /// つなぐ間だけ持つ。起動を待つことがあるので、`link` は持ったまま待たない
    connecting: Mutex<()>,
    last_screen: AtomicU64,
}

impl Client {
    pub fn new(folder: PathBuf, launcher: Launcher) -> Self {
        let (link, connecting, last_screen) = Default::default();
        Self { folder, launcher, link, connecting, last_screen }
    }

    /// 画面を付ける。シェルが無ければ起動する（`Terminals::open` と同じ）。
    /// `folder` を引けなくても、動いているシェルには戻れる。
    pub fn open<E>(
        &self,
        task: TaskId,
        folder: Result<String, E>,
        size: Size,
        restart: bool,
        listener: Listener,
    ) -> Result<ListenerId, HostError<E>> {
        let lost = || HostError::Lost("the host went away".into());
        let link = self.connect(true)?.ok_or_else(lost)?;
        let screen = self.last_screen.fetch_add(1, Ordering::Relaxed);
        let (waiting, answer) = channel();
        lock(&link.screens).as_mut().ok_or_else(lost)?.insert(screen, Screen { listener, waiting: Some(waiting) });
        let (folder, unknown) = match folder {
            Ok(folder) => (Some(folder), None),
            Err(e) => (None, Some(e)),
        };
        link.send(&Request::Open { screen, task, folder, size, restart }, &[]);
        // 切れたら、待っている相手は捨てられる
        match (answer.recv(), unknown) {
            (Ok(Ok(())), _) => Ok(screen),
            (Ok(Err(Refusal::NoFolder)), Some(e)) => Err(HostError::Folder(e)),
            (Ok(Err(Refusal::Pty(e))), _) => Err(HostError::Pty(e)),
            (Ok(Err(Refusal::NoFolder)), None) | (Err(_), _) => Err(lost()),
        }
    }

    /// 画面を外す。シェルは止めない。
    pub fn detach(&self, screen: ListenerId, drawn: usize) {
        if let Some(link) = self.current() {
            lock(&link.screens).as_mut().map(|s| s.remove(&screen));
            link.send(&Request::Detach { screen, drawn }, &[]);
        }
    }

    /// 付いている画面を全部外す（画面の側が、外すと言わずに消えたとき）。
    pub fn detach_all(&self) {
        let Some(link) = self.current() else { return };
        let screens: Vec<_> = lock(&link.screens).iter().flat_map(HashMap::keys).copied().collect();
        screens.into_iter().for_each(|screen| self.detach(screen, usize::MAX));
    }

    pub fn drawn(&self, screen: ListenerId, drawn: usize) {
        self.send(&Request::Drawn { screen, drawn }, &[]);
    }

    pub fn write(&self, task: TaskId, data: &[u8]) {
        self.send(&Request::Write { task }, data);
    }

    pub fn resize(&self, task: TaskId, size: Size) {
        self.send(&Request::Resize { task, size }, &[]);
    }

    /// シェルを止める。アプリを開いてから、まだ何も開いていなくても、前から動いているものを止める。
    pub fn close(&self, task: TaskId) {
        match self.connect::<()>(false) {
            Ok(Some(link)) => link.send(&Request::Close { task }, &[]),
            Ok(None) => {}
            // 前の版のホストのシェルは、番号では止められない。「完全に終了」で止まる
            Err(e) => log::error!("could not stop the shell of a removed task: {e:?}"),
        }
    }

    /// 動いているシェルの数。前の版のホストのものも数える。
    pub fn running(&self) -> usize {
        self.greet().map_or(0, |(_, hello)| hello.running as usize)
    }

    /// シェルを全部止めて、ホストを終わらせる。前の版のホストも止める。
    pub fn stop(&self) -> io::Result<()> {
        let _connecting = lock(&self.connecting);
        match self.greet() {
            Ok((stream, _)) => stop(stream),
            // いない
            Err(_) => Ok(()),
        }
    }

    fn current(&self) -> Option<Arc<Link>> {
        lock(&self.link).clone().filter(|link| lock(&link.screens).is_some())
    }

    fn send(&self, request: &Request, body: &[u8]) {
        if let Some(link) = self.current() {
            link.send(request, body);
        }
    }

    /// つながっていなければつなぐ。ホストがいないときは、`launch` なら起動し、そうでなければ None。
    fn connect<E>(&self, launch: bool) -> Result<Option<Arc<Link>>, HostError<E>> {
        let _connecting = lock(&self.connecting);
        if let Some(link) = self.current() {
            return Ok(Some(link));
        }
        let lost = |e: io::Error| HostError::Lost(e.to_string());
        let start = Instant::now();
        let mut launched = None::<Instant>;
        loop {
            match self.greet() {
                Ok((stream, hello)) if hello.protocol == wire::PROTOCOL => {
                    let link = Link::new(stream).map_err(lost)?;
                    *lock(&self.link) = Some(link.clone());
                    return Ok(Some(link));
                }
                Ok((_, hello)) if hello.running > 0 => {
                    return Err(HostError::OtherVersion { running: hello.running as usize });
                }
                // 前の版だが、何も動いていない
                Ok((stream, _)) => stop(stream).map_err(lost)?,
                Err(_) if !launch => return Ok(None),
                Err(e) if start.elapsed() > PATIENCE => return Err(lost(e)),
                // 終わりかけのホストと入れ違うことがあるので、出てこなければ起動し直す
                Err(_) if launched.is_none_or(|at| at.elapsed() > PATIENCE / 2) => {
                    self.launcher.launch(&self.folder).map_err(lost)?;
                    launched = Some(Instant::now());
                }
                Err(_) => thread::sleep(Duration::from_millis(10)),
            }
        }
    }

    fn greet(&self) -> io::Result<(UnixStream, Hello)> {
        let mut stream = wire::through_short_path(&self.folder, |path| UnixStream::connect(path))?;
        stream.set_read_timeout(Some(PATIENCE))?;
        let hello = Hello::receive(&mut stream)?;
        Ok((stream, hello))
    }
}

/// 止め終わる（切れる）まで待つ。
fn stop(mut stream: UnixStream) -> io::Result<()> {
    io::Write::write_all(&mut stream, &[wire::STOP])?;
    match io::Read::read(&mut stream, &mut [0]) {
        Err(e) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => Err(e),
        _ => Ok(()),
    }
}

impl Link {
    fn new(mut stream: UnixStream) -> io::Result<Arc<Self>> {
        stream.set_read_timeout(None)?;
        io::Write::write_all(&mut stream, &[wire::TALK])?;
        let out = wire::outbox(stream.try_clone()?);
        let screens: Arc<Screens> = Arc::new(Mutex::new(Some(HashMap::new())));
        let receiving = screens.clone();
        thread::spawn(move || {
            let mut reader = io::BufReader::new(&stream);
            while let Ok((reply, body)) = wire::read(&mut reader) {
                receive(&receiving, reply, &body);
            }
            // ホストが終わったので、シェルも全部終わっている
            for (_, screen) in lock(&receiving).take().into_iter().flatten() {
                if screen.waiting.is_none() {
                    (screen.listener)(Output::Exit);
                }
            }
            let _ = stream.shutdown(Shutdown::Both);
        });
        Ok(Arc::new(Self { out, screens }))
    }

    fn send(&self, request: &Request, body: &[u8]) {
        let _ = self.out.send(wire::frame(request, &[body]));
    }
}

fn receive(screens: &Screens, reply: Reply, body: &[u8]) {
    let mut screens = lock(screens);
    let Some(screens) = &mut *screens else { return };
    // 外した後に届いたものは捨てる
    let show = |screen, output: Output| {
        if let Some(screen) = screens.get(&screen) {
            (screen.listener)(output);
        }
    };
    match reply {
        Reply::Redraw { screen, seen } => {
            let (seen, unseen) = body.split_at(seen.min(body.len()));
            show(screen, Output::Redraw { seen, unseen });
        }
        Reply::Data { screen } => show(screen, Output::Data(body)),
        Reply::Exit { screen } => show(screen, Output::Exit),
        Reply::Opened { screen, result } => {
            let failed = result.is_err();
            if let Some(waiting) = screens.get_mut(&screen).and_then(|s| s.waiting.take()) {
                let _ = waiting.send(result);
            }
            if failed {
                screens.remove(&screen);
            }
        }
    }
}
