//! ショートカット。打たれたキーを、日本語入力・画面・メニューより先に見て、操作に付いているものなら、その操作をする。
//! メニューには、今のキーを見せるだけ。受け取るのを任せないのは、画面（WebKit）が ⌃⇥ などを自分で使い、ターミナルが ⌃ や ⌥ の付くキーを
//! 入力として受け取るため。JIS 配列の記号（⌘@ など）は、メニューに出しても当たらないことがある。

use std::{
    collections::HashMap,
    ffi::c_void,
    ptr::{NonNull, null_mut},
    sync::{
        Mutex, MutexGuard, PoisonError,
        mpsc::{Receiver, Sender, channel},
    },
    time::{Duration, Instant},
};

use app_core::{Core, Label, Shortcut};
use block2::RcBlock;
use config::Config;
use message::Messages;
use objc2::{MainThreadMarker, rc::Retained};
use objc2_app_kit::{NSApplication, NSEvent, NSEventMask, NSEventModifierFlags as Flags, NSMenu};
use objc2_foundation::NSString;
use shortcut::Keys;
use tauri::{AppHandle, Emitter, Manager};

use crate::menu;

/// 文字でないキーの名前と、メニューのキーに使う文字。
const NAMED: &[(&str, char)] = &[
    ("enter", '\r'),
    ("tab", '\t'),
    ("space", ' '),
    ("escape", '\u{1b}'),
    ("backspace", '\u{8}'),
    ("delete", '\u{7f}'),
    ("up", '\u{f700}'),
    ("down", '\u{f701}'),
    ("left", '\u{f702}'),
    ("right", '\u{f703}'),
    ("home", '\u{f729}'),
    ("end", '\u{f72b}'),
    ("pageup", '\u{f72c}'),
    ("pagedown", '\u{f72d}'),
];
/// F1 の文字。F2 からは、続きの番号。
const F1: u32 = 0xf704;
/// 英数・かなのキーの番号。文字は、空白として届く。
const EISU_KANA: [u16; 2] = [0x66, 0x68];
/// ⌘Q を続けて打ったとみなす間。画面の案内（QuitHint.svelte）も、この間だけ出す。
const QUIT_AGAIN: Duration = Duration::from_secs(2);

#[derive(Default)]
struct State {
    /// 今のキーと、メニューの言語
    now: (&'static str, Vec<Shortcut>),
    /// キー → 操作
    operations: HashMap<Keys, String>,
    /// 日本語などを変換している途中
    composing: bool,
    /// ⌘Q は、続けて 2 回で終わる（設定の `general.quit_twice`）
    quit_twice: bool,
    /// 1 回目の ⌘Q が打たれた時
    quitting: Option<Instant>,
    /// 次に打たれるキーを待っている所（設定で、新しいキーを打ってもらうとき）
    next: Option<Sender<String>>,
}

#[derive(Default)]
pub struct Keyboard(Mutex<State>);

impl Keyboard {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// 次に打たれるキーを 1 つ、操作にもターミナルにも渡さずに受け取る口。待つのは 1 か所だけで、前のものは終わる。
    pub fn next(&self) -> Receiver<String> {
        let (to, from) = channel();
        self.state().next = Some(to);
        from
    }

    /// 待つのをやめる。
    pub fn stop(&self) {
        self.state().next = None;
    }

    pub fn compose(&self, on: bool) {
        self.state().composing = on;
    }
}

/// 打たれたキーを見始める。起動のときに 1 回だけ、メインスレッドで呼ぶ。
pub fn watch(app: &AppHandle) {
    let app = app.clone();
    let look = RcBlock::new(move |event: NonNull<NSEvent>| {
        // SAFETY: AppKit が渡す、呼ばれている間は生きているもの
        if take(&app, unsafe { event.as_ref() }) { null_mut() } else { event.as_ptr() }
    });
    // SAFETY: 返すのは、受け取ったものか null だけ
    let watching = unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(NSEventMask::KeyDown, &look) };
    // アプリが終わるまで、外さない
    std::mem::forget(watching);
}

