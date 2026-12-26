//! アプリ側。ホストにつなぎ、いなければ起動する。

use std::{
    collections::{BTreeMap, HashMap, VecDeque},
    io,
    net::Shutdown,
    os::unix::{fs::MetadataExt, net::UnixStream},
    path::PathBuf,
    sync::{
        Arc, Mutex, RwLock, RwLockWriteGuard, TryLockError,
        atomic::{AtomicU64, AtomicUsize, Ordering},
        mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    },
    thread,
    time::{Duration, Instant},
};

use kernel::TaskId;
use terminal::{Front, Listener, ListenerId, Output, PtyError, Size, Start, TerminalId};

use crate::{
    Launcher, launch, lock,
    wire::{self, Hello, Refusal, Reply, Request, ScreenId},
};

/// ホストが起動するか、終わるのを待つ時間。使われていないホストが自分で終わる間隔（host.rs の IDLE）より長くする。
const PATIENCE: Duration = Duration::from_secs(if cfg!(test) { 4 } else { 8 });

/// 開けなかった理由。`E` は、フォルダを引けなかった理由。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostError<E> {
    Folder(E),
    Pty(PtyError),
    /// 違う版のホストが使われている。止めないと、この版では開けない
    OtherVersion {
        running: usize,
    },
    /// ホストが起動しない・途中で終わった。中身は開発者向けの説明
    Lost(String),
}

/// 開けたら、シェルの大きさ（前の版のホストなら None）と、出力があったか。
type Opened = Result<(Option<Size>, bool), Refusal>;

enum Mode {
    Screen { size: Size, restart: bool },
    Read,
    Input,
}

struct Screen {
    listener: Arc<Mutex<Listener>>,
    /// 開けたかの返事を待っている相手と、この頼みへの描き直しに出力があったか（前の版のホスト用）
    waiting: Option<(Sender<Opened>, bool)>,
}

/// 1 つの接続に付いている画面。None は、切れた後。
type Screens = Mutex<Option<HashMap<ScreenId, Screen>>>;

/// 1 つの接続。手放すと切れる。
struct Link {
    identity: Identity,
    out: Sender<Vec<u8>>,
    screens: Arc<Screens>,
    asked: Arc<Asked>,
    left_running: Vec<TerminalId>,
}

/// 端末ごとに、送った順で 1 件ずつ返す。時間切れでも、その返事を次の相手に渡さない。
/// 返事には、出力を足せる版のホストかも付く。
type Asked = Mutex<BTreeMap<TerminalId, VecDeque<Sender<(Front, bool)>>>>;

/// ホストを見分けるもの。ソケットのファイルの番号と、作られた時刻（ホストは、始まるたびに作り直す）。
type Identity = (u64, i64, i64);

/// 見つけたホスト。どの版のものでも、止められる。
pub struct Found {
    stream: UnixStream,
    identity: Identity,
    protocol: u32,
    /// 動いているシェルの数
    pub running: usize,
}

pub struct Client {
    /// ソケットなどを置く所。ほかの利用者は入れない
    folder: PathBuf,
    launcher: Launcher,
    link: Mutex<Option<Arc<Link>>>,
    /// つなぐ間だけ持つ。起動を待つことがあるので、`link` は持ったまま待たない
    connecting: Mutex<()>,
    /// 開くのを頼む間は読み、`pause` は書く側で持つ。返事を待つ間は持たない（つながらないフォルダでは、長く待つ）
    opening: RwLock<()>,
    /// 起動を頼んで、返事を待っている数
    starting: AtomicUsize,
    /// 違う版で開けなかったときの、その相手。`replace` は、これだけを止める。
    /// 接続は持っておかない（つながっている間、ホストは自分で終われない）
    refused: Mutex<Option<Identity>>,
    /// `detach_all` の回数。開いている間に増えたら、その画面はもう無い
    vanished: AtomicU64,
    last_screen: AtomicU64,
    /// 画面に出しているターミナルと、その大きさ。`Request::Open` の `keep` を知らない、前の版のホストのため
    shown: Mutex<HashMap<ScreenId, (TerminalId, Size)>>,
}

