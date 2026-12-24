//! ページを出しておく、別の窓。いつもほかの窓の上にあり、どのデスクトップでも見える。閉じると、タブに戻る。

use std::ptr::NonNull;

use block2::RcBlock;
use browser::PageId;
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send, rc::Retained, runtime::Bool};
use objc2_app_kit::{
    NSBackingStoreType, NSEvent, NSEventModifierFlags, NSPanel, NSView, NSWindow,
    NSWindowCollectionBehavior as Behavior, NSWindowStyleMask as Style, NSWindowWillCloseNotification,
};
use objc2_foundation::{NSNotification, NSNotificationCenter, NSPoint, NSRect, NSSize};

use crate::stage;

/// 初めの大きさ。
const SIZE: NSSize = NSSize { width: 480.0, height: 360.0 };

define_class!(
    // SAFETY: NSPanel の子クラスにするのに、ほかの決まりは無い
    #[unsafe(super(NSPanel))]
    #[thread_kind = MainThreadOnly]
    pub struct Apart;

    impl Apart {
        /// ⌘W は、この窓を閉じる。メニューに届くと、アプリの窓のタブが閉じる。
        #[unsafe(method(performKeyEquivalent:))]
        fn key_equivalent(&self, event: &NSEvent) -> Bool {
            // Caps Lock の間は、大文字で届く
            let key = event.charactersIgnoringModifiers().map(|key| key.to_string().to_lowercase());
            if key.as_deref() == Some("w") && event.modifierFlags().contains(NSEventModifierFlags::Command) {
                self.performClose(None);
                return Bool::YES;
            }
            // SAFETY: 受け取ったものを、そのまま親に渡す
            unsafe { msg_send![super(self), performKeyEquivalent: event] }
        }
    }
);

/// `frame`（ページの入れ物）を入れた窓を、アプリの窓の右下に出す。
pub fn open(page: PageId, frame: &NSView, beside: Option<&NSWindow>, main: MainThreadMarker) -> Retained<Apart> {
    let corner = beside.map(|window| window.frame()).map_or(NSPoint::ZERO, |NSRect { origin, size }| {
        NSPoint::new(origin.x + size.width - SIZE.width - 24.0, origin.y + 24.0)
    });
    let style = Style::Titled | Style::Closable | Style::Resizable | Style::UtilityWindow;
    // SAFETY: 決まった初期化。閉じても解放させない（まだ持っている）
    let window: Retained<Apart> = unsafe {
        let window: Retained<Apart> = msg_send![
            Apart::alloc(main),
            initWithContentRect: NSRect::new(corner, SIZE),
            styleMask: style,
            backing: NSBackingStoreType::Buffered,
            defer: false
        ];
        window.setReleasedWhenClosed(false);
        window
    };
    window.setFloatingPanel(true);
    window.setHidesOnDeactivate(false);
    window.setCollectionBehavior(Behavior::CanJoinAllSpaces | Behavior::FullScreenAuxiliary);
    window.setMinSize(NSSize::new(200.0, 160.0));
    window.setContentView(Some(frame));
    let closed = RcBlock::new(move |_: NonNull<NSNotification>| stage::later(move |stage| stage.together(page)));
    // SAFETY: この窓のものだけを、渡した所（画面のスレッド）で受け取る
    unsafe {
        NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
            Some(NSWindowWillCloseNotification),
            Some(&window),
            None,
            &closed,
        );
    }
    // キーボードは、今使っている所に残す
    window.orderFront(None);
    window
}
