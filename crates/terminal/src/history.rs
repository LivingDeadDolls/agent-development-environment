//! 後から付いた画面を、同じ見た目にするための記録。

use std::collections::VecDeque;

/// 残す出力の上限（バイト）。画面が遡れる量（5000 行）を、ふつうの出力なら満たす。
// shortcut: これより前の出力は、画面を開き直すと遡れない。変わった所だけを描く全画面のプログラム（htop など）では、これより前に
// 描いて変わっていない所が空く（プログラムの描き直しか、窓の大きさの変更で戻る）。困ったら、端末の画面そのものを core で持つ
pub const TAIL: usize = 1024 * 1024;
/// 覚えるモードの数の上限（端末が持つのは 30 ほど。でたらめな番号を大量に含む出力で遅くならないように）
const MODES: usize = 64;

#[derive(Default)]
pub struct History {
    tail: VecDeque<u8>,
    /// 捨てた出力の中で切り替わったモード
    modes: Modes,
    /// 末尾のうち、まだどの画面にも渡していないバイト数
    unseen: usize,
}

impl History {
    /// `seen` は、どれかの画面に渡したか。
    pub fn push(&mut self, data: &[u8], seen: bool) {
        self.unseen = if seen { 0 } else { self.unseen + data.len() };
        self.tail.extend(data);
        let mut over = self.tail.len().saturating_sub(TAIL);
        // 制御シーケンスの途中では切らない（残りが文字として出てしまう）
        while over > 0 || !self.modes.sequence.is_empty() {
            let Some(byte) = self.tail.pop_front() else { break };
            self.modes.read(byte);
            over = over.saturating_sub(1);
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
        out.extend(&self.tail);
        let unseen = out.split_off(out.len() - std::mem::take(&mut self.unseen).min(self.tail.len()));
        (out, unseen)
    }
}

/// 端末のモード（`ESC [ ? 番号 h` で入り、`l` で切れる）。複数行の貼り付けを 1 つの入力として送る 2004 や、
/// 全画面の表示に移る 1049 など。最初に 1 回だけ切り替えるプログラムが多く、捨てた出力と一緒に失うと動きが変わる。
#[derive(Default)]
struct Modes {
    /// 番号と h / l。最後に切り替わった順
    changed: Vec<(u16, u8)>,
    /// 読みかけの制御シーケンス
    sequence: Vec<u8>,
}

impl Modes {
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
            (1, b'[' | b']' | b'P' | b'_' | b'^' | b'X') | (2..64, 0x20..=0x3f) => self.sequence.push(byte),
            (_, last) => {
                let sequence = std::mem::take(&mut self.sequence);
                match (sequence.strip_prefix(b"\x1b[?"), last) {
                    (Some(numbers), b'h' | b'l') => self.switch(numbers, last),
                    // 端末の初期化（reset コマンドなど）
                    (_, b'c') if sequence.len() == 1 => self.changed.clear(),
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

    fn replay(chunks: &[&[u8]]) -> Vec<u8> {
        let mut history = History::default();
        chunks.iter().for_each(|c| history.push(c, true));
        history.replay().0
    }

    #[test]
    fn a_short_output_is_replayed_as_it_was() {
        assert_eq!(replay(&[b"\x1b[?2004h$ ", b"ls"]), b"\x1b[?2004h$ ls");
    }

    #[test]
    fn modes_switched_in_the_dropped_part_are_restored() {
        let log = [b'x'; TAIL];
        // 塊の境目で切れた切り替え、まとめての切り替え、後から切ったもの
        let out = replay(&[b"\x1b[?20", b"04h\x1b[?1000;1006h\x1b[31m\x1b[?1000l", &log]);
        assert_eq!(out, [b"\x1b[?2004h\x1b[?1006h\x1b[?1000l".as_slice(), &log].concat());
        assert_eq!(replay(&[b"\x1b[?2004h\x1bc", &log]), log);
    }

    #[test]
    fn the_cut_never_falls_inside_a_control_sequence() {
        let rest = [b'x'; TAIL - 3];
        // 上限ちょうどで切ると「04h」が残る
        assert_eq!(replay(&[b"\x1b[?2004h", &rest]), [b"\x1b[?2004h".as_slice(), &rest].concat());
        // タイトルの途中で切ると、残りが本文に出る。終わり方は BEL と ESC \ の 2 つ
        assert_eq!(replay(&[b"\x1b]0;title", b" is long\x07", &rest]), rest);
        assert_eq!(replay(&[b"\x1b]0;title is long\x1b\\", &rest]), rest);
    }

    #[test]
    fn output_no_screen_has_seen_comes_separately_once() {
        let mut history = History::default();
        history.push(b"seen", true);
        history.push(b"\x1b[6n", false);
        history.push(b"?", false);
        assert_eq!(history.replay(), (b"seen".to_vec(), b"\x1b[6n?".to_vec()));
        assert_eq!(history.replay(), (b"seen\x1b[6n?".to_vec(), vec![]));
        history.push(&[b'x'; TAIL + 1], false);
        assert_eq!(history.replay(), (vec![], vec![b'x'; TAIL]));
    }
}
