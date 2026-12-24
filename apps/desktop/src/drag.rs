//! ファイルを、Finder などのほかのアプリや、このアプリのターミナルへドラッグして渡す。
//! 画面（WebKit）の中のドラッグは、窓の外へ出られず、落ちたファイルを受け取る口（wry）とも両立しない。

use std::{cell::RefCell, path::Path};

use objc2::{
    AnyThread, MainThreadMarker, MainThreadOnly, define_class, msg_send, rc::Retained, runtime::ProtocolObject,
};
use objc2_app_kit::{
    NSDragOperation, NSDraggingContext, NSDraggingItem, NSDraggingSession, NSDraggingSource, NSEvent,
    NSEventModifierFlags, NSEventType, NSWindow, NSWorkspace,
};
use objc2_foundation::{
    NSArray, NSObject, NSObjectProtocol, NSPoint, NSProcessInfo, NSRect, NSSize, NSString, NSURL,
};

/// 指す先に付いてくる絵の大きさ。
const ICON: f64 = 32.0;

define_class!(
    // SAFETY: NSObject は、継承するのに守ることが無い。Drop も実装していない
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    struct Source;

    // SAFETY: 守ることが無い
    unsafe impl NSObjectProtocol for Source {}

    // SAFETY: 引数と戻り値は、AppKit の宣言のとおり
    unsafe impl NSDraggingSource for Source {
        /// 写すことだけを許す。動かすことも許すと、Finder に落としたときに、作業フォルダから消える。
        #[unsafe(method(draggingSession:sourceOperationMaskForDraggingContext:))]
        fn operations(&self, _session: &NSDraggingSession, _context: NSDraggingContext) -> NSDragOperation {
            NSDragOperation::Copy
        }
    }
);

thread_local! {
    /// 今の渡し手。AppKit は、離すまで持っていてくれるとは書いていない。
    static SOURCE: RefCell<Option<Retained<Source>>> = const { RefCell::new(None) };
}

/// 渡し始める。`files` は絶対パス。マウスを押している間に、メインスレッドで呼ぶ。
pub fn start(window: &NSWindow, files: &[String]) {
    let (Some(main), Some(view)) = (MainThreadMarker::new(), window.contentView()) else { return };
    // 頼みが届くまでに離していたら、始めない（始めると、次に押すまで付いてくる）
    if NSEvent::pressedMouseButtons() & 1 == 0 {
        return;
    }
    let at = window.mouseLocationOutsideOfEventStream();
    let event = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
        NSEventType::LeftMouseDragged,
        at,
        NSEventModifierFlags::empty(),
        NSProcessInfo::processInfo().systemUptime(),
        window.windowNumber(),
        None,
        0,
        1,
        1.0,
    );
    let Some(event) = event else { return };
    let NSPoint { x, y } = view.convertPoint_fromView(at, None);
    let frame = NSRect::new(NSPoint::new(x, y - ICON / 2.0), NSSize::new(ICON, ICON));
    let item = |file: &String| {
        let url = NSURL::fileURLWithPath_isDirectory(&NSString::from_str(file), Path::new(file).is_dir());
        let item = NSDraggingItem::initWithPasteboardWriter(NSDraggingItem::alloc(), ProtocolObject::from_ref(&*url));
        let icon = NSWorkspace::sharedWorkspace().iconForFile(&NSString::from_str(file));
        // SAFETY: 絵には NSImage を渡してよい
        unsafe { item.setDraggingFrame_contents(frame, Some(&icon)) };
        item
    };
    let items: Vec<_> = files.iter().map(item).collect();
    // SAFETY: NSObject の init は、いつでも呼べる
    let source: Retained<Source> = unsafe { msg_send![Source::alloc(main), init] };
    view.beginDraggingSessionWithItems_event_source(
        &NSArray::from_retained_slice(&items),
        &event,
        ProtocolObject::from_ref(&*source),
    );
    SOURCE.set(Some(source));
}
