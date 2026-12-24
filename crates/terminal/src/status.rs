//! 中のプログラムが端末に知らせる、自分の状態（OSC 7501、Program Status Protocol）と、題（OSC 0 と 2）。
//! 仕様: <https://www.superlogical.com/rex/docs/build/program-status>

use std::collections::BTreeMap;

use base64::{
    Engine,
    alphabet::STANDARD,
    engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig},
};
use serde::{
    Deserialize, Deserializer, Serialize,
    de::{IntoDeserializer, value::Error},
};

const ESC: u8 = 0x1b;
const START: &[u8] = b"\x1b]7501;";
const TITLES: [&[u8]; 2] = [b"\x1b]0;", b"\x1b]2;"];
/// シェルがプロンプトを出した（OSC 133）。中のプログラムは終わっている。ssh の先など、前面のコマンドでは分からないとき用
const PROMPT: &[u8] = b"\x1b]133;A";
/// 貼り付けの始まりと終わりに印を付ける頼み（bracketed paste）。続く h で頼み、l でやめる。シェルは、行を打つのを待つ間だけ頼む
const PASTE: &[u8] = b"\x1b[?2004";
/// 1 件の長さの上限（仕様の値）。
const LIMIT: usize = 4096;
/// 題の文字数の上限。長いものを、確認の文などにそのまま出さないように。
const TITLE: usize = 100;
/// 外から付ける短い文字の、文字数の上限。
const LABEL: usize = 30;
/// 覚えておく、一部の作業の数の上限。仕様は、64 は覚えることを求めている。
const PARTS: usize = 256;
/// 末尾の = は、あってもなくてもよい。
const BASE64: GeneralPurpose = GeneralPurpose::new(
    &STANDARD,
    GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent),
);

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

/// 知らない状態は、無いものとみなす。端末ホストのほうが新しいと、この版には無い状態が届く。読めないことにすると、つながりごと切れる。
pub fn known<'de, D: Deserializer<'de>>(from: D) -> Result<Option<Status>, D::Error> {
    let name = Option::<String>::deserialize(from)?;
    Ok(name.and_then(|name| Status::deserialize(IntoDeserializer::<Error>::into_deserializer(name)).ok()))
}

/// 出力の中から、状態を読む。出力はどこで切れて届いてもよい。
#[derive(Default)]
pub struct Reader {
    /// 読みかけの制御シーケンス。`START` か `TITLES` で始まるかもしれない間だけ持つ
    held: Vec<u8>,
    /// プログラム自身の状態と、その説明
    own: Option<Said>,
    /// 一部の作業（`id` のあるもの。サブエージェントや、起動時の確認など）のうち、利用者の答えを待っているものと、その説明。
    /// 作業中かどうかは見ない（開発サーバーなどを動かしている間、ずっと作業中になる）
    parts: BTreeMap<String, Option<String>>,
    /// 今の結果を、利用者が見た
    seen: bool,
    changes: u32,
    /// 前に `reported` を呼んだ後に、知らせがあった
    reported: bool,
    /// 貼り付けの印（`PASTE`）を頼んでいるか。1 度も言わなければ None
    pasting: Option<bool>,
    /// 最後の結果。利用者が見ても、プログラムが終わっても残り、次の状態が届くと消える
    result: Option<Status>,
    /// 前に `retitled` を呼んだ後に届いた題。取り消されたら、中身が None
    title: Option<Option<String>>,
}

type Said = (Status, Option<String>);

/// 1 件の知らせ。
enum Report {
    Own(Option<Said>),
    /// 一部の作業。答えを待っていなければ None
    Part(String, Option<Option<String>>),
    /// `id` の作業と、その下のもの。無ければ全部
    Clear(Option<String>),
}

impl Reader {
    /// 今の状態と説明。一部でも利用者の答えを待っていれば、それ。
    pub fn now(&self) -> Option<Said> {
        let own = self.own.clone().filter(|(status, _)| !(self.seen && status.is_result()));
        match self.parts.values().next() {
            Some(message) if own.as_ref().is_none_or(|(status, _)| *status != Status::Blocked) => {
                Some((Status::Blocked, message.clone()))
            }
            _ => own,
        }
    }

