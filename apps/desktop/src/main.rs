//! Tauri の窓口。組み立てと薄い中継だけを置く。

mod menu;

use message::{Layer, Messages};

#[tauri::command]
fn message_layers() -> Vec<Layer> {
    app_core::message_layers()
}

fn main() {
    let (messages, _) = Messages::new(&app_core::message_layers());
    tauri::Builder::default()
        .menu(move |app| menu::build(app, &messages))
        .invoke_handler(tauri::generate_handler![message_layers])
        .run(tauri::generate_context!())
        .expect("failed to start the app");
}
