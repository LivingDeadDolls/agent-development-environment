//! ターミナルのセッション。画面が付いていなくても動き続ける。

mod history;
mod pty;
mod session;
mod settings;
mod status;
mod watch;

pub use history::text;
pub use pty::{OnExit, OnOutput, Pty, PtyError, PtyProcess, Size, Start};
pub use session::{Listener, ListenerId, Output};
pub use settings::{cleared, pastes, reset};
pub use status::{Run, Status, plain};
pub use watch::{News, Said, Watch};

use std::{
    collections::BTreeMap,
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

use kernel::TaskId;
use serde::{Deserialize, Serialize};
use session::Session;

/// ターミナルの番号。1 つのタスクに、いくつでも持てる。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct TerminalId {
    pub task: TaskId,
    /// タスクの中での番号。決めるのは呼ぶ側
    pub number: u32,
}

/// シェルの中で、前面にあるもの。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Front {
    /// コマンドが動いているか、途中で止めてある（Ctrl-Z）
    pub busy: bool,
    /// そのコマンドの名前。動いていないか、分からなければ None
    #[serde(default)]
    pub command: Option<String>,
    /// そのコマンドが付けた題。付けていなければ None
    #[serde(default)]
    pub title: Option<String>,
    /// 外（プラグインなど）から、そのコマンドに付けた短い文字（使っているアカウントの名前など）
    #[serde(default)]
    pub label: Option<String>,
    /// 外（プラグインなど）から、そのコマンドに付けた、見出しに出すもの。形は付ける側が決め、ここでは読まない
    #[serde(default)]
    pub info: Option<String>,
    /// 外（プラグインなど）から、そのコマンドに付けた、していることの短い名前。タブに出す
    #[serde(default)]
    pub name: Option<String>,
    /// 最後の作業（指示 1 つ分）。状態を知らせないプログラムと、前の版のホストからは None
    #[serde(default)]
    pub run: Option<Run>,
    /// プログラムが知らせた状態
    #[serde(default, deserialize_with = "status::known")]
    pub status: Option<Status>,
    /// その状態の説明（何の確認を待っているかなど）
    #[serde(default)]
    pub message: Option<String>,
    /// そのコマンド（動いていなければ、シェル）のプロセスグループ。前の版のホストからは None。今いるフォルダは、これを使って
    /// アプリの側で調べる。つながらないネットワークのフォルダにいると返事が無く、ホストで調べると、ほかのシェルまで止まる
    #[serde(default)]
    pub foreground: Option<i32>,
    /// 状態か説明が変わった回数。前の版のホストからは 0
    #[serde(default)]
    pub changes: u32,
    /// 最後の結果。`status` と違い、利用者が見ても、プログラムが終わっても残る。前の版のホストからは None
    #[serde(default, deserialize_with = "status::known")]
    pub result: Option<Status>,
}

/// 明るい・暗いが切り替わった知らせ（mode 2031）の始まり。画面が送る（ui/src/features/terminal/screen.ts）。
const SCHEME: &[u8] = b"\x1b[?997;";

#[derive(Default)]
struct Slot {
    /// 起動している間だけ持つ。起動は遅いことがある（ネットワーク上のフォルダなど）ので、`session` は持ったまま待たない
    starting: Mutex<()>,
    /// `session` を取る順番の札。大量の出力のスレッドは、放した直後にまた取るので、札が無いと入力や画面の操作に
    /// 順番が回らず、画面全体が秒単位で固まる
    turn: Mutex<()>,
    session: Mutex<Session>,
    /// 閉じられた。起動の途中だったシェルは、起動し終わったところで止める
    closed: AtomicBool,
}

impl Slot {
    fn session(&self) -> MutexGuard<'_, Session> {
        let _turn = lock(&self.turn);
        lock(&self.session)
    }

    /// シェルを止めて、付いている画面に終わりを知らせる。
    fn close(&self) {
        self.closed.store(true, Ordering::SeqCst);
        self.session().exit();
    }
}

/// 開けなかった理由。フォルダを引くのは呼ぶ側なので、その失敗はそのまま返す。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpenError<E> {
    Folder(E),
    Pty(PtyError),
}

