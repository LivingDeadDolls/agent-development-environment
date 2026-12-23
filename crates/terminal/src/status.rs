//! 中のプログラムが端末に知らせる、自分の状態（OSC 7501、Program Status Protocol）。
//! 仕様: <https://www.superlogical.com/rex/docs/build/program-status>

use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};

const ESC: u8 = 0x1b;
const START: &[u8] = b"\x1b]7501;";
/// 1 件の長さの上限（仕様の値）。
const LIMIT: usize = 4096;

/// 問い合わせ（`?`）への答え。これが返らないと、何も知らせないプログラムがある。
/// 状態を並べるのは、端末が打ち返した答えを、問い合わせと取り違えないため。
pub const ANSWER: &[u8] = b"\x1b]7501;?:states=idle,working,done,blocked,error\x1b\\";

/// 待っているだけ（idle）なら、状態は無い。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Working,
    /// 利用者の答えを待っている
    Blocked,
    Done,
    Error,
}

impl Status {
    /// 結果なので、プログラムが終わっても、利用者が見るまで残す。
    pub fn is_result(self) -> bool {
        matches!(self, Self::Done | Self::Error)
    }
}

/// 出力の中から、状態を読む。出力はどこで切れて届いてもよい。
#[derive(Default)]
pub struct Reader {
    /// 読みかけの制御シーケンス。`START` で始まるかもしれない間だけ持つ
    held: Vec<u8>,
    pub status: Option<Status>,
    /// その説明
    pub message: Option<String>,
    /// どちらかが変わった回数。すぐに元と同じ状態へ戻っても、別のことだと分かるように
    pub changes: u32,
}

impl Reader {
    fn change(&mut self, status: Option<Status>, message: Option<String>) {
        self.changes += u32::from(self.status != status || self.message != message);
        (self.status, self.message) = (status, message);
    }

    /// 問い合わせがあれば true。
    pub fn read(&mut self, mut data: &[u8]) -> bool {
        let mut asked = false;
        loop {
            if self.held.is_empty() {
                let Some(at) = data.iter().position(|b| *b == ESC) else { return asked };
                data = &data[at..];
            }
            let [byte, rest @ ..] = data else { return asked };
            data = rest;
            // 中身の中の ESC は、終わり（ESC \）か、次のシーケンスの始まり
            if self.held.len() > 1 && self.held.last() == Some(&ESC) && *byte != b'\\' {
                self.held = vec![ESC];
            }
            self.held.push(*byte);
            let Some(body) = self.held.strip_prefix(START) else {
                // 端末の初期化（RIS）
                if self.held == b"\x1bc" {
                    self.change(None, None);
                }
                if !START.starts_with(&self.held) {
                    self.held = if *byte == ESC { vec![ESC] } else { vec![] };
                }
                continue;
            };
            if let Some(body) = body.strip_suffix(b"\x07").or(body.strip_suffix(b"\x1b\\")) {
                asked |= body == b"?";
                if let Some((status, message)) = read(body) {
                    self.change(status, message);
                }
                self.held.clear();
            } else if self.held.len() >= LIMIT {
                // 最後が ESC なら、次の報告の始まりかもしれない
                self.held = if *byte == ESC { vec![ESC] } else { vec![] };
            }
        }
    }
}

/// 1 件の中身。知らない状態と、一部の作業（`id` があるもの。サブエージェントなど）は読まない。
fn read(body: &[u8]) -> Option<(Option<Status>, Option<String>)> {
    // 壊れた文字があっても、ほかの項目は読む
    let body = String::from_utf8_lossy(body);
    let pairs =
        || body.split(':').filter_map(|pair| pair.split_once('=')).map(|(key, value)| (key.trim(), value.trim()));
    if pairs().any(|(key, _)| key == "id") {
        return None;
    }
    let last = |name: &str| Some(pairs().rfind(|(key, _)| *key == name)?.1);
    let status = match last("state")? {
        "idle" | "clear" => None,
        "working" => Some(Status::Working),
        "blocked" => Some(Status::Blocked),
        "done" => Some(Status::Done),
        "error" => Some(Status::Error),
        _ => return None,
    };
    Some((status, last("msg").and_then(message)))
}

