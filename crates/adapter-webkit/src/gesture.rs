//! マウスとキーボードの代わり。ページの WKWebView に、じかに出来事を渡す。窓を通さないので、本物のポインターも、
//! 使っている所のキーボードも動かない。ページから見ると、本物と同じ（`isTrusted` が true で、押したことで開くものも開く）。

use std::{
    sync::mpsc::Sender,
    time::{Duration, Instant},
};

use browser::{Gesture, Miss, News, PageId};
use objc2::{msg_send, rc::Retained, runtime::AnyObject, sel};
use objc2_app_kit::{NSEvent, NSEventModifierFlags as Flags, NSEventType as Kind};
use objc2_foundation::{NSNotFound, NSObjectProtocol, NSPoint, NSProcessInfo, NSRange, NSString};
use serde_json::{Value, json};

use crate::{
    stage::Stage,
    tools::{ask, wait},
    view::PageView,
};

/// キーがページに届くのを待つ、いちばん長い時間。
const LATE: Duration = Duration::from_millis(700);
/// 文字でないキーの名前・届く文字・キーの番号（ANSI 配列。`HIToolbox/Events.h` の kVK_）。
const NAMED: &[(&str, char, u16)] = &[
    ("enter", '\r', 0x24),
    ("tab", '\t', 0x30),
    ("space", ' ', 0x31),
    ("backspace", '\u{7f}', 0x33),
    ("escape", '\u{1b}', 0x35),
    ("delete", '\u{f728}', 0x75),
    ("home", '\u{f729}', 0x73),
    ("end", '\u{f72b}', 0x77),
    ("pageup", '\u{f72c}', 0x74),
    ("pagedown", '\u{f72d}', 0x79),
    ("left", '\u{f702}', 0x7b),
    ("right", '\u{f703}', 0x7c),
    ("down", '\u{f701}', 0x7d),
    ("up", '\u{f700}', 0x7e),
];
/// 文字のキー。並びの順が、キーの番号（ANSI 配列）。
const LETTERS: &str = "asdfhgzxcv\u{0}bqweryt123465=97-80]ou[ip\u{0}lj'k;\\,/nm.";

pub fn gesture(page: PageId, gesture: Gesture) -> Result<(), Miss> {
    let (is_key, uploads) = (matches!(gesture, Gesture::Key(_)), matches!(gesture, Gesture::Upload { .. }));
    let before = if is_key { ask(page, "pressed", &json!([])).ok() } else { None };
    let done = wait(page, move |stage, done| stage.gesture(page, gesture, done)).and_then(|()| arrived(page, before));
    // できなかったときも取り下げる。残しておくと、次に利用者がファイルを選ぶときに、これが渡る
    let took = wait(page, move |stage, done| drop(done.send(Ok(stage.took(page)))));
    done?;
    match took? {
        false if uploads => Err(Miss::Fileless),
        true if !uploads => Err(Miss::Filing),
        _ => Ok(()),
    }
}

/// キーは、日本語入力を通ってから届く。続けて頼まれたことが先にならないように、離したことがページに届くまで待つ。
/// `before` は、押す前に離されていたキーの数。キーでなければ None。
fn arrived(page: PageId, before: Option<Value>) -> Result<(), Miss> {
    let end = Instant::now() + LATE;
    while let Some(before) = &before
        && Instant::now() < end
    {
        match ask(page, "pressed", &json!([])) {
            Ok(now) if now == *before => std::thread::sleep(Duration::from_millis(10)),
            Err(Miss::Asking(asking)) => return Err(Miss::Asking(asking)),
            _ => break,
        }
    }
    Ok(())
}

/// 1 つのキーと、一緒に押すもの。
#[derive(Debug, PartialEq)]
struct Key {
    held: Flags,
    letter: char,
    code: u16,
}