    /// 変わった回数。すぐに元と同じ状態へ戻っても、別のことだと分かるように。結果の説明だけが後から届いても、数えない
    /// （Claude Code は、完了の数秒後に、要約を付けてもう一度知らせる）。
    pub fn changes(&self) -> u32 {
        self.changes
    }

    /// 前に呼んだ後に、状態の知らせがあったか（同じ状態でも、手が空いたという知らせでも）。
    pub fn reported(&mut self) -> bool {
        std::mem::take(&mut self.reported)
    }

    /// 最後の結果。`now` と違い、見たかどうかに関わらない。
    pub fn result(&self) -> Option<Status> {
        self.result
    }

    /// 打つのを待っているシェルか（貼り付けの印を頼んでいる）。分からなければ None。
    pub fn prompt(&self) -> Option<bool> {
        self.pasting
    }

    /// 前に呼んだ後に題が変わっていれば、それ。取り消されたら Some(None)。
    pub fn retitled(&mut self) -> Option<Option<String>> {
        self.title.take()
    }

    /// 利用者が見た。結果は、もう出さない。
    pub fn see(&mut self) {
        self.seen = true;
    }

    /// プログラムが、何も言わずに終わった。まだ見ていない結果だけを残す（見たものを覚えていると、次に動かしたものの
    /// 同じ結果まで隠す）。
    pub fn end(&mut self) {
        self.parts.clear();
        self.own.take_if(|(status, _)| self.seen || !status.is_result());
    }

    fn change(&mut self, report: Report) {
        let before = self.now();
        match report {
            Report::Own(said) => {
                self.seen &= said.as_ref().map(|(status, _)| status) == self.own.as_ref().map(|(status, _)| status);
                self.own = said;
            }
            Report::Part(id, None) => drop(self.parts.remove(&id)),
            Report::Part(id, Some(message)) if self.parts.len() < PARTS || self.parts.contains_key(&id) => {
                self.parts.insert(id, message);
            }
            Report::Part(..) => {}
            Report::Clear(None) => (self.own, self.parts) = Default::default(),
            Report::Clear(Some(id)) => self
                .parts
                .retain(|part, _| !part.strip_prefix(&id).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))),
        }
        let now = self.now();
        let same = match (&before, &now) {
            (Some((was, _)), Some((is, _))) if is.is_result() => was == is,
            _ => before == now,
        };
        if !same {
            self.changes += 1;
            self.result = now.map(|(status, _)| status).filter(|status| status.is_result());
        }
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
            let titled = TITLES.iter().find_map(|start| self.held.strip_prefix(*start));
            let Some(body) = self.held.strip_prefix(START).or(titled) else {
                // 端末の初期化（RIS）
                if self.held == b"\x1bc" {
                    self.change(Report::Clear(None));
                }
                if self.held == PROMPT {
                    self.end();
                }
                if let Some([mode @ (b'h' | b'l')]) = self.held.strip_prefix(PASTE) {
                    self.pasting = Some(*mode == b'h');
                }
                let known = [START, PROMPT, PASTE, TITLES[0], TITLES[1]];
                let known = known.iter().any(|start| start.starts_with(&self.held));
                if !known || self.held == PROMPT {
                    self.held = if *byte == ESC { vec![ESC] } else { vec![] };
                }
                continue;
            };
            if let Some(body) = body.strip_suffix(b"\x07").or(body.strip_suffix(b"\x1b\\")) {
                if titled.is_some() {
                    self.title = Some(title(body));
                } else if body == b"?" {
                    asked = true;
                } else if let Some(report) = read(body) {
                    self.change(report);
                    self.reported = true;
                }
                self.held.clear();
            } else if self.held.len() >= LIMIT {
                // 最後が ESC なら、次の報告の始まりかもしれない
                self.held = if *byte == ESC { vec![ESC] } else { vec![] };
            }
        }
    }
}

