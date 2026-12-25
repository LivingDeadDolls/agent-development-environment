//! 会話の中を探す。保存してあるのは Markdown で、画面に出る文字とは違う。ここでは、合うかもしれないものを選ぶ。
//! どこに合うかは、描く文字を知っている画面が決める（ui/src/domain/chat-find.ts）。

use crate::model::Item;

/// Markdown の印になりうる文字。
const MARKS: &str = "*_`~\\[]()!#>|-";

/// 印と空白と、大文字・小文字の違いを除いた文字。強調の ** やコードの ` が間に入っていても、合うように。
fn bare(text: &str) -> String {
    let text = text.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&amp;", "&");
    text.chars().filter(|c| !c.is_whitespace() && !MARKS.contains(*c)).flat_map(char::to_lowercase).collect()
}

/// リンクの行き先（`](…)`）を除いた文字。画面には、リンクの文字だけが出る。
fn without_places(text: &str) -> String {
    let mut parts = text.split("](");
    let mut shown = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        shown.push_str(part.split_once(')').map_or(part, |(_, rest)| rest));
    }
    shown
}

/// 画面に出る文字。画面の側（`wordsOf`）と、入るものをそろえる。
fn words(item: &Item) -> Vec<&str> {
    match item {
        Item::User { text, .. } | Item::Agent { text } | Item::Thought { text } => vec![text],
        Item::Tool(tool) => vec![&tool.title],
        Item::Subagent(one) => vec![&one.title, &one.detail],
        Item::Plan { steps } => steps.iter().map(|step| step.text.as_str()).collect(),
        Item::Question(question) => vec![&question.message],
        Item::Notice { title, detail, .. } => vec![title, detail],
        Item::End { detail, .. } => vec![detail],
        _ => vec![],
    }
}

/// 探す文字。
pub(crate) struct Sought<'a> {
    text: &'a str,
    bare: String,
}

impl<'a> Sought<'a> {
    pub fn new(text: &'a str) -> Self {
        Self { text, bare: bare(text) }
    }

    /// 合うかもしれないか。合うものを、合わないとは言わない。
    pub fn may_be_in(&self, item: &Item) -> bool {
        words(item).into_iter().any(|text| {
            // 印だけを探すときは、書かれたとおりに見る
            if self.bare.is_empty() {
                return text.contains(self.text);
            }
            bare(text).contains(&self.bare) || (text.contains("](") && bare(&without_places(text)).contains(&self.bare))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{acp::blank_subagent, model::Subagent};

    #[test]
    fn marks_and_case_do_not_hide_what_is_shown() {
        let said = |text: &str| Item::Agent { text: text.into() };
        let found = |sought: &str, text: &str| Sought::new(sought).may_be_in(&said(text));
        assert!(found("戻り先を", "**戻り先**を読む"));
        assert!(found("LOGIN.ts", "`src/login.ts` を直した"));
        assert!(found("->", "a -> b"));
        assert!(found("login.ts を直し", "[src/**login.ts**](src/login.ts:3) を直しました"));
        assert!(found("f(x) は", "`a[0](b)` と `f(x)` は"));
        assert!(found("C++", "**c**++ で書く") && !found("C++", "c で書く"));
        assert!(found("a & b", "a &amp; b"));
        assert!(!found("戻り値", "**戻り先**を読む"));
        assert!(!found("=>", "a -> b"));
        let plan = Item::Plan { steps: vec![] };
        assert!(!Sought::new("a").may_be_in(&plan));
        let helper =
            Item::Subagent(Subagent {
                title: "調べる人".into(), detail: "Login を読む".into(), ..blank_subagent()
            });
        assert!(Sought::new("login").may_be_in(&helper) && Sought::new("調べる").may_be_in(&helper));
    }
}
