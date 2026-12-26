//! 中のプログラムが変えた、端末の設定。

/// 覚える設定の数の上限（モードが 30 ほどと、256 色の配色。でたらめな番号を大量に含む出力で遅くならないように）
const SETTINGS: usize = 320;
/// 覚える制御シーケンスの長さの上限。これより長い文字列（タイトルなど）は、途中であることだけを覚える。
pub const TEXT: usize = 64;
/// OSC 4・104 なら、256 色をまとめて変更する指定も受け取る（番号と rgb:ffff/ffff/ffff など）。
const PALETTE: usize = 8 * 1024;
/// 積める、キーの送り方の数。越えたら、古いものから捨てる（ui/src/features/terminal/keys.ts と同じ）
const KEYS: usize = 16;
/// 入力の形のうち、モードで頼むもの。マウスの知らせ（9・1000〜1003）と、フォーカスの知らせ（1004）
const INPUTS: [&[u8]; 6] = [b"\x1b[?9", b"\x1b[?1000", b"\x1b[?1001", b"\x1b[?1002", b"\x1b[?1003", b"\x1b[?1004"];

/// 入力の形（キーの送り方と `INPUTS`）を、初めのものに戻す出力。隠れたままのカーソルも出す。
pub const INPUTS_OFF: &str = "\x1b[<99u\x1b[?9l\x1b[?1000l\x1b[?1001l\x1b[?1002l\x1b[?1003l\x1b[?1004l\x1b[?25h";

/// 画面と、流れて消えた行を消し、カーソルのある行（折り返していれば、その始まりから）だけを一番上に残す印。番号は、このアプリの中
/// だけのもの（ui/src/features/terminal/clear.ts と同じ）。何行消すかは、描く側（xterm.js と `history` の vt100）が、それぞれ決める。
/// 幅を変えた後は、折り返しの数が両方で違うので、行数を渡すと、打ちかけの行まで消える。
pub const CLEAR: &str = "\x1b]7998\x07";

/// 画面を消すために足す出力。`output` は、直前までのもの。全画面の表示の中なら None（消しても、中のプログラムは描き直さない）。
pub fn cleared(output: &[u8]) -> Option<&'static str> {
    (!after(output).full).then_some(CLEAR)
}

/// `output` を描き終えた端末が、何行もの貼り付けを、1 つの入力として受け取るか（モード 2004）。
pub fn pastes(output: &[u8]) -> bool {
    after(output).editing
}

/// おかしくなった表示と入力の形を、初めのものに戻す出力。シェルが行の編集で使うもの（貼り付けの印）には触らない。
/// `output` は、直前までのもの。`idle` は、何も動いていないとき。落ちたプログラムの全画面の表示からも抜ける。
pub fn reset(output: &[u8], idle: bool) -> String {
    // 全画面でないときに抜けると、カーソルが、前に覚えた位置に飛ぶ。キーの送り方は、画面ごとに積んである
    let full = if idle && after(output).full { "\x1b[?1049l\x1b[<99u" } else { "" };
    // 初めの CAN は、途中で切れた制御シーケンスを打ち切る（続きの出力が、全部その中身になる）。
    // 続けて、入力の形、矢印とテンキーの形、折り返し、まとめて描く印、上書き、スクロールの範囲（左上に戻るので、位置を覚えておく）、
    // 色、文字集合、カーソルの形
    format!(
        "\x18{INPUTS_OFF}{full}\x1b[?1l\x1b>\x1b[?7h\x1b[?2026l\x1b[4l\x1b7\x1b[?6l\x1b[r\x1b8\x1b[m\x1b(B\x0f\x1b[0 q"
    )
}

fn after(output: &[u8]) -> Settings {
    let mut settings = Settings::default();
    settings.scan(output);
    settings
}

/// 端末の設定。モード（`ESC [ ? 番号 h` で入り、`l` で切れる。複数行の貼り付けを 1 つの入力として送る 2004 や、
/// 全画面の表示に移る 1049 など）と、カーソルの形、配色、キーの送り方。最初に 1 回だけ変えるプログラムが多く、
/// 捨てた出力と一緒に失うと動きが変わる。
#[derive(Default)]
pub struct Settings {
    /// 何の設定かと、それを変えた制御シーケンス。最後に変わった順
    changed: Vec<(Vec<u8>, Vec<u8>)>,
    /// 頼まれたキーの送り方（kitty の形）を、積んだ順に。ふつうの画面と、全画面で、別に持つ
    keys: [Vec<u16>; 2],
    /// 全画面の表示の中
    full: bool,
    /// 行を編集している（貼り付けの印を頼んでから、やめるまで）
    editing: bool,
    /// 入力の形を頼まれた回数と、最後に頼まれたのが、行を編集している間か
    asked: (usize, bool),
    /// 読みかけの制御シーケンス
    sequence: Vec<u8>,
    /// 英字を罫線として描いている（`ESC ( 0` から `ESC ( B` まで）
    lines: bool,
}

