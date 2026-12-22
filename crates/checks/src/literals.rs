//! Rust のソースを字句のまま読む。コメントとテストの中は含めない。

use std::str::FromStr;

use proc_macro2::{Delimiter, LexError, TokenStream, TokenTree};
use syn::LitStr;

#[derive(Debug, Default)]
pub struct Source {
    /// 文字列リテラルと行番号
    pub strings: Vec<(usize, String)>,
    /// `phrases::名前` と書いて使っている文言
    pub phrases: Vec<String>,
    /// `#[test]` と `#[cfg(test)]` の付いた項目の行数
    pub test_lines: usize,
}

pub fn read(source: &str) -> Result<Source, LexError> {
    let mut out = Source::default();
    walk(TokenStream::from_str(source)?, &mut out);
    Ok(out)
}

fn walk(tokens: TokenStream, out: &mut Source) {
    let mut tokens = tokens.into_iter().peekable();
    let mut before = [const { String::new() }; 3];
    while let Some(token) = tokens.next() {
        if is(&token, '#') {
            tokens.next_if(|t| is(t, '!'));
            if let Some(TokenTree::Group(attribute)) = tokens.next_if(|t| matches!(t, TokenTree::Group(_))) {
                if is_test(&attribute.stream()) {
                    let end = skip_item(&mut tokens).unwrap_or(attribute.span().end().line);
                    out.test_lines += end + 1 - token.span().start().line;
                } else if !is_for_developers(&attribute.stream()) {
                    walk(attribute.stream(), out);
                }
            }
            continue;
        }
        match &token {
            TokenTree::Group(g) => walk(g.stream(), out),
            TokenTree::Ident(i) if before == ["phrases", ":", ":"] => out.phrases.push(i.to_string()),
            TokenTree::Literal(l) => {
                if let Ok(lit) = syn::parse_str::<LitStr>(&l.to_string()) {
                    out.strings.push((l.span().start().line, lit.value()));
                }
            }
            _ => {}
        }
        before.rotate_left(1);
        before[2] = token.to_string();
    }
}

fn is(token: &TokenTree, c: char) -> bool {
    matches!(token, TokenTree::Punct(p) if p.as_char() == c)
}

/// 項目の終わり（最初の `{ … }` か `;`）まで読み飛ばし、最後の行を返す。
fn skip_item(tokens: &mut impl Iterator<Item = TokenTree>) -> Option<usize> {
    let ends = |t: &TokenTree| matches!(t, TokenTree::Group(g) if g.delimiter() == Delimiter::Brace) || is(t, ';');
    tokens.find(ends).map(|t| t.span().end().line)
}

fn is_test(attribute: &TokenStream) -> bool {
    let a = attribute.to_string().replace(' ', "");
    match attribute.clone().into_iter().nth(1) {
        Some(TokenTree::Group(condition)) if a.starts_with("cfg(") => !without_test(condition.stream()).can_hold,
        _ => a == "test" || a.ends_with("::test"),
    }
}

/// テスト以外のビルドで、条件が成り立ちうるか・成り立たないことがあるか。
struct Outcome {
    can_hold: bool,
    can_fail: bool,
}

fn without_test(condition: TokenStream) -> Outcome {
    let tokens: Vec<_> = condition.into_iter().collect();
    let name = tokens.first().map(|t| t.to_string()).unwrap_or_default();
    let Some(TokenTree::Group(inner)) = tokens.get(1) else {
        // OS や feature など、`test` 以外はどちらもありうる
        return Outcome { can_hold: tokens.len() != 1 || name != "test", can_fail: true };
    };
    let inner: Vec<_> = inner.stream().into_iter().collect();
    let parts: Vec<_> = inner
        .split(|t| is(t, ','))
        .filter(|p| !p.is_empty())
        .map(|p| without_test(p.iter().cloned().collect()))
        .collect();
    let (hold, fail) = (|o: &Outcome| o.can_hold, |o: &Outcome| o.can_fail);
    match name.as_str() {
        "not" => Outcome { can_hold: parts.iter().any(fail), can_fail: parts.iter().any(hold) },
        "any" => Outcome { can_hold: parts.iter().any(hold), can_fail: parts.iter().all(fail) },
        _ => Outcome { can_hold: parts.iter().all(hold), can_fail: parts.iter().any(fail) },
    }
}

/// 開発者だけが読む属性か。ほかの属性（`#[error("…")]` など）の文字は、利用者に届くことがある。
fn is_for_developers(attribute: &TokenStream) -> bool {
    let name = attribute.clone().into_iter().next().map(|t| t.to_string()).unwrap_or_default();
    ["doc", "allow", "expect", "deprecated", "must_use"].contains(&name.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(source: &str) -> Vec<String> {
        read(source).unwrap().strings.into_iter().map(|(_, text)| text).collect()
    }

    #[test]
    fn finds_strings_in_code_macros_and_visible_attributes() {
        let source = r##"
            /// "doc"
            #[deprecated(note = "for developers")]
            #[error("attr")]
            fn a() { f("plain"); println!("macro {}", g(["nested"])); f(r#"raw"#); } // "comment"
        "##;
        assert_eq!(strings(source), ["attr", "plain", "macro {}", "nested", "raw"]);
        assert_eq!(read("\nconst A: &str = \"x\";").unwrap().strings, [(2, "x".into())]);
    }

    #[test]
    fn skips_test_items_of_any_kind() {
        let source = r#"
            #[cfg(test)] use a::b;
            #[cfg(test)] const X: &str = "const";
            #[cfg(all(test, unix))] mod t { const Y: &str = "mod"; }
            #[tokio::test] #[ignore] async fn c() { f("fn"); }
            #[cfg(not(test))] const Z: &str = "product";
            #[cfg(feature = "test")] const W: &str = "feature";
            #[cfg(all(test, not(windows)))] const V: &str = "all";
            #[cfg(any(test, all(test, unix)))] const U: &str = "any";
            #[cfg(not(any(not(test), windows)))] const T: &str = "not";
            #[cfg(all(unix, any(test, target_os = "macos")))] const S: &str = "mac";
        "#;
        assert_eq!(strings(source), ["product", "test", "feature", "macos", "mac"]);
    }

    #[test]
    fn counts_test_lines() {
        assert_eq!(read("fn a() {}\n\n#[cfg(test)]\nmod t {\n    // x\n}\n").unwrap().test_lines, 4);
    }

    #[test]
    fn finds_phrases_except_in_comments_and_tests() {
        let source =
            "fn a() { t!(app_core::phrases::menu_copy()); } // phrases::old()\n#[test] fn b() { phrases::c(); }";
        assert_eq!(read(source).unwrap().phrases, ["menu_copy"]);
    }
}