/// 今の設定のキーにする。設定を読んだときと、変えたときに、メニューの言語を合わせた後で呼ぶ。
pub fn set(app: &AppHandle, config: &Config) {
    let core = app.state::<Core>();
    let now = (core.language(), core.shortcuts(config));
    let keyboard = app.state::<Keyboard>();
    let mut state = keyboard.state();
    state.quit_twice = config.general.quit_twice;
    // 設定は、窓に戻るたびに読み直される
    if state.now == now {
        return;
    }
    let messages = Messages::new(&app_core::table(now.0));
    let mut shown = HashMap::new();
    state.operations.clear();
    for Shortcut { id, title, keys, .. } in &now.1 {
        if let Label::Phrase(title) = title {
            shown.insert(messages.format(title), keys.clone());
        }
        state.operations.extend(keys.clone().map(|keys| (keys, id.clone())));
    }
    state.now = now;
    drop(state);
    let show = move || {
        let main = MainThreadMarker::new().and_then(|main| NSApplication::sharedApplication(main).mainMenu());
        main.into_iter().for_each(|main| show(&main, &shown));
    };
    if let Err(e) = app.run_on_main_thread(show) {
        log::error!("could not show the shortcuts in the menu: {e}");
    }
}

/// メニューの項目（名前 → キー）に、キーを出す。Tauri の `set_accelerator` は、外すときに何もせず、JIS 配列の記号も受け取らない。
fn show(menu: &NSMenu, shown: &HashMap<String, Option<Keys>>) {
    for item in menu.itemArray() {
        if let Some(inner) = item.submenu() {
            show(&inner, shown);
        }
        if let Some(keys) = shown.get(&item.title().to_string()) {
            let (key, held) = keys.as_ref().map_or_else(|| (String::new(), Flags::empty()), equivalent);
            // キーボードの配列に合わせて、別のキーに変えられないように
            item.setAllowsAutomaticKeyEquivalentLocalization(false);
            item.setKeyEquivalent(&NSString::from_str(&key));
            item.setKeyEquivalentModifierMask(held);
        }
    }
}

/// メニューの項目に付ける文字と、修飾キー。
fn equivalent(keys: &Keys) -> (String, Flags) {
    let function = keys.key.strip_prefix('f').and_then(|number| number.parse::<u32>().ok());
    let function = function.and_then(|number| char::from_u32(F1 + number - 1));
    let named = NAMED.iter().find(|(name, _)| *name == keys.key).map(|(_, character)| *character);
    let held = [
        (keys.cmd, Flags::Command),
        (keys.ctrl, Flags::Control),
        (keys.alt, Flags::Option),
        (keys.shift, Flags::Shift),
    ];
    let held = held.into_iter().filter(|(on, _)| *on).fold(Flags::empty(), |all, (_, one)| all | one);
    (function.or(named).map_or_else(|| keys.key.clone(), String::from), held)
}

/// 押し続けても、1 回だけする操作。プラグインのエージェントや、終了の確認が、いくつも開く。探す画面は、開いてすぐ閉じる。
/// 番号のタブは、探す画面で行を選ぶのにも使うので、続きが、閉じた後のタブに届く。
fn once(id: &str) -> bool {
    let numbered = id.strip_prefix("tab-").is_some_and(|rest| rest.parse::<u8>().is_ok());
    numbered || id.contains('.') || [menu::QUIT_ALL, "palette"].contains(&id)
}