/// 聞く前に、動いているコマンドに付けるもの（`Request::Busy`）。
#[derive(Default)]
struct Given {
    label: Option<String>,
    info: Option<String>,
    name: Option<String>,
    show: Option<String>,
}

impl Client {
    pub fn new(folder: PathBuf, launcher: Launcher) -> Self {
        let (link, connecting, opening, starting, refused, vanished, last_screen, shown) = Default::default();
        Self { folder, launcher, link, connecting, opening, starting, refused, vanished, last_screen, shown }
    }

    /// 画面を付ける。シェルが無ければ起動する（`Terminals::open` と同じ）。`start` は、起動するときだけ呼ぶ。
    pub fn open<E>(
        &self,
        terminal: TerminalId,
        start: impl FnOnce() -> Result<Start, E>,
        size: Size,
        restart: bool,
        listener: Listener,
    ) -> Result<ListenerId, HostError<E>> {
        let (screen, _, _) = self.attach(terminal, start, Mode::Screen { size, restart }, listener)?;
        lock(&self.shown).insert(screen, (terminal, size));
        Ok(screen)
    }

    /// 画面に出さずに付く。大きさを変えない。シェルが無ければ起動する。返すのは、番号と、シェルの大きさ。
    pub fn join<E>(
        &self,
        terminal: TerminalId,
        start: impl FnOnce() -> Result<Start, E>,
        listener: Listener,
    ) -> Result<(ListenerId, Size), HostError<E>> {
        let (screen, size, _) = self.attach(terminal, start, Mode::Read, listener)?;
        Ok((screen, size))
    }

    /// 打ち込むために付く。出力があったかを番号と一緒に返す。描き直しが届くのは前の版のホストだけ。
    pub fn join_input<E>(
        &self,
        terminal: TerminalId,
        start: impl FnOnce() -> Result<Start, E>,
        listener: Listener,
    ) -> Result<(ListenerId, bool), HostError<E>> {
        let (screen, _, has_output) = self.attach(terminal, start, Mode::Input, listener)?;
        Ok((screen, has_output))
    }

    fn attach<E>(
        &self,
        terminal: TerminalId,
        start: impl FnOnce() -> Result<Start, E>,
        mode: Mode,
        listener: Listener,
    ) -> Result<(ListenerId, Size, bool), HostError<E>> {
        let input_only = matches!(mode, Mode::Input);
        let (size, keep, restart) = match mode {
            Mode::Screen { size, restart } => (size, false, restart),
            Mode::Read | Mode::Input => {
                let shown = lock(&self.shown).values().find(|(shown, _)| *shown == terminal).map(|(_, size)| *size);
                (shown.unwrap_or(Size { cols: 80, rows: 24 }), true, false)
            }
        };
        let opening = || self.opening.read().unwrap_or_else(|e| e.into_inner());
        let lost = || HostError::Lost("the host went away".into());
        let listener = Arc::new(Mutex::new(listener));
        let before = self.vanished.load(Ordering::SeqCst);
        // 途中でホストが切れたら None
        let open = |screen, start: Option<Start>| {
            let (folder, shell, env) = match start {
                Some(Start { folder, shell, env }) => (Some(folder), shell, env),
                None => Default::default(),
            };
            Request::Open { screen, terminal, folder, shell, env, keep, input_only, size, restart }
        };
        let ask = || -> Result<_, HostError<E>> {
            let asking = opening();
            let link = self.connect(true)?.ok_or_else(lost)?;
            let screen = self.last_screen.fetch_add(1, Ordering::Relaxed);
            let request = open(screen, None);
            let answer = link.ask(screen, Some(listener.clone()), &request);
            drop(asking);
            // 頼んでから見る。この後に消えたら、`detach_all` がこの画面も外す
            let gone = || self.vanished.load(Ordering::SeqCst) != before;
            if gone() {
                self.detach(screen, usize::MAX);
            }
            let answer = answer.recv();
            if gone() {
                return Err(HostError::Lost("the screen went away while opening".into()));
            }
            Ok(answer.ok().map(|answer| (link, screen, answer)))
        };
        // つながっていたホストが、ちょうど終わるところのことがある
        let first = ask()?;
        let (link, screen, answer) = if first.is_some() { first } else { ask()? }.ok_or_else(lost)?;
        let result = match answer {
            // ホストはもう席を取っている。この後に閉じられても、続く close で止まる
            Err(Refusal::NoFolder) => {
                let asking = opening();
                match start() {
                    Ok(start) => {
                        self.starting.fetch_add(1, Ordering::SeqCst);
                        let answer = link.ask(screen, None, &open(screen, Some(start)));
                        drop(asking);
                        let answer = answer.recv();
                        self.starting.fetch_sub(1, Ordering::SeqCst);
                        answer
                    }
                    Err(e) => {
                        self.detach(screen, 0);
                        return Err(HostError::Folder(e));
                    }
                }
            }
            answer => Ok(answer),
        };
        match result {
            Ok(Ok((now, has_output))) => Ok((screen, now.unwrap_or(size), has_output)),
            Ok(Err(Refusal::Pty(e))) => {
                self.detach(screen, 0);
                Err(HostError::Pty(e))
            }
            // 切れると、待っている相手は捨てられる
            Ok(Err(Refusal::NoFolder)) | Err(_) => Err(lost()),
        }
    }

