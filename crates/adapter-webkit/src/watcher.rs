//! ページ 1 つで起きることを受け取る。開いてよいかも、ここで決める。

use std::{
    cell::{Cell, RefCell},
    ffi::c_void,
    ptr::null_mut,
    sync::mpsc::Sender,
};

use block2::DynBlock;
use browser::{News, PageId, Problem, State};
use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    rc::Retained,
    runtime::{AnyObject, NSObject},
};
use objc2_app_kit::NSEventModifierFlags;
use objc2_foundation::{
    NSDictionary, NSError, NSKeyValueChangeKey, NSKeyValueObservingOptions, NSObjectNSKeyValueObserverRegistration,
    NSObjectProtocol, NSString, NSURL, NSURLRequest,
};
use objc2_web_kit::{
    WKNavigation, WKNavigationAction, WKNavigationActionPolicy, WKNavigationDelegate, WKNavigationResponse,
    WKNavigationResponsePolicy, WKNavigationType, WKUIDelegate, WKWebView, WKWebViewConfiguration, WKWindowFeatures,
};

use crate::stage;

/// 変わったら知らせてもらう、WKWebView の項目。
const WATCHED: [&str; 6] = ["URL", "title", "loading", "estimatedProgress", "canGoBack", "canGoForward"];

pub struct Watched {
    /// まだペインに入っていなければ None
    page: Cell<Option<PageId>>,
    news: Sender<News>,
    /// 開こうとしている URL。開けなかったときに見せ、読み直しで開く
    wanted: RefCell<String>,
    problem: RefCell<Option<Problem>>,
}

define_class!(
    // SAFETY: NSObject の子クラスにするのに、ほかの決まりは無い
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Watched]
    pub struct Watcher;

    // SAFETY: NSObject が実装している
    unsafe impl NSObjectProtocol for Watcher {}

    impl Watcher {
        #[unsafe(method(observeValueForKeyPath:ofObject:change:context:))]
        fn observe(
            &self,
            _: Option<&NSString>,
            _: Option<&AnyObject>,
            _: Option<&NSDictionary<NSKeyValueChangeKey, AnyObject>>,
            _: *mut c_void,
        ) {
            self.changed();
        }
    }

    // SAFETY: 引数と返す値の型は、WKNavigationDelegate の宣言と同じ
    unsafe impl WKNavigationDelegate for Watcher {
        #[unsafe(method(webView:decidePolicyForNavigationAction:decisionHandler:))]
        fn decide(&self, _: &WKWebView, action: &WKNavigationAction, answer: &DynBlock<dyn Fn(WKNavigationActionPolicy)>) {
            let allowed = self.allows(action);
            answer.call((if allowed { WKNavigationActionPolicy::Allow } else { WKNavigationActionPolicy::Cancel },));
        }

        #[unsafe(method(webView:decidePolicyForNavigationResponse:decisionHandler:))]
        fn receive(
            &self,
            _: &WKWebView,
            response: &WKNavigationResponse,
            answer: &DynBlock<dyn Fn(WKNavigationResponsePolicy)>,
        ) {
            // SAFETY: WebKit から渡された、生きているもの
            let (shown, main) = unsafe { (response.canShowMIMEType(), response.isForMainFrame()) };
            if !shown && main {
                self.fail(Problem::Content);
            }
            answer.call((if shown { WKNavigationResponsePolicy::Allow } else { WKNavigationResponsePolicy::Cancel },));
        }

        #[unsafe(method(webView:didStartProvisionalNavigation:))]
        fn start(&self, view: &WKWebView, _: Option<&WKNavigation>) {
            // SAFETY: WebKit から渡された、生きているもの
            if let Some(url) = unsafe { view.URL() } {
                self.ivars().wanted.replace(text(&url));
            }
        }

        #[unsafe(method(webView:didCommitNavigation:))]
        fn commit(&self, _: &WKWebView, _: Option<&WKNavigation>) {
            // 開けなかった理由は、次のものが出るまで見せておく
            self.ivars().problem.take();
            self.changed();
        }

        #[unsafe(method(webView:didFailProvisionalNavigation:withError:))]
        fn fail_to_open(&self, _: &WKWebView, _: Option<&WKNavigation>, error: &NSError) {
            if let Some(problem) = problem(error) {
                self.fail(problem);
            }
        }

        #[unsafe(method(webViewWebContentProcessDidTerminate:))]
        fn crash(&self, view: &WKWebView) {
            // SAFETY: WebKit から渡された、生きているもの
            if let Some(url) = unsafe { view.URL() } {
                self.ivars().wanted.replace(text(&url));
            }
            self.fail(Problem::Crashed);
        }
    }

    // SAFETY: 引数と返す値の型は、WKUIDelegate の宣言と同じ
    unsafe impl WKUIDelegate for Watcher {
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
        fn close(&self, _: &WKWebView) {
            self.page().into_iter().for_each(|page| self.tell(News::Closed(page)));
        }
    }
);

