//! 会話に残さない値。利用者がファイルで渡した鍵などを、エージェントが出しても、伏せてから読む。

use std::sync::{PoisonError, RwLock};

/// 値の代わりに残すもの。
const MARK: &str = "••••••";
/// これより短い値は、ふつうの文にも出るので伏せない。何行もある値（秘密鍵など）の 1 行は、長いものだけ。
const SHORT: usize = 6;
const LINE: usize = 20;

/// 伏せる値。どの会話でも同じ。
#[derive(Default)]
pub struct Hidden(RwLock<Vec<String>>);

impl Hidden {
    /// 伏せる値を、全部入れ替える。
    pub fn set(&self, values: &[String]) {
        let mut all = vec![];
        for value in values {
            let value = value.trim();
            // 1 行ずつ出すこともある
            all.extend(value.lines().map(str::trim).filter(|line| line.len() >= LINE).map(str::to_owned));
            if value.len() >= SHORT {
                all.push(value.to_owned());
            }
        }
        // JSON の中では、別の書き方になる
        let written = all.iter().filter_map(|value| {
            let json = serde_json::to_string(value).ok()?;
            Some(json[1..json.len() - 1].to_owned()).filter(|json| json != value)
        });
        all.extend(written.collect::<Vec<_>>());
        // 長いものから（短いものが、長いものの一部のことがある）
        all.sort_by_key(|value| std::cmp::Reverse(value.len()));
        all.dedup();
        *self.0.write().unwrap_or_else(PoisonError::into_inner) = all;
    }

    /// 値があれば、伏せたもの。無ければ None。
    pub fn masked(&self, text: &str) -> Option<String> {
        let all = self.0.read().unwrap_or_else(PoisonError::into_inner);
        let mut masked = None;
        for value in all.iter() {
            let now = masked.as_deref().unwrap_or(text);
            if now.contains(value.as_str()) {
                masked = Some(now.replace(value.as_str(), MARK));
            }
        }
        masked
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
        hidden.set(&["sk-abc\"def".into(), "sk-abc\"def-long".into(), "x".into(), key.into()]);
        for (text, expected) in [
            ("a sk-abc\"def b", Some("a •••••• b")),
            (r#"{"text":"sk-abc\"def-long"}"#, Some(r#"{"text":"••••••"}"#)),
            ("MIIEvQIBADANBgkqhkiG9w0BAQEF", Some("••••••")),
            (key, Some("••••••")),
            ("x short", None),
        ] {
            assert_eq!(hidden.masked(text).as_deref(), expected, "{text}");
        }
        hidden.set(&[]);
        assert_eq!(hidden.masked("sk-abc\"def"), None);
    }
}
