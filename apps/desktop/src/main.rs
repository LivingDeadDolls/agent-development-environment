//! Tauri の窓口。組み立てと薄い中継だけを置く。

use std::{path::PathBuf, time::Duration};

mod clipboard;
mod commands;
mod drag;
mod glass;
mod keys;
mod menu;
mod pages;
mod quit;
mod update;
mod work;

use app_core::Core;
use clipboard::Dropped;
use keys::Keyboard;
use tauri::{
    AppHandle, Context, DragDropEvent, Emitter, Manager, RunEvent, WindowEvent, async_runtime::spawn_blocking,
    webview::PageLoadEvent,
};

/// 中のプログラムの状態を見て、知らせる。画面は、隠れている間は見ていないので、ここで続ける。
fn watch(app: AppHandle) {
    std::thread::spawn(move || {
        let mut badge = 0;
        loop {
            std::thread::sleep(Duration::from_secs(1));
            // 保存できないことは、次に指示を送ったときに、画面が知らせる
            let _ = app.state::<Core>().save_chats();
            let windows = app.webview_windows();
            let active = windows.values().any(|window| window.is_focused().unwrap_or(false));
            // 一覧を読めないことは、画面が知らせる
            let count = app.state::<Core>().watch(active, |notice| drop(app.emit("notice", notice))).unwrap_or(0);
            if std::mem::replace(&mut badge, count) != count {
                if count > 0 {
                    app.state::<Core>().allow_badge();
                }
                for window in windows.values() {
                    let _ = window.set_badge_count(i64::try_from(count).ok().filter(|count| *count > 0));
                }
            }
        }
    });
}