/// 罫線の文字集合で、0x60（`）から 0x7e（~）までが表す文字。
const LINES: &str = "◆▒␉␌␍␊°±␤␋┘┐┌└┼⎺⎻─⎼⎽├┤┴┬│≤≥π≠£·";

impl Settings {
    /// 制御シーケンスの途中か。
    pub fn reading(&self) -> bool {
        !self.sequence.is_empty()
    }

    /// 英字を罫線として描いているか。
    pub fn lines(&self) -> bool {
        self.lines
    }

    /// 今頼まれている、キーの送り方。頼まれていなければ 0。
    pub fn flags(&self) -> u16 {
        self.keys[usize::from(self.full)].last().copied().unwrap_or(0)
    }

    /// 入力の形を頼まれた回数と、最後に頼まれたのが、行を編集している間か。
    pub fn asked(&self) -> (usize, bool) {
        self.asked
    }

    /// 入力の形が、初めのものから変わったままか。
    pub fn asks_inputs(&self) -> bool {
        let on = |(target, sequence): &(Vec<u8>, Vec<u8>)| INPUTS.contains(&&**target) && sequence.ends_with(b"h");
        self.flags() > 0 || self.changed.iter().any(on)
    }

    /// まっさらな端末を、同じ設定にする出力。文字集合のほか。
    pub fn restore(&self) -> Vec<u8> {
        let push = |keys: &Vec<u16>| keys.iter().flat_map(|flags| format!("\x1b[>{flags}u").into_bytes()).collect();
        let modes = self.changed.iter().flat_map(|(_, sequence)| sequence.clone()).collect();
        let full = if self.full { push(&self.keys[1]) } else { vec![] };
        [push(&self.keys[0]), modes, full].concat()
    }

