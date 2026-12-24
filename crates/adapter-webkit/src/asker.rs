//! ページが、窓や利用者に頼むこと（新しいタブ、閉じる、確認、ファイル選び）。

use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    path::PathBuf,
    ptr::null_mut,
    sync::{Mutex, PoisonError, mpsc::Sender},
};

use block2::{DynBlock, RcBlock};
use browser::{Asking, News, PageId, Question};
use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    rc::Retained,
    runtime::{Bool, NSObject},
};
use objc2_app_kit::{NSEventModifierFlags, NSModalResponse, NSModalResponseOK, NSOpenPanel};
use objc2_foundation::{NSArray, NSObjectProtocol, NSString, NSURL};
use objc2_web_kit::{
    WKFrameInfo, WKMediaCaptureType, WKNavigationAction, WKOpenPanelParameters, WKPermissionDecision, WKSecurityOrigin,
    WKUIDelegate, WKWebView, WKWebViewConfiguration, WKWindowFeatures,
};

use crate::{
    stage,
    watcher::{address, is_open},
};

/// 画面に出す文の長さ。ページが、窓いっぱいの文で、ほかのものを隠せないように。
const LONGEST: usize = 1000;

/// 答えを待っているページ。ページに頼んで待っている側（`tools::wait`）が、待っても無駄だと分かるように。
static WAITING: Mutex<BTreeMap<PageId, Asking>> = Mutex::new(BTreeMap::new());

pub fn asking(page: PageId) -> Option<Asking> {
    WAITING.lock().unwrap_or_else(PoisonError::into_inner).get(&page).cloned()
}

/// 答えの返し先。ページのスクリプトは、答えるまで止まっている。
enum Reply {
    Alert(RcBlock<dyn Fn()>),
    Confirm(RcBlock<dyn Fn(Bool)>),
    Prompt(RcBlock<dyn Fn(*mut NSString)>),
}

pub struct Asked {
    /// まだペインに入っていなければ None
    page: Cell<Option<PageId>>,
    /// このページを開いたページ
    opener: Option<PageId>,
    news: Sender<News>,
    waiting: RefCell<Option<(Asking, Reply)>>,
    /// 閉じるよう頼まれた
    closing: Cell<bool>,
    /// 次にファイルを選ぶ画面を出そうとしたら、選んだことにするもの
    offer: RefCell<Option<Vec<PathBuf>>>,
}