/// 1 件の中身。知らない状態は読まない。
fn read(body: &[u8]) -> Option<Report> {
    // 壊れた文字があっても、ほかの項目は読む
    let body = String::from_utf8_lossy(body);
    let pairs =
        || body.split(':').filter_map(|pair| pair.split_once('=')).map(|(key, value)| (key.trim(), value.trim()));
    let last = |name: &str| Some(pairs().rfind(|(key, _)| *key == name)?.1);
    let id = last("id").map(str::to_owned);
    let status = match last("state")? {
        "clear" => return Some(Report::Clear(id)),
        "idle" => None,
        "working" => Some(Status::Working),
        "blocked" => Some(Status::Blocked),
        "done" => Some(Status::Done),
        "error" => Some(Status::Error),
        _ => return None,
    };
    let message = last("msg").and_then(message);
    Some(match id {
        Some(id) => Report::Part(id, (status == Some(Status::Blocked)).then_some(message)),
        None => Report::Own(status.map(|status| (status, message))),
    })
}

/// 題。先頭の、動き続ける印（点字の文字で回る）は除く。残すと、名前が変わり続け、同じ題とも見分けられない。
fn title(body: &[u8]) -> Option<String> {
    let spins = |c| matches!(c, ' ' | '\u{2800}'..='\u{28ff}');
    let text: String = std::str::from_utf8(body).ok()?.trim_start_matches(spins).chars().take(TITLE).collect();
    plain(&text)
}

/// 外から付ける短い文字。空か、使えない文字があれば None。
pub fn label(text: &str) -> Option<String> {
    plain(&text.chars().take(LABEL).collect::<String>())
}

fn message(encoded: &str) -> Option<String> {
    plain(std::str::from_utf8(&BASE64.decode(encoded).ok()?).ok()?)
}

/// 利用者に見せる文。制御文字の入ったものは使わない。並びを逆にする・行を分ける・見えない、など、見た目を変える文字は除く
/// （行を分ける U+2028 と U+2029 は、1 行に収めるはずの通知を何行にもする）。字をつなぐ U+200C と U+200D は、絵文字などに要るので残す。
fn plain(text: &str) -> Option<String> {
    let hidden = |c| matches!(c, '\u{ad}' | '\u{61c}' | '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}' | '\u{2066}'..='\u{2069}' | '\u{feff}');
    let shown: String = text.chars().filter(|c| !hidden(*c)).collect();
    (!shown.trim().is_empty() && !shown.contains(char::is_control)).then_some(shown)
}

#[cfg(test)]
mod tests {
    use base64::engine::general_purpose::STANDARD;

    use super::*;

    fn status(reader: &Reader) -> Option<Status> {
        reader.now().map(|(status, _)| status)
    }

    fn told(reader: &mut Reader, report: &str) -> (Option<Status>, u32) {
        reader.read(format!("\x1b]7501;{report}\x07").as_bytes());
        (status(reader), reader.changes())
    }

    #[test]
    fn a_result_told_again_with_a_summary_is_the_same_result() {
        let mut reader = Reader::default();
        assert_eq!(told(&mut reader, "state=done"), (Some(Status::Done), 1));
        assert_eq!(told(&mut reader, "state=done:msg=YWI"), (Some(Status::Done), 1));
        assert_eq!(reader.now().unwrap().1.as_deref(), Some("ab"));
        // 見た後に要約が届いても、また出さない。次の作業の結果は出す
        reader.see();
        assert_eq!(told(&mut reader, "state=done:msg=YWJj"), (None, 1));
        assert_eq!(told(&mut reader, "state=working"), (Some(Status::Working), 2));
        assert_eq!(told(&mut reader, "state=done"), (Some(Status::Done), 3));
        // 見た後に終わり、次に動かしたものが、結果だけを知らせた
        reader.see();
        reader.end();
        assert_eq!(told(&mut reader, "state=done"), (Some(Status::Done), 4));
    }