    /// 1 バイト読み、vt100 に渡すものを `drawn` に足す。
    pub fn pass(&mut self, byte: u8, drawn: &mut Vec<u8>) {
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

    /// 出力を続けて読む。制御シーケンスの外は、まとめて飛ばす。
    pub fn scan(&mut self, mut data: &[u8]) {
        loop {
            if !self.reading() {
                let Some(at) = data.iter().position(|b| *b == 0x1b) else { return };
                data = &data[at..];
            }
            let [byte, rest @ ..] = data else { return };
            self.read(*byte);
            data = rest;
        }
    }

    pub fn read(&mut self, byte: u8) {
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
                    if matches!(number, b"47" | b"1047" | b"1049") {
                        self.full = last == b'h';
                    }
                    if number == b"2004" {
                        self.editing = last == b'h';
                    }
                    if last == b'h' && INPUTS.contains(&&*mode) {
                        self.ask();
                    }
                    self.remember(mode.clone(), [&*mode, &[last]].concat());
                }
            }
            ([0x1b, b'[', how @ (b'<' | b'=' | b'>'), numbers @ ..], b'u') => self.key(*how, numbers),
            // カーソルの形
            ([0x1b, b'[', .., b' '], b'q') => self.remember(b" q".to_vec(), [&*sequence, b"q"].concat()),
            _ => {}
        }
    }

    /// キーの送り方の頼みを、積む（`>`）・外す（`<`）・変える（`=`）。
    fn key(&mut self, how: u8, numbers: &[u8]) {
        let number = |n: &[u8]| std::str::from_utf8(n).ok()?.parse::<u16>().ok();
        let mut numbers = numbers.split(|b| *b == b';').map(number);
        let (first, second) = (numbers.next().flatten(), numbers.next().flatten());
        let flags = first.unwrap_or(0);
        let stack = &mut self.keys[usize::from(self.full)];
        match how {
            b'>' => {
                if stack.len() == KEYS {
                    stack.remove(0);
                }
                stack.push(flags);
            }
            b'<' => stack.truncate(stack.len().saturating_sub(first.unwrap_or(1).max(1).into())),
            _ => {
                let now = stack.pop().unwrap_or(0);
                stack.push(match second {
                    Some(2) => now | flags,
                    Some(3) => now & !flags,
                    _ => flags,
                });
            }
        }
        if how != b'<' && self.flags() > 0 {
            self.ask();
        }
    }

    fn ask(&mut self) {
        self.asked = (self.asked.0 + 1, self.editing);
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

#[cfg(test)]
mod tests {
    use super::*;

    fn after(output: &str) -> Settings {
        let mut settings = Settings::default();
        // どこで分かれて届いてもよい
        output.as_bytes().chunks(3).for_each(|part| settings.scan(part));
        settings
    }

    #[test]
    fn the_ways_to_send_keys_are_piled_up_and_taken_back() {
        for (output, flags) in [
            ("\x1b[>1u", 1),
            ("a\x1b[>1ub\x1b[>7u", 7),
            ("\x1b[>1u\x1b[>7u\x1b[<u", 1),
            ("\x1b[>1u\x1b[>7u\x1b[<2u", 0),
            ("\x1b[<9u\x1b[<0u", 0),
            ("\x1b[>u", 0),
            // 変える・足す・除く
            ("\x1b[>1u\x1b[=5u", 5),
            ("\x1b[=1u\x1b[=4;2u", 5),
            ("\x1b[=5u\x1b[=1;3u", 4),
            // 今の値の問い合わせと、カーソルの位置を戻すもの
            ("\x1b[>1u\x1b[?u\x1b[u", 1),
            // 全画面では、別に積む
            ("\x1b[>1u\x1b[?1049h", 0),
            ("\x1b[>1u\x1b[?1049h\x1b[>3u\x1b[?1049l", 1),
            ("\x1b[>1u\x1bc", 0),
            // 読めない数
            ("\x1b[>99999u", 0),
        ] {
            let settings = after(output);
            assert_eq!(settings.flags(), flags, "{output:?}");
            // 開き直した画面でも同じ
            let again = after(std::str::from_utf8(&settings.restore()).unwrap());
            assert_eq!((again.flags(), again.keys[0].len()), (flags, settings.keys[0].len()), "{output:?}");
        }
        assert_eq!(after(&"\x1b[>1u".repeat(99)).keys[0].len(), KEYS);
    }

    #[test]
    fn what_a_program_asked_of_the_input_is_known_until_it_is_taken_back() {
        for (output, on) in [
            ("\x1b[?1000;1006h", true),
            ("\x1b[?1002h\x1b[?1002l", false),
            ("\x1b[?1004h", true),
            ("\x1b[>1u", true),
            ("\x1b[>1u\x1b[<u", false),
            // 貼り付けの印は、シェルが使う
            ("\x1b[?2004h\x1b[?25l", false),
        ] {
            let mut settings = after(output);
            assert_eq!(settings.asks_inputs(), on, "{output:?}");
            settings.scan(INPUTS_OFF.as_bytes());
            assert!(!settings.asks_inputs(), "{output:?}");
        }
        for (output, asked) in [
            ("\x1b[?1000h\x1b[>1u", (2, false)),
            ("\x1b[?1000l\x1b[<u", (0, false)),
            // プロンプトのシェル（fish）と、そこから動かしたもの
            ("\x1b[?2004h\x1b[>4;1m\x1b[=5u", (1, true)),
            ("\x1b[?2004h\x1b[=5u\x1b[?2004l\x1b[>1u", (2, false)),
        ] {
            assert_eq!(after(output).asked(), asked, "{output:?}");
        }
    }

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

    #[test]
    fn a_reset_leaves_what_the_shell_uses() {
        let output = "\x1b[?2004h\x1b[?1049h\x1b[?1003h\x1b[>7u\x1b(0\x1b]0;cut off";
        let mut settings = after(output);
        settings.scan(reset(output.as_bytes(), true).as_bytes());
        assert!(!settings.full && !settings.lines && !settings.asks_inputs());
        let kept = String::from_utf8(settings.restore()).unwrap();
        assert!(kept.contains("\x1b[?2004h"), "{kept:?}");
        // 動いているプログラムの全画面からは、抜けない。全画面でなければ、抜ける出力も足さない
        for (output, idle) in [(output, false), ("\x1b[?1049h\x1b[?1049l", true)] {
            assert!(!reset(output.as_bytes(), idle).contains("1049"), "{output:?}");
        }
    }
}
