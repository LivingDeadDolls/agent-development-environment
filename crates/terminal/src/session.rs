//! 1 つのシェルと、それに付いている画面。

use std::collections::BTreeMap;

use crate::{
    Front, PtyProcess, Size,
    history::{FLOWED, History, TAIL},
    settings::INPUTS_OFF,
    status::{self, ANSWER, Reader},
};

/// 描き終えていない出力がこれを超えた画面には、送るのをやめる。
const AHEAD: usize = 2 * 1024 * 1024;
/// 残りがこれを下回ったら、直前までの出力から描き直してもらう。
/// 画面が描き終えを知らせる間隔（ui/src/adapters/tauri/terminal.ts の REPORT）より大きくする。
const CAUGHT_UP: usize = 512 * 1024;
// 描き直した直後に、また遅れたとみなさないように
const _: () = assert!(CAUGHT_UP + TAIL + FLOWED + FLOWED / 8 < AHEAD);

/// 端末の種類の問い合わせ（DA1）と、xterm.js と同じ答え。
const IDENTIFY: [&[u8]; 2] = [b"\x1b[c", b"\x1b[0c"];
const IDENTITY: &[u8] = b"\x1b[?1;2c";
/// 描き終わりまで画面に出さない描き方（同期描画）に対応しているかの問い合わせと、xterm.js と同じ答え。
const SYNCS: &[u8] = b"\x1b[?2026$p";
const SYNC: &[u8] = b"\x1b[?2026;2$y";
/// 今のキーの送り方（kitty の形）の問い合わせ。答えると、対応しているとみなされる。
const KEYS: &[u8] = b"\x1b[?u";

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
        history.seen();
        self.behind = false;
        self.sent += seen.len() + unseen.len();
        (self.listener)(Output::Redraw { seen: &seen, unseen: &unseen });
    }
}

/// 明暗の切り替わりを知らせる頼み（mode 2031）。
const SCHEMES: &[u8] = b"\x1b[?2031h";
const SHELL_SCHEMES: &[u8] = b"\x1b[?2004h\x1b[?2031h";
const SCHEME_TAIL: usize = SHELL_SCHEMES.len() - 1;

/// 最後の頼みが、シェルが行の編集を始めるときの並び（fish）か。出力の境目でも、その直前まで含めて見る。
fn scheme_request(previous: &mut [u8; SCHEME_TAIL], data: &[u8]) -> Option<bool> {
    let mut boundary = [0; SCHEME_TAIL * 2];
    let added = data.len().min(SCHEME_TAIL);
    boundary[..SCHEME_TAIL].copy_from_slice(previous);
    boundary[SCHEME_TAIL..SCHEME_TAIL + added].copy_from_slice(&data[..added]);
    if let Some(last) = data.last_chunk() {
        *previous = *last;
    } else {
        previous.copy_from_slice(&boundary[added..added + SCHEME_TAIL]);
    }
    let last = |bytes: &[u8]| {
        bytes.windows(SHELL_SCHEMES.len()).rfind(|part| part.ends_with(SCHEMES)).map(|part| part == SHELL_SCHEMES)
    };
    last(data).or_else(|| last(&boundary[..SCHEME_TAIL + added]))
}

fn has(data: &[u8], ask: &[u8]) -> bool {
    data.windows(ask.len()).any(|part| part == ask)
}

/// 動いているコマンド（プロセスグループ）に付ける。何も動いていなければ、付かない。
fn give(all: &mut BTreeMap<i32, String>, group: Option<i32>, text: Option<String>) {
    let Some(group) = group else { return };
    match text {
        Some(text) => drop(all.insert(group, text)),
        None => drop(all.remove(&group)),
    }
}

/// 同じ名前のコマンドを複数動かしても、どれが前面にいたかを区別する。
type Command = (String, Option<i32>);

#[derive(Default)]
enum SchemeAsker {
    #[default]
    Unknown,
    Shell,
    Program(Command),
}

