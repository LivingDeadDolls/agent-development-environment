//! macOS のクリップボード。
//! 画面（WebKit）からは、押した直後でないと書けず、読むと「ペースト」のボタンが出て、もう 1 回押すことになる。

use objc2::{MainThreadMarker, sel};
use objc2_app_kit::{NSApplication, NSPasteboard, NSPasteboardTypeString};
use objc2_foundation::NSString;

pub fn copy(text: &str) {
    let board = NSPasteboard::generalPasteboard();
    board.clearContents();
    // SAFETY: AppKit が持つ、変わらない文字列
    board.setString_forType(&NSString::from_str(text), unsafe { NSPasteboardTypeString });
}

/// メニューの「ペースト」と同じことをする。メインスレッドで呼ぶ。
pub fn paste() {
    if let Some(main) = MainThreadMarker::new() {
        // SAFETY: `paste:` は、送り手だけを受け取る標準の操作
        unsafe { NSApplication::sharedApplication(main).sendAction_to_from(sel!(paste:), None, None) };
    }
}
