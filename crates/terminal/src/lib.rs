//! ターミナルのセッション。画面が付いていなくても動き続ける。

mod history;
mod pty;
mod session;

pub use pty::{OnExit, OnOutput, Pty, PtyError, PtyProcess, Size};
pub use session::{Listener, ListenerId, Output};

use std::{
    collections::BTreeMap,
    path::Path,
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicU64, Ordering},
    },
};

use kernel::TaskId;
use session::Session;

#[derive(Default)]
struct Slot {
    /// 起動している間だけ持つ。起動は遅いことがある（ネットワーク上のフォルダなど）ので、`session` は持ったまま待たない
    starting: Mutex<()>,
    session: Mutex<Session>,
}

/// タスクごとに 1 つのターミナル。
pub struct Terminals {
    pty: Box<dyn Pty>,
    slots: Mutex<BTreeMap<TaskId, Arc<Slot>>>,
    last_listener: AtomicU64,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Terminals {
    pub fn new(pty: Box<dyn Pty>) -> Self {
        Self { pty, slots: Mutex::default(), last_listener: AtomicU64::default() }
    }

    /// 画面を付ける。まだシェルが無ければ `folder` で起動する。
    /// 終わったシェルなら、最後の画面と終わりを知らせるだけで、`restart` のときだけ新しく起動する（見ていない間の出力を失わない）。
    pub fn open(
        &self,
        task: TaskId,
        folder: &Path,
        size: Size,
        restart: bool,
        listener: Listener,
    ) -> Result<ListenerId, PtyError> {
        let id = self.last_listener.fetch_add(1, Ordering::Relaxed);
        let slot = lock(&self.slots).entry(task).or_default().clone();
        let _starting = lock(&slot.starting);
        {
            let mut session = lock(&slot.session);
            let keep = session.process().is_some() || (session.exited() && !restart);
            if !keep {
                *session = Session::default();
            }
            session.resize(size);
            session.attach(id, listener);
            if keep {
                return Ok(id);
            }
        }
        // 弱い参照で持つ。強いと、シェルとセッションが互いを持ち合い、セッションを手放してもシェルが残る
        let (out, end) = (Arc::downgrade(&slot), Arc::downgrade(&slot));
        let started = self.pty.spawn(
            folder,
            size,
            Box::new(move |data| {
                if let Some(slot) = out.upgrade() {
                    lock(&slot.session).output(data);
                }
            }),
            Box::new(move || {
                if let Some(slot) = end.upgrade() {
                    lock(&slot.session).exit();
                }
            }),
        );
        let mut session = lock(&slot.session);
        match started {
            Ok(process) => session.started(process),
            Err(e) => {
                session.detach(id, 0);
                return Err(e);
            }
        }
        Ok(id)
    }

    fn with(&self, task: TaskId, act: impl FnOnce(&mut Session)) {
        let slot = lock(&self.slots).get(&task).cloned();
        if let Some(slot) = slot {
            act(&mut lock(&slot.session));
        }
    }

    /// 画面を外す。シェルは止めない。`drawn` は、付いてから描き終えたバイト数。
    pub fn detach(&self, task: TaskId, id: ListenerId, drawn: usize) {
        self.with(task, |s| s.detach(id, drawn));
    }

    /// 付いている画面を全部外す（画面の側が、外すと言わずに消えたとき）。
    pub fn detach_all(&self) {
        let slots: Vec<_> = lock(&self.slots).values().cloned().collect();
        slots.iter().for_each(|slot| lock(&slot.session).detach_all());
    }

    /// 画面が、付いてから合計 `bytes` バイトまで描き終えた。知らせないと、遅れているとみなして送るのをやめる。
    pub fn drawn(&self, task: TaskId, id: ListenerId, bytes: usize) {
        self.with(task, |s| s.drawn(id, bytes));
    }

    pub fn write(&self, task: TaskId, data: &[u8]) {
        self.with(task, |s| {
            if let Some(process) = s.process() {
                process.write(data);
            }
        });
    }

    pub fn resize(&self, task: TaskId, size: Size) {
        self.with(task, |s| s.resize(size));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TASK: TaskId = TaskId(1);
    const SIZE: Size = Size { cols: 80, rows: 24 };

    /// 起動したシェル 1 つの、出力と終わりを起こす口と、手放されたかを見る口。
    struct Shell {
        out: OnOutput,
        exit: Option<OnExit>,
        alive: std::sync::Weak<()>,
    }

    type Started = Arc<Mutex<Vec<Shell>>>;

    struct FakePty(Started);
    struct FakeProcess {
        _alive: Arc<()>,
    }

    impl Pty for FakePty {
        fn spawn(&self, folder: &Path, _: Size, out: OnOutput, exit: OnExit) -> Result<Box<dyn PtyProcess>, PtyError> {
            if folder == Path::new("/gone") {
                return Err(PtyError::FolderMissing("/gone".into()));
            }
            let alive = Arc::new(());
            self.0.lock().unwrap().push(Shell { out, exit: Some(exit), alive: Arc::downgrade(&alive) });
            Ok(Box::new(FakeProcess { _alive: alive }))
        }
    }

    impl PtyProcess for FakeProcess {
        fn write(&self, _: &[u8]) {}
        fn resize(&self, _: Size) {}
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
                Output::Exit => "<exit>".into(),
            });
        };
        (Box::new(listener), seen)
    }

    #[test]
    fn a_reopened_screen_gets_the_earlier_output_first() {
        let (t, started) = terminals();
        let (first, seen) = screen();
        let id = t.open(TASK, Path::new("/w"), SIZE, false, first).unwrap();
        let emit = |text: &str| (started.lock().unwrap()[0].out)(text.as_bytes());
        emit("a");
        t.detach(TASK, id, 1);
        emit("b");
        assert_eq!(*seen.lock().unwrap(), ["<redraw>|", "a"]);

        let (second, seen) = screen();
        t.open(TASK, Path::new("/w"), SIZE, false, second).unwrap();
        // 遅れて届いた古い画面の片付けは、新しい画面を外さない
        t.detach(TASK, id, 1);
        emit("c");
        assert_eq!(*seen.lock().unwrap(), ["<redraw>a|b", "c"]);
        assert_eq!(started.lock().unwrap().len(), 1);
    }

    #[test]
    fn screens_that_vanished_without_a_word_are_dropped() {
        let (t, started) = terminals();
        let (gone, seen) = screen();
        t.open(TASK, Path::new("/w"), SIZE, false, gone).unwrap();
        t.detach_all();
        (started.lock().unwrap()[0].out)(b"later");
        assert_eq!(*seen.lock().unwrap(), ["<redraw>|"]);
        let (next, seen) = screen();
        t.open(TASK, Path::new("/w"), SIZE, false, next).unwrap();
        assert_eq!(*seen.lock().unwrap(), ["<redraw>|later"]);
    }

    #[test]
    fn dropping_the_owner_lets_go_of_running_shells() {
        let (t, started) = terminals();
        t.open(TASK, Path::new("/w"), SIZE, false, screen().0).unwrap();
        drop(t);
        assert!(started.lock().unwrap()[0].alive.upgrade().is_none());
        // 遅れて届いた出力は捨てる
        (started.lock().unwrap()[0].out)(b"late");
    }

    #[test]
    fn an_exited_shell_is_let_go_but_its_last_screen_stays_until_restarted() {
        let (t, started) = terminals();
        let (first, seen) = screen();
        t.open(TASK, Path::new("/w"), SIZE, false, first).unwrap();
        (started.lock().unwrap()[0].out)(b"bye");
        assert!(started.lock().unwrap()[0].alive.upgrade().is_some());
        let exit = started.lock().unwrap()[0].exit.take().unwrap();
        exit();
        assert_eq!(*seen.lock().unwrap(), ["<redraw>|", "bye", "<exit>"]);
        assert!(started.lock().unwrap()[0].alive.upgrade().is_none());

        let (second, seen) = screen();
        t.open(TASK, Path::new("/w"), SIZE, false, second).unwrap();
        assert_eq!(*seen.lock().unwrap(), ["<redraw>bye|", "<exit>"]);
        assert_eq!(started.lock().unwrap().len(), 1);

        let (third, seen) = screen();
        t.open(TASK, Path::new("/w"), SIZE, true, third).unwrap();
        assert_eq!(*seen.lock().unwrap(), ["<redraw>|"]);
        assert_eq!(started.lock().unwrap().len(), 2);
    }

    #[test]
    fn a_missing_folder_is_an_error_and_can_be_retried() {
        let (t, _) = terminals();
        let gone = t.open(TASK, Path::new("/gone"), SIZE, false, screen().0);
        assert_eq!(gone, Err(PtyError::FolderMissing("/gone".into())));
        assert!(t.open(TASK, Path::new("/w"), SIZE, false, screen().0).is_ok());
    }
}
