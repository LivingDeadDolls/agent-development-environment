//! 窓の中に置くもの。画面（Tauri の webview）の下にページを敷き、画面に開けた穴から見せる。
//! 画面の部品（メニュー・ダイアログ・知らせ）は、いつもページの上に出る。

use std::{
    cell::{Cell, RefCell},
    time::{Duration, Instant},
};

use browser::{Act, News};
use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    rc::Retained,
    runtime::{AnyObject, Bool},
    sel,
};
use objc2_app_kit::{
    NSApplication, NSEvent, NSEventModifierFlags, NSMenu, NSMenuItem, NSUserInterfaceItemIdentification, NSView,
    NSWorkspace,
};
use objc2_foundation::{NSPoint, NSRect, NSString, NSURL, NSUndoManager, ns_string};
use objc2_web_kit::{WKWebView, WKWebViewConfiguration};

use crate::{asker::Asker, stage, watcher::is_open};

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
    /// 乗せているリンクの行き先
    link: RefCell<Option<Retained<NSURL>>>,
    /// このときまで、右クリックのメニューを出さない
    hushed: Cell<Option<Instant>>,
    /// CLI が最後に動かしたとき。その後に利用者が触ったら None
    led: Cell<Option<Instant>>,
    /// CLI の出来事を渡している途中
    leading: Cell<bool>,
}

/// CLI が動かしてから、ページの頼みを、CLI のせいとみなす間。WebKit は、押してから 5 秒は、後から頼んだものも許す。
const LED: Duration = Duration::from_secs(6);

/// リンクを右クリックしたときだけ、WebKit がメニューに入れる行（「リンクを開く」）。
const OPEN_LINK: &str = "WKMenuItemIdentifierOpenLink";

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

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            self.touched();
            // SAFETY: 受け取ったものを、そのまま親に渡す
            unsafe { msg_send![super(self), mouseDown: event] }
        }

        #[unsafe(method(keyDown:))]
        fn key_down(&self, event: &NSEvent) {
            self.touched();
            // SAFETY: 受け取ったものを、そのまま親に渡す
            unsafe { msg_send![super(self), keyDown: event] }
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

        /// 右クリックのメニューは WebKit のもの。リンクなら、普段のブラウザーで開く行を足す。
        #[unsafe(method(willOpenMenu:withEvent:))]
        fn will_open_menu(&self, menu: &NSMenu, event: &NSEvent) {
            // SAFETY: 受け取ったものを、そのまま親に渡す
            let () = unsafe { msg_send![super(self), willOpenMenu: menu, withEvent: event] };
            if self.ivars().hushed.take().is_some_and(|end| Instant::now() < end) {
                // 中身が無ければ、出ない
                return menu.removeAllItems();
            }
            self.offer_outside(menu);
        }

        #[unsafe(method(openLinkOutside:))]
        fn open_link_outside(&self, _: Option<&AnyObject>) {
            if let Some(link) = &*self.ivars().link.borrow() {
                NSWorkspace::sharedWorkspace().openURL(link);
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
        let (link, hushed, led, leading) = Default::default();
        let inside = Inside { asker, undo: NSUndoManager::new(main), link, hushed, led, leading };
        let view = Self::alloc(main).set_ivars(inside);
        // SAFETY: WKWebView の決まった初期化
        unsafe { msg_send![super(view), initWithFrame: frame, configuration: settings] }
    }
}

impl PageView {
    pub fn hover(&self, link: Option<String>) {
        let url = link.as_deref().filter(|link| is_open(link)).map(NSString::from_str);
        self.ivars().link.replace(url.and_then(|url| NSURL::URLWithString(&url)));
        if let Some(page) = self.ivars().asker.page() {
            self.ivars().asker.tell(News::Hover { page, link });
        }
    }

    /// CLI が動かす。しばらくの間、ページが頼んでも、利用者の画面に何も出さない。`on` の間に届くものは、CLI が渡したもの。
    pub fn lead(&self, on: bool) {
        self.ivars().leading.set(on);
        self.ivars().led.set(Some(Instant::now()));
        self.allow_fullscreen(false);
    }

    /// 利用者ではなく、CLI が動かしているか。
    pub fn is_led(&self) -> bool {
        self.ivars().led.get().is_some_and(|since| since.elapsed() < LED)
    }

    fn touched(&self) {
        if !self.ivars().leading.get() && self.ivars().led.take().is_some() {
            self.allow_fullscreen(true);
        }
    }

    fn allow_fullscreen(&self, on: bool) {
        // SAFETY: 画面のスレッドにいる。設定は写しでも、preferences は、使っているもの
        unsafe { self.configuration().preferences().setElementFullscreenEnabled(on) };
    }

    /// 次の右クリック（CLI が頼んだもの）では、メニューを出さない。メニューは、少し後に、利用者の画面に出る。
    pub fn hush(&self) {
        self.ivars().hushed.set(Some(Instant::now() + Duration::from_secs(1)));
    }

    fn offer_outside(&self, menu: &NSMenu) {
        let all = menu.itemArray();
        let own = |item: &Retained<NSMenuItem>| item.identifier().is_some_and(|id| id.to_string() == OPEN_LINK);
        let link = self.ivars().link.borrow();
        let app = link.as_ref().and_then(|link| app_for(link));
        if let Some(((at, item), app)) = all.iter().enumerate().find(|(_, item)| own(item)).zip(app) {
            let title = NSString::from_str(&format!("{} ({app})", item.title()));
            // SAFETY: 口は、上にある。メニューは、開いている間だけのもの
            let added = unsafe {
                let action = Some(sel!(openLinkOutside:));
                let added = NSMenuItem::alloc(self.mtm());
                let added = NSMenuItem::initWithTitle_action_keyEquivalent(added, &title, action, ns_string!(""));
                added.setTarget(Some(self));
                added
            };
            menu.insertItem_atIndex(&added, at as isize + 1);
        }
    }
}

/// `url` を開くアプリの名前。http なら、普段のブラウザー。
pub fn app_for(url: &NSURL) -> Option<String> {
    let app = NSWorkspace::sharedWorkspace().URLForApplicationToOpenURL(url)?;
    Some(app.lastPathComponent()?.to_string().trim_end_matches(".app").into())
}

/// `view` か、その中のものが、キーボードを受け取っている。
pub fn has_keyboard(view: &NSView) -> bool {
    let Some(first) = view.window().and_then(|window| window.firstResponder()) else { return false };
    let first: Retained<AnyObject> = first.into_super().into();
    first.downcast::<NSView>().is_ok_and(|first| first.isDescendantOf(view))
}
