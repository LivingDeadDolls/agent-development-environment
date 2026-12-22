//! 組み立て役。責務の crate と adapter をつなぐ。ロジックは持たない。

use message::Layer;

/// 引く順に並べた文言の表。
pub fn message_layers() -> Vec<Layer> {
    // 製品名は別の表を見に行けないので、どの表にも入れる
    let brand = include_str!("../../../messages/brand.ftl");
    let ja = include_str!("../../../messages/ja.ftl");
    vec![Layer { locale: "ja".into(), source: format!("{brand}\n{ja}") }]
}