impl Watcher {
    pub fn new(page: Option<PageId>, news: Sender<News>, main: MainThreadMarker) -> Retained<Self> {
        let watched = Watched { page: Cell::new(page), news, wanted: RefCell::default(), problem: RefCell::default() };
        let watcher = Self::alloc(main).set_ivars(watched);
        // SAFETY: NSObject の init
        unsafe { msg_send![super(watcher), init] }
    }

    pub fn page(&self) -> Option<PageId> {
        self.ivars().page.get()
    }

    /// ペインに入れる。
    pub fn belong(&self, page: PageId) {
        self.ivars().page.set(Some(page));
    }

    pub fn want(&self, url: &str) {
        self.ivars().wanted.replace(url.into());
    }

    pub fn wanted(&self) -> String {
        self.ivars().wanted.borrow().clone()
    }

    pub fn problem(&self) -> Option<Problem> {
        self.ivars().problem.borrow().clone()
    }

    /// 開けなかったことを忘れる。
    pub fn forget(&self) {
        self.ivars().problem.take();
        self.changed();
    }

    pub fn tell(&self, news: News) {
        // 送れないのは、アプリが終わるとき
        let _ = self.ivars().news.send(news);
    }

    fn fail(&self, problem: Problem) {
        self.ivars().problem.replace(Some(problem));
        self.changed();
    }

    /// 今を、後で 1 回だけ知らせる（続けて変わるので、まとめる）。
    fn changed(&self) {
        if let Some(page) = self.page() {
            stage::report(page);
        }
    }

    pub fn watch(&self, view: &WKWebView) {
        for name in WATCHED {
            // SAFETY: 外すまで、どちらも `Page` が持っている
            unsafe {
                view.addObserver_forKeyPath_options_context(
                    self,
                    &NSString::from_str(name),
                    NSKeyValueObservingOptions::empty(),
                    null_mut(),
                )
            }
        }
    }

    pub fn unwatch(&self, view: &WKWebView) {
        for name in WATCHED {
            // SAFETY: `watch` で付けたもの
            unsafe { view.removeObserver_forKeyPath(self, &NSString::from_str(name)) }
        }
    }

    pub fn state(&self, view: &WKWebView) -> State {
        let problem = self.problem();
        // SAFETY: 画面のスレッドにいる。どれも読むだけ
        let (url, title, loading, progress, back, forward) = unsafe {
            (
                view.URL().map(|url| text(&url)).unwrap_or_default(),
                view.title().map(|title| title.to_string()).unwrap_or_default(),
                view.isLoading(),
                view.estimatedProgress(),
                view.canGoBack(),
                view.canGoForward(),
            )
        };
        let failed = problem.as_ref().is_some_and(|problem| *problem != Problem::Crashed);
        State {
            // 開けなければ、前のページが残っている。戻ると、それを見せる
            back: if failed { !url.is_empty() } else { back },
            url: if problem.is_some() || url.is_empty() { self.wanted() } else { url },
            title: if problem.is_some() { String::new() } else { title },
            loading,
            progress: (progress * 100.0) as u8,
            forward,
            problem,
        }
    }

    /// ページが開こうとしたもの（window.open と、新しいタブで開くリンク）のページを作り、タブに入れてもらう。
    fn open_tab(&self, settings: &WKWebViewConfiguration, action: &WKNavigationAction) -> Option<Retained<WKWebView>> {
        let from = self.page()?;
        // SAFETY: WebKit から渡された、生きているもの
        let (request, held) = unsafe { (action.request(), action.modifierFlags()) };
        let url = address(&request).filter(|url| is_open(url))?;
        // 開いたページと互いに話せるように、渡された設定のまま作って返す
        let (made, view) = stage::spare(settings, &url)?;
        let behind = held.contains(NSEventModifierFlags::Command);
        self.tell(News::Open { from, url, behind, made: Some(made) });
        Some(view)
    }

