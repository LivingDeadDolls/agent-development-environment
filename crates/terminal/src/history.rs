//! 後から付いた画面を、同じ見た目にするための記録。

use std::{
    collections::VecDeque,
    hash::{BuildHasher, Hasher, RandomState},
    num::NonZeroU16,
    panic::{AssertUnwindSafe, catch_unwind},
};

use crate::Size;

/// そのまま残す出力の上限（バイト）。
pub const TAIL: usize = 1024 * 1024;
/// それより前の出力から、流れて消えた行だけを文字にして残す上限（バイトと、画面が遡れる既定の行数）。
/// 同じ行を描き直し続けるプログラム（作業中の印を出すエージェントなど）は、数分で `TAIL` を使い切る。
// shortcut: これより前の行は、画面を開き直すと遡れない。困ったら上限を設定にする。幅を狭めたときに画面にあった行は、
// 右側が切れる（vt100 は折り返し直さない）。幅を広げたときに折り返していた行と、行の端に入りきらない全角の文字で
// 折り返した行と、捨てる境目の行は、そこで改行される
pub const FLOWED: usize = 400 * 1024;
const FLOWED_LINES: usize = 5000;
/// 覚える設定の数の上限（モードが 30 ほどと、256 色の配色。でたらめな番号を大量に含む出力で遅くならないように）
const SETTINGS: usize = 320;
/// 覚える制御シーケンスの長さの上限。これより長い文字列（タイトルなど）は、途中であることだけを覚える。
const TEXT: usize = 64;
/// OSC 4・104 なら、256 色をまとめて変更する指定も受け取る（番号と rgb:ffff/ffff/ffff など）。
const PALETTE: usize = 8 * 1024;

/// `text` で遡れる行数の上限。vt100 は、短い行も画面の幅いっぱいの量のメモリで持つ
const FARTHEST: usize = 10_000;

#[derive(Default)]
pub struct History {
    tail: VecDeque<u8>,
    /// 今までに受け取ったバイト数
    received: usize,
    /// 端末の大きさと、それが何バイト目からのものか。先頭は、`tail` の先頭での大きさ。
    /// 幅いっぱいに書いて消すもの（zsh のプロンプトの前の %）などは、同じ幅で描き直さないと、消し残る
    sizes: VecDeque<(usize, Size)>,
    /// 捨てた出力を描き終えた時点の画面。変わった所だけを描くプログラムは、捨てた所で描いたものをもう描かない。
    // shortcut: 全画面のプログラムが動いている間は、その裏のふつうの画面と、スクロールの範囲の指定は戻らない
    cut: Option<Screen>,
    /// 捨てた出力の中で変わった端末の設定（`cut` が扱わないものもある）
    settings: Settings,
    /// 末尾のうち、まだどの画面にも渡していないバイト数
    unseen: usize,
}

impl History {
    /// `seen` は、どれかの画面に渡したか。
    pub fn push(&mut self, data: &[u8], seen: bool) {
        self.unseen = if seen { 0 } else { self.unseen + data.len() };
        self.received += data.len();
        self.tail.extend(data);
        let over = self.tail.len().saturating_sub(TAIL);
        let mut dropped = 0;
        let mut drawn = vec![];
        // 制御シーケンスと文字の途中では切らない（残りが文字として出てしまう）
        while dropped < over
            || !self.settings.sequence.is_empty()
            || (dropped > 0 && matches!(self.tail.front(), Some(0x80..=0xbf)))
        {
            let at = self.received - self.tail.len();
            let Some(byte) = self.tail.pop_front() else { break };
            if let Some(&(from, size)) = self.sizes.get(1)
                && from <= at
            {
                self.draw(&std::mem::take(&mut drawn));
                self.sizes.pop_front();
                if let Some(cut) = &mut self.cut {
                    let (rows, cols) = cells(size);
                    cut.set_size(rows, cols);
                }
            }
            dropped += 1;
            self.settings.pass(byte, &mut drawn);
        }
        if dropped > 0 {
            self.draw(&drawn);
        }
    }

    /// 捨てた出力を `cut` に描く。
    fn draw(&mut self, drawn: &[u8]) {
        let (rows, cols) = cells(self.sizes.front().map_or(Size::default(), |&(_, size)| size));
        let cut = self.cut.get_or_insert_with(|| Screen::new(rows, cols, 0));
        // vt100 は、出力の並びによっては panic する（行の右端の絵文字に異体字セレクタが続いた後など）。そのままだと、
        // このシェルの出力を読む者がいなくなり、中のプログラムごと止まる。捨てた所の画面をあきらめて、続ける
        if catch_unwind(AssertUnwindSafe(|| cut.process_quickly(drawn))).is_err() {
            let flowed = std::mem::take(cut.parser.callbacks_mut());
            *cut = Screen::new(rows, cols, 0);
            *cut.parser.callbacks_mut() = Flowed { above: 0, padding: 0, ..flowed };
        }
    }

    pub fn resize(&mut self, size: Size) {
        // 何も出力しないうちに変わったものは、最後の大きさだけでよい
        self.sizes.pop_back_if(|(from, _)| *from == self.received);
        if self.sizes.back().is_none_or(|(_, last)| *last != size) {
            self.sizes.push_back((self.received, size));
        }
    }

    /// 今の大きさ。
    pub fn size(&self) -> Option<Size> {
        self.sizes.back().map(|&(_, size)| size)
    }

    /// 大きさを変えただけでは、まだ打ち込めるとはみなさない。
    pub fn has_output(&self) -> bool {
        self.received != 0
    }

    /// 次の `replay` で、まだどの画面にも渡していないとされるバイト数。
    pub fn unseen(&self) -> usize {
        self.unseen.min(self.tail.len())
    }

    /// ここまでの分は、もう画面に渡したことにする。
    pub fn seen(&mut self) {
        self.unseen = 0;
    }

    /// 末尾の `bytes` は、渡したが描かれなかった。
    pub fn unsee(&mut self, bytes: usize) {
        self.unseen += bytes;
    }