/// 「cmd+shift+k」「Enter」のような書き方を読む。`ArrowDown` のような、ページのスクリプトでの名前も読む。
fn key(text: &str) -> Option<Key> {
    let lower = text.to_lowercase();
    // 「+」そのもの
    let (held, name) = match lower.strip_suffix("++").map(|rest| (rest, "+")).or_else(|| lower.rsplit_once('+')) {
        Some((held, name)) if !name.is_empty() => (held, name),
        _ => ("", lower.as_str()),
    };
    let mut flags = Flags::empty();
    for one in held.split('+').filter(|one| !one.is_empty()) {
        flags |= match one {
            "cmd" | "meta" | "command" => Flags::Command,
            "shift" => Flags::Shift,
            "alt" | "option" => Flags::Option,
            "ctrl" | "control" => Flags::Control,
            _ => return None,
        };
    }
    let name = name.strip_prefix("arrow").unwrap_or(name);
    let name = if name == "esc" {
        "escape"
    } else if name == "return" {
        "enter"
    } else {
        name
    };
    if let Some((_, letter, code)) = NAMED.iter().find(|(known, ..)| *known == name) {
        return Some(Key { held: flags, letter: *letter, code: *code });
    }
    let mut letters = name.chars();
    let (letter, None) = (letters.next()?, letters.next()) else { return None };
    // 番号の分からない記号は、文字だけで届く
    let code = LETTERS.chars().position(|known| known == letter).unwrap_or(0xff) as u16;
    Some(Key { held: flags, letter, code })
}

impl Stage {
    fn gesture(&mut self, page: PageId, gesture: Gesture, done: Sender<Result<(), Miss>>) {
        let Some(view) = self.wake(page) else { return drop(done.send(Err(Miss::Silent))) };
        let mouse = |kind, point, count| send_mouse(&view, kind, point, count);
        let at = match &gesture {
            Gesture::Move { x, y } | Gesture::Click { x, y, .. } | Gesture::Upload { x, y, .. } => Some((*x, *y)),
            Gesture::Drag { to, .. } => Some(*to),
            Gesture::Text(_) | Gesture::Key(_) => None,
        };
        self.tell(page, News::Acted { page, at });
        // ファイルを選ぶ画面は、利用者の画面に出さない
        self.offer(page, vec![]);
        view.lead(true);
        match gesture {
            Gesture::Move { x, y } => hover(&view, (x, y)),
            Gesture::Click { x, y, count, right } => {
                if right {
                    view.hush();
                }
                hover(&view, (x, y));
                let [down, up] = if right {
                    [Kind::RightMouseDown, Kind::RightMouseUp]
                } else {
                    [Kind::LeftMouseDown, Kind::LeftMouseUp]
                };
                for turn in 1..=count.clamp(1, 3) {
                    mouse(down, (x, y), turn);
                    mouse(up, (x, y), turn);
                }
            }
            Gesture::Drag { from, to } => {
                hover(&view, from);
                mouse(Kind::LeftMouseDown, from, 1);
                // 少しずつ動かす。1 回で飛ぶと、つかんだとみなさないページがある
                for step in 1..=10 {
                    let part = f64::from(step) / 10.0;
                    let between = |a: f64, b: f64| a + (b - a) * part;
                    mouse(Kind::LeftMouseDragged, (between(from.0, to.0), between(from.1, to.1)), 1);
                }
                mouse(Kind::LeftMouseUp, to, 1);
            }
            Gesture::Upload { x, y, files } => {
                self.offer(page, files);
                mouse(Kind::LeftMouseDown, (x, y), 1);
                mouse(Kind::LeftMouseUp, (x, y), 1);
            }
            Gesture::Text(text) => insert(&view, &text),
            Gesture::Key(text) => match key(&text) {
                Some(key) => press(&view, &key),
                None => {
                    view.lead(false);
                    return drop(done.send(Err(Miss::Key)));
                }
            },
        }
        view.lead(false);
        settle(&view, done);
    }
}

/// 渡した出来事を、ページが受け取り終えたら知らせる。
fn settle(view: &PageView, done: Sender<Result<(), Miss>>) {
    let finish = block2::RcBlock::new(move || drop(done.send(Ok(()))));
    if view.respondsToSelector(sel!(_doAfterProcessingAllPendingMouseEvents:)) {
        // SAFETY: 引数の無いブロックを 1 つ取る口。あることを確かめた
        unsafe { msg_send![view, _doAfterProcessingAllPendingMouseEvents: &*finish] }
    } else {
        finish.call(());
    }
}

