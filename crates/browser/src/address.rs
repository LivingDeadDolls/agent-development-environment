//! アドレスの欄に打たれたものを、開く URL にする。

use std::net::Ipv4Addr;

use url::{Url, form_urlencoded};

/// 検索の URL で、打った言葉が入る所。
pub const QUERY: &str = "%s";

/// 開かない種類の URL（`file:` など）か、URL として読めないもの。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused;

/// `typed` が指す URL。http と https だけを開く。URL らしくなければ、`search`（`%s` に言葉が入る URL）で探す。
pub fn address(typed: &str, search: &str) -> Result<String, Refused> {
    let typed = typed.trim();
    if let Some(url) = written(typed)? {
        return Ok(url);
    }
    if let Some(url) = host(typed).and_then(|scheme| Url::parse(&format!("{scheme}://{}", local(typed))).ok()) {
        return Ok(url.into());
    }
    let words: String = form_urlencoded::byte_serialize(typed.as_bytes()).collect();
    written(&search.replace(QUERY, &words))?.ok_or(Refused)
}

/// 種類（`https://` など）から書いてある URL。書いていなければ None。
fn written(typed: &str) -> Result<Option<String>, Refused> {
    let Some((scheme, rest)) = typed.split_once(':') else { return Ok(None) };
    let scheme = scheme.to_ascii_lowercase();
    match scheme.as_str() {
        "http" | "https" if rest.starts_with("//") => {
            Url::parse(typed).map(|url| Some(url.into())).map_err(|_| Refused)
        }
        "about" if rest == "blank" => Ok(Some(typed.into())),
        // 手元のファイル・スクリプト・ページの中身そのもの。貼り付けさせて動かす手口がある
        "file" | "javascript" | "data" | "blob" | "view-source" => Err(Refused),
        _ if rest.starts_with("//") && !scheme.contains(char::is_whitespace) => Err(Refused),
        _ => Ok(None),
    }
}

/// 種類を書かずに打たれたものが、サイトの名前から始まっていれば、その種類。
fn host(typed: &str) -> Option<&'static str> {
    if typed.contains(char::is_whitespace) {
        return None;
    }
    let host = typed.split(['/', '?', '#']).next().unwrap_or_default();
    let (name, port) = match host.rsplit_once(':') {
        Some((name, port)) if !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) => (name, true),
        _ => (host, false),
    };
    let labels: Vec<_> = name.split('.').collect();
    let last = labels.last()?.to_lowercase();
    if name.starts_with('[') || name.parse::<Ipv4Addr>().is_ok() || ["localhost", "local"].contains(&last.as_str()) {
        return Some("http");
    }
    let named = |label: &&str| !label.is_empty() && label.chars().all(|c| c.is_alphanumeric() || c == '-');
    // 「:3000」は、この Mac の開発サーバー
    if port && (name.is_empty() || (labels.len() == 1 && labels.iter().all(named))) {
        return Some("http");
    }
    // 「3.5」や「まとめ.」は、サイトの名前ではない
    let top = last.starts_with("xn--") || (last.chars().count() > 1 && last.chars().all(char::is_alphabetic));
    (labels.len() > 1 && top && labels.iter().all(named)).then_some("https")
}

/// 「:3000」に、この Mac の名前を付ける。
fn local(typed: &str) -> String {
    if typed.starts_with(':') { format!("localhost{typed}") } else { typed.into() }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEARCH: &str = "https://find.example/?q=%s";

    #[test]
    fn what_looks_like_a_site_is_opened_and_the_rest_is_searched() {
        for (typed, url) in [
            ("https://a.example/x?q=1#y", "https://a.example/x?q=1#y"),
            ("HTTP://A.example", "http://a.example/"),
            (" a.example/日本 語 ", "https://find.example/?q=a.example%2F%E6%97%A5%E6%9C%AC+%E8%AA%9E"),
            ("a.example/日本", "https://a.example/%E6%97%A5%E6%9C%AC"),
            ("例え.jp", "https://xn--r8jz45g.jp/"),
            // 開発サーバーは、http で動いている
            ("localhost:3000", "http://localhost:3000/"),
            ("localhost", "http://localhost/"),
            (":5173/app", "http://localhost:5173/app"),
            ("127.0.0.1:8080/a", "http://127.0.0.1:8080/a"),
            ("[::1]:3000", "http://[::1]:3000/"),
            ("app.localhost:3000", "http://app.localhost:3000/"),
            ("mac.local", "http://mac.local/"),
            ("devbox:8080", "http://devbox:8080/"),
            ("about:blank", "about:blank"),
            ("rust", "https://find.example/?q=rust"),
            ("3.5", "https://find.example/?q=3.5"),
            ("a@b.example", "https://find.example/?q=a%40b.example"),
            ("error: cannot find a.b", "https://find.example/?q=error%3A+cannot+find+a.b"),
            ("std::fs", "https://find.example/?q=std%3A%3Afs"),
            ("and/or", "https://find.example/?q=and%2For"),
        ] {
            assert_eq!(address(typed, SEARCH).as_deref(), Ok(url), "{typed}");
        }
    }

    #[test]
    fn files_scripts_and_other_applications_are_not_opened() {
        for typed in [
            "file:///etc/passwd",
            "FILE:/etc/passwd",
            "javascript:alert(1)",
            "data:text/html,x",
            "blob:https://a.example/1",
            "view-source:https://a.example",
            "tauri://localhost/",
            "plugin://x/a.html",
            "ssh://a.example",
            "http://",
        ] {
            assert_eq!(address(typed, SEARCH), Err(Refused), "{typed}");
        }
        // 探すサービスの書き間違い
        assert_eq!(address("rust", "find.example/%s"), Err(Refused));
        assert_eq!(address("rust", "javascript:%s"), Err(Refused));
    }
}