    /// 画面を外す。シェルは止めない。
    pub fn detach(&self, screen: ListenerId, drawn: usize) {
        lock(&self.shown).remove(&screen);
        if let Some(link) = self.current() {
            link.forget(screen);
            link.send(&Request::Detach { screen, drawn }, &[]);
        }
    }

    /// 付いている画面を全部外す（画面の側が、外すと言わずに消えたとき）。
    pub fn detach_all(&self) {
        self.vanished.fetch_add(1, Ordering::SeqCst);
        let Some(link) = self.current() else { return };
        let screens: Vec<_> = lock(&link.screens).iter().flat_map(HashMap::keys).copied().collect();
        screens.into_iter().for_each(|screen| self.detach(screen, usize::MAX));
    }

    pub fn drawn(&self, screen: ListenerId, drawn: usize) {
        self.send(&Request::Drawn { screen, drawn }, &[]);
    }

    /// 画面に出しているターミナル。
    pub fn shown(&self, screen: ListenerId) -> Option<TerminalId> {
        lock(&self.shown).get(&screen).map(|(terminal, _)| *terminal)
    }

    /// `reply` は、端末が自動で答えたもの。
    pub fn write(&self, screen: ListenerId, data: &[u8], reply: bool) {
        self.send(&Request::Write { screen, reply }, data);
    }

    pub fn resize(&self, screen: ListenerId, size: Size) {
        if let Some((_, shown)) = lock(&self.shown).get_mut(&screen) {
            *shown = size;
        }
        self.send(&Request::Resize { screen, size }, &[]);
    }

    /// つないだときに、もう動いていたシェル。
    pub fn left_running(&self) -> Result<Vec<TerminalId>, HostError<()>> {
        let link = self.connect(false)?;
        Ok(link.map_or_else(Vec::new, |link| link.left_running.clone()))
    }

    /// 今動いているシェル。
    pub fn running<E>(&self) -> Result<Vec<TerminalId>, HostError<E>> {
        let lost = |e: io::Error| HostError::Lost(e.to_string());
        match self.find().map_err(lost)? {
            None => Ok(vec![]),
            // 動いているものは、つないだときに届く。そのためだけに、もう 1 本つなぐ
            Some(mut found) if found.protocol == wire::PROTOCOL => match talk(&mut found.stream) {
                Ok(running) => Ok(running),
                Err(e) if absent(&e) => Ok(vec![]),
                Err(e) => Err(lost(e)),
            },
            Some(found) => Err(HostError::OtherVersion { running: found.running }),
        }
    }

    /// シェルを止める。アプリを開いてから、まだ何も開いていなくても、前から動いているものを止める。
    pub fn close<E>(&self, terminal: TerminalId) -> Result<(), HostError<E>> {
        let Some(link) = self.connect(false)? else { return Ok(()) };
        link.send(&Request::Close { terminal }, &[]);
        // 同じ接続で頼んだことは、順に行われる。後から聞いたことに返事が来たら、もう止めている
        Self::ask_front(&link, terminal, false).map(drop)
    }

