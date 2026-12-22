//! 文言の表を引く。ファイルは読まない（表の中身は呼ぶ側が渡す）。
//! Fluent の型は外に出さない。画面側の同じ処理は ui/src/domain/translate.ts で、tests/cases.json を共有する。

use fluent_bundle::{FluentArgs, FluentResource, FluentValue, concurrent::FluentBundle};
use kernel::{Arg, Message};
use serde::{Deserialize, Serialize};
use unic_langid::LanguageIdentifier;

/// 文言の表 1 つ。先に渡したものから順に引く（利用者の上書き → 選んだ言語 → 日本語）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Layer {
    pub locale: String,
    /// Fluent（.ftl）の中身
    pub source: String,
}

/// 表の壊れている所。読める部分は使い続ける。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Broken {
    /// 渡した順の何番目の表か
    pub layer: usize,
    pub kind: BrokenKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BrokenKind {
    Locale,
    Syntax,
}

pub struct Messages {
    bundles: Vec<FluentBundle<FluentResource>>,
}

impl Messages {
    pub fn new(layers: &[Layer]) -> (Self, Vec<Broken>) {
        let mut broken = vec![];
        let mut bundles = vec![];
        for (layer, l) in layers.iter().enumerate() {
            // 正しい書き方（en-US など）だけを受ける。画面側（Intl）と採否をそろえるため
            let Some(locale) = l.locale.parse::<LanguageIdentifier>().ok().filter(|id| id.to_string() == l.locale)
            else {
                broken.push(Broken { layer, kind: BrokenKind::Locale });
                continue;
            };
            let resource = FluentResource::try_new(l.source.clone()).unwrap_or_else(|(readable, _)| {
                broken.push(Broken { layer, kind: BrokenKind::Syntax });
                readable
            });
            let mut bundle = FluentBundle::new_concurrent(vec![locale]);
            // 入れると、コピーした文字やターミナルの出力に見えない制御文字が混ざる
            bundle.set_use_isolating(false);
            bundle.add_resource_overriding(resource);
            bundles.push(bundle);
        }
        (Self { bundles }, broken)
    }

    /// 文章にする。キーが無い・値が足りない表は飛ばし、どの表でも作れなければキーをそのまま返す。
    pub fn format(&self, message: &Message) -> String {
        let args: FluentArgs = message.args.iter().map(|(k, v)| (k.as_str(), value(v))).collect();
        self.bundles
            .iter()
            .find_map(|b| {
                let pattern = b.get_message(&message.key)?.value()?;
                let mut errors = vec![];
                let text = b.format_pattern(pattern, Some(&args), &mut errors).into_owned();
                errors.is_empty().then_some(text)
            })
            .unwrap_or_else(|| message.key.clone())
    }
}

fn value(arg: &Arg) -> FluentValue<'_> {
    match arg {
        Arg::Number(n) => FluentValue::from(*n),
        Arg::Text(s) => FluentValue::from(s.as_str()),
    }
}
