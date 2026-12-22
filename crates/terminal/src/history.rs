//! 後から付いた画面を、同じ見た目にするための記録。

use std::collections::VecDeque;

/// 残す出力の上限（バイト）。画面が遡れる量（1 万行）と同じくらい。
// shortcut: これより前の出力は、画面を開き直すと遡れない。困ったら上限を設定にする
pub const TAIL: usize = 1024 * 1024;

#[derive(Default)]
pub struct History {
    tail: VecDeque<u8>,
    /// 捨てた出力の中で切り替わったモード
    modes: Modes,
}

impl History {
    pub fn push(&mut self, data: &[u8]) {
        self.tail.extend(data);
        let mut over = self.tail.len().saturating_sub(TAIL);
        // 制御シーケンスの途中では切らない（残りが文字として出てしまう）
        while over > 0 || !self.modes.sequence.is_empty() {
            let Some(byte) = self.tail.pop_front() else { break };
            self.modes.read(byte);
            over = over.saturating_sub(1);
        }
    }

    /// まっさらな画面に流すと、今の見た目になる出力。
    pub fn replay(&self) -> Vec<u8> {
        let mut out = vec![];
        for (mode, switch) in &self.modes.changed {
            out.extend(format!("\x1b[?{mode}").bytes());
            out.push(*switch);
        }
        out.extend(&self.tail);
        out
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
        match (self.sequence.len(), byte) {
            (_, 0x1b) => self.sequence = vec![byte],
            (0, _) => {}
            (1, b'[') | (2..64, 0x20..=0x3f) => self.sequence.push(byte),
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
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn replay(chunks: &[&[u8]]) -> Vec<u8> {
        let mut history = History::default();
        chunks.iter().for_each(|c| history.push(c));
        history.replay()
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
    }
}
