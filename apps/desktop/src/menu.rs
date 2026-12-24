//! macOS のメニューバー。Tauri の既定のメニューは英語の固定なので、文言の表から作る。

use app_core::phrases;
use kernel::Message;
use message::Messages;
use objc2_foundation::{NSDictionary, NSNumber, NSUserDefaults, ns_string};
use tauri::{
    AppHandle, Result, Runtime,
    menu::{Menu, MenuItem, PredefinedMenuItem as Item, Submenu},
};

/// 「完全に終了…」の番号。
pub const QUIT_ALL: &str = "quit-all";
/// 画面に渡す操作。名前は ui/src/ports/host.ts と同じ。
pub const FOR_SCREEN: &[&str] = &[
    SETTINGS,
    TAB_NEW,
    TAB_NEXT,
    TAB_PREVIOUS,
    PANE_CLOSE,
    FIND,
    SPLIT_RIGHT,
    SPLIT_DOWN,
    PANE_ZOOM,
    PANE_EQUALIZE,
    PANEL,
    PANEL_FILES,
    TERMINALS,
];
const SETTINGS: &str = "settings";
const TAB_NEW: &str = "tab-new";
const TAB_NEXT: &str = "tab-next";
const TAB_PREVIOUS: &str = "tab-previous";
const PANE_CLOSE: &str = "pane-close";
const FIND: &str = "find";
const SPLIT_RIGHT: &str = "split-right";
const SPLIT_DOWN: &str = "split-down";
const PANE_ZOOM: &str = "pane-zoom";
const PANE_EQUALIZE: &str = "pane-equalize";
const PANEL: &str = "panel";
const PANEL_FILES: &str = "panel-files";
const TERMINALS: &str = "terminals";

/// 「編集」に macOS が足す項目（作文ツール・自動入力・音声入力・絵文字と記号）を出さない。文字のキーを押し続けたら、
/// アクセント記号の一覧ではなく、続けて入力する（vim の j など）。メニューを作る前に呼ぶ。
/// 初めの 2 つのキーは Apple の文書に無い。macOS の更新で効かなくなっても、項目がまた出るだけ。
pub fn set_system_defaults() {
    let values = NSDictionary::from_slices(
        &[
            ns_string!("NSMenuDoesNotAutomaticallyInsertWritingToolsItems"),
            ns_string!("NSAutoFillSystemInsertMenuEnabled"),
            ns_string!("NSDisabledDictationMenuItem"),
            ns_string!("NSDisabledCharacterPaletteMenuItem"),
            ns_string!("ApplePressAndHoldEnabled"),
        ],
        &[true, false, true, true, false].map(NSNumber::new_bool).each_ref().map(|n| n.as_ref()),
    );
    // SAFETY: 値は、設定に入れてよい型（NSNumber）だけ
    unsafe { NSUserDefaults::standardUserDefaults().registerDefaults(&values) };
}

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
                    &MenuItem::with_id(app, SETTINGS, t(phrases::menu_settings()), true, Some("Cmd+,"))?,
                    &line()?,
                    &Item::hide(app, Some(&t(phrases::menu_hide())))?,
                    &Item::hide_others(app, Some(&t(phrases::menu_hide_others())))?,
                    &Item::show_all(app, Some(&t(phrases::menu_show_all())))?,
                    &line()?,
                    &Item::quit(app, Some(&t(phrases::menu_quit())))?,
                    &MenuItem::with_id(app, QUIT_ALL, t(phrases::menu_quit_all()), true, None::<&str>)?,
                ],
            )?,
            &Submenu::with_items(
                app,
                t(phrases::menu_file()),
                true,
                &[
                    &MenuItem::with_id(app, TAB_NEW, t(phrases::menu_tab_new()), true, Some("Cmd+T"))?,
                    &MenuItem::with_id(app, PANE_CLOSE, t(phrases::menu_pane_close()), true, Some("Cmd+W"))?,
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
                    &line()?,
                    &MenuItem::with_id(app, FIND, t(phrases::menu_find()), true, Some("Cmd+F"))?,
                ],
            )?,
            &Submenu::with_items(
                app,
                t(phrases::menu_pane()),
                true,
                &[
                    &MenuItem::with_id(app, SPLIT_RIGHT, t(phrases::menu_split_right()), true, Some("Cmd+D"))?,
                    &MenuItem::with_id(app, SPLIT_DOWN, t(phrases::menu_split_down()), true, Some("Cmd+Shift+D"))?,
                    &line()?,
                    &MenuItem::with_id(app, PANE_ZOOM, t(phrases::menu_pane_zoom()), true, Some("Cmd+Shift+Enter"))?,
                    &MenuItem::with_id(app, PANE_EQUALIZE, t(phrases::menu_pane_equalize()), true, None::<&str>)?,
                    &line()?,
                    &MenuItem::with_id(app, PANEL, t(phrases::menu_panel()), true, Some("Cmd+L"))?,
                    &MenuItem::with_id(app, PANEL_FILES, t(phrases::menu_panel_files()), true, Some("Cmd+Shift+E"))?,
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
                    &MenuItem::with_id(app, TAB_NEXT, t(phrases::menu_tab_next()), true, Some("Ctrl+Tab"))?,
                    &MenuItem::with_id(
                        app,
                        TAB_PREVIOUS,
                        t(phrases::menu_tab_previous()),
                        true,
                        Some("Ctrl+Shift+Tab"),
                    )?,
                    &line()?,
                    &MenuItem::with_id(app, TERMINALS, t(phrases::menu_terminals()), true, None::<&str>)?,
                ],
            )?,
        ],
    )
}
