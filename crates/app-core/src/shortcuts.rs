//! キーを付けられる操作の表と、今のキー。

use config::Config;
use kernel::{Arg, Message};
use plugin::{Manifest, Text};
use serde::{Serialize, Serializer};
use shortcut::{Assigned, Keys};

use crate::{Core, errors::shortcut_error, phrases};

/// メニューにある操作 1 つ。
pub struct Operation {
    /// 設定では `shortcuts.<id>`
    pub id: &'static str,
    /// 標準のキー。無ければ空
    pub keys: &'static str,
    /// 出すメニュー
    menu: fn() -> Message,
    pub title: fn() -> Message,
}

const fn one(id: &'static str, keys: &'static str, menu: fn() -> Message, title: fn() -> Message) -> Operation {
    Operation { id, keys, menu, title }
}

/// メニューにある操作の全部。設定にも、この順に並ぶ。足すときは、並べる所（apps/desktop/src/menu.rs）と、
/// 画面が受け取る所（ui/src/ports/host.ts の MenuCommand）にも足す。
/// ターミナルの操作の標準のキーは、macOS のターミナルのアプリ（Terminal・iTerm2・Ghostty・Warp など）でそろっているものだけに付ける。
#[rustfmt::skip]
pub const OPERATIONS: &[Operation] = &[
    one("settings", "cmd+,", phrases::app_name, phrases::menu_settings),
    one("welcome", "", phrases::app_name, phrases::menu_welcome),
    one("quit-all", "", phrases::app_name, phrases::menu_quit_all),
    one("tab-new", "cmd+t", phrases::menu_file, phrases::menu_tab_new),
    one("task-new", "", phrases::menu_file, phrases::menu_task_new),
    one("project-add", "", phrases::menu_file, phrases::menu_project_add),
    one("project-clone", "", phrases::menu_file, phrases::menu_project_clone),
    one("project-new", "", phrases::menu_file, phrases::menu_project_new),
    one("quick-edit", "", phrases::menu_file, phrases::menu_quick_edit),
    one("pane-close", "cmd+w", phrases::menu_file, phrases::menu_pane_close),
    one("file-open", "cmd+p", phrases::menu_file, phrases::menu_file_open),
    one("file-save", "cmd+s", phrases::menu_file, phrases::menu_file_save),
    one("find", "cmd+f", phrases::menu_edit, phrases::menu_find),
    one("panel-search", "cmd+shift+f", phrases::menu_edit, phrases::menu_panel_search),
    one("screen-clear", "", phrases::menu_edit, phrases::menu_screen_clear),
    one("terminal-reset", "", phrases::menu_edit, phrases::menu_terminal_reset),
    one("palette", "cmd+k", phrases::menu_pane, phrases::menu_palette),
    one("text-bigger", "cmd++", phrases::menu_pane, phrases::menu_text_bigger),
    one("text-smaller", "cmd+-", phrases::menu_pane, phrases::menu_text_smaller),
    one("text-reset", "cmd+0", phrases::menu_pane, phrases::menu_text_reset),
    one("sidebar", "cmd+b", phrases::menu_pane, phrases::menu_sidebar),
    one("projects-fold", "cmd+alt+p", phrases::menu_pane, phrases::menu_projects_fold),
    one("split-right", "cmd+d", phrases::menu_pane, phrases::menu_split_right),
    one("split-down", "cmd+shift+d", phrases::menu_pane, phrases::menu_split_down),
    one("focus-left", "cmd+alt+left", phrases::menu_pane, phrases::menu_focus_left),
    one("focus-right", "cmd+alt+right", phrases::menu_pane, phrases::menu_focus_right),
    one("focus-up", "cmd+alt+up", phrases::menu_pane, phrases::menu_focus_up),
    one("focus-down", "cmd+alt+down", phrases::menu_pane, phrases::menu_focus_down),
    one("pane-zoom", "cmd+shift+enter", phrases::menu_pane, phrases::menu_pane_zoom),
    one("pane-equalize", "", phrases::menu_pane, phrases::menu_pane_equalize),
    one("panel", "cmd+l", phrases::menu_pane, phrases::menu_panel),
    one("panel-files", "cmd+shift+e", phrases::menu_pane, phrases::menu_panel_files),
    one("panel-outline", "cmd+shift+o", phrases::menu_pane, phrases::menu_panel_outline),
    one("panel-changes", "cmd+shift+g", phrases::menu_pane, phrases::menu_panel_changes),
    one("panel-ports", "", phrases::menu_pane, phrases::menu_panel_ports),
    one("task-rename", "", phrases::menu_task, phrases::menu_task_rename),
    one("task-note", "", phrases::menu_task, phrases::menu_task_note),
    one("task-pin", "", phrases::menu_task, phrases::menu_task_pin),
    one("task-archive", "", phrases::menu_task, phrases::menu_task_archive),
    one("task-snooze", "", phrases::menu_task, phrases::menu_task_snooze),
    one("task-unread", "", phrases::menu_task, phrases::menu_task_unread),
    one("task-up", "", phrases::menu_task, phrases::menu_task_up),
    one("task-down", "", phrases::menu_task, phrases::menu_task_down),
    one("task-reveal", "", phrases::menu_task, phrases::menu_task_reveal),
    one("task-stop", "", phrases::menu_task, phrases::menu_task_stop),
    one("task-remove", "", phrases::menu_task, phrases::menu_task_remove),
    one("browser-new", "cmd+shift+b", phrases::browser_title, phrases::menu_browser_new),
    one("browser-split", "cmd+alt+b", phrases::browser_title, phrases::menu_browser_split),
    one("page-address", "cmd+shift+l", phrases::browser_title, phrases::menu_page_address),
    one("page-reload", "cmd+r", phrases::browser_title, phrases::browser_reload),
    one("page-back", "cmd+[", phrases::browser_title, phrases::browser_back),
    one("page-forward", "cmd+]", phrases::browser_title, phrases::browser_forward),
    one("page-pick", "cmd+shift+c", phrases::browser_title, phrases::page_pick),
    one("page-zoom-in", "cmd+=", phrases::browser_title, phrases::page_zoom_in),
    one("page-zoom-out", "cmd+-", phrases::browser_title, phrases::page_zoom_out),
    one("page-zoom-reset", "cmd+0", phrases::browser_title, phrases::page_zoom_reset),
    one("page-history", "cmd+y", phrases::browser_title, phrases::history_open),
    one("page-devtools", "cmd+alt+i", phrases::browser_title, phrases::page_devtools),
    one("tab-next", "ctrl+tab", phrases::menu_window, phrases::menu_tab_next),
    one("tab-previous", "ctrl+shift+tab", phrases::menu_window, phrases::menu_tab_previous),
    one("tab-1", "cmd+1", phrases::menu_window, || phrases::menu_tab_number(Arg::Number(1))),
    one("tab-2", "cmd+2", phrases::menu_window, || phrases::menu_tab_number(Arg::Number(2))),
    one("tab-3", "cmd+3", phrases::menu_window, || phrases::menu_tab_number(Arg::Number(3))),
    one("tab-4", "cmd+4", phrases::menu_window, || phrases::menu_tab_number(Arg::Number(4))),
    one("tab-5", "cmd+5", phrases::menu_window, || phrases::menu_tab_number(Arg::Number(5))),
    one("tab-6", "cmd+6", phrases::menu_window, || phrases::menu_tab_number(Arg::Number(6))),
    one("tab-7", "cmd+7", phrases::menu_window, || phrases::menu_tab_number(Arg::Number(7))),
    one("tab-8", "cmd+8", phrases::menu_window, || phrases::menu_tab_number(Arg::Number(8))),
    one("tab-last", "cmd+9", phrases::menu_window, phrases::menu_tab_last),
    one("task-next", "", phrases::menu_window, phrases::menu_task_next),
    one("task-previous", "", phrases::menu_window, phrases::menu_task_previous),
    one("task-back", "cmd+alt+[", phrases::menu_window, phrases::menu_task_back),
    one("task-forward", "cmd+alt+]", phrases::menu_window, phrases::menu_task_forward),
    one("terminals", "", phrases::menu_window, phrases::menu_terminals),
    one("worktrees", "", phrases::menu_window, phrases::menu_worktrees),
];