    #[test]
    fn the_last_result_is_known_even_after_it_was_seen_and_its_program_ended() {
        let mut reader = Reader::default();
        told(&mut reader, "state=working");
        assert_eq!(reader.result(), None);
        told(&mut reader, "state=done");
        reader.see();
        reader.end();
        reader.end();
        assert_eq!((status(&reader), reader.result(), reader.changes()), (None, Some(Status::Done), 2));
        told(&mut reader, "state=working");
        assert_eq!(reader.result(), None, "作業の途中で、一瞬だけ完了になったもの");
        told(&mut reader, "state=error");
        assert_eq!(reader.result(), Some(Status::Error));
        told(&mut reader, "state=blocked:id=a");
        assert_eq!((status(&reader), reader.result()), (Some(Status::Blocked), None));
    }

    #[test]
    fn a_shell_waiting_for_a_line_is_told_apart_wherever_the_output_is_cut() {
        let mut reader = Reader::default();
        reader.read(b"\x1b[?2004;1h\x1b[?200h% ");
        assert_eq!(reader.prompt(), None);
        for (output, expected) in [(&b"\x1b[?1h\x1b[?2004h% "[..], true), (b"ls\r\n\x1b[?2004l\r", false)] {
            for cut in 0..=output.len() {
                let mut reader = Reader { pasting: Some(!expected), ..Reader::default() };
                reader.read(&output[..cut]);
                reader.read(&output[cut..]);
                assert_eq!(reader.prompt(), Some(expected), "{cut}");
            }
        }
    }

    #[test]
    fn a_part_waiting_for_an_answer_is_shown_until_it_is_answered() {
        let mut reader = Reader::default();
        assert_eq!(told(&mut reader, "state=blocked:id=startup/trust"), (Some(Status::Blocked), 1));
        assert_eq!(told(&mut reader, "state=working"), (Some(Status::Blocked), 1));
        assert_eq!(told(&mut reader, "state=working:id=startup/trust"), (Some(Status::Working), 2));
        assert_eq!(told(&mut reader, "state=blocked:id=a/b"), (Some(Status::Blocked), 3));
        assert_eq!(told(&mut reader, "state=clear:id=ab"), (Some(Status::Blocked), 3));
        assert_eq!(told(&mut reader, "state=clear:id=a"), (Some(Status::Working), 4));
        assert_eq!(told(&mut reader, "state=blocked:id=a"), (Some(Status::Blocked), 5));
        assert_eq!(told(&mut reader, "state=clear"), (None, 6));
    }

    #[test]
    fn a_new_prompt_ends_the_work_but_not_the_result() {
        for (report, left) in
            [("state=working", None), ("state=blocked:id=a", None), ("state=done", Some(Status::Done))]
        {
            for prompt in ["\x1b]133;A\x07", "\x1b]133;A;cl=m\x1b\\"] {
                let mut reader = Reader::default();
                told(&mut reader, report);
                let (first, rest) = prompt.split_at(4);
                reader.read(first.as_bytes());
                reader.read(rest.as_bytes());
                assert_eq!(status(&reader), left, "{report} {prompt:?}");
                assert_eq!(told(&mut reader, "state=error").0, Some(Status::Error));
            }
        }
        let mut reader = Reader::default();
        told(&mut reader, "state=working");
        reader.read(b"\x1b]133;B\x07\x1b]133;C\x07\x1b]0;133;A\x07");
        assert_eq!(status(&reader), Some(Status::Working));
    }

    #[test]
    fn the_last_status_is_read_wherever_the_output_is_cut() {
        let output = b"a\x1b[31mb\x1b]0;title\x07\x1b]7501;state=working:app=x\x1b\\c\x1b]7501;state=blocked:kind=permission:msg=YQ==\x07d";
        for cut in 0..=output.len() {
            let mut reader = Reader::default();
            assert!(!reader.read(&output[..cut]) && !reader.read(&output[cut..]));
            assert_eq!((status(&reader), reader.held.len()), (Some(Status::Blocked), 0), "{cut}");
        }
    }