/// 開くターミナルの席。取った後に `close` したら、これで開いたシェルも止まる。
pub struct Reservation(Arc<Slot>);

pub struct Terminals {
    pty: Box<dyn Pty>,
    slots: Mutex<BTreeMap<TerminalId, Arc<Slot>>>,
    last_listener: AtomicU64,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Terminals {
    pub fn new(pty: Box<dyn Pty>) -> Self {
        Self { pty, slots: Mutex::default(), last_listener: AtomicU64::default() }
    }

    pub fn reserve(&self, terminal: TerminalId) -> Reservation {
        Reservation(lock(&self.slots).entry(terminal).or_default().clone())
    }

    /// 画面を付ける。まだシェルが無ければ `start` で起動する。`start` は起動するときだけ呼ぶ
    /// （保存先が読めなくても、動いているシェルには戻れるように）。
    /// 終わったシェルなら、最後の画面と終わりを知らせるだけで、`restart` のときだけ新しく起動する（見ていない間の出力を失わない）。
    pub fn open<E>(
        &self,
        Reservation(slot): &Reservation,
        start: impl FnOnce() -> Result<Start, E>,
        size: Size,
        restart: bool,
        listener: Listener,
    ) -> Result<ListenerId, OpenError<E>> {
        self.join(slot, start, size, restart, false, |session, id| {
            session.attach(id, listener);
            id
        })
    }

    /// 画面を付けずに、直前までの出力を受け取る。打ち込むだけなら、出力があったかだけを番号と一緒に返す。
    /// `size` は、シェルを起動するときだけ使う。使い終えたら `detach` する。
    pub fn glance<E>(
        &self,
        Reservation(slot): &Reservation,
        start: impl FnOnce() -> Result<Start, E>,
        size: Size,
        input_only: bool,
        listener: Listener,
    ) -> Result<(ListenerId, bool), OpenError<E>> {
        self.join(slot, start, size, false, true, |session, id| (id, session.glance(id, input_only, listener)))
    }

    fn join<E, T>(
        &self,
        slot: &Arc<Slot>,
        start: impl FnOnce() -> Result<Start, E>,
        size: Size,
        restart: bool,
        glance: bool,
        attach: impl FnOnce(&mut Session, ListenerId) -> T,
    ) -> Result<T, OpenError<E>> {
        let id = self.last_listener.fetch_add(1, Ordering::Relaxed);
        let _starting = lock(&slot.starting);
        {
            let mut session = slot.session();
            if session.process().is_some() || (session.exited() && !restart) {
                if !glance {
                    session.resize(size);
                }
                return Ok(attach(&mut session, id));
            }
        }
        let start = start().map_err(OpenError::Folder)?;
        let attached = {
            let mut session = slot.session();
            *session = Session::default();
            session.resize(size);
            attach(&mut session, id)
        };
        // 弱い参照で持つ。強いと、シェルとセッションが互いを持ち合い、セッションを手放してもシェルが残る
        let (out, end) = (Arc::downgrade(slot), Arc::downgrade(slot));
        let started = self.pty.spawn(
            &start,
            size,
            Box::new(move |data| {
                if let Some(slot) = out.upgrade() {
                    slot.session().output(data);
                }
            }),
            Box::new(move || {
                if let Some(slot) = end.upgrade() {
                    slot.session().exit();
                }
            }),
        );
        let mut session = slot.session();
        match started {
            Ok(process) => {
                session.started(process);
                if slot.closed.load(Ordering::SeqCst) {
                    session.exit();
                }
            }
            Err(e) => {
                session.detach(id, 0);
                return Err(OpenError::Pty(e));
            }
        }
        Ok(attached)
    }

    /// まだ何も起動していなければ None。
    fn with<T>(&self, terminal: TerminalId, act: impl FnOnce(&mut Session) -> T) -> Option<T> {
        let slot = lock(&self.slots).get(&terminal).cloned()?;
        Some(act(&mut slot.session()))
    }

    /// 画面を外す。シェルは止めない。`drawn` は、付いてから描き終えたバイト数（分からなければ usize::MAX）。
    pub fn detach(&self, terminal: TerminalId, id: ListenerId, drawn: usize) {
        self.with(terminal, |s| s.detach(id, drawn));
    }

    /// 端末の大きさ。まだ何も起動していなければ None。
    pub fn size(&self, terminal: TerminalId) -> Option<Size> {
        self.with(terminal, |s| s.size())?
    }

    /// シェルが動いているか、起動の途中のもの。
    pub fn running(&self) -> Vec<TerminalId> {
        let slots: Vec<_> = lock(&self.slots).iter().map(|(id, slot)| (*id, slot.clone())).collect();
        let running = |slot: &Slot| slot.starting.try_lock().is_err() || slot.session().process().is_some();
        slots.into_iter().filter(|(_, slot)| running(slot)).map(|(id, _)| id).collect()
    }

    /// シェルを止めて、最後の画面も捨てる。起動の途中なら、起動し終わったところで止まる。
    pub fn close(&self, terminal: TerminalId) {
        let slot = lock(&self.slots).remove(&terminal);
        if let Some(slot) = slot {
            slot.close();
        }
    }

    /// タスクのシェルを全部止める。
    pub fn close_task(&self, task: TaskId) {
        let closed: Vec<_> = lock(&self.slots).extract_if(.., |id, _| id.task == task).collect();
        closed.iter().for_each(|(_, slot)| slot.close());
    }

    /// `seen` は、利用者がこのターミナルを見ているか。見たら、作業の結果（完了・エラー）は消える。
    pub fn front(&self, terminal: TerminalId, seen: bool) -> Front {
        self.with(terminal, |s| s.front(seen)).unwrap_or_default()
    }

    /// 今動いているコマンドに、短い文字を付ける。空なら外す。何も動いていなければ、付かない。
    pub fn label(&self, terminal: TerminalId, text: &str) {
        self.with(terminal, |s| s.label(text));
    }

    /// 今動いているコマンドに、見出しに出すものを付ける。空なら外す。何も動いていなければ、付かない。
    pub fn info(&self, terminal: TerminalId, info: &str) {
        self.with(terminal, |s| s.info(info));
    }

    /// 今動いているコマンドに、していることの短い名前を付ける。空なら外す。何も動いていなければ、付かない。
    pub fn name(&self, terminal: TerminalId, text: &str) {
        self.with(terminal, |s| s.name(text));
    }

    /// 中のプログラムの出力として足す（画面を消す、入力の形を戻すなど）。シェルが動いていなければ、何もしない。
    pub fn show(&self, terminal: TerminalId, output: &[u8]) {
        self.with(terminal, |s| {
            if s.process().is_some() {
                s.show(output);
            }
        });
    }

    /// 全部のシェルを止めて、終わるまで待つ。
    pub fn close_all(&self) {
        let slots = std::mem::take(&mut *lock(&self.slots));
        slots.values().for_each(|slot| slot.close());
        // 起動の途中のものは、起動し終わって止まるまで待つ。フォルダにつながらないなど、長く待つものは諦める（まだシェルは無い）
        let start = Instant::now();
        while slots.values().any(|slot| slot.starting.try_lock().is_err()) && start.elapsed() < Duration::from_secs(2) {
            std::thread::sleep(Duration::from_millis(10));
        }
        self.pty.settle();
    }

    /// 画面が、付いてから合計 `bytes` バイトまで描き終えた。知らせないと、遅れているとみなして送るのをやめる。
    pub fn drawn(&self, terminal: TerminalId, id: ListenerId, bytes: usize) {
        self.with(terminal, |s| s.drawn(id, bytes));
    }

    /// 画面 `id` から打ち込む。終わったシェルの画面からは、その後に開き直したシェルに届かない。`resize` も同じ。
    /// `reply` は、端末への問い合わせに自動で答えたもの。同じ出力が全部の画面に届くので、1 つの画面のものだけを受ける。
    pub fn write(&self, terminal: TerminalId, id: ListenerId, data: &[u8], reply: bool) {
        self.with(terminal, |s| {
            if let Some(process) = s.process().filter(|_| if reply { s.answers(id) } else { s.has(id) }) {
                if reply && data.starts_with(SCHEME) && !s.wants_scheme() {
                    return;
                }
                process.write(data);
            }
        });
    }

    pub fn resize(&self, terminal: TerminalId, id: ListenerId, size: Size) {
        self.with(terminal, |s| {
            if s.has(id) {
                s.resize(size);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIRST: TerminalId = TerminalId { task: TaskId(1), number: 1 };
    const OTHER: TerminalId = TerminalId { task: TaskId(2), number: 1 };
    const SIZE: Size = Size { cols: 80, rows: 24 };

    fn folder(path: &str) -> impl FnOnce() -> Result<Start, &'static str> {
        move || Ok(Start { folder: path.into(), ..Start::default() })
    }

    /// 起動したシェル 1 つの、出力と終わりを起こす口と、手放されたかを見る口。
    struct Shell {
        out: OnOutput,
        exit: Option<OnExit>,
        alive: std::sync::Weak<()>,
        typed: Arc<Mutex<Vec<u8>>>,
    }

    type Started = Arc<Mutex<Vec<Shell>>>;

    struct FakePty(Started);
    struct FakeProcess {
        _alive: Arc<()>,
        typed: Arc<Mutex<Vec<u8>>>,
    }

    impl Pty for FakePty {
        fn spawn(&self, start: &Start, _: Size, out: OnOutput, exit: OnExit) -> Result<Box<dyn PtyProcess>, PtyError> {
            if start.folder == "/gone" {
                return Err(PtyError::FolderMissing("/gone".into()));
            }
            let (alive, typed) = (Arc::new(()), Arc::default());
            let shell = Shell { out, exit: Some(exit), alive: Arc::downgrade(&alive), typed: Arc::clone(&typed) };
            self.0.lock().unwrap().push(shell);
            Ok(Box::new(FakeProcess { _alive: alive, typed }))
        }
    }

    impl PtyProcess for FakeProcess {
        fn write(&self, data: &[u8]) {
            self.typed.lock().unwrap().extend(data);
        }
        fn resize(&self, _: Size) {}
        fn busy(&self) -> bool {
            self.typed.lock().unwrap().starts_with(b"busy")
        }
        fn command(&self) -> Option<String> {
            self.busy().then(|| "busy".into())
        }
    }

    fn terminals() -> (Terminals, Started) {
        let started = Started::default();
        (Terminals::new(Box::new(FakePty(started.clone()))), started)
    }

    /// 届いたものを、1 回ずつ分けて記録する画面。
    fn screen() -> (Listener, Arc<Mutex<Vec<String>>>) {
        let seen = Arc::new(Mutex::new(vec![]));
        let log = seen.clone();
        let text = |d: &[u8]| String::from_utf8(d.to_vec()).unwrap();
        let listener = move |o: Output| {
            log.lock().unwrap().push(match o {
                Output::Redraw { seen, unseen } => format!("<redraw>{}|{}", text(seen), text(unseen)),
                Output::Data(d) => text(d),
                Output::Exit | Output::Lost => "<exit>".into(),
            });
        };
        (Box::new(listener), seen)
    }

    #[test]
    fn a_reopened_screen_gets_the_earlier_output_first() {
        let (t, started) = terminals();
        let (first, seen) = screen();
        let id = t.open(&t.reserve(FIRST), folder("/w"), SIZE, false, first).unwrap();
        let emit = |text: &str| (started.lock().unwrap()[0].out)(text.as_bytes());
        emit("a");
        t.detach(FIRST, id, 1);
        emit("b");
        assert_eq!(*seen.lock().unwrap(), ["<redraw>|", "a"]);

        let (second, seen) = screen();
        t.open(&t.reserve(FIRST), folder("/w"), SIZE, false, second).unwrap();
        // 遅れて届いた古い画面の片付けは、新しい画面を外さない
        t.detach(FIRST, id, 1);
        emit("c");
        assert_eq!(*seen.lock().unwrap(), ["<redraw>a|b", "c"]);
        assert_eq!(started.lock().unwrap().len(), 1);
    }

    #[test]
    fn a_status_lasts_while_its_program_runs_and_a_result_until_it_is_seen() {
        let (t, started) = terminals();
        let id = t.open(&t.reserve(FIRST), folder("/w"), SIZE, false, screen().0).unwrap();
        let emit = |text: &str| (started.lock().unwrap()[0].out)(text.as_bytes());
        let status = |seen| t.front(FIRST, seen).status;
        emit("\x1b]7501;?\x07");
        let typed = started.lock().unwrap()[0].typed.clone();
        assert_eq!(std::mem::take(&mut *typed.lock().unwrap()), status::ANSWER);

        t.write(FIRST, id, b"busy", false);
        emit("\x1b]7501;state=working\x07");
        assert_eq!([status(true), status(false)], [Some(Status::Working); 2]);
        // 何も言わずに終わって、プロンプトに戻った
        typed.lock().unwrap().clear();
        assert_eq!(status(false), None);
        emit("\x1b]7501;state=done\x07");
        assert_eq!([false, false, true, false].map(status), [Some(Status::Done), Some(Status::Done), None, None]);
    }

    #[test]
    fn what_a_vanished_screen_got_counts_as_seen() {
        let (t, started) = terminals();
        let (gone, seen) = screen();
        let id = t.open(&t.reserve(FIRST), folder("/w"), SIZE, false, gone).unwrap();
        t.detach(FIRST, id, usize::MAX);
        (started.lock().unwrap()[0].out)(b"later");
        assert_eq!(*seen.lock().unwrap(), ["<redraw>|"]);
        let (next, seen) = screen();
        t.open(&t.reserve(FIRST), folder("/w"), SIZE, false, next).unwrap();
        assert_eq!(*seen.lock().unwrap(), ["<redraw>|later"]);
    }

    #[test]
    fn a_running_shell_is_reachable_even_when_its_folder_cannot_be_looked_up() {
        let (t, _) = terminals();
        let unreadable = || Err("no database");
        let failed = t.open(&t.reserve(FIRST), unreadable, SIZE, false, screen().0);
        assert_eq!(failed, Err(OpenError::Folder("no database")));
        t.open(&t.reserve(FIRST), folder("/w"), SIZE, false, screen().0).unwrap();
        assert!(t.open(&t.reserve(FIRST), unreadable, SIZE, false, screen().0).is_ok());
    }

    #[test]
    fn typing_is_not_starved_by_a_flood_of_output() {
        let (t, started) = terminals();
        let id = t.open(&t.reserve(FIRST), folder("/w"), SIZE, false, Box::new(|_| {})).unwrap();
        let shell = started.lock().unwrap().remove(0);
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let stopped = stop.clone();
        let start = std::time::Instant::now();
        let flood = std::thread::spawn(move || {
            // 入力が待たされ続けても、テストは終わるように
            while !stopped.load(Ordering::SeqCst) && start.elapsed() < std::time::Duration::from_secs(15) {
                (shell.out)(&[b'x'; 64 * 1024]);
            }
        });
        // 札が無いと、1 回で秒単位の待ちになる
        for _ in 0..20 {
            t.write(FIRST, id, b"\x03", false);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        let elapsed = start.elapsed();
        stop.store(true, Ordering::SeqCst);
        flood.join().unwrap();
        // ほかの仕事で混んだ Mac では、札があっても 5 秒近くかかる
        assert!(elapsed < std::time::Duration::from_secs(10), "{elapsed:?}");
    }

    #[test]
    fn dropping_the_owner_lets_go_of_running_shells() {
        let (t, started) = terminals();
        t.open(&t.reserve(FIRST), folder("/w"), SIZE, false, screen().0).unwrap();
        drop(t);
        assert!(started.lock().unwrap()[0].alive.upgrade().is_none());
        // 遅れて届いた出力は捨てる
        (started.lock().unwrap()[0].out)(b"late");
    }

    #[test]
    fn closing_lets_go_of_the_shell_even_while_it_is_starting() {
        let (t, started) = terminals();
        let alive = |i: usize| started.lock().unwrap()[i].alive.upgrade().is_some();
        t.open(&t.reserve(FIRST), folder("/w"), SIZE, false, screen().0).unwrap();
        t.open(&t.reserve(OTHER), folder("/w"), SIZE, false, screen().0).unwrap();
        assert_eq!(t.running(), [FIRST, OTHER]);
        t.close(FIRST);
        assert!(!alive(0));
        assert!(alive(1));
        assert_eq!(t.running(), [OTHER]);

        let closed_meanwhile = || {
            t.close(FIRST);
            Ok::<_, &str>(Start { folder: "/w".into(), ..Start::default() })
        };
        t.open(&t.reserve(FIRST), closed_meanwhile, SIZE, false, screen().0).unwrap();
        assert!(!alive(2));
        let reserved = t.reserve(FIRST);
        t.close(FIRST);
        t.open(&reserved, folder("/w"), SIZE, false, screen().0).unwrap();
        assert_eq!(started.lock().unwrap().len(), 3, "閉じた席では、起動もしない");
        t.close_all();
        assert!(!alive(1));
        assert_eq!(t.running(), []);
    }

    #[test]
    fn a_task_has_many_terminals_that_close_one_by_one_or_together() {
        let (t, _) = terminals();
        let second = TerminalId { number: 2, ..FIRST };
        let open = |id| t.open(&t.reserve(id), folder("/w"), SIZE, false, screen().0).unwrap();
        let screens = [FIRST, second, OTHER].map(open);
        t.write(second, screens[1], b"busy", false);
        assert_eq!([FIRST, second, OTHER].map(|id| t.front(id, false).busy), [false, true, false]);
        assert_eq!(t.front(second, false).command.as_deref(), Some("busy"));
        t.close(second);
        assert_eq!(t.running(), [FIRST, OTHER]);
        assert_eq!(t.front(second, false), Front::default());
        open(second);
        t.close_task(TaskId(1));
        assert_eq!(t.running(), [OTHER]);
    }

    #[test]
    fn an_exited_shell_is_let_go_but_its_last_screen_stays_until_restarted() {
        let (t, started) = terminals();
        let (first, seen) = screen();
        t.open(&t.reserve(FIRST), folder("/w"), SIZE, false, first).unwrap();
        (started.lock().unwrap()[0].out)(b"bye");
        assert!(started.lock().unwrap()[0].alive.upgrade().is_some());
        let exit = started.lock().unwrap()[0].exit.take().unwrap();
        exit();
        assert_eq!(*seen.lock().unwrap(), ["<redraw>|", "bye", "<exit>"]);
        assert!(started.lock().unwrap()[0].alive.upgrade().is_none());

        let (second, seen) = screen();
        t.open(&t.reserve(FIRST), folder("/w"), SIZE, false, second).unwrap();
        assert_eq!(*seen.lock().unwrap(), ["<redraw>bye|", "<exit>"]);
        assert_eq!(started.lock().unwrap().len(), 1);

        let (third, seen) = screen();
        t.open(&t.reserve(FIRST), folder("/w"), SIZE, true, third).unwrap();
        assert_eq!(*seen.lock().unwrap(), ["<redraw>|"]);
        assert_eq!(started.lock().unwrap().len(), 2);
    }

    #[test]
    fn a_missing_folder_is_an_error_and_can_be_retried() {
        let (t, _) = terminals();
        let gone = t.open(&t.reserve(FIRST), folder("/gone"), SIZE, false, screen().0);
        assert_eq!(gone, Err(OpenError::Pty(PtyError::FolderMissing("/gone".into()))));
        assert!(t.open(&t.reserve(FIRST), folder("/w"), SIZE, false, screen().0).is_ok());
    }

    #[test]
    fn a_screen_of_the_exited_shell_cannot_type_into_the_next_one() {
        let (t, started) = terminals();
        let open = |restart| t.open(&t.reserve(FIRST), folder("/w"), SIZE, restart, screen().0).unwrap();
        let old = open(false);
        let exit = started.lock().unwrap()[0].exit.take().unwrap();
        exit();
        let new = open(true);
        t.write(FIRST, old, b"rm", false);
        t.write(FIRST, new, b"ls", false);
        assert_eq!(*started.lock().unwrap()[1].typed.lock().unwrap(), b"ls");
    }

    #[test]
    fn a_shell_that_is_still_starting_counts_as_running() {
        let (t, _) = terminals();
        let starting = || {
            assert_eq!(t.running(), [FIRST]);
            Err("stop here")
        };
        t.open(&t.reserve(FIRST), starting, SIZE, false, screen().0).unwrap_err();
        assert_eq!(t.running(), []);
    }

    #[test]
    fn closing_tells_every_screen_and_does_not_wait_for_the_output_to_be_handled() {
        let (t, started) = terminals();
        let (listener, seen) = screen();
        t.open(&t.reserve(FIRST), folder("/w"), SIZE, false, listener).unwrap();
        // 出力を処理している間は、別の所も席を持っている
        let _handling = t.reserve(FIRST);
        t.close(FIRST);
        assert!(started.lock().unwrap()[0].alive.upgrade().is_none());
        assert_eq!(*seen.lock().unwrap(), ["<redraw>|", "<exit>"]);
    }

    #[test]
    fn a_change_of_the_scheme_is_not_typed_at_a_prompt() {
        let started = Started::default();
        let t = Terminals::new(Box::new(FakePty(started.clone())));
        let id = t.open(&t.reserve(FIRST), folder("/w"), SIZE, false, Box::new(|_| {})).unwrap();
        let typed = || String::from_utf8(started.lock().unwrap()[0].typed.lock().unwrap().clone()).unwrap();
        let scheme = || t.write(FIRST, id, b"\x1b[?997;1n", true);
        let output = |data: &[u8]| (started.lock().unwrap()[0].out)(data);
        let ask = || output(b"\x1b[?2031h");
        let clear = || started.lock().unwrap()[0].typed.lock().unwrap().clear();
        // 頼んで、すぐ終わったプログラム
        ask();
        scheme();
        assert_eq!(typed(), "");
        // プロンプトで頼むシェル（fish）
        output(b"\x1b[?2004h\x1b[?2031h");
        scheme();
        assert_eq!(typed(), "\x1b[?997;1n");
        clear();
        t.write(FIRST, id, b"busy", false);
        ask();
        scheme();
        assert_eq!(typed(), "busy\x1b[?997;1n");
        // 頼んだプログラムが、やめると言わずに終わった
        clear();
        scheme();
        assert_eq!(typed(), "");
    }

    #[test]
    fn scheme_requests_cross_output_boundaries_for_commands_and_the_shell() {
        let (t, started) = terminals();
        let id = t.open(&t.reserve(FIRST), folder("/w"), SIZE, false, Box::new(|_| {})).unwrap();
        let scheme = b"\x1b[?997;1n";
        let output = |data: &[u8]| (started.lock().unwrap()[0].out)(data);
        let take = || std::mem::take(&mut *started.lock().unwrap()[0].typed.lock().unwrap());
        for size in 1..=16 {
            t.write(FIRST, id, b"busy", false);
            b"\x1b[?2031h".chunks(size).for_each(output);
            t.write(FIRST, id, scheme, true);
            assert_eq!(take(), b"busy\x1b[?997;1n", "{size}");
            t.write(FIRST, id, scheme, true);
            assert!(take().is_empty(), "{size}");
            b"\x1b[?2004h\x1b[?2031h".chunks(size).for_each(output);
            t.write(FIRST, id, scheme, true);
            assert_eq!(take(), scheme, "{size}");
        }
        output(b"\x1b[?2004h\x1b[?2031h\x1b[?2031h");
        t.write(FIRST, id, scheme, true);
        assert!(take().is_empty(), "まとめて届いたときも最後の頼みを見る");
    }

    #[test]
    fn only_one_screen_answers_for_the_terminal() {
        let (t, started) = terminals();
        let open = || t.open(&t.reserve(FIRST), folder("/w"), SIZE, false, screen().0).unwrap();
        let (first, second) = (open(), open());
        t.write(FIRST, first, b"1", true);
        t.write(FIRST, second, b"2", true);
        t.write(FIRST, second, b"typed", false);
        t.detach(FIRST, first, usize::MAX);
        t.write(FIRST, second, b"3", true);
        assert_eq!(*started.lock().unwrap()[0].typed.lock().unwrap(), b"1typed3");
    }
}