    /// タスクのシェルを全部止める。
    pub fn close_tasks(&self, tasks: &[TaskId]) {
        match self.connect::<()>(false) {
            Ok(Some(link)) => tasks.iter().for_each(|&task| link.send(&Request::CloseTask { task }, &[])),
            Ok(None) => {}
            // 先に `ready` で確かめているので、ふつうは来ない
            Err(e) => log::error!("could not stop a shell: {e:?}"),
        }
    }

    /// シェルの中で、何が動いているか。ホストがいなければ、何も動いていない。
    pub fn front<E>(&self, terminal: TerminalId) -> Result<Front, HostError<E>> {
        self.connect(false)?.map_or(Ok(Front::default()), |link| Self::ask_front(&link, terminal, false))
    }

    /// 動いているコマンドに、短い文字を付ける。空なら外す。返すのは、付けた後の `front`（付けられない、前の版のホストなら、付いていない）。
    pub fn label<E>(&self, terminal: TerminalId, text: &str) -> Result<Front, HostError<E>> {
        self.give(terminal, Given { label: Some(text.into()), ..Given::default() })
    }

    /// 動いているコマンドに、見出しに出すものを付ける。ほかは `label` と同じ。
    pub fn info<E>(&self, terminal: TerminalId, info: &str) -> Result<Front, HostError<E>> {
        self.give(terminal, Given { info: Some(info.into()), ..Given::default() })
    }

    /// 動いているコマンドに、していることの短い名前を付ける。ほかは `label` と同じ。
    pub fn name<E>(&self, terminal: TerminalId, text: &str) -> Result<Front, HostError<E>> {
        self.give(terminal, Given { name: Some(text.into()), ..Given::default() })
    }

    fn give<E>(&self, terminal: TerminalId, given: Given) -> Result<Front, HostError<E>> {
        let Some(link) = self.connect(false)? else { return Ok(Front::default()) };
        Self::ask(&link, terminal, false, given).map(|(front, _)| front)
    }

    /// 中のプログラムの出力として足す。足せない、前の版のホストなら false。
    pub fn show<E>(&self, terminal: TerminalId, output: String) -> Result<bool, HostError<E>> {
        let Some(link) = self.connect(false)? else { return Ok(true) };
        Self::ask(&link, terminal, false, Given { show: Some(output), ..Given::default() }).map(|(_, shows)| shows)
    }

    /// このアプリの、今の画面にだけ、出力として足す。
    pub fn show_here(&self, terminal: TerminalId, output: &str) {
        let Some(link) = self.current() else { return };
        for (&screen, _) in lock(&self.shown).iter().filter(|(_, (shown, _))| *shown == terminal) {
            receive(&link.screens, Reply::Data { screen }, output.as_bytes());
        }
    }

    /// ホストが動いていれば、つなぐ。いなくても、起動はしない。つながっていれば true。
    pub fn reach(&self) -> bool {
        self.connect::<()>(false).is_ok_and(|link| link.is_some())
    }

    /// それぞれのシェルの中で、何が動いているか。`seen` は、利用者が見ているもの。何度も聞かれるので、つながっていなければ、つなぎに行かない。
    /// 分からなければ None（何も動いていないのとは違う）。
    pub fn fronts(&self, terminals: &[TerminalId], seen: &[TerminalId]) -> Option<Vec<Front>> {
        Self::ask_fronts(self.current()?.as_ref(), terminals, seen)
    }

    /// 印と知らせを調べる。動いているものを先に調べて絞るときも、最後まで同じ接続で聞く。
    /// `narrow` に渡すのは、つないだときに動いていた数と、アプリを開いてから画面を頼んだ回数の合計。
    /// 重複や終わったものも数えるので、もう 1 本つなぐかの目安にだけ使う。
    /// 絞れなければ `select` に空を渡す。途中で接続が切れたら None。
    pub fn watch_fronts(
        &self,
        narrow: impl FnOnce(usize) -> bool,
        select: impl FnOnce(&[TerminalId]) -> Vec<TerminalId>,
    ) -> Option<Vec<(TerminalId, Front)>> {
        let link = self.current()?;
        let opened = link.left_running.len() + self.last_screen.load(Ordering::Relaxed) as usize;
        let running = if narrow(opened) { self.running_on(&link).unwrap_or_default() } else { vec![] };
        let ids = select(&running);
        let fronts = Self::ask_fronts(&link, &ids, &[])?;
        Some(ids.into_iter().zip(fronts).collect())
    }

