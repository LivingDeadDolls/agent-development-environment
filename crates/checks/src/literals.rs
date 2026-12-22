//! Rust のソースを字句のまま読む。コメントとテストの中は含めない。

use std::str::FromStr;

use proc_macro2::{Delimiter, LexError, TokenStream, TokenTree};
use syn::LitStr;

/// 文字列リテラル 1 つ。
#[derive(Debug, PartialEq, Eq)]
pub struct Literal {
    pub line: usize,
    pub text: String,
    /// `Message::new("…")` の引数か
    pub message_key: bool,
}

#[derive(Debug, Default)]
pub struct Source {
    pub literals: Vec<Literal>,
    /// `#[test]` と `#[cfg(test)]` の付いた項目の行数
    pub test_lines: usize,
}

pub fn read(source: &str) -> Result<Source, LexError> {
    let mut out = Source::default();
    walk(TokenStream::from_str(source)?, false, &mut out);
    Ok(out)
}

fn walk(tokens: TokenStream, mut message_key: bool, out: &mut Source) {
    let mut tokens = tokens.into_iter().peekable();
    // `Message::new(` の直後の括弧を見分けるための、直前の 4 つの字句
    let mut before = [const { String::new() }; 4];
    while let Some(token) = tokens.next() {
        if is(&token, '#') {
            tokens.next_if(|t| is(t, '!'));
            if let Some(TokenTree::Group(attribute)) = tokens.next_if(|t| matches!(t, TokenTree::Group(_))) {
                if is_test(&attribute.stream()) {
                    let end = skip_item(&mut tokens).unwrap_or(attribute.span().end().line);
                    out.test_lines += end + 1 - token.span().start().line;
                } else if !is_for_developers(&attribute.stream()) {
                    walk(attribute.stream(), false, out);
                }
            }
            continue;
        }
        match &token {
            TokenTree::Group(g) => walk(g.stream(), before == ["Message", ":", ":", "new"], out),
            TokenTree::Literal(l) => {
                if let Ok(lit) = syn::parse_str::<LitStr>(&l.to_string()) {
                    out.literals.push(Literal { line: l.span().start().line, text: lit.value(), message_key });
                }
            }
            _ => {}
        }
        message_key = false;
        before.rotate_left(1);
        before[3] = token.to_string();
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
    let all = || a.starts_with("cfg(all(") && !a.contains("not(") && a.split(['(', ')', ',']).any(|w| w == "test");
    a == "test" || a.ends_with("::test") || a == "cfg(test)" || all()
}

/// 開発者だけが読む属性か。ほかの属性（`#[error("…")]` など）の文字は、利用者に届くことがある。
fn is_for_developers(attribute: &TokenStream) -> bool {
    let name = attribute.clone().into_iter().next().map(|t| t.to_string()).unwrap_or_default();
    ["doc", "allow", "expect", "deprecated", "must_use"].contains(&name.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(source: &str) -> Vec<String> {
        read(source).unwrap().literals.into_iter().map(|l| l.text).collect()
    }

    #[test]
    fn finds_literals_in_code_macros_and_visible_attributes() {
        let source = r##"
            /// "doc"
            #[deprecated(note = "for developers")]
            #[error("attr")]
            fn a() { f("plain"); println!("macro {}", g(["nested"])); f(r#"raw"#); } // "comment"
        "##;
        assert_eq!(texts(source), ["attr", "plain", "macro {}", "nested", "raw"]);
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
        "#;
        assert_eq!(texts(source), ["product", "test", "feature"]);
    }

    #[test]
    fn counts_test_lines() {
        assert_eq!(read("fn a() {}\n\n#[cfg(test)]\nmod t {\n    // x\n}\n").unwrap().test_lines, 4);
    }

    #[test]
    fn marks_message_keys_and_lines() {
        let source = "fn a() {\n    t!(kernel::Message::new(\"key\"));\n    Other::new(\"text\");\n}";
        let found = read(source).unwrap().literals;
        assert_eq!(
            found,
            [
                Literal { line: 2, text: "key".into(), message_key: true },
                Literal { line: 3, text: "text".into(), message_key: false },
            ]
        );
    }
}
