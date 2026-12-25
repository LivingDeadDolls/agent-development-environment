//! 利用者が打ち始めて、まだ送っていないターミナル。

use std::{
    collections::BTreeSet,
    sync::{Mutex, MutexGuard, PoisonError},
};

use terminal::TerminalId;

/// 自動で送る文が、書きかけの続きに入って、一緒に送られないように（`tab prompt --idle`）。
/// 打ったキーから見ているだけなので、1 文字ずつ消して空にしたものは、次に Enter を押すまで、書きかけのままになる。
#[derive(Default)]
pub(crate) struct Unsent {
    /// 書きかけのあるもの
    begun: Mutex<BTreeSet<TerminalId>>,
    /// 中のプログラムが、利用者の答えを待っているもの
    asking: Mutex<BTreeSet<TerminalId>>,
}

fn lock(set: &Mutex<BTreeSet<TerminalId>>) -> MutexGuard<'_, BTreeSet<TerminalId>> {
    set.lock().unwrap_or_else(PoisonError::into_inner)
}

/// 番号で届いたキー（`ESC [ 番号 ; 修飾キー u`。ui/src/domain/kitty-keys.ts）の、番号と修飾キー。離したときのものは除く。
fn numbered(data: &[u8]) -> Option<(u32, u32)> {
    let text = std::str::from_utf8(data.strip_prefix(b"\x1b[")?.strip_suffix(b"u")?).ok()?;
    let mut parts = text.split(';').map(|part| part.split(':'));
    let code = parts.next()?.next()?.parse().ok()?;
    let mut how = parts.next().into_iter().flatten();
    let held = how.next().and_then(|held| held.parse().ok()).unwrap_or(1);
    (how.next() != Some("3")).then_some((code, held))
}

/// 打ったもので、書きかけがどうなるか。足したら true、送るか捨てるかしたら false、どちらでもなければ None。
fn begins(data: &[u8]) -> Option<bool> {
    // 貼り付け。中の改行は、Enter ではない
    if data.starts_with(b"\x1b[200~") {
        return Some(true);
    }
    // Enter・⌃C・⌃U は、どれも、打った行が無くなる。ほかに ESC で始まるのは、矢印や ⇧↩ などのキーと、マウスの知らせ
    if data.starts_with(b"\x1b") {
        return match numbered(data)? {
            (13, 1) | (99 | 117, 5) => Some(false),
            // 127 は、1 文字消すキー。57344 からは、修飾キーそのものなど
            (code @ 32..57344, 1 | 2) if code != 127 => Some(true),
            _ => None,
        };
    }
    if data.iter().any(|byte| matches!(byte, b'\r' | 0x03 | 0x15)) {
        return Some(false);
    }
    data.iter().any(|&byte| byte >= b' ' && byte != 0x7f).then_some(true)
}

impl Unsent {
    /// 今、答えを待っているもの。
    pub fn ask(&self, asking: BTreeSet<TerminalId>) {
        *lock(&self.asking) = asking;
    }

    /// 利用者が、そのターミナルに打ったもの。
    pub fn hear(&self, terminal: TerminalId, data: &[u8]) {
        match begins(data) {
            Some(false) => _ = lock(&self.begun).remove(&terminal),
            // 答えを待っているときの「1」や「y」は、Enter を押さなくても受け取られるので、書きかけではない
            Some(true) if !lock(&self.asking).contains(&terminal) => _ = lock(&self.begun).insert(terminal),
            _ => {}
        }
    }

    pub fn has(&self, terminal: TerminalId) -> bool {
        lock(&self.begun).contains(&terminal)
    }
}

#[cfg(test)]
mod tests {
    use kernel::TaskId;

    use super::*;

    #[test]
    fn a_line_is_unsent_until_it_is_sent_or_thrown_away() {
        let (terminal, other) = (TerminalId { task: TaskId(1), number: 1 }, TerminalId { task: TaskId(1), number: 2 });
        let unsent = Unsent::default();
        let hear = |data: &[u8]| {
            unsent.hear(terminal, data);
            unsent.has(terminal)
        };
        assert!(!hear(b"\x7f") && !hear(b"\x1b[A") && !hear(b"\x1b[<0;1;1M"));
        assert!(hear("あ".as_bytes()) && hear(b"\x1b[D") && hear(b"\x1b\r") && hear(b"\x7f"));
        assert!(!unsent.has(other));
        assert!(!hear(b"\r") && hear(b"a") && !hear(b"\x03") && hear(b" ") && !hear(b"\x15"));
        // 貼り付けた文の中の改行
        assert!(hear(b"\x1b[200~a\rb\x1b[201~") && !hear(b"\r"));
        // キーを番号で受け取るプログラム（Claude Code など）。⌃C、離したとき、⇧ そのもの
        assert!(hear(b"\x1b[97u") && hear(b"\x1b[13;2u") && !hear(b"\x1b[99;5u") && !hear(b"\x1b[97;1:3u"));
        assert!(!hear(b"\x1b[57441;2u") && hear(b"\x1b[97:65;2;65u") && !hear(b"\x1b[13u") && !hear(b"\x1b[?1u"));
        // 問いへの答え。前からの書きかけは、そのまま
        unsent.ask([terminal].into());
        assert!(!hear(b"1"));
        unsent.ask([other].into());
        assert!(hear(b"1"));
        unsent.ask([terminal].into());
        assert!(hear(b"2"));
    }
}
