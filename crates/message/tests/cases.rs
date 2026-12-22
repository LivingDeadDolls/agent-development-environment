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
    assert_eq!(broken, [Broken { layer: 0, kind: BrokenKind::Syntax }]);
    for c in shared.cases {
        assert_eq!(messages.format(&c.message), c.text, "{}", c.why);
    }
}

#[test]
fn unknown_locale_is_reported_and_skipped() {
    let layers =
        [Layer { locale: "??".into(), source: "a = x".into() }, Layer { locale: "ja".into(), source: "a = y".into() }];
    let (messages, broken) = Messages::new(&layers);
    assert_eq!(broken, [Broken { layer: 0, kind: BrokenKind::Locale }]);
    assert_eq!(messages.format(&Message::new("a")), "y");
}
