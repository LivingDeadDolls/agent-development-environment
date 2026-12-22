//! macOS のメニューバー。Tauri の既定のメニューは英語の固定なので、文言の表から作る。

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
                t(Message::new("app-name")),
                true,
                &[
                    &Item::about(app, Some(&t(Message::new("menu-about"))), None)?,
                    &line()?,
                    &Item::hide(app, Some(&t(Message::new("menu-hide"))))?,
                    &Item::hide_others(app, Some(&t(Message::new("menu-hide-others"))))?,
                    &Item::show_all(app, Some(&t(Message::new("menu-show-all"))))?,
                    &line()?,
                    &Item::quit(app, Some(&t(Message::new("menu-quit"))))?,
                ],
            )?,
            &Submenu::with_items(
                app,
                t(Message::new("menu-edit")),
                true,
                &[
                    &Item::undo(app, Some(&t(Message::new("menu-undo"))))?,
                    &Item::redo(app, Some(&t(Message::new("menu-redo"))))?,
                    &line()?,
                    &Item::cut(app, Some(&t(Message::new("menu-cut"))))?,
                    &Item::copy(app, Some(&t(Message::new("menu-copy"))))?,
                    &Item::paste(app, Some(&t(Message::new("menu-paste"))))?,
                    &Item::select_all(app, Some(&t(Message::new("menu-select-all"))))?,
                ],
            )?,
            &Submenu::with_items(
                app,
                t(Message::new("menu-window")),
                true,
                &[
                    &Item::minimize(app, Some(&t(Message::new("menu-minimize"))))?,
                    &Item::fullscreen(app, Some(&t(Message::new("menu-fullscreen"))))?,
                    &line()?,
                    &Item::close_window(app, Some(&t(Message::new("menu-close-window"))))?,
                ],
            )?,
        ],
    )
}