    /// もう 1 本つないで調べる。ソケットが別のホストに替わったり、調べる間に数が変わったりしたら使わない。
    fn running_on(&self, link: &Link) -> Option<Vec<TerminalId>> {
        let mut found = self.greet().ok()??;
        if found.identity != link.identity || found.protocol != wire::PROTOCOL {
            return None;
        }
        let running = talk(&mut found.stream).ok()?;
        (running.len() == found.running).then_some(running)
    }

    fn ask_fronts(link: &Link, terminals: &[TerminalId], seen: &[TerminalId]) -> Option<Vec<Front>> {
        let ask = |id: &TerminalId| Self::ask_front::<()>(link, *id, seen.contains(id)).ok();
        let fronts = terminals.iter().map(ask).collect::<Option<_>>();
        // 途中で切れると、残りは、何も動いていないものとして返っている
        fronts.filter(|_| lock(&link.screens).is_some())
    }

    fn ask_front<E>(link: &Link, terminal: TerminalId, seen: bool) -> Result<Front, HostError<E>> {
        Self::ask(link, terminal, seen, Given::default()).map(|(front, _)| front)
    }

    fn ask<E>(
        link: &Link,
        terminal: TerminalId,
        seen: bool,
        Given { label, info, name, show }: Given,
    ) -> Result<(Front, bool), HostError<E>> {
        // 切れたので、シェルも終わっている
        let ended = || (Front::default(), true);
        let (waiting, answer) = channel();
        {
            // 別のスレッドからも聞かれるので、登録と送信の順が入れ替わらないようにする
            let mut asked = lock(&link.asked);
            asked.entry(terminal).or_default().push_back(waiting);
            link.send(&Request::Busy { terminal, seen, label, info, name, show }, &[]);
        }
        // 聞く前に切れていたら、返事は来ない
        if lock(&link.screens).is_none() {
            return Ok(ended());
        }
        match answer.recv_timeout(PATIENCE) {
            Ok(answer) => Ok(answer),
            Err(RecvTimeoutError::Disconnected) => Ok(ended()),
            Err(RecvTimeoutError::Timeout) => Err(HostError::Lost("the host does not answer".into())),
        }
    }

    /// 動いているホストを見つける。いなければ None。返事が無いのは、いないのとは違うので、失敗にする。
    pub fn find(&self) -> io::Result<Option<Found>> {
        loop {
            match self.greet() {
                Ok(Some(found)) => return Ok(Some(found)),
                // 挨拶の間に、次のホストに入れ替わった
                Ok(None) => {}
                Err(e) if absent(&e) => return Ok(None),
                Err(e) => return Err(e),
            }
        }
    }

    fn greet(&self) -> io::Result<Option<Found>> {
        let identity = || {
            let socket = std::fs::metadata(self.folder.join("socket"))?;
            io::Result::Ok((socket.ino(), socket.ctime(), socket.ctime_nsec()))
        };
        // 頼んだばかりで、ホストがまだ数えていないものも入れる。ホストに聞く前に見る（後だと、聞いた後に開けたものが、どちらからも漏れる）
        let starting = self.starting.load(Ordering::SeqCst);
        let before = identity()?;
        let mut stream = unix_socket::connect(&self.folder)?;
        limit(&stream, Some(PATIENCE))?;
        let Hello { protocol, running } = Hello::receive(&mut stream)?;
        let running = (running as usize).max(starting);
        let found = Found { stream, identity: before, protocol, running };
        Ok((identity()? == before).then_some(found))
    }

    /// 使えるか。違う版のホストが動いていたら、失敗にする。いないのは、失敗ではない。
    pub fn ready<E>(&self) -> Result<(), HostError<E>> {
        self.connect(false).map(drop)
    }

