//! 後から付いた画面を、同じ見た目にするための記録。

use std::{collections::VecDeque, num::NonZeroU16};

use crate::Size;

/// 残す出力の上限（バイト）。画面が遡れる量（5000 行）を、ふつうの出力なら満たす。
// shortcut: これより前の出力は、画面を開き直すと遡れない。困ったら上限を設定にする
pub const TAIL: usize = 1024 * 1024;
/// 覚えるモードの数の上限（端末が持つのは 30 ほど。でたらめな番号を大量に含む出力で遅くならないように）
const MODES: usize = 64;

#[derive(Default)]
pub struct History {
    tail: VecDeque<u8>,
    size: Size,
    /// 捨てた出力を描き終えた時点の画面。変わった所だけを描くプログラムは、捨てた所で描いたものをもう描かない。
    // shortcut: 全画面のプログラムが動いている間は、その裏のふつうの画面と、スクロールの範囲の指定は戻らない
    cut: Option<vt100::Parser>,
    /// 捨てた出力の中で切り替わったモード（`cut` が扱わないものもある）
    modes: Modes,
    /// 末尾のうち、まだどの画面にも渡していないバイト数
    unseen: usize,
}

impl History {
    /// `seen` は、どれかの画面に渡したか。
    pub fn push(&mut self, data: &[u8], seen: bool) {
        self.unseen = if seen { 0 } else { self.unseen + data.len() };
        self.tail.extend(data);
        let over = self.tail.len().saturating_sub(TAIL);
        let mut dropped = 0;
        let mut drawn = vec![];
        // 制御シーケンスと文字の途中では切らない（残りが文字として出てしまう）
        while dropped < over
            || !self.modes.sequence.is_empty()
            || (dropped > 0 && matches!(self.tail.front(), Some(0x80..=0xbf)))
        {
            let Some(byte) = self.tail.pop_front() else { break };
            dropped += 1;
            match self.modes.line(byte) {
                Some(line) => drawn.extend(line.encode_utf8(&mut [0; 4]).bytes()),
                None => drawn.push(byte),
            }
            self.modes.read(byte);
        }
        if dropped > 0 {
            let (rows, cols) = cells(self.size);
            self.cut.get_or_insert_with(|| vt100::Parser::new(rows, cols, 0)).process(&drawn);
        }
    }

    pub fn resize(&mut self, size: Size) {
        self.size = size;
        if let Some(cut) = &mut self.cut {
            let (rows, cols) = cells(size);
            cut.set_size(rows, cols);
        }
    }

    /// 末尾の `bytes` は、渡したが描かれなかった。
    pub fn unsee(&mut self, bytes: usize) {
        self.unseen += bytes;
    }

    /// まっさらな画面に続けて流すと、今の見た目になる出力。前の画面にもう渡したものと、まだどの画面にも渡していないもの。
    /// 分けるのは、後のほうにある端末への問い合わせには、まだ誰も答えていないため。
    pub fn replay(&mut self) -> (Vec<u8>, Vec<u8>) {
        let mut out = vec![];
        for (mode, switch) in &self.modes.changed {
            out.extend(format!("\x1b[?{mode}").bytes());
            out.push(*switch);
        }
        if let Some(cut) = &self.cut {
            out.extend(cut.screen().contents_formatted().bytes());
        }
        if self.modes.lines {
            out.extend(b"\x1b(0");
        }
        out.extend(&self.tail);
        let unseen = out.split_off(out.len() - std::mem::take(&mut self.unseen).min(self.tail.len()));
        (out, unseen)
    }
}

fn cells(size: Size) -> (NonZeroU16, NonZeroU16) {
    let cells = |n| NonZeroU16::new(n).unwrap_or(NonZeroU16::MIN);
    (cells(size.rows), cells(size.cols))
}

/// 端末のモード（`ESC [ ? 番号 h` で入り、`l` で切れる）。複数行の貼り付けを 1 つの入力として送る 2004 や、
/// 全画面の表示に移る 1049 など。最初に 1 回だけ切り替えるプログラムが多く、捨てた出力と一緒に失うと動きが変わる。
#[derive(Default)]
struct Modes {
    /// 番号と h / l。最後に切り替わった順
    changed: Vec<(u16, u8)>,
    /// 読みかけの制御シーケンス
    sequence: Vec<u8>,
    /// 英字を罫線として描いている（`ESC ( 0` から `ESC ( B` まで）
    lines: bool,
}