    /// まっさらな画面に続けて流すと、今の見た目になる出力。前の画面にもう渡したものと、まだどの画面にも渡していないもの。
    /// 分けるのは、後のほうにある端末への問い合わせには、まだ誰も答えていないため。
    /// 途中で大きさが変わった所には、`resized` の印が入る。
    pub fn replay(&self) -> (Vec<u8>, Vec<u8>) {
        // 中のプログラムが同じ印を出しても、当てられない合言葉。画面は、最初の印と違うものを読み飛ばす
        let key = RandomState::new().build_hasher().finish();
        let mut sizes = self.sizes.iter().copied().peekable();
        let first = sizes.next();
        // 変わっていなければ、付いた画面と同じ大きさ
        let mut out = first.filter(|_| self.sizes.len() > 1).map_or_else(Vec::new, |(_, size)| resized(size, key));
        if let Some(cut) = &self.cut {
            let flowed = cut.parser.callbacks();
            for line in flowed.lines.iter().chain(flowed.started.then_some(&flowed.line)) {
                out.extend(line.bytes());
                out.extend(b"\x1b[m\r\n");
            }
            // 全部を画面の上へ流してから、続きを描く。上に足された空の行の所には、流れた行の最後を残す
            out.extend(b"\n".repeat(cut.parser.screen().size().0.get().into()).iter().skip(1 + cut.blank()));
        }
        for (_, sequence) in &self.settings.changed {
            out.extend(sequence);
        }
        if let Some(cut) = &self.cut {
            // 続きが、捨てた所で覚えた位置に戻ることがある。無いと左上に戻り、前の出力の上に描く
            if let Some((row, col)) = cut.saved {
                out.extend(format!("\x1b[{};{}H\x1b7", row + 1, col + 1).into_bytes());
            }
            let contents = cut.parser.screen().contents_formatted();
            // 最初に画面を消すところを除く
            let contents = if cut.blank() > 0 { contents.replacen("\x1b[J", "", 1) } else { contents };
            out.extend(contents.bytes());
        }
        if self.settings.lines {
            out.extend(b"\x1b(0");
        }
        // 大きさの印を入れないなら、1 バイトずつ調べず、前の画面に渡した所で分けてそのまま写す。
        if sizes.peek().is_none() {
            let mut seen = self.tail.len() - self.unseen();
            out.reserve(seen);
            let mut unseen = Vec::with_capacity(self.unseen());
            let (first, second) = self.tail.as_slices();
            for part in [first, second] {
                let (old, new) = part.split_at(seen.min(part.len()));
                out.extend_from_slice(old);
                unseen.extend_from_slice(new);
                seen -= old.len();
            }
            return (out, unseen);
        }
        let start = self.received - self.tail.len();
        let seen = self.tail.len() - self.unseen();
        let mut unseen = Vec::with_capacity(self.unseen());
        let (first, second) = self.tail.as_slices();
        let copy = |from: usize, to: usize, dst: &mut Vec<u8>| {
            dst.extend_from_slice(&first[from.min(first.len())..to.min(first.len())]);
            dst.extend_from_slice(&second[from.saturating_sub(first.len())..to.saturating_sub(first.len())]);
        };
        let mut at = 0;
        for (from, size) in sizes {
            let Some(next) = self.mark_at(at, from - start) else { break };
            let split = seen.clamp(at, next);
            copy(at, split, &mut out);
            copy(split, next, &mut unseen);
            // 境目ちょうどの印は、前の画面に渡した側に入れる。
            let dst = if next <= seen { &mut out } else { &mut unseen };
            dst.extend(resized(size, key));
            at = next;
        }
        copy(at, seen.max(at), &mut out);
        copy(seen.max(at), self.tail.len(), &mut unseen);
        (out, unseen)
    }

    /// 制御シーケンスと文字の途中を避けて、大きさの印を入れられる最初の位置を探す。
    fn mark_at(&self, previous: usize, from: usize) -> Option<usize> {
        let mut at = from.max(previous);
        // Settings::read は ESC で必ず新しい列を始めるので、直前の ESC から読めば足りる。
        if let Some(offset) = self.tail.range(previous..at).rposition(|&byte| byte == 0x1b) {
            let mut reader = Settings::default();
            let mut end = previous + offset;
            loop {
                reader.read(*self.tail.get(end)?);
                end += 1;
                if reader.sequence.is_empty() {
                    break;
                }
            }
            at = at.max(end);
        }
        while matches!(self.tail.get(at), Some(0x80..=0xbf)) {
            at += 1;
        }
        Some(at)
    }
}

/// 画面の上へ流れて消えた行。
#[derive(Default)]
struct Flowed {
    /// 色などを付けた文字。どの行も、色の無い状態から始まる
    lines: VecDeque<String>,
    /// その合計のバイト数
    size: usize,
    /// 折り返しが続いている途中の行。空の行もあるので、始まっているかを別に持つ
    line: String,
    started: bool,
    state: vt100::capture::BasicFormattedCaptureState,
    /// 高さを広げたときに、画面に戻るはずの、上へ流れた行の数
    above: usize,
    /// そのうち、vt100 が持っていないので、代わりに上に足した空の行の数。流れてきても、出力ではない
    padding: usize,
    /// どうせ上限で消える行なので、文字にしない
    quiet: bool,
}

impl Flowed {
    fn finish(&mut self) {
        self.started = false;
        self.line.shrink_to_fit();
        self.size += self.line.len();
        self.lines.push_back(std::mem::take(&mut self.line));
        while self.size > FLOWED || self.lines.len() > FLOWED_LINES {
            self.size -= self.lines.pop_front().map_or(0, |line| line.len());
        }
    }
}

impl vt100::Callbacks for Flowed {
    fn on_scroll(&mut self, row: vt100::capture::RowContents<'_>, alternate_screen: bool) {
        // 全画面のプログラムの表示は、もともと遡れない
        if alternate_screen {
            return;
        }
        self.above += 1;
        if self.quiet {
            return;
        }
        let before = (self.padding > 0).then(|| self.state.clone());
        let end = self.line.len();
        // 文字列に書くので、失敗しない
        let _ = row.write_formatted_basic(&mut self.line, &mut self.state);
        if let Some(before) = before {
            if self.line[end..].trim_start_matches('\n').is_empty() {
                self.padding -= 1;
                self.line.truncate(end);
                self.state = before;
                return;
            }
            self.padding = 0;
        }
        // 前の行が折り返していなければ、改行から始まる
        if self.line[end..].starts_with('\n') {
            let next = self.line.split_off(end);
            // 前の行の色が残っていると、この行が色の無い状態から始まらない
            let colored = self.line.contains('\x1b');
            self.finish();
            if colored {
                self.state = Default::default();
                let _ = row.write_formatted_basic(&mut self.line, &mut self.state);
            } else {
                self.line.push_str(&next[1..]);
            }
        }
        self.started = true;
        // 改行の無い出力が、いつまでも続くことがある
        if self.line.len() > FLOWED / 8 {
            self.finish();
            self.state = Default::default();
        }
    }
}

/// 出力を描いた画面。
struct Screen {
    parser: vt100::Parser<Flowed>,
    /// 読みかけの制御シーケンス
    held: Vec<u8>,
    /// プログラムが最後に覚えさせたカーソルの位置（行と桁）
    saved: Option<(u16, u16)>,
}

impl Screen {
    fn new(rows: NonZeroU16, cols: NonZeroU16, scrollback: usize) -> Self {
        let parser = vt100::Parser::new_with_callbacks(rows, cols, scrollback, Flowed::default());
        Self { parser, held: vec![], saved: None }
    }

    fn set_size(&mut self, rows: NonZeroU16, cols: NonZeroU16) {
        let added = usize::from(rows.get().saturating_sub(self.parser.screen().size().0.get()));
        self.parser.set_size(rows, cols);
        let flowed = self.parser.callbacks_mut();
        let back = added.min(flowed.above);
        flowed.above -= back;
        flowed.padding += back;
    }

    /// 上に足された空の行のうち、まだ画面の一番上に残っている数。
    fn blank(&self) -> usize {
        let screen = self.parser.screen();
        let empty = screen.rows(0, screen.size().1.get()).take_while(|row| row.trim().is_empty()).count();
        self.parser.callbacks().padding.min(empty)
    }