define_class!(
    // SAFETY: NSObject の子クラスにするのに、ほかの決まりは無い
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Asked]
    pub struct Asker;

    // SAFETY: NSObject が実装している
    unsafe impl NSObjectProtocol for Asker {}

    // SAFETY: 引数と返す値の型は、WKUIDelegate の宣言と同じ
    unsafe impl WKUIDelegate for Asker {
        #[unsafe(method_id(webView:createWebViewWithConfiguration:forNavigationAction:windowFeatures:))]
        fn open(
            &self,
            _: &WKWebView,
            settings: &WKWebViewConfiguration,
            action: &WKNavigationAction,
            _: &WKWindowFeatures,
        ) -> Option<Retained<WKWebView>> {
            self.open_tab(settings, action)
        }

        #[unsafe(method(webViewDidClose:))]
        fn closed(&self, _: &WKWebView) {
            self.close();
        }

        #[unsafe(method(webView:runJavaScriptAlertPanelWithMessage:initiatedByFrame:completionHandler:))]
        fn alert(&self, _: &WKWebView, text: &NSString, frame: &WKFrameInfo, answer: &DynBlock<dyn Fn()>) {
            self.ask(Question::Alert, frame, text, "", Reply::Alert(answer.copy()));
        }

        #[unsafe(method(webView:runJavaScriptConfirmPanelWithMessage:initiatedByFrame:completionHandler:))]
        fn confirm(&self, _: &WKWebView, text: &NSString, frame: &WKFrameInfo, answer: &DynBlock<dyn Fn(Bool)>) {
            self.ask(Question::Confirm, frame, text, "", Reply::Confirm(answer.copy()));
        }

        #[unsafe(method(webView:runJavaScriptTextInputPanelWithPrompt:defaultText:initiatedByFrame:completionHandler:))]
        fn prompt(
            &self,
            _: &WKWebView,
            text: &NSString,
            usual: Option<&NSString>,
            frame: &WKFrameInfo,
            answer: &DynBlock<dyn Fn(*mut NSString)>,
        ) {
            let usual = usual.map(|usual| usual.to_string()).unwrap_or_default();
            self.ask(Question::Prompt, frame, text, &usual, Reply::Prompt(answer.copy()));
        }

        #[unsafe(method(webView:runOpenPanelWithParameters:initiatedByFrame:completionHandler:))]
        fn choose_files(
            &self,
            view: &WKWebView,
            wanted: &WKOpenPanelParameters,
            _: &WKFrameInfo,
            answer: &DynBlock<dyn Fn(*mut NSArray<NSURL>)>,
        ) {
            match self.ivars().offer.take() {
                Some(files) => {
                    let url = |file: PathBuf| NSURL::fileURLWithPath(&NSString::from_str(&file.to_string_lossy()));
                    let urls = NSArray::from_retained_slice(&files.into_iter().map(url).collect::<Vec<_>>());
                    answer.call((Retained::as_ptr(&urls).cast_mut(),));
                }
                None => choose_files(view, wanted, answer.copy()),
            }
        }

        /// カメラとマイクは、まだ渡さない。
        #[unsafe(method(webView:requestMediaCapturePermissionForOrigin:initiatedByFrame:type:decisionHandler:))]
        fn capture(
            &self,
            _: &WKWebView,
            _: &WKSecurityOrigin,
            _: &WKFrameInfo,
            _: WKMediaCaptureType,
            answer: &DynBlock<dyn Fn(WKPermissionDecision)>,
        ) {
            answer.call((WKPermissionDecision::Deny,));
        }
    }
);

impl Asker {
    pub fn new(
        page: Option<PageId>,
        opener: Option<PageId>,
        news: Sender<News>,
        main: MainThreadMarker,
    ) -> Retained<Self> {
        let (waiting, closing, offer) = Default::default();
        let asked = Asked { page: Cell::new(page), opener, news, waiting, closing, offer };
        let asker = Self::alloc(main).set_ivars(asked);
        // SAFETY: NSObject の init
        unsafe { msg_send![super(asker), init] }
    }

    pub fn page(&self) -> Option<PageId> {
        self.ivars().page.get()
    }

    pub fn opener(&self) -> Option<PageId> {
        self.ivars().opener
    }

    /// ペインに入れる。
    pub fn belong(&self, page: PageId) {
        self.ivars().page.set(Some(page));
        self.mark();
        if self.ivars().closing.get() {
            self.close();
        }
    }

    /// 答えを待っているかを、`asking` で分かるようにする。
    fn mark(&self) {
        let Some(page) = self.page() else { return };
        let mut waiting = WAITING.lock().unwrap_or_else(PoisonError::into_inner);
        match self.asking() {
            Some(asking) => drop(waiting.insert(page, asking)),
            None => drop(waiting.remove(&page)),
        }
    }

    /// 次にファイルを選ぶ画面を出そうとしたら、`files` を選んだことにする。返すのは、前に渡して、使われなかったか。
    pub fn offer(&self, files: Option<Vec<PathBuf>>) -> bool {
        self.ivars().offer.replace(files).is_some()
    }

    pub fn tell(&self, news: News) {
        // 送れないのは、アプリが終わるとき
        let _ = self.ivars().news.send(news);
    }

    /// ページが開いたタブを、閉じてもらう。利用者が開いたタブは、ページには閉じさせない。
    pub fn close(&self) {
        self.ivars().closing.set(true);
        if let (Some(page), Some(opener)) = (self.page(), self.opener()) {
            self.tell(News::Closed { page, opener });
        }
    }

