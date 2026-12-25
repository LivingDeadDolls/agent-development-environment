//! 会話に残さない値。利用者がファイルで渡した鍵などを、エージェントが出しても、伏せてから読む。

use std::{
    mem,
    sync::{PoisonError, RwLock},
};

/// 値の代わりに残すもの。
pub(crate) const MARK: &str = "••••••";
/// これより短い値は、ふつうの文にも出るので伏せない。何行もある値（秘密鍵など）の 1 行は、長いものだけ。
const SHORT: usize = 6;
const LINE: usize = 20;
/// 英小文字だけで、これより短い値は、ふつうの言葉（`password` など）と見分けられないので伏せない。画面が、入力したときに知らせる
/// （ui/src/domain/secret.ts の `isPlain`）。
const WORD: usize = 12;
/// これより短い値は、ほかの言葉の一部なら伏せない（コードの名前などが、読めなくならないように）。
const CLEAR: usize = 16;

/// 伏せる値。どの会話でも同じ。
#[derive(Default)]
pub struct Hidden(RwLock<Vec<String>>);

/// `text` の中の `value` を伏せたもの。無ければ None。
fn without(text: &str, value: &str) -> Option<String> {
    if value.len() >= CLEAR {
        return text.contains(value).then(|| text.replace(value, MARK));
    }
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let (first, last) = (value.starts_with(word), value.ends_with(word));
    let (mut kept, mut at) = (String::new(), 0);
    for (start, _) in text.match_indices(value) {
        let (before, after) = (&text[..start], &text[start + value.len()..]);
        // JSON の中の「\n」の n は、言葉の一部ではない
        let apart = ["\\n", "\\t", "\\r"].iter().any(|mark| before.ends_with(mark));
        if (first && !apart && before.ends_with(word)) || (last && after.starts_with(word)) {
            continue;
        }
        kept.push_str(&text[at..start]);
        kept.push_str(MARK);
        at = start + value.len();
    }
    (at > 0).then(|| kept + &text[at..])
}

impl Hidden {
    /// 伏せる値を足す。ファイルが消えた後も、アプリが終わるまで伏せる。
    pub fn add(&self, values: &[String]) {
        let mut new = vec![];
        for value in values {
            let value = value.trim();
            // 1 行ずつ出すこともある
            new.extend(value.lines().map(str::trim).filter(|line| line.len() >= LINE).map(str::to_owned));
            let plain = value.len() < WORD && value.bytes().all(|byte| byte.is_ascii_lowercase());
            if value.len() >= SHORT && !plain {
                new.push(value.to_owned());
            }
        }
        // JSON の中では、別の書き方になる
        let written = new.iter().filter_map(|value| {
            let json = serde_json::to_string(value).ok()?;
            Some(json[1..json.len() - 1].to_owned()).filter(|json| json != value)
        });
        new.extend(written.collect::<Vec<_>>());
        let mut all = self.0.write().unwrap_or_else(PoisonError::into_inner);
        all.extend(new);
        // 長いものから（短いものが、長いものの一部のことがある）
        all.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
        all.dedup();
    }

    /// 値があれば、伏せたもの。無ければ None。
    pub fn masked(&self, text: &str) -> Option<String> {
        let all = self.0.read().unwrap_or_else(PoisonError::into_inner);
        let mut masked: Option<String> = None;
        for value in all.iter() {
            if let Some(now) = without(masked.as_deref().unwrap_or(text), value) {
                masked = Some(now);
            }
        }
        masked
    }

    /// 届いた続き（`more`）を、`all` の後ろに足す。値は、いくつかに分かれて届くことがある。書き出しかもしれない終わりの部分は、
    /// 続きが届くまで `held` に除けておく（途中で保存しても、止めても、残らないように）。`all` の、前からあった所も変わったら true。
    pub fn join(&self, all: &mut String, held: &mut String, more: &str) -> bool {
        let before = all.len();
        all.push_str(&mem::take(held));
        all.push_str(more);
        let masked = self.masked(all);
        let changed = masked.is_some();
        if let Some(masked) = masked {
            *all = masked;
        }
        if let Some(at) = self.unfinished(all) {
            *held = all.split_off(at);
        }
        changed || all.len() < before
    }

    /// 値の書き出しで終わっていれば、それが始まる所。
    fn unfinished(&self, text: &str) -> Option<usize> {
        let all = self.0.read().unwrap_or_else(PoisonError::into_inner);
        let longest = |value: &String| {
            let ends = |len: &usize| value.get(..*len).is_some_and(|start| text.ends_with(start));
            (SHORT..value.len()).rev().find(ends)
        };
        all.iter().filter_map(longest).max().map(|len| text.len() - len)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_is_hidden_however_it_is_written() {
        let hidden = Hidden::default();
        assert_eq!(hidden.masked("sk-abc\"def"), None);
        let key = "-----BEGIN KEY-----\nMIIEvQIBADANBgkqhkiG9w0BAQEF\nshort\n-----END KEY-----";
        hidden.add(&["sk-abc\"def".into(), "sk-abc\"def-long".into(), "x".into()]);
        hidden.add(&[key.into(), "hunter2".into(), "password".into()]);
        for (text, expected) in [
            ("a sk-abc\"def b", Some("a •••••• b")),
            (r#"{"text":"sk-abc\"def-long"}"#, Some(r#"{"text":"••••••"}"#)),
            ("MIIEvQIBADANBgkqhkiG9w0BAQEF", Some("••••••")),
            (key, Some("••••••")),
            ("x short", None),
            ("鍵はhunter2です。PW=hunter2", Some("鍵は••••••です。PW=••••••")),
            (r"a\nhunter2\n", Some(r"a\n••••••\n")),
            // ほかの言葉の一部と、ふつうの言葉は、そのまま
            ("hunter2_id my_hunter2 hunter22", None),
            ("password: password_hash", None),
        ] {
            assert_eq!(hidden.masked(text).as_deref(), expected, "{text}");
        }
    }

    #[test]
    fn a_value_that_arrives_in_pieces_is_never_seen_halfway() {
        let hidden = Hidden::default();
        hidden.add(&["sk-0123456789".into()]);
        let (mut all, mut held) = (String::new(), String::new());
        let mut seen = vec![];
        for more in ["鍵は ", "sk-", "01", "2345", "6789", " と sk-0123", "x です"] {
            let changed = hidden.join(&mut all, &mut held, more);
            seen.push((all.clone(), changed));
        }
        let expected = [
            ("鍵は ", false),
            ("鍵は sk-", false),
            ("鍵は sk-01", false),
            // 書き出しだと分かる長さになったら、続きが届くまで、見せたものも引っ込める
            ("鍵は ", true),
            ("鍵は ••••••", true),
            ("鍵は •••••• と ", false),
            ("鍵は •••••• と sk-0123x です", false),
        ];
        assert_eq!(seen, expected.map(|(text, changed)| (text.to_owned(), changed)));
        assert_eq!(held, "");
    }
}