    /// 短い行が大量に続く所（`yes` など）は、流れた行として残るものだけを文字にする。全部をすると、何倍も遅い。
    fn process_quickly(&mut self, bytes: &[u8]) {
        // ESC より後ろなら、改行のたびに、必ず 1 行ずつ流れる（流れない設定なら、どの行も残らないので、同じこと）
        let plain = bytes.iter().rposition(|b| *b == 0x1b).unwrap_or(0);
        let kept = FLOWED_LINES + usize::from(self.parser.screen().size().0.get());
        let quiet = bytes[plain..].iter().rposition({
            let mut lines = 0;
            move |b| {
                lines += usize::from(*b == b'\n');
                lines > kept
            }
        });
        let (first, rest) = bytes.split_at(plain);
        let (skipped, last) = rest.split_at(quiet.unwrap_or(0));
        self.process(first);
        self.parser.callbacks_mut().quiet = true;
        self.process(skipped);
        self.parser.callbacks_mut().quiet = false;
        self.process(last);
    }

    /// vt100 は、直前の文字の繰り返し（b）を、書いてある回数だけ行う。数十 KB の出力で何秒もかかり、その間は、
    /// ほかのターミナルの入力も止まるので、抑えて渡す。
    fn process(&mut self, bytes: &[u8]) {
        let mut tamed = Vec::with_capacity(bytes.len());
        for &byte in bytes {
            match (self.held.len(), byte) {
                (_, 0x1b) => {
                    tamed.append(&mut self.held);
                    self.held.push(byte);
                }
                (0, _) => tamed.push(byte),
                (1, b'[') => self.held.push(byte),
                // 流れた行も消すもの（clear コマンドなど）と、端末の初期化
                (1, b'c') | (3, b'J') if matches!(&*self.held, b"\x1b" | b"\x1b[3") => {
                    tamed.append(&mut self.held);
                    tamed.push(byte);
                    self.parser.process(&std::mem::take(&mut tamed));
                    // 全画面の表示の中で消しても、裏の行は残る
                    self.saved.take_if(|_| byte == b'c');
                    if byte == b'c' || !self.parser.screen().alternate_screen() {
                        *self.parser.callbacks_mut() = Flowed::default();
                    }
                }
                // 画面を消すと、上に足された空の行も、消した後の空きになる
                // （左上からの「ここから下を消す」も、画面を消す。Node の console.clear() など）
                (2 | 3, b'J') if matches!(&*self.held, b"\x1b[" | b"\x1b[0" | b"\x1b[2") => {
                    let all = self.held == b"\x1b[2";
                    tamed.append(&mut self.held);
                    tamed.push(byte);
                    self.parser.process(&std::mem::take(&mut tamed));
                    let screen = self.parser.screen();
                    if !screen.alternate_screen() && (all || screen.cursor_position() == (0, 0)) {
                        self.parser.callbacks_mut().padding = 0;
                    }
                }
                // カーソルの位置を覚える・戻す（ESC 7 と ESC 8、ESC [ s と ESC [ u）。vt100 は、後のほうを知らない
                (1, b'7') | (2, b's') if matches!(&*self.held, b"\x1b" | b"\x1b[") => {
                    self.held.clear();
                    tamed.extend(b"\x1b7");
                    self.parser.process(&std::mem::take(&mut tamed));
                    self.saved = Some(self.parser.screen().cursor_position());
                }
                (2, b'u') if self.held == b"\x1b[" => {
                    self.held.clear();
                    tamed.extend(b"\x1b8");
                }
                // 画面ごと上へ送る。xterm.js では、送られた行は遡れない。数バイトで画面の全部が流れるので、文字にすると、
                // 大量に続いたときに、ほかのターミナルの入力まで何秒も止まる
                (2.., b'S') => {
                    self.parser.process(&std::mem::take(&mut tamed));
                    let quiet = std::mem::replace(&mut self.parser.callbacks_mut().quiet, true);
                    self.held.push(byte);
                    self.parser.process(&std::mem::take(&mut self.held));
                    self.parser.callbacks_mut().quiet = quiet;
                }
                (2.., 0x20..=0x3f) => {
                    if self.held.len() < TEXT {
                        self.held.push(byte);
                    }
                }
                // 途中の改行などは、そこで行われ、制御シーケンスは続く。CAN と SUB は、取り消し
                (2.., ..0x20) => {
                    tamed.push(byte);
                    if matches!(byte, 0x18 | 0x1a) {
                        self.held.clear();
                    }
                }
                (2.., 0x7f..) => {}
                (_, last) => {
                    let count =
                        self.held.get(2..).unwrap_or_default().split(|b| b";:".contains(b)).next().unwrap_or_default();
                    let digits = count.iter().skip_while(|b| **b == b'0').count();
                    if last == b'b' && digits > 3 && count.iter().all(u8::is_ascii_digit) {
                        tamed.extend(b"\x1b[1000");
                        self.held.clear();
                    }
                    tamed.append(&mut self.held);
                    tamed.push(last);
                }
            }
        }
        self.parser.process(&tamed);
    }
}

/// `replay` の出力を、今の大きさが `size` の端末に描いたときの文字。色などは落とす。`lines` があれば、流れて消えた分も含めた、
/// 最後のその行数（`FARTHEST` まで）。無ければ、画面に出ている分だけ。
pub fn text(output: &[u8], size: Size, lines: Option<usize>) -> String {
    let lines = lines.map(|lines| lines.min(FARTHEST));
    plain_text(output, size, lines).unwrap_or_else(|| screen_text(output, size, lines))
}

/// 印字できる ASCII と改行だけで、どの行も右端に届かないなら、1 行が画面のちょうど 1 行になる。
/// 大きさの印や改行以外の制御文字があれば、先頭から vt100 に任せる。
fn plain_text(output: &[u8], size: Size, lines: Option<usize>) -> Option<String> {
    let output = std::str::from_utf8(output).ok()?;
    // PTY が CRLF の CR を重ねても、同じ行頭に戻るだけ。末尾が CR のままなら vt100 に任せる。
    let fits = |line: &str| {
        let line = line.trim_end_matches('\r');
        line.len() < usize::from(size.cols) && line.bytes().all(|b| (b' '..=b'~').contains(&b))
    };
    if size.rows == 0 || output.ends_with('\r') || !output.split("\r\n").all(fits) {
        return None;
    }

    // 最後の改行の後も 1 行を使う。画面と遡れる分に絞ってから、末尾の空行を除いて数える。
    let kept = usize::from(size.rows) + lines.unwrap_or_default();
    let mut shown: Vec<_> = output
        .rsplit("\r\n")
        .take(kept)
        .map(str::trim_end)
        .skip_while(|line| line.is_empty())
        .take(lines.unwrap_or(kept))
        .collect();
    shown.reverse();
    Some(shown.join("\n"))
}