    /// 移ってよいか。別のタブで開くものは、ここから頼んで、移らない。
    fn allows(&self, action: &WKNavigationAction) -> bool {
        // SAFETY: WebKit から渡された、生きているもの
        let (request, target, kind, held, button) = unsafe {
            (
                action.request(),
                action.targetFrame(),
                action.navigationType(),
                action.modifierFlags(),
                action.buttonNumber(),
            )
        };
        let Some(url) = address(&request) else { return false };
        // SAFETY: 同じ
        let whole = target.as_ref().is_none_or(|frame| unsafe { frame.isMainFrame() });
        if !is_open(&url) && (whole || !is_inner(&url)) {
            return false;
        }
        // ⌘ を押しながらのクリックと、中ボタン。新しいタブで開くリンクは、`open` に届く
        let aside = held.contains(NSEventModifierFlags::Command) || button == MIDDLE;
        if kind != WKNavigationType::LinkActivated || !aside || target.is_none() {
            return true;
        }
        let behind = !held.contains(NSEventModifierFlags::Shift);
        self.page().into_iter().for_each(|from| self.tell(News::Open { from, url: url.clone(), behind, made: None }));
        false
    }
}

/// 中ボタンの番号（`WKNavigationAction` の `buttonNumber`）。
const MIDDLE: isize = 4;

pub fn text(url: &NSURL) -> String {
    url.absoluteString().map(|url| url.to_string()).unwrap_or_default()
}

fn address(request: &NSURLRequest) -> Option<String> {
    request.URL().map(|url| text(&url))
}

fn starts(url: &str, schemes: &[&str]) -> bool {
    url.split_once(':').is_some_and(|(scheme, _)| schemes.contains(&scheme.to_ascii_lowercase().as_str()))
}

/// タブで開いてよいもの。手元のファイル（`file:`）と、ほかのアプリを開くもの（`mailto:` など）は、開かない。
fn is_open(url: &str) -> bool {
    starts(url, &["http", "https", "blob"]) || url == "about:blank"
}

/// ページの中の枠でだけ、開いてよいもの。タブで開くと、偽のページを本物に見せるのに使える。
fn is_inner(url: &str) -> bool {
    starts(url, &["about", "data", "javascript"])
}

/// 見せる失敗。取りやめただけなら None。
fn problem(error: &NSError) -> Option<Problem> {
    let (domain, code) = (error.domain().to_string(), error.code());
    let found = match (domain.as_str(), code) {
        // 取りやめた。ほかのもの（ダウンロードなど）に変わった
        ("NSURLErrorDomain", -999) | ("WebKitErrorDomain", 102 | 204) => return None,
        ("NSURLErrorDomain", -1003 | -1006) => Problem::Unknown,
        ("NSURLErrorDomain", -1004) => Problem::Refused,
        ("NSURLErrorDomain", -1009) => Problem::Offline,
        ("NSURLErrorDomain", -1001) => Problem::Timeout,
        ("NSURLErrorDomain", -1206..=-1200) => Problem::Certificate,
        _ => Problem::Failed(format!("{domain} {code}: {}", error.localizedDescription())),
    };
    Some(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_pages_on_the_web_are_opened_as_a_tab() {
        for url in ["http://a.example/", "HTTPS://a.example/", "blob:https://a.example/1", "about:blank"] {
            assert!(is_open(url), "{url}");
        }
        for url in [
            "file:///etc/passwd",
            "data:text/html,x",
            "javascript:1",
            "tauri://localhost",
            "plugin://x/",
            "ipc://localhost",
            "mailto:a@b",
            "about:srcdoc",
            "",
        ] {
            assert!(!is_open(url), "{url}");
        }
        for url in ["file:///etc/passwd", "tauri://localhost", "plugin://x/", "ipc://localhost", "mailto:a@b"] {
            assert!(!is_inner(url), "{url}");
        }
    }
}
