use proc_macro2::{TokenStream, TokenTree};
use syn::{
    Attribute, ItemFn, ItemMod, LitStr, Macro,
    visit::{self, Visit},
};

/// Rust の文字列リテラルと行番号。コメント・属性（doc など）・テストの中は含めない。
pub fn strings(source: &str) -> syn::Result<Vec<(usize, String)>> {
    let mut found = Found(vec![]);
    found.visit_file(&syn::parse_file(source)?);
    Ok(found.0)
}

struct Found(Vec<(usize, String)>);

impl Found {
    fn push(&mut self, lit: &LitStr) {
        self.0.push((lit.span().start().line, lit.value()));
    }

    /// マクロの引数は構文木にならないので、字句のまま見る
    fn tokens(&mut self, tokens: TokenStream) {
        for t in tokens {
            match t {
                TokenTree::Group(g) => self.tokens(g.stream()),
                TokenTree::Literal(l) => {
                    if let Ok(lit) = syn::parse_str::<LitStr>(&l.to_string()) {
                        self.0.push((l.span().start().line, lit.value()));
                    }
                }
                _ => {}
            }
        }
    }
}

fn is_test(attrs: &[Attribute]) -> bool {
    attrs.iter().any(|a| {
        a.path().is_ident("test")
            || (a.path().is_ident("cfg") && a.parse_args::<syn::Path>().is_ok_and(|p| p.is_ident("test")))
    })
}

impl<'a> Visit<'a> for Found {
    fn visit_lit_str(&mut self, lit: &'a LitStr) {
        self.push(lit);
    }

    fn visit_macro(&mut self, m: &'a Macro) {
        self.tokens(m.tokens.clone());
    }

    fn visit_attribute(&mut self, _: &'a Attribute) {}

    fn visit_item_mod(&mut self, m: &'a ItemMod) {
        if !is_test(&m.attrs) {
            visit::visit_item_mod(self, m);
        }
    }

    fn visit_item_fn(&mut self, f: &'a ItemFn) {
        if !is_test(&f.attrs) {
            visit::visit_item_fn(self, f);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_literals_in_code_and_macros_but_not_in_docs_or_tests() {
        let source = r#"
            /// "doc"
            #[deprecated(note = "attr")]
            fn a() { f("plain"); println!("macro {}", g(["nested"])); } // "comment"
            #[test] fn b() { f("in test fn"); }
            #[cfg(test)] mod t { const X: &str = "in test mod"; }
        "#;
        let texts: Vec<_> = strings(source).unwrap().into_iter().map(|(_, s)| s).collect();
        assert_eq!(texts, ["plain", "macro {}", "nested"]);
    }

    #[test]
    fn reports_the_line() {
        assert_eq!(strings("\nconst A: &str = \"x\";").unwrap(), [(2, "x".into())]);
    }
}