    /// 前の版のホストが残っていて、どのシェルも何も動かしていなければ、止める。次に開くと、今の版で起動する。
    /// 前の版のままだと、アプリを更新しても、ホストの側の直しが効かない。アプリを開いた直後の、まだ何もつないでいない間に呼ぶ。
    pub fn renew(&self) -> io::Result<()> {
        let _paused = self.pause()?;
        if self.current().is_some() {
            return Ok(());
        }
        match self.find()? {
            Some(found) if !self.launcher.current(&self.folder)? && launch::idle(&self.folder, found.running)? => {
                found.stop()
            }
            _ => Ok(()),
        }
    }

    /// 違う版で開けなかったホストを、シェルごと止める。その後に現れた別のホストには触らない。
    pub fn replace(&self) -> io::Result<()> {
        let Some(refused) = lock(&self.refused).take() else { return Ok(()) };
        match self.find()? {
            Some(found) if found.identity == refused => found.stop(),
            _ => Ok(()),
        }
    }

    /// 返したものを手放すまで、このアプリからは、新しく開くのを頼ませない。もう頼んだものは、`Found::running` に入る。
    pub fn pause(&self) -> io::Result<RwLockWriteGuard<'_, ()>> {
        let start = Instant::now();
        loop {
            match self.opening.try_write() {
                Ok(paused) => return Ok(paused),
                Err(TryLockError::Poisoned(e)) => return Ok(e.into_inner()),
                Err(TryLockError::WouldBlock) if start.elapsed() < 2 * PATIENCE => {
                    thread::sleep(Duration::from_millis(10));
                }
                Err(TryLockError::WouldBlock) => return Err(io::Error::other("still asking for a terminal")),
            }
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
            match self.find().map_err(lost)? {
                Some(found) if found.protocol == wire::PROTOCOL => match Link::new(found.stream, found.identity) {
                    Ok(link) => {
                        *lock(&self.link) = Some(link.clone());
                        return Ok(Some(link));
                    }
                    Err(e) if absent(&e) => {}
                    Err(e) => return Err(lost(e)),
                },
                Some(found) if found.running > 0 || start.elapsed() > PATIENCE => {
                    let running = found.running;
                    if launch && running > 0 {
                        *lock(&self.refused) = Some(found.identity);
                    }
                    return Err(HostError::OtherVersion { running });
                }
                // 違う版だが、何も動いていない。使っているアプリがいなければ、自分で終わるので待つ
                // （止めると、この間に始まった作業まで止めてしまう）
                Some(found) => {
                    drop(found);
                    thread::sleep(Duration::from_millis(100));
                }
                None if !launch => return Ok(None),
                None if start.elapsed() > PATIENCE => return Err(HostError::Lost("the host did not start".into())),
                // 終わりかけのホストと入れ違うことがあるので、出てこなければ起動し直す
                None if launched.is_none_or(|at| at.elapsed() > PATIENCE / 2) => {
                    self.launcher.launch(&self.folder).map_err(lost)?;
                    launched = Some(Instant::now());
                }
                None => thread::sleep(Duration::from_millis(10)),
            }
        }
    }
}

/// ホストがいないか、終わるところ。
fn absent(e: &io::Error) -> bool {
    use io::ErrorKind::{BrokenPipe, ConnectionRefused, ConnectionReset, NotFound, UnexpectedEof};
    matches!(e.kind(), BrokenPipe | ConnectionRefused | ConnectionReset | NotFound | UnexpectedEof)
}

/// 読むのを待つ時間を決める。macOS は、相手がもう切っていると InvalidInput を返すので、切れたことが分かる形にする。
fn limit(stream: &UnixStream, time: Option<Duration>) -> io::Result<()> {
    stream.set_read_timeout(time).map_err(|e| match e.kind() {
        io::ErrorKind::InvalidInput => io::ErrorKind::ConnectionReset.into(),
        _ => e,
    })
}

impl Found {
    /// シェルを全部止めて、ホストを終わらせる。終わるまで待つ。
    pub fn stop(mut self) -> io::Result<()> {
        // 書けないのは、もう終わっているとき
        if io::Write::write_all(&mut self.stream, &[wire::STOP]).is_err() {
            return Ok(());
        }
        match io::Read::read(&mut self.stream, &mut [0]) {
            Err(e) if timed_out(&e) => Err(e),
            _ => Ok(()),
        }
    }
}