/// 画面に出す名前。
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Label {
    Phrase(Message),
    /// プラグインの宣言に書いてあるものと、よく使うコマンドの名前
    Text(String),
}

/// 操作 1 つと、今のキー。
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Shortcut {
    /// 標準の操作の名前か、`<プラグイン>.<コマンド>` か、`quick.<よく使うコマンド>`。設定では `shortcuts.<id>`
    pub id: String,
    /// 見出し（メニューか、プラグインの名前）
    pub group: Label,
    pub title: Label,
    /// 画面には、⇧⌘D のような形で渡す
    #[serde(serialize_with = "symbols")]
    pub keys: Option<Keys>,
    /// 設定に書いてある（標準に戻せる）
    pub changed: bool,
    /// 書いてあるもの（無ければ、標準のもの）を使えない理由
    pub problem: Option<Message>,
}

fn symbols<S: Serializer>(keys: &Option<Keys>, to: S) -> Result<S::Ok, S::Error> {
    keys.as_ref().map(Keys::symbols).serialize(to)
}

/// 標準のキー。無ければ空。
pub(crate) fn usual(id: &str) -> &'static str {
    OPERATIONS.iter().find(|one| one.id == id).map_or("", |one| one.keys)
}

impl Core {
    /// キーを付けられる操作の全部。プラグインのコマンドは、有効なもののうち、画面のメニューに出るもの。
    /// よく使うコマンド（`quick.<名前>`）は、設定に登録したもの。
    pub fn shortcuts(&self, config: &Config) -> Vec<Shortcut> {
        let standard = OPERATIONS.iter().map(|one| {
            let [group, title] = [one.menu, one.title].map(|phrase| Label::Phrase(phrase()));
            (one.id.to_owned(), group, title)
        });
        let language = self.language();
        let text = |text: &Text| Label::Text(text.of(language).into());
        let on = self.installed().into_iter().filter(|plugin| config.plugins.enabled.contains(&plugin.id));
        let own = on.filter_map(|plugin| plugin.manifest.ok()).flat_map(|Manifest { id, name, commands, .. }| {
            // 選んでから動かすもの（choices）は、キーだけでは動かせない
            let shown = commands.into_iter().filter(|command| command.menu.is_some() && command.choices.is_none());
            shown.map(move |c| (format!("{id}.{}", c.id), text(&name), text(&c.title)))
        });
        let quick =
            |name: &String| (format!("quick.{name}"), Label::Phrase(phrases::quick_title()), Label::Text(name.clone()));
        let quicks = config.quick_names().into_iter().map(quick);
        let all: Vec<_> = standard.chain(own).chain(quicks).collect();
        let named: Vec<_> = all.iter().map(|(id, ..)| (id.as_str(), usual(id))).collect();
        let assigned = shortcut::assign(&named, |id| config.shortcut(id));
        let whole = all.into_iter().zip(assigned).map(|((id, group, title), Assigned { keys, refused })| {
            let changed = config.shortcut(&id).is_some();
            Shortcut { id, group, title, keys, changed, problem: refused.map(shortcut_error) }
        });
        whole.collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_operation_has_its_own_name_and_a_key_that_can_be_used() {
        let named: Vec<_> = OPERATIONS.iter().map(|one| (one.id, one.keys)).collect();
        for ((id, keys), assigned) in named.iter().zip(shortcut::assign(&named, |_| None)) {
            assert_eq!(assigned.refused, None, "{id}");
            assert_eq!(assigned.keys.map(|keys| keys.to_string()).unwrap_or_default(), *keys, "{id}");
            assert_eq!(named.iter().filter(|(other, _)| other == id).count(), 1, "{id}");
        }
    }
}
