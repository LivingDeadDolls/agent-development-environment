//! Tauri の窓口。組み立てと薄い中継だけを置く。

use std::{sync::Arc, time::Duration};

mod clipboard;
mod commands;
mod menu;
mod quit;

use app_core::Core;
use message::Messages;
use tauri::{Emitter, Manager, webview::PageLoadEvent};

fn main() {
    let mut args = std::env::args_os().skip(1);
    match args.next() {
        Some(a) if a == app_core::TERMINAL_HOST => {
            return app_core::run_terminal_host(args.next().unwrap_or_default().as_ref());
        }
        Some(a) if a == app_core::CLI => {
            let words: Vec<_> = args.map(|a| a.to_string_lossy().into_owned()).collect();
            std::process::exit(cli::run(&words));
        }
        _ => {}
    }
    menu::keep_system_items_out();
    let messages = Arc::new(Messages::new(&app_core::message_layers()));
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .menu({
            let messages = messages.clone();
            move |app| menu::build(app, &messages)
        })
        .on_menu_event(move |app, event| {
            if event.id() == menu::QUIT_ALL {
                quit::all(app.clone(), messages.clone());
            } else if menu::FOR_SCREEN.contains(&event.id().as_ref()) {
                // 送れないのは、画面がまだ無いとき
                let _ = app.emit("menu", event.id().as_ref());
            }
        })
        .setup(|app| {
            let data = app.path().app_data_dir()?;
            // 開発用の起動（mise run start）は置き場所を分ける。作りかけの表の形が、普段使っている .app のデータに入らないように
            let data = if cfg!(debug_assertions) { data.join("dev") } else { data };
            app_core::init_log(&data);
            // 開発用の起動では、リポジトリのものを使う
            let bundled = if cfg!(debug_assertions) {
                std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins")
            } else {
                app.path().resource_dir()?.join("plugins")
            };
            app.manage(Core::open(&data, std::env::current_exe()?, bundled));
            let (outside, screen) = (app.handle().clone(), app.handle().clone());
            app.state::<Core>().serve(
                move |id, args| outside.state::<Core>().run(id, args),
                // 送れないのは、画面がまだ無いとき。画面は、開いたときに読む
                move |change| drop(screen.emit("changed", change)),
            );
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                handle.state::<Core>().renew_terminals();
                // 前の版のホストが動いている間などは、確かめられない
                while !handle.state::<Core>().close_orphans() {
                    std::thread::sleep(Duration::from_secs(60));
                }
            });
            Ok(())
        })
        // 画面が読み込み直される（表示のプロセスが落ちたとき）と、前の画面は外すと言わずに消える
        .on_page_load(|webview, page| {
            if page.event() == PageLoadEvent::Started
                && let Some(core) = webview.try_state::<Core>()
            {
                core.detach_all_terminals();
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::message_layers,
            commands::log_error,
            commands::load_config,
            commands::save_config,
            commands::open_config,
            commands::open_plugins,
            commands::run_command,
            commands::copy_text,
            commands::paste_clipboard,
            commands::board,
            commands::add_project,
            commands::move_project,
            commands::project_image,
            commands::add_task,
            commands::rename_task,
            commands::open_task,
            commands::remove_task,
            commands::remove_project,
            commands::layout,
            commands::add_group,
            commands::split_pane,
            commands::merge_group,
            commands::place_pane,
            commands::place_pane_beside,
            commands::move_pane,
            commands::detach_pane,
            commands::close_group,
            commands::close_pane,
            commands::focus_pane,
            commands::move_group,
            commands::equalize_panes,
            commands::resize_split,
            commands::running,
            commands::panes_busy,
            commands::pane_fronts,
            commands::statuses,
            commands::find_files,
            commands::open_link,
            commands::open_terminal,
            commands::detach_terminal,
            commands::terminal_drawn,
            commands::write_terminal,
            commands::resize_terminal,
            commands::replace_terminals,
        ])
        .run(tauri::generate_context!())
        .expect("failed to start the app");
}
