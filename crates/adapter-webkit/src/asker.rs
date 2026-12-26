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
    DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send,
    rc::Retained,
    runtime::{Bool, NSObject},
};
use objc2_app_kit::{NSEventModifierFlags, NSModalResponse, NSModalResponseOK, NSOpenPanel, NSWorkspace};
use objc2_foundation::{
    NSArray, NSObjectProtocol, NSString, NSURL, NSURLCredential, NSURLCredentialPersistence, NSURLRequest,
    NSURLSessionAuthChallengeDisposition,
};
use objc2_web_kit::{
    WKDownload, WKFrameInfo, WKMediaCaptureType, WKNavigationAction, WKOpenPanelParameters, WKPermissionDecision,
    WKSecurityOrigin, WKUIDelegate, WKWebView, WKWebViewConfiguration, WKWindowFeatures,
};

use crate::{
    stage,
    view::{PageView, app_for},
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
    Login(RcBlock<dyn Fn(NSURLSessionAuthChallengeDisposition, *mut NSURLCredential)>),
    App(Retained<NSURL>),
    Capture(RcBlock<dyn Fn(WKPermissionDecision)>),
}

pub struct Asked {
    /// まだペインに入っていなければ None
    page: Cell<Option<PageId>>,
    /// このページを開いたページ
    opener: Option<PageId>,
    news: Sender<News>,
    /// 聞いた数
    turn: Cell<u32>,
    waiting: RefCell<Option<(Asking, Reply)>>,
    /// 閉じるよう頼まれた
    closing: Cell<bool>,
    /// 次にファイルを選ぶ画面を出そうとしたら、出さずに、選んだことにするもの。空なら、選ばなかったことにする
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
            self.ask(Question::Alert, &site_of(frame), &text.to_string(), "", Reply::Alert(answer.copy()));
        }

        #[unsafe(method(webView:runJavaScriptConfirmPanelWithMessage:initiatedByFrame:completionHandler:))]
        fn confirm(&self, _: &WKWebView, text: &NSString, frame: &WKFrameInfo, answer: &DynBlock<dyn Fn(Bool)>) {
            self.ask(Question::Confirm, &site_of(frame), &text.to_string(), "", Reply::Confirm(answer.copy()));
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
            self.ask(Question::Prompt, &site_of(frame), &text.to_string(), &usual, Reply::Prompt(answer.copy()));
        }

        #[unsafe(method(webView:runOpenPanelWithParameters:initiatedByFrame:completionHandler:))]
        fn choose_files(
            &self,
            view: &WKWebView,
            wanted: &WKOpenPanelParameters,
            _: &WKFrameInfo,
            answer: &DynBlock<dyn Fn(*mut NSArray<NSURL>)>,
        ) {
            // SAFETY: 画面のスレッドにいる
            let unseen = unsafe { view.superview() }.is_none_or(|frame| frame.alphaValue() == 0.0);
            let led = view.downcast_ref::<PageView>().is_some_and(PageView::is_led);
            match self.ivars().offer.take() {
                Some(files) if files.is_empty() => answer.call((null_mut(),)),
                // 見せていないページと、CLI が動かしたページのために、使っている窓に画面を出さない
                None if unseen || led => answer.call((null_mut(),)),
                Some(files) => {
                    let url = |file: PathBuf| NSURL::fileURLWithPath(&NSString::from_str(&file.to_string_lossy()));
                    let urls = NSArray::from_retained_slice(&files.into_iter().map(url).collect::<Vec<_>>());
                    answer.call((Retained::as_ptr(&urls).cast_mut(),));
                }
                None => choose_files(view, wanted, answer.copy()),
            }
        }

        #[unsafe(method(webView:requestMediaCapturePermissionForOrigin:initiatedByFrame:type:decisionHandler:))]
        fn capture(
            &self,
            _: &WKWebView,
            site: &WKSecurityOrigin,
            frame: &WKFrameInfo,
            what: WKMediaCaptureType,
            answer: &DynBlock<dyn Fn(WKPermissionDecision)>,
        ) {
            let question = match what {
                WKMediaCaptureType::Camera => Question::Camera,
                WKMediaCaptureType::Microphone => Question::Microphone,
                _ => Question::Both,
            };
            let from = site_of(frame);
            let site = if from.1.is_empty() { from } else { named(site) };
            self.ask(question, &site, "", "", Reply::Capture(answer.copy()));
        }
    }

    impl Asker {
        /// 右クリックの「リンク先のファイルをダウンロード」など。Apple の文書に無い口で、WebKit が、あれば呼ぶ。
        #[unsafe(method(_webView:contextMenuDidCreateDownload:))]
        fn save_from_menu(&self, _: &WKWebView, download: &WKDownload) {
            stage::keep_download(download, self.page());
        }
    }
);

