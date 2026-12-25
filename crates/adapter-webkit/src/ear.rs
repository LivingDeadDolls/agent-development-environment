//! ページの中の道具（kit.js）から届くもの。口は、ページからは見えない世界にだけある。

use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send, rc::Retained, runtime::NSObject};
use objc2_foundation::{NSObjectProtocol, NSString};
use objc2_web_kit::{WKScriptMessage, WKScriptMessageHandler, WKUserContentController};

use crate::view::PageView;

define_class!(
    // SAFETY: NSObject の子クラスにするのに、ほかの決まりは無い
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    pub struct Ear;

    // SAFETY: NSObject が実装している
    unsafe impl NSObjectProtocol for Ear {}

    // SAFETY: 引数の型は、WKScriptMessageHandler の宣言と同じ
    unsafe impl WKScriptMessageHandler for Ear {
        /// 届くのは、乗せたリンクの行き先（離れたら空）だけ。
        #[unsafe(method(userContentController:didReceiveScriptMessage:))]
        fn hear(&self, _: &WKUserContentController, message: &WKScriptMessage) {
            // SAFETY: WebKit から渡された、生きているもの
            let (view, body) = unsafe { (message.webView(), message.body()) };
            let link = body.downcast::<NSString>().map(|link| link.to_string()).unwrap_or_default();
            if let Some(view) = view.and_then(|view| view.downcast::<PageView>().ok()) {
                view.hover(Some(link).filter(|link| !link.is_empty()));
            }
        }
    }
);

impl Ear {
    pub fn new(main: MainThreadMarker) -> Retained<Self> {
        // SAFETY: NSObject の init
        unsafe { msg_send![Self::alloc(main), init] }
    }
}
