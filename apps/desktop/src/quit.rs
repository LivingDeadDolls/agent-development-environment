//! 「完全に終了…」。ふつうの終了では、ターミナルは裏で動き続ける。

use std::sync::Arc;

use app_core::phrases;
use kernel::{Arg, Message};
use message::Messages;
use tauri::{AppHandle, Manager, async_runtime::spawn_blocking};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

use crate::commands::App;

/// 動いているものがあれば確かめてから、全部止めて終わる。止められなければ、終わらない。
pub fn all(app: AppHandle, messages: Arc<Messages>) {
    spawn_blocking(move || {
        let state = app.state::<App>();
        let Ok(core) = state.core() else { return app.exit(0) };
        let t = |message: Message| messages.format(&message);
        let running = core.running_terminals();
        if running > 0 {
            let buttons =
                MessageDialogButtons::OkCancelCustom(t(phrases::quit_all_submit()), t(phrases::dialog_cancel()));
            let title = t(phrases::quit_all_title(Arg::Number(running as i64)));
            let ask = app.dialog().message(t(phrases::quit_all_detail())).title(title);
            let ask = ask.kind(MessageDialogKind::Warning).buttons(buttons);
            // 窓を渡さないと、アプリと関係のない所に出る
            let ask = match app.get_webview_window("main") {
                Some(window) => ask.parent(&window),
                None => ask,
            };
            if !ask.blocking_show() {
                return;
            }
        }
        match core.stop_terminals() {
            Ok(()) => app.exit(0),
            Err(e) => app.dialog().message(t(e)).kind(MessageDialogKind::Error).show(|_| {}),
        }
    });
}