fn screen_text(output: &[u8], size: Size, lines: Option<usize>) -> String {
    // 最初の印が、本物の合言葉を持つ（`replay`）
    let mark = |bytes: &[u8]| {
        // 印でないものを、末尾まで探さない（改行の無い描画が続くと、制御シーケンスの数だけ繰り返す）
        let length = bytes.strip_prefix(b"\x1b]7999;")?.iter().take(TEXT).position(|b| *b == 0x07)?;
        let end = b"\x1b]7999;".len() + length;
        let numbers = std::str::from_utf8(&bytes[end - length..end]).ok()?;
        let [cols, rows, key] = numbers.split(';').collect::<Vec<_>>()[..] else { return None };
        Some((Size { cols: cols.parse().ok()?, rows: rows.parse().ok()? }, key.to_owned(), end + 1))
    };
    let key = mark(output).map(|(_, key, _)| key);
    let new = |size| {
        let (rows, cols) = cells(size);
        Screen::new(rows, cols, lines.unwrap_or_default())
    };
    let mut at = size;
    let mut terminal = new(at);
    let mut settings = Settings::default();
    let mut rest = output;
    while !rest.is_empty() {
        if let Some((size, found, length)) = mark(rest)
            && Some(&found) == key.as_ref()
        {
            let (rows, cols) = cells(size);
            terminal.set_size(rows, cols);
            (at, rest) = (size, &rest[length..]);
            continue;
        }
        // 1 行ずつ描く。vt100 が panic しても（`History::draw`）、失うのがそこまでの分で済むように
        let end = rest.iter().position(|b| *b == b'\n').map_or(rest.len(), |i| i + 1);
        let next = (1..end).find(|&i| rest[i] == 0x1b && mark(&rest[i..end]).is_some()).unwrap_or(end);
        let mut drawn = Vec::with_capacity(next);
        for &byte in &rest[..next] {
            settings.pass(byte, &mut drawn);
        }
        if catch_unwind(AssertUnwindSafe(|| terminal.process(&drawn))).is_err() {
            terminal = new(at);
        }
        rest = &rest[next..];
    }
    let screen = terminal.parser.screen_mut();
    let (rows, cols) = screen.size();
    let (height, mut above) = (usize::from(rows.get()), screen.scrollback_len());
    let mut shown = vec![String::new()];
    loop {
        screen.set_scrollback(above);
        let count = if above == 0 { height } else { above.min(height) };
        for (row, text) in (0..).zip(screen.rows(0, cols.get())).take(count) {
            shown.last_mut().expect("never empty").push_str(&text);
            // 端で折り返しただけの行は、つなぐ
            if !screen.row_wrapped(row) {
                shown.push(String::new());
            }
        }
        if above == 0 {
            break;
        }
        above -= count;
    }
    let shown: Vec<_> = shown.iter().map(|line| line.trim_end()).collect();
    let end = shown.iter().rposition(|line| !line.is_empty()).map_or(0, |i| i + 1);
    let from = lines.map_or(0, |lines| end.saturating_sub(lines));
    shown[from..end].join("\n")
}

/// ここから端末の大きさが変わる、という印。番号は、このアプリの中だけのもの（ui/src/features/terminal/screen.ts と同じ）。
/// 知らない端末は、何もせずに読み飛ばす。
fn resized(Size { cols, rows }: Size, key: u64) -> Vec<u8> {
    format!("\x1b]7999;{cols};{rows};{key}\x07").into_bytes()
}

fn cells(size: Size) -> (NonZeroU16, NonZeroU16) {
    let cells = |n| NonZeroU16::new(n).unwrap_or(NonZeroU16::MIN);
    (cells(size.rows), cells(size.cols))
}

/// 端末の設定。モード（`ESC [ ? 番号 h` で入り、`l` で切れる。複数行の貼り付けを 1 つの入力として送る 2004 や、
/// 全画面の表示に移る 1049 など）と、カーソルの形、配色。最初に 1 回だけ変えるプログラムが多く、捨てた出力と一緒に失うと動きが変わる。
#[derive(Default)]
struct Settings {
    /// 何の設定かと、それを変えた制御シーケンス。最後に変わった順
    changed: Vec<(Vec<u8>, Vec<u8>)>,
    /// 読みかけの制御シーケンス
    sequence: Vec<u8>,
    /// 英字を罫線として描いている（`ESC ( 0` から `ESC ( B` まで）
    lines: bool,
}

/// 罫線の文字集合で、0x60（`）から 0x7e（~）までが表す文字。
const LINES: &str = "◆▒␉␌␍␊°±␤␋┘┐┌└┼⎺⎻─⎼⎽├┤┴┬│≤≥π≠£·";

impl Settings {
    /// 1 バイト読み、vt100 に渡すものを `drawn` に足す。
    fn pass(&mut self, byte: u8, drawn: &mut Vec<u8>) {
        match self.line(byte) {
            Some(line) => drawn.extend(line.encode_utf8(&mut [0; 4]).bytes()),
            None => drawn.push(byte),
        }
        self.read(byte);
    }

    /// 罫線として描く文字。vt100 はこの文字集合を知らないので、渡す前に置き換える。
    fn line(&self, byte: u8) -> Option<char> {
        let shown = self.lines && self.sequence.is_empty();
        shown.then(|| LINES.chars().nth(byte.checked_sub(0x60)?.into())).flatten()
    }

    fn read(&mut self, byte: u8) {
        // タイトルやリンク（ESC ]）など、中に文字列を持つもの。BEL か ESC \ か、取り消し（CAN・SUB）まで続く
        let text = matches!(self.sequence.get(1), Some(b']' | b'P' | b'_' | b'^' | b'X'));
        match (self.sequence.len(), byte) {
            (_, 0x1b) => {
                self.color();
                self.sequence = vec![byte];
            }
            (0, _) => {}
            _ if text => match byte {
                0x07 => {
                    self.color();
                    self.sequence.clear();
                }
                0x18 | 0x1a => self.sequence.clear(),
                _ if self.sequence.len() < self.limit() => self.sequence.push(byte),
                _ => {}
            },
            (1, b'[' | b']' | b'P' | b'_' | b'^' | b'X') | (1..TEXT, 0x20..=0x2f) => self.sequence.push(byte),
            (2..TEXT, 0x30..=0x3f) if self.sequence[1] == b'[' => self.sequence.push(byte),
            (_, last) => self.finish(last),
        }
    }

    fn limit(&self) -> usize {
        if self.sequence.starts_with(b"\x1b]4;") || self.sequence.starts_with(b"\x1b]104;") { PALETTE } else { TEXT }
    }

    /// 文字列を持たない制御シーケンスの終わり。
    fn finish(&mut self, last: u8) {
        let sequence = std::mem::take(&mut self.sequence);
        match (&*sequence, last) {
            // 端末の初期化（reset コマンドなど）
            (b"\x1b", b'c') => *self = Self::default(),
            (b"\x1b(", _) => self.lines = last == b'0',
            ([0x1b, b'[', b'?', numbers @ ..], b'h' | b'l') => {
                for number in numbers.split(|b| *b == b';') {
                    // 画面と同様に、ほかのモードと一緒に頼まれた明暗の通知は受けない
                    if number == b"2031" && number != numbers {
                        continue;
                    }
                    let mode = [b"\x1b[?", number].concat();
                    self.remember(mode.clone(), [&*mode, &[last]].concat());
                }
            }
            // カーソルの形
            ([0x1b, b'[', .., b' '], b'q') => self.remember(b" q".to_vec(), [&*sequence, b"q"].concat()),
            _ => {}
        }
    }

