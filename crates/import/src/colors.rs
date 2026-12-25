//! ターミナルの色から、このアプリの配色を作る。

use serde_json::{Map, Value};

type Rgb = [u8; 3];

/// 16 色の名前。番号の順。
const NAMES: [&str; 16] = [
    "black",
    "red",
    "green",
    "yellow",
    "blue",
    "magenta",
    "cyan",
    "white",
    "bright_black",
    "bright_red",
    "bright_green",
    "bright_yellow",
    "bright_blue",
    "bright_magenta",
    "bright_cyan",
    "bright_white",
];

/// 設定に書いてあった色。
#[derive(Debug, Default, Clone)]
pub struct Palette {
    pub background: Option<Rgb>,
    pub foreground: Option<Rgb>,
    pub ansi: [Option<Rgb>; 16],
}

/// `#rrggbb`・`rrggbb`・`0xrrggbb`・`#rgb`。色の名前などは読まない。
pub fn parse(text: &str) -> Option<Rgb> {
    let hex = text.trim_start_matches("0x").trim_start_matches('#');
    if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let of = |at: usize, length: usize| u8::from_str_radix(&hex[at..at + length], 16).ok();
    match hex.len() {
        6 => Some([of(0, 2)?, of(2, 2)?, of(4, 2)?]),
        3 => Some([of(0, 1)? * 17, of(1, 1)? * 17, of(2, 1)? * 17]),
        _ => None,
    }
}

/// `to` の色を、`share` の割合だけ混ぜる。
fn mix(from: Rgb, to: Rgb, share: f64) -> Rgb {
    let one = |i: usize| f64::from(from[i]) + (f64::from(to[i]) - f64::from(from[i])) * share;
    [0, 1, 2].map(|i| one(i).round() as u8)
}

fn is_dark([red, green, blue]: Rgb) -> bool {
    0.299 * f64::from(red) + 0.587 * f64::from(green) + 0.114 * f64::from(blue) < 128.0
}

impl Palette {
    /// 背景の色が分からなければ、作らない（ライトとダークのどちらのときに使うか、決められない）。返すのは、暗いかと、色。
    pub fn theme(&self) -> Option<(bool, Map<String, Value>)> {
        let panel = self.background?;
        let dark = is_dark(panel);
        let text = self.foreground.unwrap_or(if dark { [230; 3] } else { [27; 3] });
        // ターミナルの色だけを変えると、周りの色と合わない
        let around = [
            ("panel", panel),
            ("background", mix(panel, [0; 3], if dark { 0.25 } else { 0.04 })),
            ("raised", mix(panel, text, 0.1)),
            ("line", mix(panel, text, 0.18)),
            ("muted", mix(text, panel, 0.35)),
            ("text", text),
        ];
        let ansi = NAMES.into_iter().zip(self.ansi).filter_map(|(name, color)| Some((name, color?)));
        let hex = |[red, green, blue]: Rgb| Value::from(format!("#{red:02x}{green:02x}{blue:02x}"));
        Some((dark, around.into_iter().chain(ansi).map(|(name, color)| (name.into(), hex(color))).collect()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_colors_written_as_numbers_are_read() {
        assert_eq!(parse("#1d1F21"), Some([0x1d, 0x1f, 0x21]));
        assert_eq!(
            (parse("ffffff"), parse("0xff0000"), parse("#0f8")),
            (Some([255; 3]), Some([255, 0, 0]), Some([0, 255, 136]))
        );
        assert_eq!([parse("red"), parse("#12345"), parse(""), parse("日本")], [None; 4]);
    }

    #[test]
    fn the_colors_around_the_terminal_follow_its_background() {
        let theme = |background| Palette { background, ..Palette::default() }.theme();
        let (dark, colors) = theme(Some([40, 42, 54])).unwrap();
        assert_eq!((dark, &colors["panel"], &colors["background"]), (true, &"#282a36".into(), &"#1e2029".into()));
        assert!(!theme(Some([250; 3])).unwrap().0);
        assert_eq!(theme(None), None);
    }
}