    /// 利用者に聞いていること。
    pub fn asking(&self) -> Option<Asking> {
        self.ivars().waiting.borrow().as_ref().map(|(asking, _)| asking.clone())
    }

    fn ask(&self, question: Question, frame: &WKFrameInfo, text: &NSString, usual: &str, reply: Reply) {
        // 別のサイトの枠が、答えを待つ間に聞いてきたもの。見えているものを、差し替えさせない
        if self.ivars().waiting.borrow().is_some() {
            return reply.give(false, None);
        }
        // SAFETY: WebKit から渡された、生きているもの
        let site = unsafe { frame.securityOrigin().host() }.to_string();
        let short = |text: &str| text.chars().take(LONGEST).collect::<String>();
        let asking = Asking { question, site, text: short(&text.to_string()), usual: short(usual) };
        self.ivars().waiting.replace(Some((asking, reply)));
        self.mark();
        self.page().into_iter().for_each(stage::report);
    }

    /// 聞かれたことに答える。答えないまま捨てると、WebKit がアプリごと落とす。
    pub fn answer(&self, yes: bool, text: Option<String>) {
        // 答えると、続けて次のことを聞いてくることがある。先に外す
        let waiting = self.ivars().waiting.take();
        if let Some((asking, reply)) = waiting {
            self.mark();
            reply.give(yes, text.or(Some(asking.usual)));
            self.page().into_iter().for_each(stage::report);
        }
    }

    /// ページが開こうとしたもの（window.open と、新しいタブで開くリンク）のページを作り、タブに入れてもらう。
    fn open_tab(&self, settings: &WKWebViewConfiguration, action: &WKNavigationAction) -> Option<Retained<WKWebView>> {
        let from = self.page()?;
        // SAFETY: WebKit から渡された、生きているもの
        let (request, held) = unsafe { (action.request(), action.modifierFlags()) };
        // 先に空の窓を開いて、後から中身を入れるページがある
        let url = address(&request).filter(|url| !url.is_empty()).unwrap_or_else(|| "about:blank".into());
        if !is_open(&url) {
            return None;
        }
        // 開いたページと互いに話せるように、渡された設定のまま作って返す
        let (made, view) = stage::spare(settings, &url, from)?;
        let behind = held.contains(NSEventModifierFlags::Command);
        self.tell(News::Open { from, url, behind, made: Some(made) });
        Some(view)
    }
}

impl Reply {
    fn give(self, yes: bool, text: Option<String>) {
        match self {
            Self::Alert(answer) => answer.call(()),
            Self::Confirm(answer) => answer.call((Bool::new(yes),)),
            Self::Prompt(answer) => {
                let text = text.filter(|_| yes).map(|text| NSString::from_str(&text));
                answer.call((text.as_deref().map_or(null_mut(), |text| std::ptr::from_ref(text).cast_mut()),));
            }
        }
    }
}

/// ファイルを、macOS の画面で選んでもらう。ページに渡るのは、選んだものだけ。
fn choose_files(view: &WKWebView, wanted: &WKOpenPanelParameters, answer: RcBlock<dyn Fn(*mut NSArray<NSURL>)>) {
    let (Some(main), Some(window)) = (MainThreadMarker::new(), view.window()) else {
        return answer.call((null_mut(),));
    };
    let panel = NSOpenPanel::openPanel(main);
    // SAFETY: WebKit から渡された、生きているもの
    let (many, folders) = unsafe { (wanted.allowsMultipleSelection(), wanted.allowsDirectories()) };
    panel.setAllowsMultipleSelection(many);
    panel.setCanChooseDirectories(folders);
    panel.setCanChooseFiles(true);
    let chosen = panel.clone();
    let done = RcBlock::new(move |response: NSModalResponse| {
        let files = (response == NSModalResponseOK).then(|| chosen.URLs());
        answer.call((files.as_deref().map_or(null_mut(), |files| std::ptr::from_ref(files).cast_mut()),));
    });
    panel.beginSheetModalForWindow_completionHandler(&window, &done);
}
