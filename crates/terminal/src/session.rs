//! 1 つのシェルと、それに付いている画面。

use crate::{
    Front, PtyProcess, Size,
    history::{History, TAIL},
    status::{ANSWER, Reader},
};

/// 描き終えていない出力がこれを超えた画面には、送るのをやめる。
const AHEAD: usize = 2 * 1024 * 1024;
/// 残りがこれを下回ったら、直前までの出力から描き直してもらう。
/// 画面が描き終えを知らせる間隔（ui/src/adapters/tauri/terminal.ts の REPORT）より大きくする。
const CAUGHT_UP: usize = 512 * 1024;
// 描き直した直後に、また遅れたとみなさないように
const _: () = assert!(CAUGHT_UP + TAIL < AHEAD);

/// 画面に届くもの。
#[derive(Debug, PartialEq, Eq)]
pub enum Output<'a> {
    /// 直前までの出力。画面をまっさらにしてから、続けて描く。付いたときに必ず最初に届き、遅れて途中を飛ばしたときにも届く。
    /// `unseen` はまだどの画面にも渡していない分（その中の端末への問い合わせには、答える必要がある）
    Redraw { seen: &'a [u8], unseen: &'a [u8] },
    /// 続きの出力。UTF-8 の文字の途中で切れていることがある
    Data(&'a [u8]),
    /// シェルが終わった。この後は何も届かない
    Exit,
    /// シェルを持つプロセスごと無くなった。送るのは `adapter-terminal-host` だけ。この後は何も届かない
    Lost,
}

pub type Listener = Box<dyn Fn(Output) + Send>;

/// 付いている画面の番号。
pub type ListenerId = u64;

struct Screen {
    id: ListenerId,
    listener: Listener,
    /// 送ったバイト数と、そのうち描き終えたバイト数
    sent: usize,
    drawn: usize,
    /// 最後の描き直しからの、この画面が初めて受け取った分のバイト数
    fresh: usize,
    /// 描くのが遅れていて、送るのをやめている。シェルを待たせると、アプリを裏に回しただけで
    /// 中のプログラムが止まる（裏では画面がほとんど描かれない）ので、途中を飛ばす
    behind: bool,
}

impl Screen {
    /// 送ったら true。
    fn send(&mut self, data: &[u8]) -> bool {
        self.behind |= self.sent.saturating_sub(self.drawn) > AHEAD;
        if !self.behind {
            self.sent += data.len();
            self.fresh += data.len();
            (self.listener)(Output::Data(data));
        }
        !self.behind
    }

    fn redraw(&mut self, history: &mut History) {
        self.fresh = history.unseen();
        let (seen, unseen) = history.replay();
        self.behind = false;
        self.sent += seen.len() + unseen.len();
        (self.listener)(Output::Redraw { seen: &seen, unseen: &unseen });
    }
}

#[derive(Default)]
pub struct Session {
    /// 動いているシェル。終わったら手放す（端末とスレッドを残さない）
    process: Option<Box<dyn PtyProcess>>,
    exited: bool,
    history: History,
    status: Reader,
    screens: Vec<Screen>,
}

impl Session {
    pub fn process(&self) -> Option<&dyn PtyProcess> {
        self.process.as_deref()
    }

    pub fn front(&mut self, seen: bool) -> Front {
        let Some(process) = &self.process else { return Front::default() };
        let busy = process.busy();
        // 何も言わずに終わったプログラムの「作業中」を残さない
        self.status.status.take_if(|status| if status.is_result() { seen } else { !busy });
        let message = self.status.message.clone().filter(|_| self.status.status.is_some());
        Front { busy, command: process.command(), status: self.status.status, message }
    }

    /// 起動したシェルを持つ。もう終わっていれば、すぐ手放す。
    pub fn started(&mut self, process: Box<dyn PtyProcess>) {
        self.process = (!self.exited).then_some(process);
    }

    /// シェルが終わっている。最後の画面は残っている。
    pub fn exited(&self) -> bool {
        self.exited
    }

    /// 動いているシェルに付いている画面か。
    pub fn has(&self, id: ListenerId) -> bool {
        self.screens.iter().any(|s| s.id == id)
    }

    /// 端末への問い合わせに答える役の画面か。描くのが遅れて出力を受け取っていない画面より、受け取っている画面を先にする。
    /// どれも遅れていれば、最初の画面（遅れる前に届いた問い合わせに、これから答える）。
    pub fn answers(&self, id: ListenerId) -> bool {
        self.screens.iter().find(|s| !s.behind).or(self.screens.first()).is_some_and(|s| s.id == id)
    }

    pub fn size(&self) -> Option<Size> {
        self.history.size()
    }

    pub fn resize(&mut self, size: Size) {
        self.history.resize(size);
        if let Some(process) = &self.process {
            process.resize(size);
        }
    }

    pub fn attach(&mut self, id: ListenerId, listener: Listener) {
        let mut screen = Screen { id, listener, sent: 0, drawn: 0, fresh: 0, behind: false };
        screen.redraw(&mut self.history);
        if self.exited {
            return (screen.listener)(Output::Exit);
        }
        self.screens.push(screen);
    }

