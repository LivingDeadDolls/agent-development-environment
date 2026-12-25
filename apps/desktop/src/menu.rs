//! macOS のメニューバー。Tauri の既定のメニューは英語の固定なので、文言の表から作る。

use std::sync::{Mutex, PoisonError};

use app_core::{Core, OPERATIONS, phrases};
use kernel::Message;
use message::Messages;
use objc2_foundation::{
    NSArgumentDomain, NSDictionary, NSLocale, NSMutableArray, NSMutableDictionary, NSNumber, NSString, NSUserDefaults,
    ns_string,
};
use tauri::{
    AppHandle, Emitter, Manager, Result, Wry,
    menu::{Menu, MenuItem, PredefinedMenuItem as Item, Submenu},
};

use crate::quit;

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

/// 「終了」。macOS が用意したものは、押したら必ず終わるので、確かめてから終わるものを作る。キー（⌘Q）は、変えられない（続けて 2 回にはできる。keys.rs）。
const QUIT: &str = "quit";
/// 「完全に終了…」。
pub const QUIT_ALL: &str = "quit-all";

/// 操作をする。メニューで選んだときも、キーを打ったときも、ここを通る。終了のほかは、画面がする。
pub fn act(app: &AppHandle, id: &str) {
    match id {
        QUIT => quit::app(app.clone()),
        QUIT_ALL => quit::all(app.clone()),
        // 送れないのは、画面がまだ無いとき
        _ => drop(app.emit("menu", id)),
    }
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
    // キーは、この後に付ける（keys.rs）
    let item = |id: &str| {
        let one = OPERATIONS.iter().find(|one| one.id == id).expect("no such operation");
        MenuItem::with_id(app, id, t((one.title)()), true, None::<&str>)
    };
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
                    &item("settings")?,
                    &item("welcome")?,
                    &line()?,
                    &Item::hide(app, Some(&t(phrases::menu_hide())))?,
                    &Item::hide_others(app, Some(&t(phrases::menu_hide_others())))?,
                    &Item::show_all(app, Some(&t(phrases::menu_show_all())))?,
                    &line()?,
                    &MenuItem::with_id(app, QUIT, t(phrases::menu_quit()), true, Some("Cmd+Q"))?,
                    &item(QUIT_ALL)?,
                ],
            )?,
            &Submenu::with_items(
                app,
                t(phrases::menu_file()),
                true,
                &[
                    &item("tab-new")?,
                    &item("task-new")?,
                    &line()?,
                    &item("project-add")?,
                    &item("project-clone")?,
                    &item("project-new")?,
                    &item("quick-edit")?,
                    &line()?,
                    &item("file-open")?,
                    &item("file-save")?,
                    &line()?,
                    &item("pane-close")?,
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
                    &item("find")?,
                    &item("panel-search")?,
                    &line()?,
                    &item("screen-clear")?,
                    &item("terminal-reset")?,
                ],
            )?,
            &Submenu::with_items(
                app,
                t(phrases::menu_pane()),
                true,
                &[
                    &item("palette")?,
                    &item("sidebar")?,
                    &item("projects-fold")?,
                    &line()?,
                    &item("text-bigger")?,
                    &item("text-smaller")?,
                    &item("text-reset")?,
                    &line()?,
                    &item("split-right")?,
                    &item("split-down")?,
                    &line()?,
                    &item("focus-left")?,
                    &item("focus-right")?,
                    &item("focus-up")?,
                    &item("focus-down")?,
                    &line()?,
                    &item("pane-zoom")?,
                    &item("pane-equalize")?,
                    &line()?,
                    &item("panel")?,
                    &item("panel-files")?,
                    &item("panel-outline")?,
                    &item("panel-changes")?,
                    &item("panel-ports")?,
                ],
            )?,
            &Submenu::with_items(
                app,
                t(phrases::menu_task()),
                true,
                &[
                    &item("task-rename")?,
                    &item("task-note")?,
                    &line()?,
                    &item("task-pin")?,
                    &item("task-archive")?,
                    &item("task-snooze")?,
                    &item("task-unread")?,
                    &line()?,
                    &item("task-up")?,
                    &item("task-down")?,
                    &item("task-reveal")?,
                    &line()?,
                    &item("task-stop")?,
                    &item("task-remove")?,
                ],
            )?,
            &Submenu::with_items(
                app,
                t(phrases::browser_title()),
                true,
                &[
                    &item("browser-new")?,
                    &item("browser-split")?,
                    &line()?,
                    &item("page-address")?,
                    &item("page-reload")?,
                    &item("page-back")?,
                    &item("page-forward")?,
                    &line()?,
                    &item("page-zoom-in")?,
                    &item("page-zoom-out")?,
                    &item("page-zoom-reset")?,
                    &line()?,
                    &item("page-history")?,
                    &item("page-pick")?,
                    &item("page-devtools")?,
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
                    &item("tab-next")?,
                    &item("tab-previous")?,
                    &Submenu::with_items(
                        app,
                        t(phrases::menu_tab_pick()),
                        true,
                        &[
                            &item("tab-1")?,
                            &item("tab-2")?,
                            &item("tab-3")?,
                            &item("tab-4")?,
                            &item("tab-5")?,
                            &item("tab-6")?,
                            &item("tab-7")?,
                            &item("tab-8")?,
                            &item("tab-last")?,
                        ],
                    )?,
                    &line()?,
                    &item("task-next")?,
                    &item("task-previous")?,
                    &item("task-back")?,
                    &item("task-forward")?,
                    &line()?,
                    &item("terminals")?,
                    &item("worktrees")?,
                ],
            )?,
        ],
    )
}