fn timed_out(e: &io::Error) -> bool {
    matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut)
}

/// 話し始める。返るのは、動いているシェル。
fn talk(stream: &mut UnixStream) -> io::Result<Vec<TerminalId>> {
    io::Write::write_all(stream, &[wire::TALK])?;
    wire::read(stream).map(|(running, _)| running)
}

impl Link {
    fn new(mut stream: UnixStream, identity: Identity) -> io::Result<Arc<Self>> {
        let left_running = talk(&mut stream)?;
        limit(&stream, None)?;
        let out = wire::outbox(stream.try_clone()?);
        let screens: Arc<Screens> = Arc::new(Mutex::new(Some(HashMap::new())));
        let asked = Arc::new(Asked::default());
        let (receiving, answered) = (screens.clone(), asked.clone());
        thread::spawn(move || {
            let mut reader = io::BufReader::new(&stream);
            while let Ok((reply, body)) = wire::read(&mut reader) {
                match reply {
                    Reply::Busy { terminal, shows, front } => {
                        let mut asked = lock(&answered);
                        if let Some(queue) = asked.get_mut(&terminal) {
                            if let Some(asker) = queue.pop_front() {
                                let _ = asker.send((front, shows));
                            }
                            if queue.is_empty() {
                                asked.remove(&terminal);
                            }
                        }
                    }
                    reply => receive(&receiving, reply, &body),
                }
            }
            // ホストが終わったので、シェルも全部終わっている
            log::warn!("the terminal host went away");
            for (_, screen) in lock(&receiving).take().into_iter().flatten() {
                if screen.waiting.is_none() {
                    lock(&screen.listener)(Output::Lost);
                }
            }
            lock(&answered).clear();
            let _ = stream.shutdown(Shutdown::Both);
        });
        Ok(Arc::new(Self { identity, out, screens, asked, left_running }))
    }

    fn send(&self, request: &Request, body: &[u8]) {
        let _ = self.out.send(wire::frame(request, &[body]));
    }

    /// 開くのを頼む。返事は、返した口に届く。切れていたら、口は捨てられる。
    /// `listener` は、最初に頼むときに渡す。2 度目からは、その間に外された画面なら頼まない。
    fn ask(&self, screen: ScreenId, listener: Option<Arc<Mutex<Listener>>>, request: &Request) -> Receiver<Opened> {
        let (waiting, answer) = channel();
        let waiting = Some((waiting, false));
        let mut screens = lock(&self.screens);
        let Some(screens) = &mut *screens else { return answer };
        if let Some(listener) = listener {
            // 返事を待つ印と一緒に入れる。別々にすると、間に切れたときに、開いていない画面に終わりを知らせてしまう
            screens.insert(screen, Screen { listener, waiting });
        } else if let Some(screen) = screens.get_mut(&screen) {
            screen.waiting = waiting;
        } else {
            return answer;
        }
        self.send(request, &[]);
        answer
    }

    fn forget(&self, screen: ScreenId) {
        lock(&self.screens).as_mut().map(|s| s.remove(&screen));
    }
}