    /// 読み終えた文字列が、配色の変更（`ESC ] 4 ; 番号 ; 色` など）か、それを戻すものなら覚える。
    fn color(&mut self) {
        let limit = self.limit();
        let sequence = std::mem::take(&mut self.sequence);
        let Some(body) = sequence.strip_prefix(b"\x1b]").filter(|_| sequence.len() < limit) else { return };
        let mut fields = body.split(|b| *b == b';');
        let kind = fields.next().unwrap_or_default();
        // 番号を省いた 104 だけは全色を戻す。それ以外は、変更もリセットも色の番号ごとに覚える
        if matches!(body, b"104" | b"104;") {
            self.changed.retain(|(target, _)| !target.starts_with(b"4;"));
            self.remember(b"104".to_vec(), b"\x1b]104\x07".to_vec());
            return;
        }
        if matches!(kind, b"4" | b"104") {
            while let Some(index) = fields.next() {
                let color = if kind == b"4" { fields.next() } else { None };
                // 空の番号を単独の 104 にすると、全色を戻してしまう
                if !index.iter().all(u8::is_ascii_digit) {
                    continue;
                }
                let Some(number) = std::str::from_utf8(index).ok().and_then(|n| n.parse::<u8>().ok()) else { continue };
                let change = match color {
                    Some(b"?") => continue,
                    Some(color) => [&b"\x1b]4;"[..], index, b";", color, b"\x07"].concat(),
                    None if kind == b"104" => [&b"\x1b]104;"[..], index, b"\x07"].concat(),
                    None => break,
                };
                self.remember(format!("4;{number}").into_bytes(), change);
            }
            return;
        }
        let colors: [&[u8]; 6] = [b"10", b"11", b"12", b"110", b"111", b"112"];
        // ? で終わるのは、今の色の問い合わせ
        if colors.contains(&kind) && !body.ends_with(b"?") {
            let target = body.iter().rposition(|b| *b == b';').map_or(body, |i| &body[..i]).to_vec();
            self.remember(target, [&*sequence, b"\x07"].concat());
        }
    }

    fn remember(&mut self, target: Vec<u8>, sequence: Vec<u8>) {
        self.changed.retain(|(t, _)| *t != target);
        self.changed.push((target, sequence));
        if self.changed.len() > SETTINGS {
            self.changed.remove(0);
        }
    }
}

