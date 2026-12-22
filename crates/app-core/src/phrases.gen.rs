// messages/ja.ftl から `mise run gen` で作る。手で直さない
use kernel::Message;

pub fn app_name() -> Message {
    Message { key: "app-name".into(), args: [].into() }
}

pub fn home_empty() -> Message {
    Message { key: "home-empty".into(), args: [].into() }
}

pub fn menu_about() -> Message {
    Message { key: "menu-about".into(), args: [].into() }
}

pub fn menu_hide() -> Message {
    Message { key: "menu-hide".into(), args: [].into() }
}

pub fn menu_hide_others() -> Message {
    Message { key: "menu-hide-others".into(), args: [].into() }
}

pub fn menu_show_all() -> Message {
    Message { key: "menu-show-all".into(), args: [].into() }
}

pub fn menu_quit() -> Message {
    Message { key: "menu-quit".into(), args: [].into() }
}

pub fn menu_edit() -> Message {
    Message { key: "menu-edit".into(), args: [].into() }
}

pub fn menu_undo() -> Message {
    Message { key: "menu-undo".into(), args: [].into() }
}

pub fn menu_redo() -> Message {
    Message { key: "menu-redo".into(), args: [].into() }
}

pub fn menu_cut() -> Message {
    Message { key: "menu-cut".into(), args: [].into() }
}

pub fn menu_copy() -> Message {
    Message { key: "menu-copy".into(), args: [].into() }
}

pub fn menu_paste() -> Message {
    Message { key: "menu-paste".into(), args: [].into() }
}

pub fn menu_select_all() -> Message {
    Message { key: "menu-select-all".into(), args: [].into() }
}

pub fn menu_window() -> Message {
    Message { key: "menu-window".into(), args: [].into() }
}

pub fn menu_minimize() -> Message {
    Message { key: "menu-minimize".into(), args: [].into() }
}

pub fn menu_fullscreen() -> Message {
    Message { key: "menu-fullscreen".into(), args: [].into() }
}

pub fn menu_close_window() -> Message {
    Message { key: "menu-close-window".into(), args: [].into() }
}
