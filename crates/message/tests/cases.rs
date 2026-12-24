//! 画面側（ui/src/domain/translate.test.ts）と同じ期待値で確かめる。

use std::collections::BTreeMap;

use kernel::Message;
use message::{Messages, Table};
use serde::Deserialize;

#[derive(Deserialize)]
struct Shared {
    /// 言語 → 文言の表
    tables: BTreeMap<String, String>,
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    why: String,
    locale: String,
    message: Message,
    text: String,
}

#[test]
fn shared_cases() {
    let shared: Shared = serde_json::from_str(include_str!("cases.json")).unwrap();
    for Case { why, locale, message, text } in shared.cases {
        let messages = Messages::new(&Table { source: shared.tables[&locale].clone(), locale });
        assert_eq!(messages.format(&message), text, "{why}");
    }
}