    /// 画面を外す。`drawn` は、付いてから描き終えたバイト数（分からなければ usize::MAX。全部描いたとみなす）。
    /// 描かずに外れた分は、次の画面に渡し直す
    /// （その中の端末への問い合わせには、まだ誰も答えていない）。
    pub fn detach(&mut self, id: ListenerId, drawn: usize) {
        let Some(i) = self.screens.iter().position(|s| s.id == id) else { return };
        let screen = self.screens.remove(i);
        if self.screens.is_empty() {
            self.history.unsee(screen.sent.saturating_sub(drawn).min(screen.fresh));
        }
    }

    pub fn output(&mut self, data: &[u8]) {
        // 画面が無くても答える。画面より先に答えるのは、ほかの問い合わせの答えが先に届くと、対応していないとみなされるため
        if self.status.read(data)
            && let Some(process) = &self.process
        {
            process.write(ANSWER);
        }
        let mut seen = false;
        for screen in &mut self.screens {
            seen |= screen.send(data);
        }
        self.history.push(data, seen);
    }

    /// 画面が、付いてから `drawn` バイトまで描き終えた。
    pub fn drawn(&mut self, id: ListenerId, drawn: usize) {
        if let Some(screen) = self.screens.iter_mut().find(|s| s.id == id) {
            screen.drawn = drawn;
            if screen.behind && screen.sent.saturating_sub(drawn) < CAUGHT_UP {
                screen.redraw(&mut self.history);
            }
        }
    }

    pub fn exit(&mut self) {
        for screen in &mut self.screens {
            if screen.behind {
                screen.redraw(&mut self.history);
            }
            (screen.listener)(Output::Exit);
        }
        self.screens.clear();
        self.process = None;
        self.exited = true;
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    /// 画面を付けて `drawn` バイト描いたところで外し、描き直しで届いた分を返す。
    fn glance(session: &mut Session, id: ListenerId, drawn: usize) -> (String, String) {
        let seen = Arc::new(Mutex::new(None));
        let log = seen.clone();
        let text = |d: &[u8]| String::from_utf8(d.to_vec()).unwrap();
        session.attach(
            id,
            Box::new(move |o| {
                if let Output::Redraw { seen, unseen } = o {
                    *log.lock().unwrap() = Some((text(seen), text(unseen)));
                }
            }),
        );
        session.detach(id, drawn);
        seen.lock().unwrap().take().unwrap()
    }

    #[test]
    fn what_a_screen_left_without_drawing_is_unseen_for_the_next_one() {
        let mut session = Session::default();
        session.output(b"ab");
        assert_eq!(glance(&mut session, 1, 1), (String::new(), "ab".into()));
        // 1 バイト目だけ描いて外れた
        assert_eq!(glance(&mut session, 2, 0), ("a".into(), "b".into()));
        // 何も描かずに外れても、前の画面が描いた分は戻さない
        assert_eq!(glance(&mut session, 3, 2), ("a".into(), "b".into()));
        assert_eq!(glance(&mut session, 4, 0), ("ab".into(), String::new()));
        assert_eq!(glance(&mut session, 5, 0), ("ab".into(), String::new()));
    }

    #[test]
    fn a_slow_screen_skips_the_middle_and_is_redrawn_from_the_end() {
        let seen = Arc::new(Mutex::new(vec![]));
        let log = seen.clone();
        let mut session = Session::default();
        session.attach(
            1,
            Box::new(move |o| {
                log.lock().unwrap().push(match o {
                    Output::Redraw { seen, unseen } => ("redraw", seen.len(), unseen.to_vec()),
                    Output::Data(d) => ("data", d.len(), vec![]),
                    Output::Exit | Output::Lost => ("exit", 0, vec![]),
                });
            }),
        );
        let chunk = vec![b'x'; AHEAD + 1];
        session.output(&chunk);
        session.output(b"skipped");
        session.output(b"end");
        assert_eq!(*seen.lock().unwrap(), [("redraw", 0, vec![]), ("data", chunk.len(), vec![])]);
        session.drawn(1, 1024);
        assert_eq!(seen.lock().unwrap().len(), 2, "まだ遅れている");
        session.drawn(1, chunk.len());
        session.output(b"next");
        let skipped = b"skippedend".to_vec();
        // 切った時点の画面が前に付くので、末尾より長い
        assert!(
            matches!(&seen.lock().unwrap()[2], ("redraw", n, unseen) if *n >= TAIL - skipped.len() && *unseen == skipped)
        );
        assert_eq!(seen.lock().unwrap()[3..], [("data", 4, vec![])]);
        // 遅れたまま終わっても、最後の出力は届く
        session.output(&chunk);
        session.output(b"end");
        session.exit();
        let seen = seen.lock().unwrap();
        assert!(matches!(&seen[seen.len() - 2..], [("redraw", _, last), ("exit", ..)] if last == b"end"));
    }

    #[test]
    fn a_screen_that_fell_behind_does_not_have_to_answer() {
        let mut session = Session::default();
        session.attach(1, Box::new(|_| {}));
        session.attach(2, Box::new(|_| {}));
        assert!(session.answers(1) && !session.answers(2));
        let chunk = vec![b'x'; AHEAD + 1];
        session.output(&chunk);
        session.drawn(2, chunk.len());
        session.output(b"question");
        assert!(session.answers(2) && !session.answers(1));
        session.detach(2, usize::MAX);
        assert!(session.answers(1), "1 つだけなら、遅れていても答える");
    }
}
