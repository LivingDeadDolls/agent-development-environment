//! Tauri の窓口。組み立てと薄い中継だけを置く。

mod commands;
mod menu;

use app_core::Core;
use commands::App;
use message::Messages;
use tauri::Manager;

fn main() {
    let (messages, _) = Messages::new(&app_core::message_layers());
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .menu(move |app| menu::build(app, &messages))
        .setup(|app| {
            app.manage(App(Core::open(&app.path().app_data_dir()?)));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::message_layers,
            commands::board,
            commands::add_project,
            commands::add_task,
            commands::open_terminal,
            commands::detach_terminal,
            commands::terminal_drawn,
            commands::write_terminal,
            commands::resize_terminal,
        ])
        .run(tauri::generate_context!())
        .expect("failed to start the app");
}
