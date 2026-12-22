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

    /// 画面を付ける。動いているシェルがあればそれに、無ければ `folder` で新しく起動する。
    /// 動いているシェルに付けたときは、最初に直前までの出力（`Output::Earlier`）が届く。
    pub fn open(&self, task: TaskId, folder: &Path, size: Size, listener: Listener) -> Result<ListenerId, PtyError> {
        let id = self.last_listener.fetch_add(1, Ordering::Relaxed);
        let slot = lock(&self.slots).entry(task).or_default().clone();
        let _starting = lock(&slot.starting);
        {
            let mut session = lock(&slot.session);
            if let Some(process) = session.process() {
                process.resize(size);
                session.join(id, listener);
                return Ok(id);
            }
            *session = Session::default();
            session.attach(id, listener);
        }
        let (out, end) = (slot.clone(), slot.clone());
        let started = self.pty.spawn(
            folder,
            size,
            Box::new(move |data| lock(&out.session).output(data)),
            Box::new(move || lock(&end.session).exit()),
        );
        let mut session = lock(&slot.session);
        match started {
            Ok(process) => session.started(process),
            Err(e) => {
                session.detach(id);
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

    /// 画面を外す。シェルは止めない。
    pub fn detach(&self, task: TaskId, id: ListenerId) {
        self.with(task, |s| s.detach(id));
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
        self.with(task, |s| {
            if let Some(process) = s.process() {
                process.resize(size);
            }
        });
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
                Output::Earlier(d) => format!("<earlier>{}", text(d)),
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
        let id = t.open(TASK, Path::new("/w"), SIZE, first).unwrap();
        let emit = |text: &str| (started.lock().unwrap()[0].out)(text.as_bytes());
        emit("a");
        t.detach(TASK, id);
        emit("b");
        assert_eq!(*seen.lock().unwrap(), ["a"]);

        let (second, seen) = screen();
        t.open(TASK, Path::new("/w"), SIZE, second).unwrap();
        // 遅れて届いた古い画面の片付けは、新しい画面を外さない
        t.detach(TASK, id);
        emit("c");
        assert_eq!(*seen.lock().unwrap(), ["<earlier>ab", "c"]);
        assert_eq!(started.lock().unwrap().len(), 1);
    }

    #[test]
    fn an_exited_shell_is_let_go_and_opening_again_starts_a_new_one() {
        let (t, started) = terminals();
        let (first, seen) = screen();
        t.open(TASK, Path::new("/w"), SIZE, first).unwrap();
        (started.lock().unwrap()[0].out)(b"bye");
        assert!(started.lock().unwrap()[0].alive.upgrade().is_some());
        let exit = started.lock().unwrap()[0].exit.take().unwrap();
        exit();
        assert_eq!(*seen.lock().unwrap(), ["bye", "<exit>"]);
        assert!(started.lock().unwrap()[0].alive.upgrade().is_none());

        let (second, seen) = screen();
        t.open(TASK, Path::new("/w"), SIZE, second).unwrap();
        assert!(seen.lock().unwrap().is_empty());
        assert_eq!(started.lock().unwrap().len(), 2);
    }

    #[test]
    fn a_missing_folder_is_an_error_and_can_be_retried() {
        let (t, _) = terminals();
        let gone = t.open(TASK, Path::new("/gone"), SIZE, screen().0);
        assert_eq!(gone, Err(PtyError::FolderMissing("/gone".into())));
        assert!(t.open(TASK, Path::new("/w"), SIZE, screen().0).is_ok());
    }
}
