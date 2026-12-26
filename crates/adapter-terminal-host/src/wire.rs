//! アプリと端末ホストの間の通信の形。

use std::{
    collections::BTreeMap,
    io::{self, Read, Write},
    os::unix::net::UnixStream,
    sync::mpsc::{Sender, channel},
    thread,
};

use kernel::TaskId;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use terminal::{Front, PtyError, Size, TerminalId};

/// この下の形か意味を変えたら上げる（形は、下のテストが固定している）。違う版どうしは、`Hello` より先の話をしない。
/// 上げると、利用者は動いているシェルを全部終わらせることになる。無くても困らない項目を足すだけなら、`#[serde(default)]` を
/// 付けて、上げない（前の版は知らない項目を読み飛ばし、前の版から届かなければ既定の値になる）。
pub const PROTOCOL: u32 = 4;

/// ホストが、つながった直後に送るもの。どの版でも変えない。
pub struct Hello {
    pub protocol: u32,
    /// 動いているシェルの数
    pub running: u32,
}

/// `Hello` への返事。どの版でも変えない。
pub const TALK: u8 = 0;
/// シェルを全部止めて、ホストを終わらせる。
pub const STOP: u8 = 1;

impl Hello {
    pub fn send(&self, stream: &mut impl Write) -> io::Result<()> {
        stream.write_all(&[self.protocol.to_le_bytes(), self.running.to_le_bytes()].concat())
    }

    pub fn receive(stream: &mut impl Read) -> io::Result<Self> {
        let mut number = || {
            let mut bytes = [0; 4];
            stream.read_exact(&mut bytes).map(|()| u32::from_le_bytes(bytes))
        };
        Ok(Self { protocol: number()?, running: number()? })
    }
}

/// 付いている画面の番号。アプリが決める（開けたという返事より先に、出力が届き始めるため）。
pub type ScreenId = u64;

/// アプリ → ホスト。
#[derive(Serialize, Deserialize)]
pub enum Request {
    /// `folder` は、最初は None（もう動いているシェルには要らない）。`NoFolder` が返ったら、同じ `screen` で送り直す
    Open {
        screen: ScreenId,
        terminal: TerminalId,
        folder: Option<String>,
        /// `Start::shell`。前の版のホストは読み飛ばし、ログインシェルを起動する
        #[serde(default)]
        shell: String,
        /// `Start::env`。前の版のホストは読み飛ばす
        #[serde(default)]
        env: BTreeMap<String, String>,
        /// 画面ではなく、CLI が付く。動いているシェルの大きさを変えず、続きの出力も届かない。前の版のホストは読み飛ばして、画面として扱う
        #[serde(default)]
        keep: bool,
        /// `keep` で打ち込むだけなら、描き直しの代わりに `Opened` で出力の有無を返す。前の版は描き直しを送る
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        input_only: bool,
        size: Size,
        restart: bool,
    },
    Detach {
        screen: ScreenId,
        drawn: usize,
    },
    Drawn {
        screen: ScreenId,
        drawn: usize,
    },
    /// 続くバイト列を打ち込む。`reply` は、端末が自動で答えたもの
    Write {
        screen: ScreenId,
        reply: bool,
    },
    Resize {
        screen: ScreenId,
        size: Size,
    },
    Close {
        terminal: TerminalId,
    },
    CloseTask {
        task: TaskId,
    },
    /// `Reply::Busy` が返る
    Busy {
        terminal: TerminalId,
        /// 利用者が見ている。前の版のホストは読み飛ばす
        #[serde(default)]
        seen: bool,
        /// 聞く前に、動いているコマンドに付ける短い文字。空なら外す。前の版のホストは読み飛ばす（別の頼みにすると、読めずに切れる）
        #[serde(default)]
        label: Option<String>,
        /// 聞く前に、動いているコマンドに付ける、見出しに出すもの。空なら外す。前の版のホストは読み飛ばす
        #[serde(default)]
        info: Option<String>,
        /// 聞く前に、動いているコマンドに付ける、していることの短い名前。空なら外す。前の版のホストは読み飛ばす
        #[serde(default)]
        name: Option<String>,
        /// 聞く前に、中のプログラムの出力として足すもの。前の版のホストは読み飛ばす（足せるかは、返事の `shows` で分かる）
        #[serde(default)]
        show: Option<String>,
    },
}

/// ホスト → アプリ。`TALK` の後、最初の 1 件だけは、動いているシェルの一覧（`Vec<TerminalId>`）。
#[derive(Serialize, Deserialize)]
pub enum Reply {
    Opened {
        screen: ScreenId,
        result: Result<(), Refusal>,
        /// 付いた後の、シェルの大きさ
        #[serde(default)]
        size: Option<Size>,
        /// `input_only` で付いたときに、すでに出力があった
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        has_output: bool,
    },
    /// 続くバイト列の、`seen` バイトまでが `Output::Redraw` の seen、残りが unseen
    Redraw {
        screen: ScreenId,
        seen: usize,
    },
    Data {
        screen: ScreenId,
    },
    Exit {
        screen: ScreenId,
    },
    Busy {
        terminal: TerminalId,
        /// `Request::Busy` の `show` を足せる版のホストか。前の版のホストからは false
        #[serde(default)]
        shows: bool,
        #[serde(flatten)]
        front: Front,
    },
}