/// ページの px を、窓の中の座標にする。
fn in_window(view: &PageView, (x, y): (f64, f64)) -> NSPoint {
    // SAFETY: 画面のスレッドにいる
    let zoom = unsafe { view.pageZoom() };
    // WKWebView は、左上から数える
    view.convertPoint_toView(NSPoint::new(x * zoom, y * zoom), None)
}

fn event(view: &PageView, kind: Kind, at: (f64, f64), count: u8) -> Option<Retained<NSEvent>> {
    let window = view.window()?;
    let now = NSProcessInfo::processInfo().systemUptime();
    let pressed = !matches!(kind, Kind::LeftMouseUp | Kind::RightMouseUp | Kind::MouseMoved);
    NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
        kind,
        in_window(view, at),
        Flags::empty(),
        now,
        window.windowNumber(),
        None,
        0,
        count.into(),
        if pressed { 1.0 } else { 0.0 },
    )
}

fn send_mouse(view: &PageView, kind: Kind, at: (f64, f64), count: u8) {
    let Some(event) = event(view, kind, at, count) else { return };
    match kind {
        Kind::LeftMouseDown => view.mouseDown(&event),
        Kind::LeftMouseUp => view.mouseUp(&event),
        Kind::LeftMouseDragged => view.mouseDragged(&event),
        Kind::RightMouseDown => view.rightMouseDown(&event),
        _ => view.rightMouseUp(&event),
    }
}

/// 乗せたことにする。Apple の文書に無い口なので、無ければ、何もしない（押すことはできる）。
fn hover(view: &PageView, at: (f64, f64)) {
    if view.respondsToSelector(sel!(_simulateMouseMove:))
        && let Some(event) = event(view, Kind::MouseMoved, at, 0)
    {
        // SAFETY: NSEvent を 1 つ取る口。あることを確かめた
        unsafe { msg_send![view, _simulateMouseMove: &*event] }
    }
}

fn insert(view: &PageView, text: &str) {
    let text = NSString::from_str(text);
    // SAFETY: NSTextInputClient の、文字を入れる口。入力の変換は通らない
    unsafe {
        let nowhere = NSRange::new(NSNotFound as usize, 0);
        let text: &AnyObject = &text;
        msg_send![view, insertText: text, replacementRange: nowhere]
    }
}

fn press(view: &PageView, Key { held, letter, code }: &Key) {
    let (Some(window), now) = (view.window(), NSProcessInfo::processInfo().systemUptime()) else { return };
    let plain = NSString::from_str(&letter.to_string());
    let typed = if held.contains(Flags::Shift) { letter.to_uppercase().to_string() } else { letter.to_string() };
    let typed = NSString::from_str(&typed);
    for kind in [Kind::KeyDown, Kind::KeyUp] {
        let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
            kind, NSPoint::ZERO, *held, now, window.windowNumber(), None, &typed, &plain, false, *code,
        );
        match event {
            Some(event) if kind == Kind::KeyDown => view.keyDown(&event),
            Some(event) => view.keyUp(&event),
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_read_the_way_people_write_them() {
        let read = |text: &str| key(text).map(|key| (key.held, key.letter, key.code));
        assert_eq!(read("Enter"), Some((Flags::empty(), '\r', 0x24)));
        assert_eq!(read("ArrowDown"), read("down"));
        assert_eq!(read("esc"), read("Escape"));
        assert_eq!(read("cmd+shift+K"), Some((Flags::Command | Flags::Shift, 'k', 0x28)));
        assert_eq!(read("Meta+a"), Some((Flags::Command, 'a', 0)));
        assert_eq!(read("m"), Some((Flags::empty(), 'm', 0x2e)));
        assert_eq!(read("5"), Some((Flags::empty(), '5', 0x17)));
        assert_eq!(read("+").map(|key| key.1), Some('+'));
        assert_eq!(read("cmd++").map(|key| (key.0, key.1)), Some((Flags::Command, '+')));
        assert_eq!([read("hyper+a"), read("Entr"), read("")], [None, None, None]);
    }
}