/// データを置くフォルダ。Tauri の `app_data_dir` と同じ所を、アプリを作る前に知るため。
fn data_folder(identifier: &str) -> PathBuf {
    let data = std::env::home_dir().expect("no home folder").join("Library/Application Support").join(identifier);
    // 開発用の起動（mise run start）は置き場所を分ける。作りかけの表の形が、普段使っている .app のデータに入らないように
    if cfg!(debug_assertions) { data.join("dev") } else { data }
}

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
    let context: Context = tauri::generate_context!();
    let data = data_folder(&context.config().identifier);
    let language = app_core::language(&data);
    menu::set_system_defaults(language);
    let mut builder = tauri::Builder::default().plugin(tauri_plugin_dialog::init());
    // 設定が無いのに入れると、起動に失敗する
    if update::possible(context.config()) {
        builder = builder.plugin(tauri_plugin_updater::Builder::new().build());
    }
    builder
        .manage(Keyboard::default())
        .manage(Dropped::default())
        .plugin(pages::listener())
        .register_asynchronous_uri_scheme_protocol(pages::SCHEME, |context, request, responder| {
            let app = context.app_handle().clone();
            // ファイルを読むのを待つ間、画面を止めない
            spawn_blocking(move || responder.respond(pages::answer(&app.state::<Core>(), request.uri())));
        })
        .register_asynchronous_uri_scheme_protocol(work::SCHEME, |context, request, responder| {
            let app = context.app_handle().clone();
            spawn_blocking(move || responder.respond(work::answer(&app.state::<Core>(), &request)));
        })
        .menu(move |app| menu::build(app, language))
        .on_menu_event(|app, event| menu::act(app, event.id().as_ref()))
        .setup(move |app| {
            app_core::init_log(&data);
            // 開発用の起動では、リポジトリのものを使う
            let bundled = if cfg!(debug_assertions) {
                std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins")
            } else {
                app.path().resource_dir()?.join("plugins")
            };
            app.manage(Core::open(&data, std::env::current_exe()?, bundled));
            keys::watch(app.handle());
            keys::set(app.handle(), &app.state::<Core>().load_config().config);
            let (outside, screen) = (app.handle().clone(), app.handle().clone());
            app.state::<Core>().serve(
                move |id, args| outside.state::<Core>().run_outside(id, args),
                // 送れないのは、画面がまだ無いとき。画面は、開いたときに読む
                move |change| drop(screen.emit("changed", change)),
            );
            let opening = app.handle().clone();
            app.state::<Core>().on_notice_opened(move |id| {
                // 送れないのは、画面がまだ無いとき
                let _ = opening.emit("notice-opened", ());
                // もう閉じたタブなら、アプリが前に出るだけ
                let _ = opening.state::<Core>().open_notice(&id);
            });
            if let Some(window) = app.get_webview_window("main") {
                let pages = app.handle().clone();
                // SAFETY: 窓に入っている、画面の WKWebView
                window.with_webview(move |screen| unsafe { pages.state::<Core>().attach_browser(screen.inner()) })?;
            }
            let pages = app.handle().clone();
            // 送れないのは、画面がまだ無いとき。画面は、開いたときに読む
            std::thread::spawn(move || pages.state::<Core>().serve_pages(|news| drop(pages.emit("page", news))));
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                handle.state::<Core>().renew_terminals();
                // 前の版のホストを入れ替えた後に、つなぐ
                watch(handle.clone());
                handle.state::<Core>().sweep_chat_records();
                // 前の版のホストが動いている間などは、確かめられない
                while !handle.state::<Core>().close_orphans() {
                    std::thread::sleep(Duration::from_secs(60));
                }
            });
            let looking = app.handle().clone();
            std::thread::spawn(move || looking.state::<Core>().look_for_programs(false));
            let tidying = app.handle().clone();
            std::thread::spawn(move || {
                loop {
                    // 開いたすぐ後は、ほかのことで忙しい
                    std::thread::sleep(Duration::from_secs(10 * 60));
                    tidying.state::<Core>().tidy_worktrees();
                    std::thread::sleep(Duration::from_secs(6 * 60 * 60));
                }
            });
            Ok(())
        })
        // 窓は 1 つなので、閉じるとアプリも終わる
        .on_window_event(|window, event| {
            let app = window.app_handle();
            // 画面が受け取ってから写すと、間に合わないことがある
            if let WindowEvent::DragDrop(DragDropEvent::Drop { paths, .. }) = event {
                app.state::<Dropped>().keep(&app.config().identifier, paths);
            }
            // 別のアプリで、エージェントを入れてきたかもしれない
            if let WindowEvent::Focused(true) = event {
                let app = app.clone();
                std::thread::spawn(move || app.state::<Core>().look_for_programs(false));
            }
            if let WindowEvent::CloseRequested { api, .. } = event
                && app.state::<Core>().working_chats() > 0
            {
                api.prevent_close();
                quit::app(app.clone());
            }
        })
        // 画面が読み込み直される（表示のプロセスが落ちたとき）と、前の画面は外すと言わずに消える
        .on_page_load(|webview, page| {
            if page.event() == PageLoadEvent::Started
                && let Some(core) = webview.try_state::<Core>()
            {
                core.detach_all_terminals();
                let keyboard = webview.state::<Keyboard>();
                keyboard.stop();
                keyboard.compose(false);
                core.leave_all_chats();
                core.place_pages(&[], &[], false);
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::messages,
            commands::log_error,
            commands::load_config,
            commands::change_config,
            commands::choose_background,
            commands::background,
            commands::open_config,
            commands::open_plugins,
            commands::shortcuts,
            commands::act,
            commands::next_keys,
            commands::stop_keys,
            commands::composing,
            commands::run_command,
            commands::allow_quick,
            commands::run_page_command,
            commands::copy_text,
            commands::paste_clipboard,
            commands::clipboard_files,
            commands::keep_files,
            commands::copy_file_items,
            commands::pasted_files,
            commands::drag_files,
            commands::board,
            commands::choose_folder,
            commands::add_folder,
            commands::find_repositories,
            commands::usual_place,
            commands::create_project,
            commands::clone_target,
            commands::clone_project,
            commands::cancel_clone,
            commands::move_project,
            commands::rename_project,
            commands::save_text,
            commands::relocate_project,
            commands::choose_project_icon,
            commands::reset_project_icon,
            commands::project_image,
            commands::can_have_worktrees,
            commands::project_branches,
            commands::add_task,
            commands::resume_task,
            commands::add_scratch_task,
            commands::promote_task,
            commands::move_out,
            commands::stop_moving,
            commands::rename_task,
            commands::change_tasks,
            commands::move_tasks,
            commands::stop_tasks,
            commands::group_project,
            commands::task_branches,
            commands::ports,
            commands::stop_port,
            commands::view,
            commands::save_view,
            commands::open_task,
            commands::remove_task,
            commands::made_worktree,
            commands::worktrees,
            commands::folder_size,
            commands::remove_worktree,
            commands::remove_project,
            commands::layout,
            commands::add_group,
            commands::split_pane,
            commands::merge_group,
            commands::place_pane,
            commands::place_pane_beside,
            commands::move_pane,
            commands::detach_pane,
            commands::close_pane,
            commands::focus_pane,
            commands::move_group,
            commands::equalize_panes,
            commands::resize_split,
            commands::panel,
            commands::set_panel,
            commands::work_folder,
            commands::list_files,
            commands::file_marks,
            commands::watch_files,
            commands::unwatch_files,
            commands::open_file,
            commands::reveal_file,
            commands::show_file,
            commands::keep_file,
            commands::read_file,
            commands::save_file,
            commands::create_file,
            commands::add_file,
            commands::rename_file,
            commands::shift_files,
            commands::copy_files,
            commands::trash_files,
            commands::undo_files,
            commands::file_symbols,
            commands::view_bytes,
            commands::convert_file,
            commands::page_online,
            commands::archive_entries,
            commands::tidy_file,
            commands::blame,
            commands::unlock_archive,
            commands::book_chapters,
            commands::database_tables,
            commands::database_rows,
            commands::long_lines,
            commands::copy_image,
            commands::copy_picture,
            commands::open_url,
            commands::find_names,
            commands::find_symbols,
            commands::close_names,
            commands::search_files,
            commands::stop_search,
            commands::draft_paths,
            commands::draft,
            commands::keep_draft,
            commands::unsaved,
            commands::set_pane_data,
            commands::changes,
            commands::changed_files,
            commands::patches,
            commands::change_text,
            commands::branches,
            commands::commits,
            commands::commit_message,
            commands::discarded,
            commands::change,
            commands::change_image,
            commands::conflicts,
            commands::write_message,
            commands::free_branch,
            commands::ask_agent,
            commands::stop_change,
            commands::show_changes,
            commands::history,
            commands::show_history,
            commands::fetch_behind,
            commands::committed_text,
            commands::review,
            commands::change_review,
            commands::note_places,
            commands::repositories_in,
            commands::choose_repository,
            commands::start_managing,
            commands::running,
            commands::panes_busy,
            commands::pane_fronts,
            commands::active,
            commands::tabs,
            commands::readings,
            commands::open_notice,
            commands::open_notice_settings,
            commands::open_access_settings,
            commands::wanted_project,
            commands::command_link,
            commands::set_command_link,
            commands::find_files,
            commands::open_link,
            commands::open_terminal,
            commands::detach_terminal,
            commands::terminal_drawn,
            commands::write_terminal,
            commands::resize_terminal,
            commands::place_pages,
            commands::focus_page,
            commands::page_tool,
            commands::shoot_page,
            commands::keep_picture,
            commands::page_frame,
            commands::link_preview,
            commands::keep_recording,
            commands::replace_terminals,
            commands::listen_chat,
            commands::leave_chat,
            commands::chat_items,
            commands::search_chat,
            commands::chat_detail,
            commands::sent_prompts,
            commands::keep_chat_draft,
            commands::send_chat_draft,
            commands::shelve_draft,
            commands::unshelve_draft,
            commands::send_to_many,
            commands::current_branch,
            commands::attach_files,
            commands::attach_image,
            commands::choose_attachments,
            commands::detach,
            commands::attached_image,
            commands::attached_text,
            commands::annotate,
            commands::attach_secret,
            commands::answer_secret,
            commands::wake_chat,
            commands::hold_waiting,
            commands::wait_for_quota,
            commands::plan_chat,
            commands::move_chat,
            commands::can_update,
            commands::check_update,
            commands::install_update,
            commands::cancel_update,
        ])
        .build(context)
        .expect("failed to start the app")
        .run(|app, event| {
            if let RunEvent::Exit = event {
                app.state::<Core>().stop_making();
                app.state::<Core>().quit_chats();
                update::reopen(app);
            }
        });
}