/// 利用者に見せる説明。制御文字の入ったものは使わない。並びを逆にするなど、見た目を変える文字は除く。
fn message(encoded: &str) -> Option<String> {
    let text = String::from_utf8(STANDARD.decode(encoded).ok()?).ok()?;
    let hidden =
        |c| matches!(c, '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
    let shown: String = text.chars().filter(|c| !hidden(*c)).collect();
    (!shown.trim().is_empty() && !shown.contains(char::is_control)).then_some(shown)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_status_is_read_wherever_the_output_is_cut() {
        let output = b"a\x1b[31mb\x1b]0;title\x07\x1b]7501;state=working:app=x\x1b\\c\x1b]7501;state=blocked:kind=permission:msg=YQ==\x07d";
        for cut in 0..=output.len() {
            let mut reader = Reader::default();
            assert!(!reader.read(&output[..cut]) && !reader.read(&output[cut..]));
            assert_eq!((reader.status, reader.held.len()), (Some(Status::Blocked), 0), "{cut}");
        }
    }

    #[test]
    fn a_message_is_shown_only_when_it_is_plain_text() {
        let mut reader = Reader::default();
        for (text, shown) in [("許可: \u{202e}ls", Some("許可: ls")), ("a\x1b[2J", None), (" ", None)] {
            reader.read(format!("\x1b]7501;state=blocked:msg={}\x07", STANDARD.encode(text)).as_bytes());
            assert_eq!((reader.status, reader.message.as_deref()), (Some(Status::Blocked), shown));
        }
        reader.read(b"\x1b]7501;state=error:msg=%%%\x07");
        assert_eq!((reader.status, reader.message), (Some(Status::Error), None));
    }

    #[test]
    fn a_question_is_told_apart_from_its_echoed_answer() {
        let mut reader = Reader::default();
        assert!(!reader.read(b"\x1b]7501;"));
        assert!(reader.read(b"?\x1b\\"));
        assert!(!reader.read(ANSWER));
        assert_eq!(reader.status, None);
    }

    #[test]
    fn what_is_not_the_status_of_the_program_itself_changes_nothing() {
        let mut reader = Reader::default();
        reader.read(b"\x1b]7501;state=done\x07");
        let long = format!("\x1b]7501;state=error:msg={}\x07", "a".repeat(LIMIT));
        for other in ["state=working:id=agent/1", "state=dancing", "progress=3", &long[START.len()..long.len() - 1]] {
            reader.read(format!("\x1b]7501;{other}\x07").as_bytes());
            assert_eq!(reader.status, Some(Status::Done), "{}", &other[..12.min(other.len())]);
        }
        // 途中で別のシーケンスが始まった
        reader.read(b"\x1b]7501;state=err\x1b[0m\x1b]7501;state=idle\x07");
        assert_eq!(reader.status, None);
    }

    #[test]
    fn a_broken_or_endless_report_does_not_hide_the_next_state() {
        for length in LIMIT - 3..LIMIT + 3 {
            let mut output = b"\x1b]7501;state=error:msg=".to_vec();
            output.resize(length, b'a');
            output.extend(b"\x1b]7501;state=working\x07");
            let mut reader = Reader::default();
            reader.read(&output);
            assert_eq!(reader.status, Some(Status::Working), "{length}");
        }
        let mut reader = Reader::default();
        reader.read(b"\x1b]7501;state=done:foo=\xff\x07");
        assert_eq!(reader.status, Some(Status::Done));
    }

    #[test]
    fn spaces_are_ignored_and_a_reset_clears_the_status() {
        let mut reader = Reader::default();
        reader.read(b"\x1b]7501; state = done : app = x\x07");
        assert_eq!(reader.status, Some(Status::Done));
        reader.read(b"\x1b");
        reader.read(b"c");
        assert_eq!(reader.status, None);
    }
}
