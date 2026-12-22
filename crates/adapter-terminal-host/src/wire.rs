//! アプリと端末ホストの間の通信の形。

use std::{
    io::{self, Read, Write},
    os::unix::net::UnixStream,
    path::Path,
    sync::{
        atomic::{AtomicU32, Ordering},
        mpsc::{Sender, channel},
    },
    thread,
};

use kernel::TaskId;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use terminal::{PtyError, Size};

/// 下の形か意味を変えたら上げる。違う版どうしは、`Hello` より先の話をしない。
pub const PROTOCOL: u32 = 1;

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
    /// `folder` は、アプリが引けなかったら None（もう動いているシェルには要らない）
    Open {
        screen: ScreenId,
        task: TaskId,
        folder: Option<String>,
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
    /// 続くバイト列を打ち込む
    Write {
        task: TaskId,
    },
    Resize {
        task: TaskId,
        size: Size,
    },
    Close {
        task: TaskId,
    },
}

/// ホスト → アプリ。
#[derive(Serialize, Deserialize)]
pub enum Reply {
    Opened {
        screen: ScreenId,
        result: Result<(), Refusal>,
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

/// ソケットのパスは 103 バイトまでなので、短い名前のリンクを通して使う。
pub fn through_short_path<T>(folder: &Path, act: impl FnOnce(&Path) -> io::Result<T>) -> io::Result<T> {
    static COUNT: AtomicU32 = AtomicU32::new(0);
    // macOS の一時フォルダは、ほかの利用者が書けない
    let name = format!("terminals-{}-{}", std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed));
    let link = std::env::temp_dir().join(name);
    let _ = std::fs::remove_file(&link);
    std::os::unix::fs::symlink(folder, &link)?;
    let result = act(&link.join("socket"));
    let _ = std::fs::remove_file(&link);
    result
}
