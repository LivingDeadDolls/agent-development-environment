//! 1 つのシェルと、それに付いている画面。

use crate::{PtyProcess, history::History};

/// 描き終えていない出力がこれを超えた画面には、送るのをやめる。
const AHEAD: usize = 2 * 1024 * 1024;
/// 残りがこれを下回ったら、直前までの出力から描き直してもらう。
const CAUGHT_UP: usize = 512 * 1024;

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
            (self.listener)(Output::Data(data));
        }
        !self.behind
    }

    fn redraw(&mut self, history: &mut History) {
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
    screens: Vec<Screen>,
}

impl Session {
    pub fn process(&self) -> Option<&dyn PtyProcess> {
        self.process.as_deref()
    }

    /// 起動したシェルを持つ。もう終わっていれば、すぐ手放す。
    pub fn started(&mut self, process: Box<dyn PtyProcess>) {
        self.process = (!self.exited).then_some(process);
    }

    pub fn attach(&mut self, id: ListenerId, listener: Listener) {
        let mut screen = Screen { id, listener, sent: 0, drawn: 0, behind: false };
        screen.redraw(&mut self.history);
        self.screens.push(screen);
    }

    pub fn detach(&mut self, id: ListenerId) {
        self.screens.retain(|s| s.id != id);
    }

    pub fn output(&mut self, data: &[u8]) {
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
        *self = Self { exited: true, ..Self::default() };
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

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
                    Output::Exit => ("exit", 0, vec![]),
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
        assert_eq!(
            seen.lock().unwrap()[2..],
            [("redraw", crate::history::TAIL - skipped.len(), skipped), ("data", 4, vec![])]
        );
        // 遅れたまま終わっても、最後の出力は届く
        session.output(&chunk);
        session.output(b"end");
        session.exit();
        let seen = seen.lock().unwrap();
        let last = ("redraw", crate::history::TAIL - 3, b"end".to_vec());
        assert_eq!(seen[seen.len() - 2..], [last, ("exit", 0, vec![])]);
    }
}