#[derive(Default)]
pub struct Session {
    /// 動いているシェル。終わったら手放す（端末とスレッドを残さない）
    process: Option<Box<dyn PtyProcess>>,
    exited: bool,
    history: History,
    status: Reader,
    /// 前面のコマンドと、それが付けた題。シェル自身が付けたもの（`user@host` など）は、何をしているかではないので持たない
    title: Option<(Command, String)>,
    /// 動いているコマンド（プロセスグループ）に、外から付けた短い文字。名前で持つと、同じ名前の別のもの（止めてある claude と、
    /// その後に動かした claude）を取り違える
    labels: BTreeMap<i32, String>,
    /// 同じく、見出しに出すもの
    infos: BTreeMap<i32, String>,
    /// 同じく、していることの短い名前
    names: BTreeMap<i32, String>,
    screens: Vec<Screen>,
    /// 打ち込むか、直前までの出力を受け取るだけで、続きは受け取らない相手（CLI）
    glances: Vec<ListenerId>,
    /// まだ画面に渡していない出力が届いたときに、前面にあったコマンド
    asker: Option<Command>,
    /// 明暗の切り替わりを知らせるよう頼んだときに、前面にあったコマンド
    scheme_asker: SchemeAsker,
    /// 分かれて届く明暗の頼みを読むための、前の出力の末尾
    scheme_tail: [u8; SCHEME_TAIL],
    /// 入力の形（キーの送り方、マウスやフォーカスの知らせ）を最後に頼んだときに、前面にあったコマンド。シェル自身なら None、もう終わって
    /// いれば空
    input_asker: Option<String>,
}

impl Session {
    pub fn process(&self) -> Option<&dyn PtyProcess> {
        self.process.as_deref()
    }

