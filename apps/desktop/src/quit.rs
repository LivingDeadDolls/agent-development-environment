//! 「終了」と「完全に終了…」。ふつうの終了では、ターミナルは裏で動き続け、会話のエージェントは止まる。

use std::sync::Arc;

use app_core::{Core, phrases};
use kernel::{Arg, Message};
use message::Messages;
use tauri::{AppHandle, Manager, Wry, async_runtime::spawn_blocking};
use tauri_plugin_dialog::{DialogExt, MessageDialogBuilder, MessageDialogButtons, MessageDialogKind};

/// 作業の途中の会話があれば、止まってよいか確かめてから終わる。Dock からの終了とログアウトでは、確かめられない
/// （途中で止まったことは、次に開いたときに会話に出る）。
pub fn app(app: AppHandle, messages: Arc<Messages>) {
    spawn_blocking(move || {
        if stop_chats(&app, |message| messages.format(&message)) {
            app.exit(0);
        }
    });
}

/// やめたら false。
fn stop_chats(app: &AppHandle, t: impl Fn(Message) -> String) -> bool {
    let working = app.state::<Core>().working_chats();
    let buttons = MessageDialogButtons::OkCancelCustom(t(phrases::quit_submit()), t(phrases::dialog_cancel()));
    let ask = || {
        let title = t(phrases::quit_chats_title(Arg::Number(working as i64)));
        let ask = dialog(app, t(phrases::quit_chats_detail())).title(title);
        ask.kind(MessageDialogKind::Warning).buttons(buttons).blocking_show()
    };
    working == 0 || ask()
}

/// 動いているものがあれば確かめてから、全部止めて終わる。止められないか、分からなければ、終わらない。
pub fn all(app: AppHandle, messages: Arc<Messages>) {
    spawn_blocking(move || {
        let t = |message: Message| messages.format(&message);
        match stop(&app, t) {
            Ok(true) => app.exit(0),
            Ok(false) => {}
            Err(e) => dialog(&app, t(e)).kind(MessageDialogKind::Error).show(|_| {}),
        }
    });
}

/// 窓を渡さないと、アプリと関係のない所に出る。
fn dialog(app: &AppHandle, message: String) -> MessageDialogBuilder<Wry> {
    let dialog = app.dialog().message(message);
    match app.get_webview_window("main") {
        Some(window) => dialog.parent(&window),
        None => dialog,
    }
}

/// やめたら false。
fn stop(app: &AppHandle, t: impl Fn(Message) -> String) -> Result<bool, Message> {
    let core = app.state::<Core>();
    let paused = core.pause_terminals()?;
    // 使われていないホストは、自分で終わる
    let Some(found) = core.find_terminals()?.filter(|found| found.running > 0) else {
        let stopped = stop_chats(app, t);
        if stopped {
            std::mem::forget(paused);
        }
        return Ok(stopped);
    };
    let buttons = MessageDialogButtons::OkCancelCustom(t(phrases::quit_all_submit()), t(phrases::dialog_cancel()));
    let title = t(phrases::quit_all_title(Arg::Number(found.running as i64)));
    let ask = dialog(app, t(phrases::quit_all_detail())).title(title);
    if !ask.kind(MessageDialogKind::Warning).buttons(buttons).blocking_show() {
        return Ok(false);
    }
    core.stop_terminals(found)?;
    // 終わるまでの間に、待っていたものが開かないように、止めたままにする
    std::mem::forget(paused);
    Ok(true)
}