/// 罫線の文字集合で、0x60（`）から 0x7e（~）までが表す文字。
const LINES: &str = "◆▒␉␌␍␊°±␤␋┘┐┌└┼⎺⎻─⎼⎽├┤┴┬│≤≥π≠£·";

impl Modes {
    /// 罫線として描く文字。vt100 はこの文字集合を知らないので、渡す前に置き換える。
    fn line(&self, byte: u8) -> Option<char> {
        let shown = self.lines && self.sequence.is_empty();
        shown.then(|| LINES.chars().nth(byte.checked_sub(0x60)?.into())).flatten()
    }

    fn read(&mut self, byte: u8) {
        // タイトルやリンク（ESC ]）など、中に文字列を持つもの。BEL か ESC \ か、取り消し（CAN・SUB）まで続く
        let text = matches!(self.sequence.get(1), Some(b']' | b'P' | b'_' | b'^' | b'X'));
        match (self.sequence.len(), byte) {
            (_, 0x1b) => self.sequence = vec![byte],
            (0, _) => {}
            _ if text => {
                if matches!(byte, 0x07 | 0x18 | 0x1a) {
                    self.sequence.clear();
                }
            }
            (1, b'[' | b']' | b'P' | b'_' | b'^' | b'X') | (1..64, 0x20..=0x2f) => self.sequence.push(byte),
            (2..64, 0x30..=0x3f) if self.sequence[1] == b'[' => self.sequence.push(byte),
            (_, last) => {
                let sequence = std::mem::take(&mut self.sequence);
                match (sequence.strip_prefix(b"\x1b[?"), last) {
                    (Some(numbers), b'h' | b'l') => self.switch(numbers, last),
                    // 端末の初期化（reset コマンドなど）
                    (_, b'c') if sequence.len() == 1 => *self = Self::default(),
                    _ if sequence == b"\x1b(" => self.lines = last == b'0',
                    _ => {}
                }
            }
        }
    }