/// `output` を描き終えた端末が、何行もの貼り付けを、1 つの入力として受け取るか（モード 2004）。
pub fn pastes(output: &[u8]) -> bool {
    let mut settings = Settings::default();
    output.iter().for_each(|byte| settings.read(*byte));
    settings.changed.iter().any(|(_, sequence)| sequence == b"\x1b[?2004h")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_terminal_takes_a_paste_as_one_while_the_program_asks_for_it() {
        for (output, taken) in [
            (&b""[..], false),
            (b"\x1b[?2004h$ ", true),
            (b"\x1b[?2004h$ \x1b[?2004l", false),
            (b"\x1b[?1004;2004hx", true),
            (b"\x1b[?2004h\x1bc", false),
            (b"\x1b]0;\x1b[?2004h", true),
        ] {
            assert_eq!(pastes(output), taken, "{}", output.escape_ascii());
        }
    }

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

    fn has(output: &[u8], part: &[u8]) -> bool {
        output.windows(part.len()).any(|w| w == part)
    }

    #[test]
    fn output_that_vt100_cannot_take_does_not_stop_the_terminal() {
        // 右下の隅の「⚠️」（異体字セレクタ付き）の後、1 行上がったその行の右端に書く。vt100 0.18.1 は、ここで panic する
        let breaking = "\x1b[5;20H\u{26a0}\u{fe0f}\x1b[4;20Hx\x1b[5;1H".as_bytes();
        let replayed = replay(&[breaking, &vec![b'y'; TAIL + 1], b"after"]);
        assert!(replayed.ends_with(b"after"));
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
    fn the_cursor_shape_and_colors_set_once_are_restored() {
        let log = [b'x'; TAIL];
        let title = [b"\x1b]0;", &[b't'; 200][..], b"\x07"].concat();
        let chunks: [&[u8]; 5] = [
            b"\x1b[5 q\x1b]4;1;rgb:ff/00/00\x07",
            b"\x1b]11;#101010\x1b\\\x1b]11;?\x07",
            &title,
            b"\x1b]4;1;#0f0\x07",
            &log,
        ];
        assert!(has(&replay(&chunks), b"\x1b[5 q\x1b]11;#101010\x07\x1b]4;1;#0f0\x07\x1b["));
    }

    #[test]
    fn resetting_one_palette_entry_does_not_undo_the_reset_of_another() {
        let log = vec![b'x'; TAIL];
        let replayed = replay(&[b"\x1b]4;1;#00ff00\x07\x1b]104;1\x07", b"\x1b]104;2\x07", &log]);
        assert!(has(&replayed, b"\x1b]104;1\x07\x1b]104;2\x07"));
        let replayed = replay(&[b"\x1b]104;1;2\x07\x1b]4;2;#0f0\x07\x1b]104;1;3\x1b\\", &log]);
        assert!(has(&replayed, b"\x1b]4;2;#0f0\x07\x1b]104;1\x07\x1b]104;3\x07"));
        let replayed = replay(&[b"\x1b]4;1;#0f0;2;#fed\x07\x1b]104;1;\x07", &log]);
        assert!(has(&replayed, b"\x1b]4;2;#fed\x07\x1b]104;1\x07"));
        assert!(!has(&replayed, b"\x1b]104;\x07"));
        let replayed = replay(&[b"\x1b]4;1;#0f0\x07\x1b]104\x07\x1b]104;2\x07", &log]);
        assert!(has(&replayed, b"\x1b]104\x07\x1b]104;2\x07"));
        assert!(!has(&replayed, b"\x1b]4;1;"));
        let all = (0..=255).map(|n| n.to_string()).collect::<Vec<_>>().join(";");
        let reset = format!("\x1b]104;{all}\x07");
        let replayed = replay(&[b"\x1b]4;240;#0f0\x07", reset.as_bytes(), &log]);
        assert!(!has(&replayed, b"#0f0"));
        assert!(has(&replayed, b"\x1b]104;240\x07"));
    }

    #[test]
    fn a_combined_mode_does_not_enable_scheme_notifications_when_replayed() {
        let replayed = replay(&[b"\x1b[?2004;2031h", &vec![b'x'; TAIL]]);
        assert!(has(&replayed, b"\x1b[?2004h"));
        assert!(!has(&replayed, b"\x1b[?2031h"));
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
        assert!(has(&replay(&chunks), b"\x1b[?2004h\x1b[?1006h\x1b[?1004l"));
        assert_same_after_replay(&chunks);
        assert!(!has(&replay(&[b"\x1b[?2004h\x1bc", &log]), b"\x1b[?2004h"));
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
    fn lines_that_flowed_away_long_ago_are_kept_even_if_the_same_line_is_redrawn_all_the_time() {
        let read = |history: &mut History| text(&history.replay().0, SIZE, Some(FARTHEST));
        // 1 行ごとに、下の行の「作業中」を何度も描き直す。色と、折り返す長い行も混ぜる
        let spin = "\r\x1b[2K\x1b[33m* working\x1b[m".repeat(30);
        let line = |n: usize| format!("\r\x1b[2K\x1b[3{}mline {n}\x1b[m{}\r\n{spin}", n % 8, "+".repeat(n % 50));
        let lines = 4000;
        let output: Vec<String> = (0..lines).map(line).collect();
        assert!(output.concat().len() > 2 * TAIL);
        let mut log = history(&output.iter().map(|one| one.as_bytes()).collect::<Vec<_>>());
        let shown = read(&mut log);
        let expected: Vec<_> = (0..lines).map(|n| format!("line {n}{}", "+".repeat(n % 50))).collect();
        assert_eq!(shown.lines().take(lines).collect::<Vec<_>>(), expected);
        assert!(String::from_utf8(log.replay().0).unwrap().contains("\x1b[31mline 1"));
        // clear（流れた行も消すもの）の後と、全画面の表示の中身は残らない
        log.push(b"\x1b[H\x1b[2J\x1b[3J", true);
        log.push("\x1b[?1049hfull\r\n".repeat(TAIL / 8).as_bytes(), true);
        assert!(!read(&mut log).contains("line 1") && !read(&mut log).contains("full\nfull\nfull\nfull\nfull\nfull"));
    }

    /// `chunks` の後に、同じ行の描き直しで全部を捨てさせてから、遡れる行を読む。
    fn flowed(log: &mut History) -> Vec<String> {
        log.push("\r\x1b[2K* working".repeat(TAIL / 8).as_bytes(), true);
        let size = log.size().unwrap();
        text(&log.replay().0, size, Some(FARTHEST)).lines().map(str::to_owned).collect()
    }

    fn numbered(lines: std::ops::RangeInclusive<usize>) -> String {
        lines.map(|n| format!("{n}\r\n")).collect()
    }

    #[test]
    fn making_the_screen_higher_adds_no_blank_lines() {
        let mut log = history(&[numbered(1..=20).as_bytes()]);
        for (rows, lines) in [(3, 21..=30), (12, 31..=60), (4, 61..=62), (9, 63..=90)] {
            log.resize(Size { rows, ..SIZE });
            log.push(numbered(lines).as_bytes(), true);
        }
        let expected: Vec<_> = (1..=90).map(|n| n.to_string()).chain(["* working".into()]).collect();
        assert_eq!(flowed(&mut log), expected);
    }

    #[test]
    fn making_the_screen_higher_adds_no_blank_lines_in_a_full_screen_program_or_before_much_is_printed() {
        let high = Size { rows: 12, ..SIZE };
        // 全画面の表示の間に広げた
        let mut log = history(&[numbered(1..=20).as_bytes(), b"\x1b[?1049hfull"]);
        log.resize(high);
        log.push(b"\x1b[2J\x1b[?1049l", true);
        log.push(numbered(21..=60).as_bytes(), true);
        let expected = |last: usize| (1..=last).map(|n| n.to_string()).chain(["* working".into()]).collect::<Vec<_>>();
        assert_eq!(flowed(&mut log), expected(60));
        // 広げた分だけの行が、まだ流れていない
        for more in 21..=30 {
            let mut log = history(&[numbered(1..=20).as_bytes()]);
            log.resize(high);
            log.push(numbered(21..=more).as_bytes(), true);
            assert_eq!(flowed(&mut log), expected(more));
        }
        // 画面を消した後の空きには、前の行を出さない
        for clear in ["\x1b[H\x1b[2J", "\x1b[1;1H\x1b[0J", "\x1b[H\x1b[J"] {
            let mut log = history(&[numbered(1..=20).as_bytes()]);
            log.resize(high);
            log.push(format!("{clear}\r\n\r\nprompt\r\n").as_bytes(), true);
            flowed(&mut log);
            let (rows, cols) = cells(high);
            let mut shown = vt100::Parser::new(rows, cols, 0);
            shown.process(&log.replay().0);
            assert!(shown.screen().contents().starts_with("\n\nprompt\n"), "{clear:?} {:?}", shown.screen().contents());
        }
    }

    #[test]
    fn blank_lines_of_the_output_are_kept_when_nothing_was_there_to_come_back() {
        let blank = "\r\n".repeat(20) + "end\r\n";
        let breaking = "\x1b[5;20H\u{26a0}\u{fe0f}\x1b[4;20Hx\x1b[5;1H";
        // 全画面の中で流れたものと、vt100 が落ちる前に流れたものは、画面に戻らない
        for before in
            [format!("\x1b[?1049h{}\x1b[?1049l", numbered(1..=50)), numbered(1..=50) + breaking + "\x1b[H\x1b[2J"]
        {
            let mut log = history(&[before.as_bytes()]);
            // 捨てさせてから広げる
            log.push("\x1b[H".repeat(TAIL / 2).as_bytes(), true);
            log.resize(Size { rows: 12, ..SIZE });
            log.push(blank.as_bytes(), true);
            let shown = flowed(&mut log);
            let end = shown.iter().position(|line| line == "end").unwrap();
            assert_eq!(shown[..end].iter().rev().take_while(|line| line.is_empty()).count(), 20);
        }
    }

    #[test]
    fn what_a_program_does_on_the_whole_screen_does_not_erase_the_lines_behind() {
        let mut log = history(&[numbered(1..=20).as_bytes(), b"\x1b[?1049h\x1b[2J\x1b[3J\x1b[Hfull\x1b[?1049l"]);
        assert_eq!(flowed(&mut log)[..10], (1..=10).map(|n| n.to_string()).collect::<Vec<_>>());
    }

    #[test]
    fn blank_lines_and_output_vt100_cannot_take_do_not_lose_lines() {
        // 最後に流れた行が空
        let mut log = history(&[b"a\r\n\r\nb\r\nc\r\nd\r\ne\r\nf"]);
        assert_eq!(flowed(&mut log)[..4], ["a", "", "b", "c"]);
        let breaking = "\x1b[5;20H\u{26a0}\u{fe0f}\x1b[4;20Hx\x1b[5;1H";
        let mut log = history(&[numbered(1..=20).as_bytes(), breaking.as_bytes()]);
        assert_eq!(flowed(&mut log)[..10], (1..=10).map(|n| n.to_string()).collect::<Vec<_>>());
    }

    #[test]
    fn a_flood_of_short_lines_keeps_the_last_ones_without_a_gap() {
        let last = |log: &mut History| {
            let shown = flowed(log);
            shown[..shown.len() - 1].to_vec()
        };
        let mut log = history(&[b"\x1b[mfirst\r\n", numbered(1..=300_000).as_bytes()]);
        let shown = last(&mut log);
        assert!(shown.len() >= FLOWED_LINES);
        let from: usize = shown[0].parse().unwrap();
        assert_eq!(shown, (from..=300_000).map(|n| n.to_string()).collect::<Vec<_>>());
        // 上の 1 行を固定して流すと、どの行も遡れない。前のものも消えない
        let mut log = history(&[
            numbered(1..=20).as_bytes(),
            b"\x1b[2;5r\x1b[5;1H",
            numbered(1..=300_000).as_bytes(),
            b"\x1b[r\x1b[5;1H",
        ]);
        assert_eq!(last(&mut log)[..10], (1..=10).map(|n| n.to_string()).collect::<Vec<_>>());
    }

    #[test]
    fn what_flowed_away_has_a_limit() {
        let log = history(&["x".repeat(5 * TAIL).as_bytes(), "\n".repeat(2 * TAIL).as_bytes()]);
        let flowed = log.cut.as_ref().unwrap().parser.callbacks();
        assert!(flowed.size + flowed.line.len() <= FLOWED + FLOWED / 8 && flowed.lines.len() <= FLOWED_LINES);
    }

    #[test]
    fn a_huge_count_does_not_keep_everything_waiting() {
        let (rows, cols) = cells(Size { cols: 80, rows: 24 });
        let shown = |parts: &[&[u8]]| {
            let mut screen = Screen::new(rows, cols, 0);
            parts.iter().for_each(|part| screen.process(part));
            screen.parser.screen().contents()
        };
        // ふつうの回数はそのまま。分かれて届いても同じ
        assert_eq!(shown(&[b"a\x1b[3", b"b\x1b[31mc\x1b[1;2Hz"]), "azaac");
        // 途中に改行や、余分な 0 が入っていても
        for count in
            ["\x1b[65535b", "\x1b[655\n35b", "\x1b[00000065535b", "\x1b[65535;1b", "\x1b[65535:1b", "\x1b[65535\x7fb"]
        {
            let mut screen = Screen::new(rows, cols, 0);
            screen.process(format!("x{count}").as_bytes());
            // 65535 回なら、800 行ほど流れる
            assert!(screen.parser.callbacks().above < 100, "{count:?}: {}", screen.parser.callbacks().above);
            assert!(screen.parser.screen().contents().contains("xxx"), "{count:?}");
        }
    }

    #[test]
    fn what_comes_after_a_saved_position_is_drawn_there() {
        // どこで切れても、「作業中」と、その後の出力が、前の行の上に出ない
        for extra in 0..12 {
            let spin = "\x1b7* working\x1b8".repeat(TAIL / 8);
            let output = numbered(1..=20) + &spin + "\r\n$ " + &"x".repeat(extra);
            let log = history(&[output.as_bytes()]);
            let shown = text(&log.replay().0, SIZE, None);
            assert_eq!(shown.lines().take(4).collect::<Vec<_>>(), ["18", "19", "20", "* working"], "{extra}");
        }
    }

    #[test]
    fn a_line_redrawn_from_a_saved_position_stays_one_line() {
        let spin = "\x1b[s* working\x1b[u";
        let shown = text(format!("a\r\n{spin}{spin}{spin}").as_bytes(), SIZE, None);
        assert_eq!(shown, "a\n* working");
        let mut log = history(&[numbered(1..=20).as_bytes(), spin.repeat(TAIL / 8).as_bytes()]);
        assert_eq!(flowed(&mut log)[..20], (1..=20).map(|n| n.to_string()).collect::<Vec<_>>());
    }

    #[test]
    fn scrolling_the_whole_screen_leaves_nothing_to_go_back_to() {
        let mut log = history(&[numbered(1..=20).as_bytes(), b"\x1b[99S\x1b[H", numbered(21..=40).as_bytes()]);
        let expected: Vec<_> = (1..=16).chain(21..=40).map(|n| n.to_string()).chain(["* working".into()]).collect();
        assert_eq!(flowed(&mut log), expected);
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

    /// 印に合わせて大きさを変える端末に流したときの見た目（行末の空白は除く）。
    fn shown_with_sizes(output: &[u8]) -> String {
        let (rows, cols) = cells(SIZE);
        let mut terminal = vt100::Parser::new(rows, cols, 0);
        let output = String::from_utf8(output.to_vec()).unwrap();
        for part in output.split("\x1b]7999;") {
            let mut rest = part;
            if let Some((size, after)) = part.split_once('\x07')
                && let [cols, rows, _] = size.split(';').collect::<Vec<_>>()[..]
                && let (Ok(cols), Ok(rows)) = (cols.parse(), rows.parse())
            {
                let (rows, cols) = cells(Size { cols, rows });
                terminal.screen_mut().set_size(rows, cols);
                rest = after;
            }
            terminal.process(rest.as_bytes());
        }
        terminal.screen().contents().lines().map(str::trim_end).collect::<Vec<_>>().join("\n")
    }

    #[test]
    fn short_plain_lines_match_the_screen_including_blank_rows() {
        let size = Size { cols: 6, rows: 2 };
        for output in [
            "",
            "  ",
            " !~  ",
            "\r\na\r\n\r\n b  ",
            "a\r\nb\r\n",
            "a\r\nb\r\n \r\n\r\n\r\n",
            "abcde\r\r\nb",
            " a  \r\r\r\n\r\r\nb\r\n",
        ] {
            for lines in [None, Some(0), Some(1), Some(2), Some(9)] {
                let bytes = output.as_bytes();
                assert_eq!(
                    plain_text(bytes, size, lines),
                    Some(screen_text(bytes, size, lines)),
                    "{output:?} {lines:?}"
                );
            }
        }
        let long = numbered(1..=FARTHEST + 5);
        assert_eq!(text(long.as_bytes(), size, Some(usize::MAX)), screen_text(long.as_bytes(), size, Some(FARTHEST)));
    }

    #[test]
    fn anything_that_may_change_the_layout_needs_the_terminal() {
        let size = Size { cols: 4, rows: 2 };
        for output in [
            &b"abcd"[..],
            b"abcde",
            b"x   \r\n",
            b"a\nb",
            b"a\rb",
            b"b\r",
            b"a\r\r\nb\r\r",
            b"a\rb\r\r\n",
            b"a\r \r\r\n",
            b"abcd\r\r\n",
            b"\x1b[H\r\na\r\nb\r\nc\r\nd",
            b"\t",
            b"\x7f",
            b"\xff",
            b"\x1b[31mx",
            "語".as_bytes(),
            "e\u{301}".as_bytes(),
            b"\x1b[?2004h% ",
        ] {
            assert_eq!(plain_text(output, size, Some(1)), None, "{}", output.escape_ascii());
        }
        assert_eq!(plain_text(b"x", Size { rows: 0, ..size }, None), None);
        assert_eq!(plain_text(b"x", Size { cols: 0, ..size }, None), None);
        let mut log = history(&[b"a\r\n"]);
        log.resize(size);
        log.push(b"b", true);
        assert_eq!(plain_text(&log.replay().0, size, None), None);
    }

    #[test]
    fn the_text_on_the_screen_can_be_read_with_what_scrolled_away() {
        let mut history = history(&[b"\x1b[31mone\x1b[m\r\n"]);
        for n in 2..=9 {
            history.push(format!("{n}\r\n").as_bytes(), true);
        }
        history.push("$ とても長い行なので折り返す abc".as_bytes(), true);
        let read = |history: &mut History, lines| text(&history.replay().0, history.size().unwrap(), lines);
        assert_eq!(read(&mut history, None), "7\n8\n9\n$ とても長い行なので折り返す abc");
        assert_eq!(read(&mut history, Some(3)), "8\n9\n$ とても長い行なので折り返す abc");
        assert_eq!(read(&mut history, Some(99)).lines().count(), 10);
        assert!(read(&mut history, Some(99)).starts_with("one\n2\n"));
        // 大きさの印は、本物だけに従う
        history.resize(Size { cols: 40, rows: 3 });
        history.push(b"\r\n\x1b]7999;1;1;0\x07\x1b(0lqk\x1b(B", true);
        assert!(read(&mut history, None).ends_with("┌─┐"), "{}", read(&mut history, None));
        assert_eq!(text(b"", SIZE, None), "");
    }

    /// zsh は、プロンプトの前に、% と幅いっぱいの空白を書いて消す。違う幅で描き直すと、折り返して消し残る。
    #[test]
    fn what_was_drawn_for_another_width_is_replayed_at_that_width() {
        let prompt = |cols: usize| format!("%{}\r \r$ ", " ".repeat(cols - 1)).into_bytes();
        let narrow = Size { cols: 8, rows: 5 };
        let mut history = history(&[&prompt(20)]);
        history.resize(narrow);
        assert_eq!(shown_with_sizes(&history.replay().0), "$");
        history.push(&[b"ls\r\n", &*prompt(8)].concat(), true);
        history.resize(Size { cols: 12, rows: 5 });
        assert_eq!(shown_with_sizes(&history.replay().0), "$ ls\n$");
        // 大きさの変わる前の出力を捨てても、捨てた分は、その時の幅で描く
        let lines = b"x\r\n".repeat(TAIL / 3 - 8);
        history.push(&[&*lines, &prompt(12)].concat(), true);
        history.resize(narrow);
        assert!(!shown_with_sizes(&history.replay().0).contains('%'));
    }

    #[test]
    fn a_change_of_size_is_marked_once_and_never_inside_a_sequence_or_a_character() {
        let sized = |cols, rows| resized(Size { cols, rows }, 0);
        let mut history = history(&[b"a\x1b[3"]);
        // 合言葉は毎回違うので、0 に置き換えて比べる
        let without_key = |out: Vec<u8>, key: &str| String::from_utf8(out).unwrap().replace(key, ";0\x07").into_bytes();
        let key =
            |out: &[u8]| format!(";{}\x07", std::str::from_utf8(out).unwrap().split(['\x07', ';']).nth(3).unwrap());
        history.resize(Size { cols: 9, rows: 5 });
        history.resize(Size { cols: 8, rows: 5 });
        // 途中のまま終わっているなら、続きが届くので入れない
        let first = history.replay().0;
        let old = key(&first);
        assert_eq!(without_key(first, &old), [&*sized(20, 5), b"a\x1b[3"].concat());
        history.push(b"1mb\xe8", false);
        history.resize(SIZE);
        history.push(b"\xaa\x9ec", false);
        let (seen, unseen) = history.replay();
        let new = key(&seen);
        assert_ne!(new, old, "中のプログラムが当てられない");
        let (seen, unseen) = (without_key(seen, &new), without_key(unseen, &new));
        assert_eq!(seen, [&*sized(20, 5), b"a\x1b[3"].concat());
        assert_eq!(unseen, [b"1m", &*sized(8, 5), b"b\xe8\xaa\x9e", &sized(20, 5), b"c"].concat());
    }

    #[test]
    fn delayed_size_marks_stay_together_at_the_read_boundary() {
        let narrow = Size { cols: 8, ..SIZE };
        let title = b"\x1b]0;title\x1b\\";
        let rest = "語\x1b[6n".as_bytes();
        let bytes = [&title[..], rest].concat();
        let mut log = history(&[&title[..1]]);
        log.resize(narrow);
        log.push(&title[1..title.len() - 1], true);
        log.resize(SIZE);
        log.push(&[&title[title.len() - 1..], rest].concat(), true);
        // 制御シーケンスの途中でリングが折り返し、どちらの印も終端の後に入る。
        log.tail = VecDeque::with_capacity(bytes.len());
        log.tail.extend(&bytes[4..]);
        for &byte in bytes[..4].iter().rev() {
            log.tail.push_front(byte);
        }
        assert!(!log.tail.as_slices().1.is_empty());
        for split in 0..=bytes.len() {
            log.seen();
            log.unsee(bytes.len() - split);
            let (seen, unseen) = log.replay();
            let first = seen.split(|&b| b == 7).next().unwrap();
            let key = std::str::from_utf8(first).unwrap().rsplit(';').next().unwrap().parse().unwrap();
            let start = resized(SIZE, key);
            let marks = [resized(narrow, key), resized(SIZE, key)].concat();
            let expected = [&start[..], title, &marks, rest].concat();
            let cut = start.len() + split + if split < title.len() { 0 } else { marks.len() };
            assert_eq!(seen, &expected[..cut]);
            assert_eq!(unseen, &expected[cut..]);
        }
    }

    #[test]
    fn a_wrapped_tail_can_be_split_at_any_byte() {
        let bytes = "\x1b[31m語\x1b[m\x1b[6n".as_bytes();
        // 「語」の途中でリングが折り返すように並べる。
        let mut tail = VecDeque::with_capacity(bytes.len());
        tail.extend(&bytes[6..]);
        for &byte in bytes[..6].iter().rev() {
            tail.push_front(byte);
        }
        assert!(!tail.as_slices().1.is_empty());
        let mut log = History { tail, received: bytes.len(), ..history(&[]) };
        for split in 0..=bytes.len() {
            log.seen();
            log.unsee(bytes.len() - split);
            let (seen, unseen) = log.replay();
            assert_eq!(seen, &bytes[..split]);
            assert_eq!(unseen, &bytes[split..]);
        }
    }

    #[test]
    fn output_no_screen_has_seen_comes_separately_once() {
        let mut history = history(&[b"seen"]);
        history.push(b"\x1b[6n", false);
        history.push(b"?", false);
        assert_eq!(history.replay(), (b"seen".to_vec(), b"\x1b[6n?".to_vec()));
        history.seen();
        assert_eq!(history.replay(), (b"seen\x1b[6n?".to_vec(), vec![]));
        history.push(&[b'x'; TAIL + 1], false);
        let (seen, unseen) = history.replay();
        assert_eq!(unseen, vec![b'x'; TAIL]);
        // 上限からあふれた出力を描いた分は、常に前の画面に渡した側に入る。
        assert!(has(&seen, b"seen?x"));
    }
}