/// 開けなかった理由。
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Refusal {
    /// 起動が要るのに、フォルダが分からない
    NoFolder,
    Pty(PtyError),
}

/// 1 件。先頭に、見出し（JSON）と続くバイト列の長さを置く。
pub fn frame(head: &impl Serialize, body: &[&[u8]]) -> Vec<u8> {
    let head = serde_json::to_vec(head).expect("plain data");
    let length: usize = body.iter().map(|b| b.len()).sum();
    let mut frame = Vec::with_capacity(16 + head.len() + length);
    frame.extend((head.len() as u64).to_le_bytes());
    frame.extend((length as u64).to_le_bytes());
    frame.extend(head);
    body.iter().for_each(|b| frame.extend(*b));
    frame
}

pub fn read<T: DeserializeOwned>(stream: &mut impl Read) -> io::Result<(T, Vec<u8>)> {
    let mut length = || {
        let mut bytes = [0; 8];
        stream.read_exact(&mut bytes).map(|()| u64::from_le_bytes(bytes))
    };
    let (head, body) = (length()?, length()?);
    let mut bytes = |length: u64| {
        let mut bytes = vec![];
        // 届いた分だけ確保する（壊れた長さを信じて、大きなメモリを取らない）
        let read = stream.by_ref().take(length).read_to_end(&mut bytes)?;
        if read as u64 == length { Ok(bytes) } else { Err(io::Error::from(io::ErrorKind::UnexpectedEof)) }
    };
    Ok((serde_json::from_slice(&bytes(head)?)?, bytes(body)?))
}

