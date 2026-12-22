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
                    skip_item(&mut tokens);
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

/// 項目の終わり（最初の `{ … }` か `;`）まで読み飛ばす。
fn skip_item(tokens: &mut impl Iterator<Item = TokenTree>) {
    tokens.find(|t| matches!(t, TokenTree::Group(g) if g.delimiter() == Delimiter::Brace) || is(t, ';'));
}

fn is_test(attribute: &TokenStream) -> bool {
    let a = attribute.to_string().replace(' ', "");
    a == "test" || a.ends_with("::test") || a == "cfg(test)" || a.starts_with("cfg(all(test,")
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
        "#;
        assert_eq!(strings(source), ["product", "test", "feature"]);
    }

    #[test]
    fn finds_phrases_except_in_comments_and_tests() {
        let source =
            "fn a() { t!(app_core::phrases::menu_copy()); } // phrases::old()\n#[test] fn b() { phrases::c(); }";
        assert_eq!(read(source).unwrap().phrases, ["menu_copy"]);
    }
}
