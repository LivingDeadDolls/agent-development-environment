//! Tauri の窓口。組み立てと薄い中継だけを置く。

mod commands;
mod menu;

use app_core::Core;
use commands::App;
use message::Messages;
use tauri::{Manager, webview::PageLoadEvent};

fn main() {
    menu::keep_system_items_out();
    let messages = Messages::new(&app_core::message_layers());
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .menu(move |app| menu::build(app, &messages))
        .setup(|app| {
            let data = app.path().app_data_dir()?;
            // 開発用の起動（mise run start）は置き場所を分ける。作りかけの表の形が、普段使っている .app のデータに入らないように
            let data = if cfg!(debug_assertions) { data.join("dev") } else { data };
            app_core::init_log(&data);
            app.manage(App(Core::open(&data)));
            Ok(())
        })
        // 画面が読み込み直される（表示のプロセスが落ちたとき）と、前の画面は外すと言わずに消える
        .on_page_load(|webview, page| {
            if page.event() == PageLoadEvent::Started
                && let Some(app) = webview.try_state::<App>()
                && let Ok(core) = &app.0
            {
                core.detach_all_terminals();
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::message_layers,
            commands::log_error,
            commands::board,
            commands::add_project,
            commands::project_image,
            commands::add_task,
            commands::rename_task,
            commands::remove_task,
            commands::remove_project,
            commands::open_terminal,
            commands::detach_terminal,
            commands::terminal_drawn,
            commands::write_terminal,
            commands::resize_terminal,
        ])
        .run(tauri::generate_context!())
        .expect("failed to start the app");
}
