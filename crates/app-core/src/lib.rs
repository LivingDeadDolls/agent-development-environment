//! 組み立て役。責務の crate と adapter をつなぐ。ロジックは持たない。

mod commands;
mod control;
mod core;
mod errors;
mod events;
mod notices;
mod plugins;
mod routes;

/// 文言の表の文を、1 つの関数で 1 つずつ呼ぶ。キーの誤りと、差し込む値の不足がコンパイルで分かる。
/// 使っている文を検査が数えるので、`phrases::名前()` の形で呼ぶ。
#[rustfmt::skip]
#[path = "phrases.gen.rs"]
pub mod phrases;

pub use self::core::{Core, LoadedConfig, Running, TERMINAL};
pub use commands::{COMMANDS, Change, Command};
pub use control::{BY, SOCKET, TAB, TASK, ask_app, command_name};
pub use notices::Notice;

use std::path::Path;

use message::Layer;

/// 失敗の記録を、アプリのデータを置くフォルダ `data` に残し始める。
pub fn init_log(data: &Path) {
    adapter_log_file::init(&data.join("log.txt"));
}

/// アプリの実行ファイルをこの引数で起動すると、端末ホスト（シェルを持つ裏のプロセス）になる。続く引数は、置き場所。
pub const TERMINAL_HOST: &str = "terminal-host";

/// アプリの実行ファイルをこの引数で起動すると、CLI になる。続く引数は、CLI の引数。
pub const CLI: &str = "cli";

/// CLI だけで答える操作。打ち込む文字にする。
pub const QUOTE: &str = "quote";

/// 端末ホストとして動く。使われなくなるか、止められたら戻る。
pub fn run_terminal_host(folder: &Path) {
    // アプリと同じファイルに書くと、大きくなったときの入れ替えがぶつかる
    adapter_log_file::init(&folder.join("log.txt"));
    adapter_terminal_host::serve(folder, Box::<adapter_pty::LoginShell>::default());
}

/// 引く順に並べた文言の表。
pub fn message_layers() -> Vec<Layer> {
    // 製品名は別の表を見に行けないので、どの表にも入れる
    let brand = include_str!("../../../messages/brand.ftl");
    let ja = include_str!("../../../messages/ja.ftl");
    vec![Layer { locale: "ja".into(), source: format!("{brand}\n{ja}") }]
}
