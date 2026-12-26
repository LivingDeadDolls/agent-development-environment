use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// 配色が、ライトとダークの、どちらのときに使うものか。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Base {
    Light,
    Dark,
}

/// 標準のテーマのうち、選べる名前のあるもの。色は ui/src/domain/standard-themes.ts。
pub const STANDARD: &[(&str, Base)] = &[("colors.blue-gray", Base::Dark), ("colors.cream", Base::Light)];

/// 変えられる色。画面の変数との対応は ui/src/domain/theme.ts。
#[rustfmt::skip]
const COLORS: &[&str] = &[
    "background", "panel", "raised", "text", "muted", "line", "accent", "on_accent", "focus", "error", "blocked", "done", "match", "match_current",
    // ターミナルの 16 色
    "black", "red", "green", "yellow", "blue", "magenta", "cyan", "white",
    "bright_black", "bright_red", "bright_green", "bright_yellow", "bright_blue", "bright_magenta", "bright_cyan", "bright_white",
];

/// 配色の色。名前（`COLORS`）→ `#rrggbb`。書いていない色は、標準のまま。画面では、そのまま CSS に入れるので、ほかの形は受け取らない。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "BTreeMap<String, String>")]
pub struct Colors(BTreeMap<String, String>);

impl TryFrom<BTreeMap<String, String>> for Colors {
    type Error = String;

    fn try_from(colors: BTreeMap<String, String>) -> Result<Self, String> {
        for (name, color) in &colors {
            if !COLORS.contains(&name.as_str()) {
                return Err(format!("color {name:?} is not one of {}", COLORS.join(", ")));
            }
            let hex =
                color.strip_prefix('#').filter(|hex| hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()));
            if hex.is_none() {
                return Err(format!("color {name:?} must be written as #rrggbb, not {color:?}"));
            }
        }
        Ok(Self(colors))
    }
}