/// 打たれたキーを使ったら true。続きには渡さない。
fn take(app: &AppHandle, event: &NSEvent) -> bool {
    // フォルダを選ぶ画面など、ほかの窓に打ったものは、そちらのもの
    let own = app.get_webview_window("main").and_then(|window| window.ns_window().ok());
    let at = MainThreadMarker::new().and_then(|main| event.window(main));
    if own.is_none() || at.map(|at| Retained::as_ptr(&at).cast_mut().cast::<c_void>()) != own {
        return false;
    }
    let first = |text: Option<Retained<NSString>>| text.and_then(|text| text.to_string().chars().next());
    let held = event.modifierFlags();
    // ⌘ を付けて打つと別の文字になる配列（キリル文字など）では、そちらを使う
    let plain = first(event.charactersByApplyingModifiers(held & Flags::Command));
    let Some([keys, other]) = read(event.keyCode(), held, first(event.charactersIgnoringModifiers()), plain) else {
        return false;
    };
    let keyboard = app.state::<Keyboard>();
    let mut state = keyboard.state();
    // 押し続けている間の繰り返し
    let again = event.isARepeat();
    if state.next.is_some() {
        // 行を選ぶのに押した Enter などの、繰り返しは数えない
        if let Some(next) = state.next.take_if(|_| !again) {
            // 送れないのは、画面が読み込み直されたとき
            let _ = next.send(keys.to_string());
        }
        return true;
    }
    // 変換の途中の、⌘ の付かないキー（⌃⇧K でカタカナにするなど）は、日本語入力のもの。⌃⇥ は使われず、画面に渡すと消える
    if state.composing && !keys.cmd && keys.key != "tab" {
        return false;
    }
    // 「+」は、⇧ を押して打つ配列が多い（英語は =、JIS は ;）。⇧ を忘れても、⌘+ とみなす
    let plus = (first(event.charactersByApplyingModifiers(Flags::Shift)) == Some('+'))
        .then(|| Keys { key: "+".into(), ..keys.clone() });
    if state.quit_twice && keys.to_string() == "cmd+q" {
        // 押し続けている間の繰り返しは、2 回目に数えない
        let second = !again && state.quitting.replace(Instant::now()).is_some_and(|at| at.elapsed() < QUIT_AGAIN);
        drop(state);
        if !second && !again {
            // 送れないのは、画面がまだ無いとき
            let _ = app.emit("menu", "quit-again");
        }
        // 2 回目は、メニューの ⌘Q に任せる
        return !second;
    }
    let typed = [Some(keys), Some(other), plus];
    let Some(id) = typed.iter().flatten().find_map(|keys| state.operations.get(keys)).cloned() else { return false };
    drop(state);
    if !(again && once(&id)) {
        menu::act(app, &id);
    }
    true
}

/// 打たれたキー。⇧ で別の記号になるものは、設定に 2 通りに書ける（JIS 配列の ⇧⌘; は、`cmd+shift+;` か `cmd++`）。
/// `typed` は、⇧ だけを効かせた文字。`plain` は、⇧ も効かせない文字。文字の無いものと、英数・かなは None。
fn read(code: u16, held: Flags, typed: Option<char>, plain: Option<char>) -> Option<[Keys; 2]> {
    if EISU_KANA.contains(&code) {
        return None;
    }
    let typed = typed?;
    // 打ったときに届く文字は、メニューのキーに使う文字と少し違う（テンキーの Enter、⇧⇥、⌫、⌦）
    let special = match typed {
        '\u{3}' => '\r',
        '\u{19}' => '\t',
        '\u{7f}' => '\u{8}',
        '\u{f728}' => '\u{7f}',
        other => other,
    };
    let function = u32::from(special).checked_sub(F1).filter(|i| *i < 20).map(|i| format!("f{}", i + 1));
    let named = NAMED.iter().find(|(_, character)| *character == special).map(|(name, _)| (*name).to_owned());
    let named = function.or(named);
    let shift = held.contains(Flags::Shift);
    let keys = |shift: bool, key: String| Keys {
        cmd: held.contains(Flags::Command),
        ctrl: held.contains(Flags::Control),
        alt: held.contains(Flags::Option),
        shift,
        key,
    };
    let character = |c: char| (!c.is_control()).then(|| c.to_lowercase().to_string());
    let first = keys(shift, named.clone().or_else(|| character(plain?))?);
    // 英字は、⇧ が付くかで別のキー（⇧⌘W で、⌘W の操作をしない）
    let other = character(typed).filter(|typed| shift && named.is_none() && *typed != first.key);
    let second = other.map_or_else(|| first.clone(), |key| keys(false, key));
    Some([first, second])
}

#[cfg(test)]
mod tests {
    use super::*;