    #[test]
    fn a_title_is_read_without_the_mark_that_keeps_spinning() {
        let mut reader = Reader::default();
        let long = "長".repeat(TITLE + 1);
        for (told, title) in [
            ("0;直す", Some("直す")),
            ("2;⠙ fix | web", Some("fix | web")),
            ("0;", None),
            ("0;⠙", None),
            ("2;a\u{202e}b", Some("ab")),
            ("0;a\nb", None),
            (&format!("0;{long}"), Some(&long[..TITLE * 3])),
        ] {
            let output = format!("x\x1b]{told}\x07\x1b]7501;state=working\x1b\\");
            for cut in 0..=output.len() {
                reader.read(&output.as_bytes()[..cut]);
                reader.read(&output.as_bytes()[cut..]);
                assert_eq!(reader.retitled(), Some(title.map(str::to_owned)), "{told:?} {cut}");
                assert_eq!((reader.retitled(), status(&reader)), (None, Some(Status::Working)));
            }
        }
        // アイコンの名前と、場所
        reader.read(b"\x1b]1;a\x07\x1b]7;file:///w\x07\x1b]20;b\x07");
        assert_eq!(reader.retitled(), None);
    }

    #[test]
    fn a_message_is_shown_only_when_it_is_plain_text() {
        let mut reader = Reader::default();
        let split = ("a\u{2028}b\u{2029}c\u{200b}\u{ad}\u{2060}\u{feff}d", Some("abcd"));
        for (text, shown) in
            [("許可: \u{202e}ls", Some("許可: ls")), split, ("\u{200b}", None), ("a\x1b[2J", None), (" ", None)]
        {
            reader.read(format!("\x1b]7501;state=blocked:msg={}\x07", STANDARD.encode(text)).as_bytes());
            assert_eq!(reader.now(), Some((Status::Blocked, shown.map(str::to_owned))));
        }
        reader.read(b"\x1b]7501;state=error:msg=%%%\x07");
        assert_eq!(reader.now(), Some((Status::Error, None)));
    }

    #[test]
    fn a_question_is_told_apart_from_its_echoed_answer() {
        let mut reader = Reader::default();
        assert!(!reader.read(b"\x1b]7501;"));
        assert!(reader.read(b"?\x1b\\"));
        assert!(!reader.read(ANSWER));
        assert_eq!(status(&reader), None);
    }

    #[test]
    fn what_is_not_the_status_of_the_program_itself_changes_nothing() {
        let mut reader = Reader::default();
        reader.read(b"\x1b]7501;state=done\x07");
        let long = format!("\x1b]7501;state=error:msg={}\x07", "a".repeat(LIMIT));
        for other in ["state=working:id=agent/1", "state=dancing", "progress=3", &long[START.len()..long.len() - 1]] {
            reader.read(format!("\x1b]7501;{other}\x07").as_bytes());
            assert_eq!(status(&reader), Some(Status::Done), "{}", &other[..12.min(other.len())]);
        }
        // 途中で別のシーケンスが始まった
        reader.read(b"\x1b]7501;state=err\x1b[0m\x1b]7501;state=idle\x07");
        assert_eq!(status(&reader), None);
    }

    #[test]
    fn a_broken_or_endless_report_does_not_hide_the_next_state() {
        for length in LIMIT - 3..LIMIT + 3 {
            let mut output = b"\x1b]7501;state=error:msg=".to_vec();
            output.resize(length, b'a');
            output.extend(b"\x1b]7501;state=working\x07");
            let mut reader = Reader::default();
            reader.read(&output);
            assert_eq!(status(&reader), Some(Status::Working), "{length}");
        }
        let mut reader = Reader::default();
        reader.read(b"\x1b]7501;state=done:foo=\xff\x07");
        assert_eq!(status(&reader), Some(Status::Done));
    }

    #[test]
    fn spaces_are_ignored_and_a_reset_clears_the_status() {
        let mut reader = Reader::default();
        reader.read(b"\x1b]7501; state = done : app = x\x07");
        assert_eq!(status(&reader), Some(Status::Done));
        reader.read(b"\x1b");
        reader.read(b"c");
        assert_eq!(status(&reader), None);
    }
}