    pub fn front(&mut self, seen: bool) -> Front {
        let Some(process) = &self.process else { return Front::default() };
        let (busy, stopped) = (process.busy(), process.stopped());
        // 何も言わずに終わったプログラムの「作業中」を残さない
        if !busy {
            self.status.end();
        }
        // 次に動かした同じコマンドに、付いていた題を残さない
        if !busy && !stopped {
            self.title = None;
            self.labels.clear();
            self.infos.clear();
            self.names.clear();
        }
        if seen {
            self.status.see();
        }
        let command = process.command();
        let group = process.group();
        let title = self
            .title
            .as_ref()
            .filter(|((by, owner), _)| command.as_ref() == Some(by) && group == *owner)
            .map(|(_, title)| title.clone());
        let given = |all: &BTreeMap<i32, String>| group.and_then(|group| all.get(&group)).cloned();
        let (label, info, name) = (given(&self.labels), given(&self.infos), given(&self.names));
        let (status, message) = self.status.now().unzip();
        let front = Front {
            busy: busy || stopped,
            command,
            title,
            label,
            info,
            name,
            run: self.status.run(),
            foreground: process.foreground(),
            changes: self.status.changes(),
            result: self.status.result(),
            status,
            message: message.flatten(),
        };
        // 入力の形を戻さずに終わった（落ちた、ssh が切れた）。そのままだと、打ったキーやマウスの動きが、記号としてプロンプトに入る
        if !front.busy && self.input_asker.take().is_some() && self.history.now().asks_inputs() {
            self.show(INPUTS_OFF.as_bytes());
        }
        front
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
        self.screens.iter().any(|s| s.id == id) || self.glances.contains(&id)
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

    /// 画面として数えずに付く。数えると、端末への問い合わせが、答えない相手に渡ったことになる。
    pub fn glance(&mut self, id: ListenerId, input_only: bool, listener: Listener) -> bool {
        if !input_only {
            let (seen, unseen) = self.history.replay();
            listener(Output::Redraw { seen: &seen, unseen: &unseen });
        }
        if self.exited {
            listener(Output::Exit);
        } else {
            self.glances.push(id);
        }
        self.history.has_output()
    }

    fn command(&self) -> Option<Command> {
        let process = self.process()?;
        Some((process.command()?, process.group()))
    }

    /// 前面のコマンドに、短い文字を付ける。空なら外す。
    pub fn label(&mut self, text: &str) {
        let group = self.group();
        give(&mut self.labels, group, status::label(text));
    }

    /// 前面のコマンドに、見出しに出すものを付ける。空なら外す。
    pub fn info(&mut self, info: &str) {
        let group = self.group();
        give(&mut self.infos, group, (!info.is_empty()).then(|| info.into()));
    }

    /// 前面のコマンドに、していることの短い名前を付ける。空なら外す。
    pub fn name(&mut self, text: &str) {
        let group = self.group();
        give(&mut self.names, group, status::label(text));
    }

    fn group(&self) -> Option<i32> {
        self.process.as_ref().and_then(|process| process.group())
    }

    /// 頼んだものが前面にいるときだけ、明暗を知らせる。終わった後だと、プロンプトに文字として残る。
    // shortcut: ssh の先や、中で開いたシェルの中で終わったものは、前面が変わらないので分からない
    pub fn wants_scheme(&self) -> bool {
        match &self.scheme_asker {
            SchemeAsker::Unknown => false,
            SchemeAsker::Shell => self.command().is_none(),
            SchemeAsker::Program(by) => self.command().as_ref() == Some(by),
        }
    }

    /// 画面が無い間に問い合わせたコマンドが、もう終わっていれば、答えない（答えると、プロンプトに打ち込まれる）。
    // shortcut: シェル自身（組み込みのコマンドを含む）の問い合わせは、見分けられないので答える
    fn forget_ended_asker(&mut self) {
        let now = self.command();
        if self.asker.is_some() && now != self.asker {
            self.history.seen();
        }
        self.asker = now;
    }

    pub fn attach(&mut self, id: ListenerId, listener: Listener) {
        if self.screens.is_empty() {
            self.forget_ended_asker();
        }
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
        self.glances.retain(|glance| *glance != id);
        let Some(i) = self.screens.iter().position(|s| s.id == id) else { return };
        let screen = self.screens.remove(i);
        if self.screens.is_empty() {
            self.asker = self.command();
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
        if let Some(title) = self.status.retitled() {
            let named = self.command().zip(title);
            self.title = named.and_then(|(command, title)| {
                let title = status::without_program(&title, &command.0)?;
                Some((command, title))
            });
        }
        if self.screens.is_empty() {
            self.forget_ended_asker();
        }
        if let Some(shell) = scheme_request(&mut self.scheme_tail, data) {
            // 出力はまとめて届くので、すぐ終わるプログラムが頼んだものは、もうシェルが前面にいる
            self.scheme_asker = match self.command() {
                Some(by) => SchemeAsker::Program(by),
                None if shell => SchemeAsker::Shell,
                None => SchemeAsker::Unknown,
            };
        }
        let (before, _) = self.history.now().asked();
        self.show(data);
        let (asked, editing) = self.history.now().asked();
        if asked != before {
            // すぐ終わるプログラム（出力の記録を表示した cat など）が頼んだものは、もうシェルが前面にいる。シェル自身（fish など）が
            // 頼むのは、行を編集している間だけ
            self.input_asker = self.command().map(|(name, _)| name).or_else(|| (!editing).then(String::new));
        }
        // 画面が無い間は、代わりに答える。答えが無いと 10 秒待つシェル（fish）がある。ほかの問い合わせの後に送り、これが返れば
        // 終わりとみなすものなので、それより前の分にも、もう答えない
        // shortcut: 2 回に分かれて届いたら気づかない。そのときは、次に開いた画面が答える
        if self.screens.is_empty()
            && let Some(process) = &self.process
            && IDENTIFY.iter().any(|ask| has(data, ask))
        {
            if has(data, SYNCS) {
                process.write(SYNC);
            }
            if has(data, KEYS) {
                process.write(format!("\x1b[?{}u", self.history.now().flags()).as_bytes());
            }
            process.write(IDENTITY);
            self.history.seen();
        }
    }

    /// 中のプログラムの出力として、画面と記録に足す。
    pub fn show(&mut self, data: &[u8]) {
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
        self.glances.clear();
        self.process = None;
        self.exited = true;
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    /// 画面を付けて `drawn` バイト描いたところで外し、描き直しで届いた分を返す。
    fn attach_and_leave(session: &mut Session, id: ListenerId, drawn: usize) -> (String, String) {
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
        assert_eq!(attach_and_leave(&mut session, 1, 1), (String::new(), "ab".into()));
        // 1 バイト目だけ描いて外れた
        assert_eq!(attach_and_leave(&mut session, 2, 0), ("a".into(), "b".into()));
        // 何も描かずに外れても、前の画面が描いた分は戻さない
        assert_eq!(attach_and_leave(&mut session, 3, 2), ("a".into(), "b".into()));
        assert_eq!(attach_and_leave(&mut session, 4, 0), ("ab".into(), String::new()));
        assert_eq!(attach_and_leave(&mut session, 5, 0), ("ab".into(), String::new()));
    }

    #[test]
    fn a_glance_leaves_the_questions_to_the_screens() {
        let log = Arc::new(Mutex::new(vec![]));
        let screen = || -> Listener {
            let log = log.clone();
            Box::new(move |o| {
                if let Output::Redraw { unseen, .. } = o {
                    log.lock().unwrap().push(unseen.to_vec());
                }
            })
        };
        let last = || log.lock().unwrap().pop().unwrap();
        let mut session = Session::default();
        session.output(b"\x1b[c");
        session.glance(1, false, screen());
        assert_eq!(last(), b"\x1b[c");
        assert!(session.has(1) && !session.answers(1));
        session.output(b"\x1b[6n");
        session.attach(2, screen());
        assert_eq!(last(), b"\x1b[c\x1b[6n");
        session.detach(1, 0);
        assert!(!session.has(1) && session.answers(2));
        // 遅れている画面が、まだ受け取っていない問い合わせ
        let flood = vec![b'x'; AHEAD + 1];
        session.output(&flood);
        session.output(b"\x1b[5n");
        assert!(session.glance(3, true, Box::new(|_| unreachable!())));
        assert!(session.has(3) && !session.answers(3));
        session.detach(3, 0);
        session.drawn(2, flood.len() + 7);
        assert_eq!(last(), b"\x1b[5n");
    }

    /// 前面のコマンドの名前と、打ち込まれたもの。
    struct Named(Arc<Mutex<Option<String>>>, Arc<Mutex<Vec<u8>>>);
    impl PtyProcess for Named {
        fn write(&self, data: &[u8]) {
            self.1.lock().unwrap().extend(data);
        }
        fn resize(&self, _: Size) {}
        fn busy(&self) -> bool {
            self.command().is_some()
        }
        fn command(&self) -> Option<String> {
            self.0.lock().unwrap().clone()
        }
    }

    #[test]
    fn a_title_belongs_to_the_command_that_gave_it() {
        let front = Arc::new(Mutex::new(None));
        let set = |name: Option<&str>| *front.lock().unwrap() = name.map(Into::into);
        let mut session = Session::default();
        session.started(Box::new(Named(front.clone(), Arc::default())));
        let title = |session: &mut Session| session.front(false).title;
        // シェルがプロンプトで付けたもの
        session.output(b"\x1b]0;me@host\x07$ ");
        set(Some("agent"));
        assert_eq!(title(&mut session), None);
        session.output(b"\x1b]0;fix\x07");
        assert_eq!(title(&mut session).as_deref(), Some("fix"));
        session.output(b"\x1b]2;renamed\x07");
        assert_eq!(title(&mut session).as_deref(), Some("renamed"));
        set(Some("other"));
        assert_eq!(title(&mut session), None);
        // 題を消さずに終わった後の、同じコマンド
        set(None);
        assert_eq!(title(&mut session), None);
        set(Some("agent"));
        assert_eq!(title(&mut session), None);
        session.output(b"\x1b]0;a\x07\x1b]0;\x07");
        assert_eq!(title(&mut session), None);
    }

    /// どれも同じ名前のコマンド。前面のものの番号（無ければシェル）と、止めてあるものがあるか。
    struct Agents(Arc<Mutex<(Option<i32>, bool)>>);
    impl PtyProcess for Agents {
        fn write(&self, _: &[u8]) {}
        fn resize(&self, _: Size) {}
        fn busy(&self) -> bool {
            self.group().is_some()
        }
        fn stopped(&self) -> bool {
            self.0.lock().unwrap().1
        }
        fn command(&self) -> Option<String> {
            self.group().map(|_| "agent".into())
        }
        fn group(&self) -> Option<i32> {
            self.0.lock().unwrap().0
        }
    }

    #[test]
    fn a_stopped_commands_title_does_not_belong_to_another_with_the_same_name() {
        let front = Arc::new(Mutex::new((Some(1), false)));
        let mut session = Session::default();
        session.started(Box::new(Agents(front.clone())));
        session.output(b"\x1b]2;first\x07");
        assert_eq!(session.front(false).title.as_deref(), Some("first"));
        *front.lock().unwrap() = (None, true);
        assert_eq!(session.front(false).title, None);
        *front.lock().unwrap() = (Some(2), true);
        assert_eq!(session.front(false).title, None);
        *front.lock().unwrap() = (Some(1), false);
        assert_eq!(session.front(false).title.as_deref(), Some("first"));
    }

    #[test]
    fn a_scheme_notification_only_goes_to_the_process_that_asked() {
        let front = Arc::new(Mutex::new((Some(1), false)));
        let mut session = Session::default();
        session.started(Box::new(Agents(front.clone())));
        assert!(!session.wants_scheme());
        session.output(b"\x1b[?20");
        session.output(b"31h");
        assert!(session.wants_scheme());
        *front.lock().unwrap() = (Some(2), true);
        assert!(!session.wants_scheme());
        *front.lock().unwrap() = (Some(1), false);
        assert!(session.wants_scheme());
    }

    #[test]
    fn a_label_belongs_to_the_process_it_was_given_to() {
        let front = Arc::new(Mutex::new((None, false)));
        let set = |group, stopped| *front.lock().unwrap() = (group, stopped);
        let mut session = Session::default();
        session.started(Box::new(Agents(front.clone())));
        let label = |session: &mut Session| session.front(false).label;
        session.label("work");
        set(Some(1), false);
        assert_eq!(label(&mut session), None, "何も動いていないときには付かない");
        session.label("work");
        // 題が変わっても残る
        session.output(b"\x1b]0;fix\x07");
        assert_eq!(label(&mut session).as_deref(), Some("work"));
        // Ctrl-Z で止めて、同じ名前の別のものを動かし、終えてから戻る
        set(None, true);
        assert_eq!(label(&mut session), None);
        set(Some(2), true);
        assert_eq!(label(&mut session), None);
        session.label("home");
        assert_eq!(label(&mut session).as_deref(), Some("home"));
        set(Some(1), false);
        assert_eq!(label(&mut session).as_deref(), Some("work"));
        // 終わったことを見る前に、同じ名前の次のものが動いた
        set(Some(3), false);
        assert_eq!(label(&mut session), None);
        set(None, false);
        assert_eq!(label(&mut session), None);
        set(Some(1), false);
        assert_eq!(label(&mut session), None, "終わった後に、同じ番号が使い回された");
        for (text, expected) in
            [("仕事\u{202e}", Some("仕事")), ("a\x1b[31m", None), ("", None), (&"x".repeat(99), Some(&*"x".repeat(30)))]
        {
            session.label("before");
            session.label(text);
            assert_eq!(label(&mut session).as_deref(), expected, "{text:?}");
        }
    }

    #[test]
    fn info_belongs_to_the_process_it_was_given_to() {
        let front = Arc::new(Mutex::new((None, false)));
        let mut session = Session::default();
        session.started(Box::new(Agents(front.clone())));
        let info = |session: &mut Session| session.front(false).info;
        session.info("{}");
        *front.lock().unwrap() = (Some(1), false);
        assert_eq!(info(&mut session), None, "何も動いていないときには付かない");
        session.info("{}");
        assert_eq!(info(&mut session).as_deref(), Some("{}"));
        session.info("");
        assert_eq!(info(&mut session), None);
        session.info("{}");
        session.name("確認");
        assert_eq!(session.front(false).name.as_deref(), Some("確認"));
        *front.lock().unwrap() = (None, false);
        assert_eq!((info(&mut session), session.front(false).name), (None, None));
        *front.lock().unwrap() = (Some(1), false);
        assert_eq!(info(&mut session), None, "終わった後に、同じ番号が使い回された");
    }

    #[test]
    fn a_question_of_a_command_that_already_ended_is_not_answered() {
        let (front, typed) = (Arc::new(Mutex::new(None)), Arc::new(Mutex::new(vec![])));
        let set = |name: Option<&str>| *front.lock().unwrap() = name.map(Into::into);
        let mut session = Session::default();
        session.started(Box::new(Named(front.clone(), typed.clone())));
        // まだ動いていれば、答える
        set(Some("ask"));
        session.output(b"\x1b[6n");
        assert_eq!(attach_and_leave(&mut session, 1, 0), (String::new(), "\x1b[6n".into()));
        // 終わった後の、シェルの問い合わせには答える
        set(None);
        session.output(b"$ \x1b[6n");
        assert_eq!(attach_and_leave(&mut session, 2, 0), ("\x1b[6n".into(), "$ \x1b[6n".into()));
        set(Some("ask"));
        session.output(b"\x1b[5n");
        set(None);
        assert_eq!(attach_and_leave(&mut session, 3, 0).1, "");
        // 画面が無くても答える。画面は、もう答えない
        session.output(b"\x1b]11;?\x07\x1b[0c");
        assert_eq!(*typed.lock().unwrap(), IDENTITY);
        assert_eq!(attach_and_leave(&mut session, 4, 0).1, "");
        // キーの送り方の問い合わせは、対応していると分かるように、先に答える
        typed.lock().unwrap().clear();
        session.output(b"\x1b[>1u\x1b[?u\x1b[c");
        assert_eq!(*typed.lock().unwrap(), [b"\x1b[?1u", IDENTITY].concat());
    }

    #[test]
    fn what_a_program_that_vanished_asked_of_the_input_is_taken_back() {
        let (front, typed) = (Arc::new(Mutex::new(None)), Arc::new(Mutex::new(vec![])));
        let set = |name: Option<&str>| *front.lock().unwrap() = name.map(Into::into);
        let mut session = Session::default();
        session.started(Box::new(Named(front.clone(), typed)));
        let seen = Arc::new(Mutex::new(vec![]));
        let log = seen.clone();
        let listener = move |o: Output| {
            if let Output::Data(data) = o {
                log.lock().unwrap().extend(data);
            }
        };
        session.attach(1, Box::new(listener));
        let shown = |session: &mut Session| {
            session.front(false);
            String::from_utf8(std::mem::take(&mut *seen.lock().unwrap())).unwrap()
        };
        // 動いている間と、頼んだものを戻してから終わったときは、何もしない
        set(Some("agent"));
        session.output(b"\x1b[>7u\x1b[?1000h");
        assert_eq!(shown(&mut session), "\x1b[>7u\x1b[?1000h");
        session.output(b"\x1b[<u\x1b[?1000l");
        set(None);
        assert_eq!(shown(&mut session), "\x1b[<u\x1b[?1000l");
        // 戻さずに終わった
        set(Some("ssh"));
        session.output(b"\x1b[?1003h");
        set(None);
        assert_eq!([shown(&mut session), shown(&mut session)], [format!("\x1b[?1003h{INPUTS_OFF}"), String::new()]);
        assert!(!session.history.now().asks_inputs());
        // 頼んだことが届いたときには、もう終わっていた
        session.output(b"\x1b[?2004l\x1b[>1u");
        assert_eq!(shown(&mut session), format!("\x1b[?2004l\x1b[>1u{INPUTS_OFF}"));
        // プロンプトで頼むシェル（fish）のものは、残す
        session.output(b"\x1b[?2004h\x1b[=5u");
        assert_eq!(shown(&mut session), "\x1b[?2004h\x1b[=5u");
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
