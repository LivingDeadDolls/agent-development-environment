//! ターミナルのセッション。画面が付いていなくても動き続ける。

mod pty;

pub use pty::{OnExit, OnOutput, Pty, PtyError, PtyProcess, Size};

use std::{
    collections::{BTreeMap, VecDeque},
    path::Path,
    sync::{Arc, Mutex, MutexGuard},
};

use kernel::TaskId;

/// 開き直した画面に渡す、直前までの出力の上限（バイト）。
// shortcut: これより前の出力は、画面を開き直すと遡れない。困ったら上限を設定にする
const TAIL: usize = 256 * 1024;

/// 画面に届くもの。
#[derive(Debug, PartialEq, Eq)]
pub enum Output<'a> {
    /// 出力。UTF-8 の文字の途中で切れていることがある
    Data(&'a [u8]),
    /// シェルが終わった
    Exit,
}

pub type Listener = Box<dyn Fn(Output) + Send>;

/// 付いている画面の番号。古い画面の片付けが、後から開いた画面を外さないように見分ける。
pub type ListenerId = u64;

#[derive(Default)]
struct Feed {
    tail: VecDeque<u8>,
    listener: Option<(ListenerId, Listener)>,
    exited: bool,
}

impl Feed {
    fn push(&mut self, data: &[u8]) {
        self.tail.extend(data);
        let over = self.tail.len().saturating_sub(TAIL);
        self.tail.drain(..over);
        self.send(Output::Data(data));
    }

    fn attach(&mut self, id: ListenerId, listener: Listener) {
        listener(Output::Data(self.tail.make_contiguous()));
        self.listener = Some((id, listener));
    }

    fn send(&self, output: Output) {
        if let Some((_, listener)) = &self.listener {
            listener(output);
        }
    }
}

struct Session {
    process: Box<dyn PtyProcess>,
    feed: Arc<Mutex<Feed>>,
}

#[derive(Default)]
struct State {
    sessions: BTreeMap<TaskId, Session>,
    last_listener: ListenerId,
}

/// タスクごとに 1 つのターミナル。
pub struct Terminals {
    pty: Box<dyn Pty>,
    state: Mutex<State>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Terminals {
    pub fn new(pty: Box<dyn Pty>) -> Self {
        Self { pty, state: Mutex::default() }
    }

    /// 画面を付ける。動いているシェルがあればそれに、無ければ `folder` で新しく起動する。
    /// `listener` には、最初に必ず 1 回、直前までの出力が届く（新しく起動したときは空）。
    pub fn open(&self, task: TaskId, folder: &Path, size: Size, listener: Listener) -> Result<ListenerId, PtyError> {
        let mut state = lock(&self.state);
        state.last_listener += 1;
        let id = state.last_listener;
        if let Some(session) = state.sessions.get(&task) {
            let mut feed = lock(&session.feed);
            if !feed.exited {
                feed.attach(id, listener);
                drop(feed);
                session.process.resize(size);
                return Ok(id);
            }
        }
        let feed = Arc::new(Mutex::new(Feed::default()));
        // 起動する前に付ける（最初の出力を、直前までの出力と取り違えないように）
        lock(&feed).attach(id, listener);
        let (out, end) = (feed.clone(), feed.clone());
        let process = self.pty.spawn(
            folder,
            size,
            Box::new(move |data| lock(&out).push(data)),
            Box::new(move || {
                let mut feed = lock(&end);
                feed.exited = true;
                feed.send(Output::Exit);
            }),
        )?;
        state.sessions.insert(task, Session { process, feed });
        Ok(id)
    }

    /// 画面を外す。シェルは止めない。
    pub fn detach(&self, task: TaskId, id: ListenerId) {
        if let Some(session) = lock(&self.state).sessions.get(&task) {
            lock(&session.feed).listener.take_if(|(attached, _)| *attached == id);
        }
    }

    pub fn write(&self, task: TaskId, data: &[u8]) {
        if let Some(session) = lock(&self.state).sessions.get(&task) {
            session.process.write(data);
        }
    }

    pub fn resize(&self, task: TaskId, size: Size) {
        if let Some(session) = lock(&self.state).sessions.get(&task) {
            session.process.resize(size);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TASK: TaskId = TaskId(1);
    const SIZE: Size = Size { cols: 80, rows: 24 };

    /// 起動したシェルの、出力と終わりを起こす口。
    type Started = Arc<Mutex<Vec<(OnOutput, Option<OnExit>)>>>;

    struct FakePty(Started);
    struct FakeProcess;

    impl Pty for FakePty {
        fn spawn(&self, folder: &Path, _: Size, out: OnOutput, exit: OnExit) -> Result<Box<dyn PtyProcess>, PtyError> {
            if folder == Path::new("/gone") {
                return Err(PtyError::FolderMissing("/gone".into()));
            }
            self.0.lock().unwrap().push((out, Some(exit)));
            Ok(Box::new(FakeProcess))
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
        let listener = move |o: Output| {
            log.lock().unwrap().push(match o {
                Output::Data(d) => String::from_utf8(d.to_vec()).unwrap(),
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
        let emit = |text: &str| started.lock().unwrap()[0].0(text.as_bytes());
        emit("a");
        t.detach(TASK, id);
        emit("b");
        assert_eq!(*seen.lock().unwrap(), ["", "a"]);

        let (second, seen) = screen();
        t.open(TASK, Path::new("/w"), SIZE, second).unwrap();
        // 遅れて届いた古い画面の片付けは、新しい画面を外さない
        t.detach(TASK, id);
        emit("c");
        assert_eq!(*seen.lock().unwrap(), ["ab", "c"]);
        assert_eq!(started.lock().unwrap().len(), 1);
    }

    #[test]
    fn opening_after_the_shell_exited_starts_a_new_one() {
        let (t, started) = terminals();
        let (first, seen) = screen();
        t.open(TASK, Path::new("/w"), SIZE, first).unwrap();
        started.lock().unwrap()[0].0(b"bye");
        let exit = started.lock().unwrap()[0].1.take().unwrap();
        exit();
        assert_eq!(*seen.lock().unwrap(), ["", "bye", "<exit>"]);

        let (second, seen) = screen();
        t.open(TASK, Path::new("/w"), SIZE, second).unwrap();
        assert_eq!(*seen.lock().unwrap(), [""]);
        assert_eq!(started.lock().unwrap().len(), 2);
    }

    #[test]
    fn only_the_end_of_a_long_output_is_kept() {
        let (t, started) = terminals();
        t.open(TASK, Path::new("/w"), SIZE, screen().0).unwrap();
        started.lock().unwrap()[0].0(&[b'x'; TAIL]);
        started.lock().unwrap()[0].0(b"end");
        let (again, seen) = screen();
        t.open(TASK, Path::new("/w"), SIZE, again).unwrap();
        let seen = seen.lock().unwrap();
        assert_eq!(seen[0].len(), TAIL);
        assert!(seen[0].ends_with("xend"));
    }

    #[test]
    fn a_missing_folder_is_an_error_and_can_be_retried() {
        let (t, _) = terminals();
        let gone = t.open(TASK, Path::new("/gone"), SIZE, screen().0);
        assert_eq!(gone, Err(PtyError::FolderMissing("/gone".into())));
        assert!(t.open(TASK, Path::new("/w"), SIZE, screen().0).is_ok());
    }
}
