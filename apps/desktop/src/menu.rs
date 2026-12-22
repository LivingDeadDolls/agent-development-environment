//! macOS のメニューバー。Tauri の既定のメニューは英語の固定なので、文言の表から作る。

use app_core::phrases;
use kernel::Message;
use message::Messages;
use tauri::{
    AppHandle, Result, Runtime,
    menu::{Menu, PredefinedMenuItem as Item, Submenu},
};

pub fn build<R: Runtime>(app: &AppHandle<R>, messages: &Messages) -> Result<Menu<R>> {
    let t = |message: Message| messages.format(&message);
    let line = || Item::separator(app);
    Menu::with_items(
        app,
        &[
            &Submenu::with_items(
                app,
                t(phrases::app_name()),
                true,
                &[
                    &Item::about(app, Some(&t(phrases::menu_about())), None)?,
                    &line()?,
                    &Item::hide(app, Some(&t(phrases::menu_hide())))?,
                    &Item::hide_others(app, Some(&t(phrases::menu_hide_others())))?,
                    &Item::show_all(app, Some(&t(phrases::menu_show_all())))?,
                    &line()?,
                    &Item::quit(app, Some(&t(phrases::menu_quit())))?,
                ],
            )?,
            &Submenu::with_items(
                app,
                t(phrases::menu_edit()),
                true,
                &[
                    &Item::undo(app, Some(&t(phrases::menu_undo())))?,
                    &Item::redo(app, Some(&t(phrases::menu_redo())))?,
                    &line()?,
                    &Item::cut(app, Some(&t(phrases::menu_cut())))?,
                    &Item::copy(app, Some(&t(phrases::menu_copy())))?,
                    &Item::paste(app, Some(&t(phrases::menu_paste())))?,
                    &Item::select_all(app, Some(&t(phrases::menu_select_all())))?,
                ],
            )?,
            &Submenu::with_items(
                app,
                t(phrases::menu_window()),
                true,
                &[
                    &Item::minimize(app, Some(&t(phrases::menu_minimize())))?,
                    &Item::fullscreen(app, Some(&t(phrases::menu_fullscreen())))?,
                    &line()?,
                    &Item::close_window(app, Some(&t(phrases::menu_close_window())))?,
                ],
            )?,
        ],
    )
}
