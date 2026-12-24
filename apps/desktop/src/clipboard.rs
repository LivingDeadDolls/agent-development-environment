//! macOS のクリップボード。
//! 画面（WebKit）からは、押した直後でないと書けず、読むと「ペースト」のボタンが出て、もう 1 回押すことになる。

use std::path::Path;

use objc2::{
    AnyThread, ClassType, MainThreadMarker,
    rc::Retained,
    runtime::{AnyObject, ProtocolObject},
    sel,
};
use objc2_app_kit::{NSApplication, NSImage, NSPasteboard, NSPasteboardTypePNG, NSPasteboardTypeString};
use objc2_foundation::{NSArray, NSData, NSString, NSURL};

pub fn copy(text: &str) {
    let board = NSPasteboard::generalPasteboard();
    board.clearContents();
    // SAFETY: AppKit が持つ、変わらない文字列
    board.setString_forType(&NSString::from_str(text), unsafe { NSPasteboardTypeString });
}

/// ファイルそのものを入れる。`files` は絶対パス。Finder などに貼り付けられる。
pub fn copy_files(files: &[String]) {
    let board = NSPasteboard::generalPasteboard();
    board.clearContents();
    let url = |file: &String| ProtocolObject::from_retained(NSURL::fileURLWithPath(&NSString::from_str(file)));
    board.writeObjects(&NSArray::from_retained_slice(&files.iter().map(url).collect::<Vec<_>>()));
}

/// 画像を入れる。画像として読めなければ false。
pub fn copy_image(file: &Path) -> bool {
    let path = NSString::from_str(&file.to_string_lossy());
    let Some(image) = NSImage::initWithContentsOfFile(NSImage::alloc(), &path) else { return false };
    let board = NSPasteboard::generalPasteboard();
    board.clearContents();
    board.writeObjects(&NSArray::from_retained_slice(&[ProtocolObject::from_retained(image)]))
}

/// PNG の画像を入れる。
pub fn copy_png(png: &[u8]) {
    let board = NSPasteboard::generalPasteboard();
    board.clearContents();
    // SAFETY: AppKit が持つ、変わらない文字列
    board.setData_forType(Some(&NSData::with_bytes(png)), unsafe { NSPasteboardTypePNG });
}

/// 入っているファイルの、絶対パス。ファイルが入っていなければ、空。
pub fn files() -> Vec<String> {
    let board = NSPasteboard::generalPasteboard();
    // SAFETY: NSURL は、クリップボードから読める型（NSPasteboardReading）
    let found = unsafe { board.readObjectsForClasses_options(&NSArray::from_slice(&[NSURL::class()]), None) };
    let path = |item: Retained<AnyObject>| Some(item.downcast::<NSURL>().ok()?.filePathURL()?.path()?.to_string());
    found.iter().flat_map(|items| items.iter()).filter_map(path).collect()
}

/// メニューの「ペースト」と同じことをする。メインスレッドで呼ぶ。
pub fn paste() {
    if let Some(main) = MainThreadMarker::new() {
        // SAFETY: `paste:` は、送り手だけを受け取る標準の操作
        unsafe { NSApplication::sharedApplication(main).sendAction_to_from(sel!(paste:), None, None) };
    }
}
