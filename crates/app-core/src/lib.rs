//! 組み立て役。責務の crate と adapter をつなぐ。ロジックは持たない。

mod changes;
mod chats;
mod commands;
mod contents;
mod control;
mod core;
mod documents;
mod drafts;
mod environment;
mod errors;
mod events;
mod fan_out;
mod files;
mod finding;
mod language;
mod making;
mod notices;
mod outside;
mod panes;
mod plugins;
mod ports;
mod programs;
mod projects;
mod reviews;
mod routes;
mod secrets;
mod servers;
mod shortcuts;
mod tidy;
mod tidying;
mod unsent;
mod views;
mod web;
mod worktrees;
mod writing;

/// 文言の表の文を、1 つの関数で 1 つずつ呼ぶ。キーの誤りと、差し込む値の不足がコンパイルで分かる。
/// 使っている文を検査が数えるので、`phrases::名前()` の形で呼ぶ。
#[rustfmt::skip]
#[path = "phrases.gen.rs"]
pub mod phrases;

pub use self::changes::Inside;
pub use self::core::{Active, Core, LoadedConfig, Opened, Running};
pub use adapter_git_worktree::size as folder_size;
// ブラウザーの画面の写し（web の Picture）と、名前を分ける
pub use adapter_image::Picture as DiffImage;
pub use adapter_macos::readings;
pub use commands::{COMMANDS, Change, Command};
pub use contents::Archive;
pub use control::{BY, SOCKET, TAB, TASK, ask_app, command_name};
pub use documents::Place;
pub use language::{language, table};
pub use making::Branch;
pub use notices::Notice;
pub use outside::CommandLink;
pub use ports::Port;
pub use reviews::Recipient;
pub use shortcuts::{Label, OPERATIONS, Shortcut};
pub use terminal::quoted;
pub use tidy::STATES;
pub use views::{Converted, Part};
pub use web::{LinkPreview, Page, PageNews, Picture};
pub use worktrees::Worktree;

pub use adapter_files::{DataRows, DataTable, Portion};

use std::path::Path;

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