    const C: Flags = Flags::Command;
    const S: Flags = Flags::Shift;
    const O: Flags = Flags::Option;
    const K: Flags = Flags::Control;

    /// 文字は、ABC 配列の英語と JIS のキーボードで打ったときに、実際に届くもの。
    #[test]
    fn a_typed_key_is_read_by_its_letter_whatever_the_keyboard_is() {
        let read = |code, held, typed: &str, plain: &str| {
            let first = |text: &str| text.chars().next();
            super::read(code, held, first(typed), first(plain)).map(|both| both.map(|keys| keys.to_string()))
        };
        for (code, held, typed, plain, expected) in [
            (0x11, C, "t", "t", ["cmd+t"; 2]),
            (0x11, C | O, "t", "t", ["cmd+alt+t"; 2]),
            (0x0d, C | S, "W", "w", ["cmd+shift+w"; 2]),
            // ⇧ が付いても同じ文字（JIS の _）と、⇧ と一緒に打つ数字（フランス語の配列の 1）
            (0x5e, C | S, "_", "_", ["cmd+shift+_"; 2]),
            (0x12, C | S, "1", "&", ["cmd+shift+&", "cmd+1"]),
            // Caps Lock
            (0x11, C | Flags::CapsLock, "T", "t", ["cmd+t"; 2]),
            // 英語の [ と、JIS の [・@・;・¥
            (0x21, C, "[", "[", ["cmd+["; 2]),
            (0x1e, C, "[", "[", ["cmd+["; 2]),
            (0x21, C, "@", "@", ["cmd+@"; 2]),
            (0x29, C | S, "+", ";", ["cmd+shift+;", "cmd++"]),
            (0x18, C | S, "+", "=", ["cmd+shift+=", "cmd++"]),
            (0x5d, C, "¥", "¥", ["cmd+¥"; 2]),
            // 文字でないキー。plain には、意味の無い文字が届く
            (0x30, K, "\t", "\t", ["ctrl+tab"; 2]),
            (0x30, K | S, "\u{19}", "\t", ["ctrl+shift+tab"; 2]),
            (0x24, C | S, "\r", "\r", ["cmd+shift+enter"; 2]),
            (0x4c, C | S | Flags::NumericPad, "\u{3}", "\u{3}", ["cmd+shift+enter"; 2]),
            (0x7b, C | O | Flags::Function, "\u{f702}", "\u{1c}", ["cmd+alt+left"; 2]),
            (0x60, C | Flags::Function, "\u{f708}", "\u{10}", ["cmd+f5"; 2]),
            (0x33, C, "\u{7f}", "\u{8}", ["cmd+backspace"; 2]),
            (0x75, C | Flags::Function, "\u{f728}", "\u{7f}", ["cmd+delete"; 2]),
            (0x31, K | S, " ", " ", ["ctrl+shift+space"; 2]),
        ] {
            assert_eq!(read(code, held, typed, plain), Some(expected.map(str::to_owned)), "{expected:?}");
        }
        // 英数・かな、文字の無いもの（アクセントのキーなど）、音量など
        for (code, typed, plain) in [(0x66, " ", " "), (0x68, " ", " "), (0x21, "", ""), (0x48, "\u{1f}", "\u{1f}")] {
            assert_eq!(read(code, C, typed, plain), None, "{code:#x}");
        }
    }

    #[test]
    fn a_key_is_shown_in_the_menu_as_appkit_writes_it() {
        for (keys, key, held) in [
            ("cmd+shift+d", "d", C | S),
            ("cmd+@", "@", C),
            ("ctrl+shift+tab", "\t", K | S),
            ("cmd+alt+left", "\u{f702}", C | O),
            ("cmd+f1", "\u{f704}", C),
            ("cmd+f", "f", C),
            ("cmd+backspace", "\u{8}", C),
        ] {
            assert_eq!(equivalent(&keys.parse().unwrap()), (key.into(), held), "{keys}");
        }
        for (name, _) in NAMED {
            assert!(name.parse::<Keys>().is_ok(), "{name}");
        }
    }
}