    fn switch(&mut self, numbers: &[u8], switch: u8) {
        for mode in String::from_utf8_lossy(numbers).split(';').filter_map(|n| n.parse().ok()) {
            self.changed.retain(|(m, _)| *m != mode);
            self.changed.push((mode, switch));
            if self.changed.len() > MODES {
                self.changed.remove(0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: Size = Size { cols: 20, rows: 5 };

    fn history(chunks: &[&[u8]]) -> History {
        let mut history = History::default();
        history.resize(SIZE);
        chunks.iter().for_each(|c| history.push(c, true));
        history
    }

    fn replay(chunks: &[&[u8]]) -> Vec<u8> {
        history(chunks).replay().0
    }

    /// 出力を端末に流したときの見た目と、入力の受け方。
    fn shown(output: &[u8]) -> (String, bool, bool) {
        let (rows, cols) = cells(SIZE);
        let mut terminal = vt100::Parser::new(rows, cols, 0);
        terminal.process(output);
        let screen = terminal.screen();
        (screen.contents_formatted(), screen.bracketed_paste(), screen.alternate_screen())
    }

    fn assert_same_after_replay(chunks: &[&[u8]]) {
        assert_eq!(shown(&replay(chunks)), shown(&chunks.concat()));
    }

    #[test]
    fn a_short_output_is_replayed_as_it_was() {
        assert_eq!(replay(&[b"\x1b[?2004h$ ", b"ls"]), b"\x1b[?2004h$ ls");
    }

    #[test]
    fn a_program_that_redraws_only_what_changed_keeps_what_it_drew_long_ago() {
        // 見出しと枠を 1 回だけ描き、後は時計の所だけを書き換え続ける
        let first = "\x1b[?1049h\x1b[2J\x1b[H\x1b[7m 見出し CPU \x1b[m\x1b[5;1HF10 終了".as_bytes();
        let ticks: Vec<u8> = (0..TAIL / 16)
            .flat_map(|i| format!("\x1b[3;5H\x1b[32m時刻 {:05}\x1b[m", i % 100_000).into_bytes())
            .collect();
        assert_same_after_replay(&[first, &ticks]);
        let text = shown(&replay(&[first, &ticks])).0;
        assert!(text.contains("見出し") && text.contains("終了"), "{text:?}");
    }

    #[test]
    fn a_frame_drawn_with_the_line_character_set_stays_a_frame() {
        let log = "\x1b[3;1H.".repeat(TAIL / 4).into_bytes();
        let shown = shown(&replay(&[b"\x1b[H\x1b(0lqqk\x1b(B ok\r\n\x1b(0x\x1b(B", &log])).0;
        assert!(shown.contains("┌──┐ ok") && shown.contains('│'), "{shown:?}");
        // 罫線を描いている途中で切れたら、続きも罫線になる
        assert!(replay(&[b"\x1b(0", &[b'q'; TAIL + 9]]).windows(4).any(|w| w == b"\x1b(0q"));
    }

    #[test]
    fn modes_switched_in_the_dropped_part_are_restored() {
        let log = [b'x'; TAIL];
        // 塊の境目で切れた切り替え、まとめての切り替え、後から切ったもの
        let chunks: [&[u8]; 3] = [b"\x1b[?20", b"04h\x1b[?1004;1006h\x1b[31m\x1b[?1004l", &log];
        assert!(replay(&chunks).starts_with(b"\x1b[?2004h\x1b[?1006h\x1b[?1004l"));
        assert_same_after_replay(&chunks);
        assert!(!replay(&[b"\x1b[?2004h\x1bc", &log]).starts_with(b"\x1b[?2004h"));
    }

    #[test]
    fn the_cut_never_falls_inside_a_sequence_or_a_character() {
        // 上限ちょうどで切ると、途中になる長さをずらしながら試す
        for start in ["\x1b[?2004h", "\x1b]0;title\x07", "\x1b]0;title\x1b\\", "\x1b(B", "\x1b(0", "日本語"] {
            for kept in 1..start.len() {
                let history = history(&[start.as_bytes(), &vec![b'x'; TAIL - kept]]);
                let rest: Vec<u8> = history.tail.iter().copied().take_while(|b| *b != b'x').collect();
                // まるごと残った文字はそのままでよい
                assert!(["", "語", "本語"].map(str::as_bytes).contains(&&*rest), "{start:?} の残り {kept}: {rest:?}");
            }
        }
    }

    #[test]
    fn broken_output_and_odd_sizes_do_not_panic() {
        // 乱数の種は固定（xorshift）
        let mut n = 0x2545_f491_4f6c_dd1d_u64;
        let mut next = || {
            n ^= n << 13;
            n ^= n >> 7;
            n ^= n << 17;
            n
        };
        let pieces: [&[u8]; 12] =
            [b"\x1b[", b"\x1b]", b"\x1b", b";", b"999", b"H", b"r", b"P", b"L", b"\n", "語".as_bytes(), b"\xff\x80"];
        let mut history = History::default();
        history.push(&[b'x'; TAIL], true);
        for _ in 0..20_000 {
            let piece = pieces[next() as usize % pieces.len()];
            history.push(&[piece, &[next() as u8]].concat(), true);
            if next() % 50 == 0 {
                history.resize(Size { cols: (next() % 30) as u16, rows: (next() % 8) as u16 });
                history.push(&[b'\n'; 4000], true);
            }
        }
        history.replay();
    }

    #[test]
    fn output_no_screen_has_seen_comes_separately_once() {
        let mut history = history(&[b"seen"]);
        history.push(b"\x1b[6n", false);
        history.push(b"?", false);
        assert_eq!(history.replay(), (b"seen".to_vec(), b"\x1b[6n?".to_vec()));
        assert_eq!(history.replay(), (b"seen\x1b[6n?".to_vec(), vec![]));
        history.push(&[b'x'; TAIL + 1], false);
        assert_eq!(history.replay().1, vec![b'x'; TAIL]);
    }
}
