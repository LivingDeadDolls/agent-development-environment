//! 1 つのシェルと、それに付いている画面。

use crate::{PtyProcess, history::History};

/// 描き終えていない出力がこれを超えた画面には、送るのをやめる。
const AHEAD: usize = 2 * 1024 * 1024;
/// 残りがこれを下回ったら、直前までの出力から描き直してもらう。
const CAUGHT_UP: usize = 512 * 1024;

/// 画面に届くもの。
#[derive(Debug, PartialEq, Eq)]
pub enum Output<'a> {
    /// 直前までの出力。画面をまっさらにしてから描く
    Earlier(&'a [u8]),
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
    fn send(&mut self, data: &[u8]) {
        self.behind |= self.sent.saturating_sub(self.drawn) > AHEAD;
        if !self.behind {
            self.sent += data.len();
            (self.listener)(Output::Data(data));
        }
    }

    fn redraw(&mut self, history: &History) {
        let earlier = history.replay();
        self.behind = false;
        self.sent += earlier.len();
        (self.listener)(Output::Earlier(&earlier));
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
        self.screens.push(Screen { id, listener, sent: 0, drawn: 0, behind: false });
    }

    /// 動いているシェルに、後から画面を付ける。
    pub fn join(&mut self, id: ListenerId, listener: Listener) {
        self.attach(id, listener);
        if let Some(screen) = self.screens.last_mut() {
            screen.redraw(&self.history);
        }
    }

    pub fn detach(&mut self, id: ListenerId) {
        self.screens.retain(|s| s.id != id);
    }

    pub fn output(&mut self, data: &[u8]) {
        self.history.push(data);
        self.screens.iter_mut().for_each(|s| s.send(data));
    }

    /// 画面が、付いてから `drawn` バイトまで描き終えた。
    pub fn drawn(&mut self, id: ListenerId, drawn: usize) {
        if let Some(screen) = self.screens.iter_mut().find(|s| s.id == id) {
            screen.drawn = drawn;
            if screen.behind && screen.sent.saturating_sub(drawn) < CAUGHT_UP {
                screen.redraw(&self.history);
            }
        }
    }

    pub fn exit(&mut self) {
        for screen in &mut self.screens {
            if screen.behind {
                screen.redraw(&self.history);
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
                    Output::Earlier(d) => ("earlier", d.len(), d.ends_with(b"end")),
                    Output::Data(d) => ("data", d.len(), d.ends_with(b"end")),
                    Output::Exit => ("exit", 0, false),
                });
            }),
        );
        let chunk = vec![b'x'; AHEAD + 1];
        session.output(&chunk);
        session.output(b"skipped");
        session.output(b"end");
        assert_eq!(seen.lock().unwrap().len(), 1, "追いつくまで送らない");
        session.drawn(1, 1024);
        assert_eq!(seen.lock().unwrap().len(), 1, "まだ遅れている");
        session.drawn(1, chunk.len());
        session.output(b"next");
        assert_eq!(seen.lock().unwrap()[1..], [("earlier", crate::history::TAIL, true), ("data", 4, false)]);
        // 遅れたまま終わっても、最後の出力は届く
        session.output(&chunk);
        session.output(b"end");
        session.exit();
        let seen = seen.lock().unwrap();
        assert_eq!(seen[seen.len() - 2..], [("earlier", crate::history::TAIL, true), ("exit", 0, false)]);
    }
}
