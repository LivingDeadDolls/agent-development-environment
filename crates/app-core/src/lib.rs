//! 組み立て役。責務の crate と adapter をつなぐ。ロジックは持たない。

mod core;
mod errors;
mod routes;

/// 文言の表の文を、1 つの関数で 1 つずつ呼ぶ。キーの誤りと、差し込む値の不足がコンパイルで分かる。
/// 使っている文を検査が数えるので、`phrases::名前()` の形で呼ぶ。
#[rustfmt::skip]
#[path = "phrases.gen.rs"]
pub mod phrases;

pub use self::core::Core;

use std::path::Path;

use message::Layer;

/// 失敗の記録を、アプリのデータを置くフォルダ `data` に残し始める。
pub fn init_log(data: &Path) {
    adapter_log_file::init(&data.join("log.txt"));
}

/// 引く順に並べた文言の表。
pub fn message_layers() -> Vec<Layer> {
    // 製品名は別の表を見に行けないので、どの表にも入れる
    let brand = include_str!("../../../messages/brand.ftl");
    let ja = include_str!("../../../messages/ja.ftl");
    vec![Layer { locale: "ja".into(), source: format!("{brand}\n{ja}") }]
}
