//! 端末ホスト（シェルを持つ裏のプロセス）の実行ファイル。`.app` に入れる。
//!
//! アプリの実行ファイルを写して使うと、署名が `.app` の Info.plist と結び付いているので無効になり、中のシェルからの
//! AppleScript などを、macOS が利用者に尋ねずに断る。開発用の起動（mise run start）では、アプリの実行ファイルを使う。

fn main() {
    // 1 つ目の引数は、アプリの実行ファイルで動かすときの印
    app_core::run_terminal_host(std::env::args_os().nth(2).unwrap_or_default().as_ref());
}
