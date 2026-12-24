//! 文言の表を引く。ファイルは読まない（表の中身は呼ぶ側が渡す）。
//! Fluent の型は外に出さない。画面側の同じ処理は ui/src/domain/translate.ts で、tests/cases.json を共有する。

use fluent_bundle::{FluentArgs, FluentResource, FluentValue, concurrent::FluentBundle};
use kernel::{Arg, Message};
use serde::Serialize;

/// 1 つの言語の、文言の表。足りない文と読めない文が無いことは、検査で確かめてある。
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Table {
    /// 言語の名前（`ja` など）
    pub locale: String,
    /// Fluent（.ftl）の中身
    pub source: String,
}

pub struct Messages {
    bundle: FluentBundle<FluentResource>,
}

impl Messages {
    pub fn new(table: &Table) -> Self {
        let resource = FluentResource::try_new(table.source.clone()).unwrap_or_else(|(readable, _)| readable);
        let mut bundle = FluentBundle::new_concurrent(vec![table.locale.parse().unwrap_or_default()]);
        // 入れると、コピーした文字やターミナルの出力に見えない制御文字が混ざる
        bundle.set_use_isolating(false);
        bundle.add_resource_overriding(resource);
        Self { bundle }
    }

    /// 文章にする。キーが無いか、値が足りなければ、キーをそのまま返す。
    pub fn format(&self, message: &Message) -> String {
        let args: FluentArgs = message.args.iter().map(|(k, v)| (k.as_str(), value(v))).collect();
        let written = || {
            let pattern = self.bundle.get_message(&message.key)?.value()?;
            let mut errors = vec![];
            let text = self.bundle.format_pattern(pattern, Some(&args), &mut errors).into_owned();
            errors.is_empty().then_some(text)
        };
        written().unwrap_or_else(|| message.key.clone())
    }
}

fn value(arg: &Arg) -> FluentValue<'_> {
    match arg {
        Arg::Number(n) => FluentValue::from(*n),
        Arg::Text(s) => FluentValue::from(s.as_str()),
    }
}