fn receive(screens: &Screens, reply: Reply, body: &[u8]) {
    let mut screens = lock(screens);
    let Some(screens) = &mut *screens else { return };
    // 外した後に届いたものは捨てる
    let show = |screen, output: Output| {
        if let Some(screen) = screens.get(&screen) {
            lock(&screen.listener)(output);
        }
    };
    match reply {
        Reply::Redraw { screen, seen } => {
            if let Some(screen) = screens.get_mut(&screen) {
                if let Some((_, has_output)) = &mut screen.waiting {
                    *has_output = !body.is_empty();
                }
                let (seen, unseen) = body.split_at(seen.min(body.len()));
                lock(&screen.listener)(Output::Redraw { seen, unseen });
            }
        }
        Reply::Data { screen } => show(screen, Output::Data(body)),
        Reply::Exit { screen } => {
            show(screen, Output::Exit);
            // ホストが続けて切れても、2 度は知らせない。開いている途中（もう終わっていたシェル）なら、返事を待つ
            if screens.get(&screen).is_some_and(|s| s.waiting.is_none()) {
                screens.remove(&screen);
            }
        }
        Reply::Busy { .. } => {}
        Reply::Opened { screen, result, size, has_output } => {
            if let Some((waiting, redrawn)) = screens.get_mut(&screen).and_then(|s| s.waiting.take()) {
                let _ = waiting.send(result.map(|()| (size, has_output || redrawn)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 取り違えると、ホストが落ちただけで、タブの並びが全部消える。
    #[test]
    fn a_host_that_vanished_is_not_taken_for_a_shell_that_exited() {
        let (app, mut host) = UnixStream::pair().unwrap();
        io::Write::write_all(&mut host, &wire::frame(&Vec::<TerminalId>::new(), &[])).unwrap();
        let link = Link::new(app, (0, 0, 0)).unwrap();
        let (heard, hear) = channel();
        for (screen, heard) in [(1, heard.clone()), (2, heard)] {
            let listener: Listener = Box::new(move |o| heard.send((screen, o == Output::Exit)).unwrap());
            let screen_of = Screen { listener: Arc::new(Mutex::new(listener)), waiting: None };
            lock(&link.screens).as_mut().unwrap().insert(screen, screen_of);
        }
        io::Write::write_all(&mut host, &wire::frame(&Reply::Exit { screen: 1 }, &[])).unwrap();
        assert_eq!(hear.recv(), Ok((1, true)));
        drop(host);
        assert_eq!(hear.recv(), Ok((2, false)));
    }

    /// 止めたことにすると、ペインだけが消えて、戻れないシェルが残る。
    #[test]
    fn a_reply_to_an_earlier_question_does_not_confirm_close() {
        let (app, mut host) = UnixStream::pair().unwrap();
        io::Write::write_all(&mut host, &wire::frame(&Vec::<TerminalId>::new(), &[])).unwrap();
        let launcher = Launcher { program: "/no/such".into(), argument: "", environment: &[], app: "test".into() };
        let client = Client::new("/no/such".into(), launcher);
        *lock(&client.link) = Some(Link::new(app, (0, 0, 0)).unwrap());
        let terminal = TerminalId { task: TaskId(1), number: 1 };
        limit(&host, Some(PATIENCE)).unwrap();
        io::Read::read_exact(&mut host, &mut [0]).unwrap(); // TALK
        thread::scope(|scope| {
            let earlier = scope.spawn(|| client.front::<()>(terminal));
            assert!(matches!(wire::read(&mut host).unwrap().0, Request::Busy { .. }));
            let closed = scope.spawn(|| client.close::<()>(terminal));
            assert!(matches!(wire::read(&mut host).unwrap().0, Request::Close { .. }));
            assert!(matches!(wire::read(&mut host).unwrap().0, Request::Busy { .. }));
            let front = Front { busy: true, ..Front::default() };
            io::Write::write_all(&mut host, &wire::frame(&Reply::Busy { terminal, shows: true, front }, &[])).unwrap();
            assert!(earlier.join().unwrap().unwrap().busy);
            assert!(matches!(closed.join().unwrap(), Err(HostError::Lost(_))));
        });
    }

    #[test]
    fn a_shell_that_starts_while_the_host_is_being_asked_is_counted() {
        let folder = tempfile::tempdir().unwrap();
        let listener = unix_socket::listen(folder.path()).unwrap();
        let launcher = Launcher { program: "/no/such".into(), argument: "", environment: &[], app: "test".into() };
        let client = Client::new(folder.path().into(), launcher);
        client.starting.store(1, Ordering::SeqCst);
        thread::scope(|scope| {
            scope.spawn(|| {
                let (mut stream, _) = listener.accept().unwrap();
                // ホストが数えた後、返事が届く前に、開き終わる
                client.starting.store(0, Ordering::SeqCst);
                Hello { protocol: wire::PROTOCOL, running: 0 }.send(&mut stream).unwrap();
                // アプリが切るまで返らない。先に切ると、もう終わったホストに見える
                io::Read::read(&mut stream, &mut [0]).unwrap();
            });
            assert_eq!(client.find().unwrap().unwrap().running, 1);
        });
    }
}
