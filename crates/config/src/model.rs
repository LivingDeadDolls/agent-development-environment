use serde::{Deserialize, Serialize};

/// 設定の全部。書いていない項目は、既定の値になる。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub appearance: Appearance,
    pub terminal: Terminal,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Appearance {
    /// ボタンの色などを、なめらかに変える
    pub animation: bool,
    /// 分割しているとき、使っていないペインを暗くする
    pub dim_unused: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Terminal {
    /// フォントの名前。空なら、アプリの既定のもの
    pub font: String,
    /// 文字の大きさ（px）
    pub font_size: i64,
    /// Shift+Enter で、送信せずに改行を送る
    pub shift_enter_newline: bool,
    pub option_as_alt: bool,
    /// ¥ のキーで `\` を送る
    pub yen_as_backslash: bool,
    pub copy_on_select: bool,
    pub paste_on_right_click: bool,
    pub paste_on_middle_click: bool,
    /// コピーするとき、選んだ行にそろって付いている行頭の空白を除く
    pub trim_indent_on_copy: bool,
    /// 中のプログラムが、クリップボードに書くのを許す（OSC 52）
    pub program_can_copy: bool,
}

/// 文字の大きさの範囲。
const FONT_SIZES: std::ops::RangeInclusive<i64> = 8..=32;

impl Default for Appearance {
    fn default() -> Self {
        Self { animation: false, dim_unused: true }
    }
}

impl Default for Terminal {
    fn default() -> Self {
        Self {
            font: String::new(),
            font_size: 12,
            shift_enter_newline: true,
            option_as_alt: false,
            yen_as_backslash: true,
            copy_on_select: false,
            paste_on_right_click: false,
            paste_on_middle_click: false,
            trim_indent_on_copy: false,
            program_can_copy: false,
        }
    }
}

impl Config {
    /// 使える値に直す。
    pub fn checked(mut self) -> Self {
        let terminal = &mut self.terminal;
        terminal.font_size = terminal.font_size.clamp(*FONT_SIZES.start(), *FONT_SIZES.end());
        // 画面では、引用符で囲んで CSS に入れる
        terminal.font.retain(|c| !matches!(c, '"' | '\'' | '\\') && !c.is_control());
        terminal.font = terminal.font.trim().into();
        self
    }
}