/// 送る順番の列。入れるほうは待たない。相手が読まずに止まっていても、シェルや画面を止めない
/// （画面が描き終えていない出力はたまりすぎないように、`Terminals` が送るのをやめる）。
pub fn outbox(mut stream: UnixStream) -> Sender<Vec<u8>> {
    let (sender, queue) = channel::<Vec<u8>>();
    thread::spawn(move || {
        for frame in queue {
            if stream.write_all(&frame).is_err() {
                break;
            }
        }
        // 読む側も終わらせる
        let _ = stream.shutdown(std::net::Shutdown::Both);
    });
    sender
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 落ちたら、期待する文字列を直すだけでなく、`PROTOCOL` を 1 つ上げる（前の版のホストと話せなくなるため）。
    /// 上げなくてよいのは、`PROTOCOL` の説明にある足し方だけ。そのときは、下の「前の版の形」のテストにも足す。
    #[test]
    fn the_shape_changes_only_together_with_the_protocol_number() {
        let (screen, task, size) = (1, TaskId(2), Size { cols: 3, rows: 4 });
        let terminal = TerminalId { task, number: 7 };
        let env = [("A".into(), "b".into())].into();
        let requests = [
            Request::Open {
                screen,
                terminal,
                folder: Some("/w".into()),
                shell: "/s".into(),
                env,
                keep: true,
                input_only: true,
                size,
                restart: true,
            },
            Request::Detach { screen, drawn: 5 },
            Request::Drawn { screen, drawn: 5 },
            Request::Write { screen, reply: true },
            Request::Resize { screen, size },
            Request::Close { terminal },
            Request::CloseTask { task },
            Request::Busy {
                terminal,
                seen: true,
                label: Some("l".into()),
                info: Some("i".into()),
                name: Some("n".into()),
                show: Some("s".into()),
            },
        ];
        let refused = |why| Reply::Opened { screen, result: Err(why), size: None, has_output: false };
        let errors = [PtyError::FolderMissing("/w".into()), PtyError::Failed("e".into())];
        let front = Front {
            busy: true,
            command: Some("c".into()),
            title: Some("t".into()),
            label: Some("l".into()),
            info: Some("i".into()),
            name: Some("n".into()),
            run: Some(terminal::Run { start: 1, end: Some(2), result: Some(terminal::Status::Done), nth: 3 }),
            status: Some(terminal::Status::Done),
            message: Some("m".into()),
            foreground: Some(8),
            changes: 2,
            result: Some(terminal::Status::Error),
        };
        let mut replies = vec![
            Reply::Opened { screen, result: Ok(()), size: Some(size), has_output: true },
            refused(Refusal::NoFolder),
            Reply::Redraw { screen, seen: 6 },
            Reply::Data { screen },
            Reply::Exit { screen },
            Reply::Busy { terminal, shows: true, front },
        ];
        replies.extend(errors.map(|e| refused(Refusal::Pty(e))));
        // 種類を足すと、ここがコンパイルできなくなる。上の例にも足して、`PROTOCOL` を上げる
        requests.iter().for_each(|r| match r {
            Request::Open { .. } | Request::Detach { .. } | Request::Drawn { .. } => {}
            Request::Write { .. } | Request::Resize { .. } | Request::Close { .. } => {}
            Request::CloseTask { .. } | Request::Busy { .. } => {}
        });
        replies.iter().for_each(|r| match r {
            Reply::Redraw { .. } | Reply::Data { .. } | Reply::Exit { .. } | Reply::Busy { .. } => {}
            Reply::Opened { result: Ok(()) | Err(Refusal::NoFolder), .. } => {}
            Reply::Opened { result: Err(Refusal::Pty(PtyError::FolderMissing(_) | PtyError::Failed(_))), .. } => {}
        });
        let shape = (PROTOCOL, requests, replies, vec![terminal]);
        assert_eq!(
            serde_json::to_string(&shape).unwrap(),
            concat!(
                r#"[4,[{"Open":{"screen":1,"terminal":{"task":2,"number":7},"folder":"/w","shell":"/s","env":{"A":"b"},"keep":true,"input_only":true,"size":{"cols":3,"rows":4},"restart":true}},"#,
                r#"{"Detach":{"screen":1,"drawn":5}},{"Drawn":{"screen":1,"drawn":5}},{"Write":{"screen":1,"reply":true}},"#,
                r#"{"Resize":{"screen":1,"size":{"cols":3,"rows":4}}},{"Close":{"terminal":{"task":2,"number":7}}},"#,
                r#"{"CloseTask":{"task":2}},{"Busy":{"terminal":{"task":2,"number":7},"seen":true,"label":"l","info":"i","name":"n","show":"s"}}],"#,
                r#"[{"Opened":{"screen":1,"result":{"Ok":null},"size":{"cols":3,"rows":4},"has_output":true}},{"Opened":{"screen":1,"result":{"Err":"NoFolder"},"size":null}},"#,
                r#"{"Redraw":{"screen":1,"seen":6}},{"Data":{"screen":1}},{"Exit":{"screen":1}},{"Busy":{"terminal":{"task":2,"number":7},"shows":true,"busy":true,"command":"c","title":"t","label":"l","info":"i","name":"n","run":{"start":1,"end":2,"result":"done","nth":3},"status":"done","message":"m","foreground":8,"changes":2,"result":"error"}},"#,
                r#"{"Opened":{"screen":1,"result":{"Err":{"Pty":{"FolderMissing":"/w"}}},"size":null}},"#,
                r#"{"Opened":{"screen":1,"result":{"Err":{"Pty":{"Failed":"e"}}},"size":null}}],[{"task":2,"number":7}]]"#
            )
        );
        let mut hello = vec![];
        Hello { protocol: 1, running: 2 }.send(&mut hello).unwrap();
        assert_eq!((hello, TALK, STOP), (vec![1, 0, 0, 0, 2, 0, 0, 0], 0, 1), "どの版でも変えない");
        assert_eq!(frame(&"h", &[b"b", b"c"]), b"\x03\0\0\0\0\0\0\0\x02\0\0\0\0\0\0\0\"h\"bc");
    }

    /// 同じ `PROTOCOL` のまま項目を足した、その前の形。更新した後も動いているホストや、前の版のアプリから届く。
    #[test]
    fn what_was_sent_from_before_an_addition_can_still_be_read() {
        let busy = r#"{"Busy":{"terminal":{"task":2,"number":7},"busy":true}}"#;
        let Reply::Busy { front, shows, .. } = serde_json::from_str(busy).unwrap() else { panic!() };
        assert_eq!((front, shows), (Front { busy: true, ..Front::default() }, false));
        let newer = r#"{"Busy":{"terminal":{"task":2,"number":7},"busy":true,"status":"not-yet-known"}}"#;
        let Reply::Busy { front, .. } = serde_json::from_str(newer).unwrap() else { panic!() };
        assert_eq!(front, Front { busy: true, ..Front::default() }, "後の版で足した状態");
        let ask = r#"{"Busy":{"terminal":{"task":2,"number":7}}}"#;
        assert!(matches!(
            serde_json::from_str(ask).unwrap(),
            Request::Busy { seen: false, label: None, info: None, name: None, show: None, .. }
        ));
        let open = r#"{"Open":{"screen":1,"terminal":{"task":2,"number":7},"folder":"/w","size":{"cols":3,"rows":4},"restart":true}}"#;
        let Request::Open { shell, env, keep, input_only, .. } = serde_json::from_str(open).unwrap() else { panic!() };
        assert_eq!((shell.as_str(), env.len(), keep, input_only), ("", 0, false, false));
        let opened = r#"{"Opened":{"screen":1,"result":{"Ok":null}}}"#;
        let Reply::Opened { size, has_output, .. } = serde_json::from_str(opened).unwrap() else { panic!() };
        assert_eq!((size, has_output), (None, false));
    }
}
