//! ターミナルの見出しに出すもの（`tab info`）。動いているプログラムのことを、プラグインが渡す。何のプログラムかは見ない。

use serde::{Deserialize, Serialize};

/// 全体の大きさの上限（バイト）。1 秒ごとに読むので、大きくしない。
const SIZE: usize = 8 * 1024;
/// 1 つの文の長さの上限（文字）。
const TEXT: usize = 100;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Heading {
    /// 今していることの名前（会話の名前など）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// 見出しの右側に、この順で並べる。幅が足りなければ、後ろのものから隠れる
    #[serde(default)]
    pub items: Vec<HeadingItem>,
    /// 乗せたときにだけ出す
    #[serde(default)]
    pub more: Vec<HeadingItem>,
}

/// 文か、時刻（1970 年からの秒）のどちらか。
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeadingItem {
    pub title: String,
    /// 見出しには、題を付けずに文だけを出す
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub alone: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// この時刻までの残りを出す
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<i64>,
    /// この時刻からの経過を出す
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<i64>,
}

fn shown(text: &str) -> Option<String> {
    terminal::plain(&text.chars().take(TEXT).collect::<String>())
}

fn kept(items: Vec<HeadingItem>) -> Vec<HeadingItem> {
    let one = |HeadingItem { title, alone, text, until, since }: HeadingItem| {
        Some(HeadingItem { title: shown(&title)?, alone, text: text.as_deref().and_then(shown), until, since })
    };
    items.into_iter().filter_map(one).filter(|i| i.text.is_some() || i.until.is_some() || i.since.is_some()).collect()
}

/// 渡された JSON を確かめ、画面に渡す形にする。空なら空。読めなければ None。
pub(crate) fn read(info: &str) -> Option<String> {
    if info.is_empty() {
        return Some(String::new());
    }
    let Heading { name, items, more } = serde_json::from_str(info).ok().filter(|_| info.len() <= SIZE)?;
    let heading = Heading { name: name.as_deref().and_then(shown), items: kept(items), more: kept(more) };
    serde_json::to_string(&heading).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_can_be_shown_is_kept() {
        let given = r#"{"name":"直す\u202e","items":[{"title":"5h","text":"42%"},{"title":"a","text":"x\u001b[31m"},{"title":"c","until":9}]}"#;
        let kept = r#"{"name":"直す","items":[{"title":"5h","text":"42%"},{"title":"c","until":9}],"more":[]}"#;
        assert_eq!(read(given).as_deref(), Some(kept));
        assert_eq!(read("").as_deref(), Some(""));
        assert_eq!(read("{}").as_deref(), Some(r#"{"items":[],"more":[]}"#));
        for broken in ["x", r#"{"other":1}"#, &format!(r#"{{"name":"{}"}}"#, "x".repeat(SIZE))] {
            assert_eq!(read(broken), None);
        }
    }
}
