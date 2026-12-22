//! 画面側（ui/src/domain/translate.test.ts）と同じ期待値で確かめる。

use kernel::Message;
use message::{Broken, BrokenKind, Layer, Messages};
use serde::Deserialize;

#[derive(Deserialize)]
struct Shared {
    layers: Vec<Layer>,
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    why: String,
    message: Message,
    text: String,
}

#[test]
fn shared_cases() {
    let shared: Shared = serde_json::from_str(include_str!("cases.json")).unwrap();
    let (messages, broken) = Messages::new(&shared.layers);
    let kinds = [BrokenKind::Locale, BrokenKind::Locale, BrokenKind::Locale, BrokenKind::Syntax];
    let expected: Vec<_> = kinds.into_iter().enumerate().map(|(layer, kind)| Broken { layer, kind }).collect();
    assert_eq!(broken, expected);
    for c in shared.cases {
        assert_eq!(messages.format(&c.message), c.text, "{}", c.why);
    }
}
