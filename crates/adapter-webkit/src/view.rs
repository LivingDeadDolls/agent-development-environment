//! 窓の中に置くもの。画面（Tauri の webview）の下にページを敷き、画面に開けた穴から見せる。
//! 画面の部品（メニュー・ダイアログ・知らせ）は、いつもページの上に出る。

use std::cell::RefCell;

use browser::{Act, News};
use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    rc::Retained,
    runtime::{AnyObject, Bool},
};
use objc2_app_kit::{NSApplication, NSEvent, NSEventModifierFlags, NSView};
use objc2_foundation::{NSPoint, NSRect, NSUndoManager};
use objc2_web_kit::{WKWebView, WKWebViewConfiguration};

use crate::{asker::Asker, stage};

thread_local! {
    /// 扉を閉じておくか（ダイアログなどを出している間）と、穴の上に出している部品の場所（窓の中の座標）。
    static COVER: RefCell<(bool, Vec<NSRect>)> = const { RefCell::new((false, vec![])) };
}

pub fn cover(all: bool, over: Vec<NSRect>) {
    COVER.set((all, over));
}

fn contains(rect: NSRect, NSPoint { x, y }: NSPoint) -> bool {
    let NSRect { origin, size } = rect;
    (origin.x..origin.x + size.width).contains(&x) && (origin.y..origin.y + size.height).contains(&y)
}

define_class!(
    /// 画面の上、穴の所に置く、何も描かない扉。押した・回した・乗せたを、下のページに渡す。
    /// WebKit は、重なったどれが一番上かを、窓の hitTest で確かめる。渡す先を変えるだけで、カーソルの形なども、ページのものになる。
    // SAFETY: NSView の子クラスにするのに、ほかの決まりは無い
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Retained<NSView>]
    pub struct Door;

    impl Door {
        /// `point` は、親の座標。
        #[unsafe(method_id(hitTest:))]
        fn hit_test(&self, point: NSPoint) -> Option<Retained<NSView>> {
            let shut = COVER.with_borrow(|(all, over)| *all || over.iter().any(|rect| contains(*rect, point)));
            // 下のものも、親は同じ
            if shut || !contains(self.frame(), point) { None } else { self.ivars().hitTest(point) }
        }
    }
);

impl Door {
    pub fn new(below: Retained<NSView>, main: MainThreadMarker) -> Retained<Self> {
        let door = Self::alloc(main).set_ivars(below);
        // SAFETY: NSView の init
        unsafe { msg_send![super(door), init] }
    }
}

/// ページに取らせない、メニューのキー（⌘ と一緒に押す）。終了、隠す、しまう。取らせると、しまえないページを作れる。
/// アプリの操作（⌘W など）のキーは、どこを使っていても、先に受けている（apps/desktop の keys.rs）。
const KEPT: [&str; 3] = ["q", "h", "m"];

pub struct Inside {
    asker: Retained<Asker>,
    /// 取り消しの履歴。分けないと、⌘Z で、画面の欄や、ほかのページに打ったものが消える
    undo: Retained<NSUndoManager>,
}

define_class!(
    /// ページを描く WKWebView。Tauri のものではないので、アプリの操作も、独自の種類の URL も持たない。
    // SAFETY: WKWebView の子クラスにするのに、ほかの決まりは無い
    #[unsafe(super(WKWebView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Inside]
    pub struct PageView;

    impl PageView {
        /// ⌘ と一緒に押すキーは、ページに先に渡り、ページが使わなければ、メニューに届く（⌘Z・⌘A など）。
        #[unsafe(method(performKeyEquivalent:))]
        fn key_equivalent(&self, event: &NSEvent) -> Bool {
            // 使っていないページにも、順に聞かれる
            if !has_keyboard(self) {
                return Bool::NO;
            }
            let key = event.charactersIgnoringModifiers().map(|key| key.to_string().to_lowercase());
            let kept = key.is_some_and(|key| KEPT.contains(&key.as_str()));
            if kept && event.modifierFlags().contains(NSEventModifierFlags::Command) {
                let menu = NSApplication::sharedApplication(self.mtm()).mainMenu();
                if menu.is_some_and(|menu| menu.performKeyEquivalent(event)) {
                    return Bool::YES;
                }
            }
            // SAFETY: 受け取ったものを、そのまま親に渡す
            unsafe { msg_send![super(self), performKeyEquivalent: event] }
        }

        /// 横の 2 つのボタンは、戻ると進む。
        #[unsafe(method(otherMouseUp:))]
        fn other_mouse_up(&self, event: &NSEvent) {
            let act = match event.buttonNumber() {
                3 => Act::Back,
                4 => Act::Forward,
                // SAFETY: 受け取ったものを、そのまま親に渡す
                _ => return unsafe { msg_send![super(self), otherMouseUp: event] },
            };
            if let Some(page) = self.ivars().asker.page() {
                stage::later(move |stage| stage.act(page, act));
            }
        }

        #[unsafe(method_id(undoManager))]
        fn undo_manager(&self) -> Option<Retained<NSUndoManager>> {
            Some(self.ivars().undo.clone())
        }

        #[unsafe(method(becomeFirstResponder))]
        fn become_first_responder(&self) -> Bool {
            // SAFETY: 親の同じ口
            let became: Bool = unsafe { msg_send![super(self), becomeFirstResponder] };
            if became.as_bool() {
                self.ivars().asker.tell(News::Focus(self.ivars().asker.page()));
            }
            became
        }

        #[unsafe(method(resignFirstResponder))]
        fn resign_first_responder(&self) -> Bool {
            // SAFETY: 親の同じ口
            let resigned: Bool = unsafe { msg_send![super(self), resignFirstResponder] };
            if resigned.as_bool() {
                self.ivars().asker.tell(News::Focus(None));
            }
            resigned
        }
    }
);

impl PageView {
    pub fn new(
        frame: NSRect,
        settings: &WKWebViewConfiguration,
        asker: Retained<Asker>,
        main: MainThreadMarker,
    ) -> Retained<Self> {
        let view = Self::alloc(main).set_ivars(Inside { asker, undo: NSUndoManager::new(main) });
        // SAFETY: WKWebView の決まった初期化
        unsafe { msg_send![super(view), initWithFrame: frame, configuration: settings] }
    }
}

impl PageView {
    pub fn hover(&self, link: Option<String>) {
        if let Some(page) = self.ivars().asker.page() {
            self.ivars().asker.tell(News::Hover { page, link });
        }
    }
}

/// `view` か、その中のものが、キーボードを受け取っている。
pub fn has_keyboard(view: &NSView) -> bool {
    let Some(first) = view.window().and_then(|window| window.firstResponder()) else { return false };
    let first: Retained<AnyObject> = first.into_super().into();
    first.downcast::<NSView>().is_ok_and(|first| first.isDescendantOf(view))
}
