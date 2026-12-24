//! macOS のメニューバー。Tauri の既定のメニューは英語の固定なので、文言の表から作る。

use std::sync::{Mutex, PoisonError};

use app_core::{Core, phrases};
use kernel::Message;
use message::Messages;
use objc2_foundation::{
    NSArgumentDomain, NSDictionary, NSLocale, NSMutableArray, NSMutableDictionary, NSNumber, NSString, NSUserDefaults,
    ns_string,
};
use tauri::{
    AppHandle, Manager, Result, Wry,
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
    TERMINALS,
    SIDEBAR,
    TASK_RENAME,
    TASK_PIN,
    TASK_ARCHIVE,
    TASK_SNOOZE,
    TASK_UNREAD,
    TASK_NOTE,
    TASK_STOP,
    TASK_UP,
    TASK_DOWN,
    TASK_BACK,
    TASK_FORWARD,
    TASK_REVEAL,
    PROJECTS_FOLD,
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
const TERMINALS: &str = "terminals";
const SIDEBAR: &str = "sidebar";
const TASK_RENAME: &str = "task-rename";
const TASK_PIN: &str = "task-pin";
const TASK_ARCHIVE: &str = "task-archive";
const TASK_SNOOZE: &str = "task-snooze";
const TASK_UNREAD: &str = "task-unread";
const TASK_NOTE: &str = "task-note";
const TASK_STOP: &str = "task-stop";
const TASK_UP: &str = "task-up";
const TASK_DOWN: &str = "task-down";
const TASK_BACK: &str = "task-back";
const TASK_FORWARD: &str = "task-forward";
const TASK_REVEAL: &str = "task-reveal";
const PROJECTS_FOLD: &str = "projects-fold";

/// 「編集」に macOS が足す項目（作文ツール・自動入力・音声入力・絵文字と記号）を出さない。文字のキーを押し続けたら、
/// アクセント記号の一覧ではなく、続けて入力する（vim の j など）。メニューを作る前に呼ぶ。
/// 初めの 2 つのキーは Apple の文書に無い。macOS の更新で効かなくなっても、項目がまた出るだけ。
/// macOS が出すもの（ファイルを選ぶ画面など）の言語は、`language` にする。こちらは、アプリを作った後では変えられない。
pub fn set_system_defaults(language: &str) {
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
    let defaults = NSUserDefaults::standardUserDefaults();
    // SAFETY: 値は、設定に入れてよい型（NSNumber）だけ
    unsafe { defaults.registerDefaults(&values) };
    // 起動の引数（-AppleLanguages）で渡したのと同じにする。どこにも保存しない（利用者が「システム設定」でこのアプリに選んだ言語を、消さないように）
    // SAFETY: Foundation が持つ、変わらない文字列
    let domain = unsafe { NSArgumentDomain };
    let arguments = NSMutableDictionary::dictionaryWithDictionary(&defaults.volatileDomainForName(domain));
    // 利用者の言語も残す。無いと、英語を選んだ画面で、日本語の漢字が中国語の字形になる
    let languages = NSMutableArray::arrayWithArray(&NSLocale::preferredLanguages());
    languages.insert(0, &NSString::from_str(language));
    arguments.insert(ns_string!("AppleLanguages"), &languages);
    // 先に消さないと、断られる
    defaults.removeVolatileDomainForName(domain);
    // SAFETY: 値は、設定に入れてよい型（文字の並び）だけ
    unsafe { defaults.setVolatileDomain_forName(&arguments, domain) };
}

/// 今のメニューの言語。
static SHOWN: Mutex<&str> = Mutex::new("");

/// メニューを、今の設定の言語にする。同じ言語なら、作り直さない（設定は、窓に戻るたびに読み直される）。
pub fn translate(app: &AppHandle) -> Result<()> {
    let language = app.state::<Core>().language();
    if *SHOWN.lock().unwrap_or_else(PoisonError::into_inner) != language {
        app.set_menu(build(app, language)?)?;
    }
    Ok(())
}

pub fn build(app: &AppHandle, language: &'static str) -> Result<Menu<Wry>> {
    *SHOWN.lock().unwrap_or_else(PoisonError::into_inner) = language;
    let messages = Messages::new(&app_core::table(language));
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
                    &MenuItem::with_id(app, SIDEBAR, t(phrases::menu_sidebar()), true, Some("Cmd+B"))?,
                    &MenuItem::with_id(app, PROJECTS_FOLD, t(phrases::menu_projects_fold()), true, Some("Alt+Cmd+P"))?,
                    &line()?,
                    &MenuItem::with_id(app, SPLIT_RIGHT, t(phrases::menu_split_right()), true, Some("Cmd+D"))?,
                    &MenuItem::with_id(app, SPLIT_DOWN, t(phrases::menu_split_down()), true, Some("Cmd+Shift+D"))?,
                    &line()?,
                    &MenuItem::with_id(app, PANE_ZOOM, t(phrases::menu_pane_zoom()), true, Some("Cmd+Shift+Enter"))?,
                    &MenuItem::with_id(app, PANE_EQUALIZE, t(phrases::menu_pane_equalize()), true, None::<&str>)?,
                ],
            )?,
            &Submenu::with_items(
                app,
                t(phrases::menu_task()),
                true,
                &[
                    &MenuItem::with_id(app, TASK_RENAME, t(phrases::menu_task_rename()), true, None::<&str>)?,
                    &MenuItem::with_id(app, TASK_NOTE, t(phrases::menu_task_note()), true, None::<&str>)?,
                    &line()?,
                    &MenuItem::with_id(app, TASK_PIN, t(phrases::menu_task_pin()), true, None::<&str>)?,
                    &MenuItem::with_id(app, TASK_ARCHIVE, t(phrases::menu_task_archive()), true, None::<&str>)?,
                    &MenuItem::with_id(app, TASK_SNOOZE, t(phrases::menu_task_snooze()), true, None::<&str>)?,
                    &MenuItem::with_id(app, TASK_UNREAD, t(phrases::menu_task_unread()), true, None::<&str>)?,
                    &line()?,
                    &MenuItem::with_id(app, TASK_UP, t(phrases::menu_task_up()), true, None::<&str>)?,
                    &MenuItem::with_id(app, TASK_DOWN, t(phrases::menu_task_down()), true, None::<&str>)?,
                    &line()?,
                    &MenuItem::with_id(app, TASK_BACK, t(phrases::menu_task_back()), true, Some("Cmd+["))?,
                    &MenuItem::with_id(app, TASK_FORWARD, t(phrases::menu_task_forward()), true, Some("Cmd+]"))?,
                    &MenuItem::with_id(app, TASK_REVEAL, t(phrases::menu_task_reveal()), true, None::<&str>)?,
                    &line()?,
                    &MenuItem::with_id(app, TASK_STOP, t(phrases::menu_task_stop()), true, None::<&str>)?,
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