/// サイトの、見せる名前（ホストとポート）と、覚えるときの名前（オリジン）。
type Site = (String, String);

fn named(site: &WKSecurityOrigin) -> Site {
    // SAFETY: WebKit から渡された、生きているもの
    let (scheme, host, port) = unsafe { (site.protocol(), site.host(), site.port()) };
    let place = if port == 0 { host.to_string() } else { format!("{host}:{port}") };
    let origin = format!("{scheme}://{place}");
    (place, origin)
}

fn site_of(frame: &WKFrameInfo) -> Site {
    // SAFETY: WebKit から渡された、生きているもの
    let site = unsafe { frame.securityOrigin() };
    let (place, origin) = named(&site);
    if !place.is_empty() {
        return (place, origin);
    }
    // 名前を持たないもの（`Content-Security-Policy: sandbox` など）。どれも同じに見えるので、覚えられないようにする
    // SAFETY: 宣言では必ずあるが、無いことがある
    let request: Option<Retained<NSURLRequest>> = unsafe { msg_send![frame, request] };
    let host = request.and_then(|request| request.URL()?.host()).map(|host| host.to_string());
    (host.unwrap_or_default(), String::new())
}

impl Asker {
    pub fn new(
        page: Option<PageId>,
        opener: Option<PageId>,
        news: Sender<News>,
        main: MainThreadMarker,
    ) -> Retained<Self> {
        let (turn, waiting, closing, offer) = Default::default();
        let asked = Asked { page: Cell::new(page), opener, news, turn, waiting, closing, offer };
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

    /// ユーザー名とパスワードを聞く。`place` は、頼んでいるサーバー。
    pub fn ask_login(
        &self,
        place: &str,
        realm: &str,
        answer: RcBlock<dyn Fn(NSURLSessionAuthChallengeDisposition, *mut NSURLCredential)>,
    ) {
        self.ask(Question::Login, &(place.into(), String::new()), realm, "", Reply::Login(answer));
    }

    /// 別のアプリでリンクを開いてよいか聞く。開けるアプリが無ければ、何もしない。
    pub fn ask_app(&self, url: &NSURL, from: Option<&WKFrameInfo>) {
        let Some(app) = app_for(url) else { return };
        let site = from.map(site_of).unwrap_or_default();
        let link = url.absoluteString().map(|link| link.to_string()).unwrap_or_default();
        self.ask(Question::App, &site, &app, &link, Reply::App(url.retain()));
    }

    fn ask(&self, question: Question, (site, origin): &Site, text: &str, usual: &str, reply: Reply) {
        // 別のサイトの枠が、答えを待つ間に聞いてきたもの。見えているものを、差し替えさせない
        if self.ivars().waiting.borrow().is_some() {
            return reply.give(false, None);
        }
        let short = |text: &str| text.chars().take(LONGEST).collect::<String>();
        let (site, origin) = (site.clone(), origin.clone());
        let turn = self.ivars().turn.get() + 1;
        self.ivars().turn.set(turn);
        let asking = Asking { turn, question, site, origin, text: short(text), usual: short(usual) };
        self.ivars().waiting.replace(Some((asking, reply)));
        self.mark();
        self.page().into_iter().for_each(stage::report);
    }

    /// `turn` 番目に聞かれたことに答える。もう別のことを聞いていれば、答えない（許していないことを、許してしまう）。
    pub fn answer_to(&self, turn: u32, yes: bool, text: Option<String>) {
        if self.asking().is_some_and(|asking| asking.turn == turn) {
            self.answer(yes, text);
        }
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
            Self::Login(answer) => {
                let typed = text.filter(|_| yes);
                let (user, password) = typed.as_deref().and_then(|typed| typed.split_once('\n')).unwrap_or_default();
                let [user, password] = [user, password].map(NSString::from_str);
                let kept = NSURLCredentialPersistence::ForSession;
                let credential = NSURLCredential::credentialWithUser_password_persistence(&user, &password, kept);
                match yes {
                    true => answer.call((
                        NSURLSessionAuthChallengeDisposition::UseCredential,
                        Retained::as_ptr(&credential).cast_mut(),
                    )),
                    // 断ると、サーバーが返した「入れません」のページが出る
                    false => answer.call((NSURLSessionAuthChallengeDisposition::PerformDefaultHandling, null_mut())),
                }
            }
            Self::App(url) if yes => drop(NSWorkspace::sharedWorkspace().openURL(&url)),
            Self::App(_) => {}
            Self::Capture(answer) => {
                answer.call((if yes { WKPermissionDecision::Grant } else { WKPermissionDecision::Deny },));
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
