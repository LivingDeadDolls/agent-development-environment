//! ページ 1 つの移動を受け取る。開いてよいかも、ここで決める。

use std::{
    cell::{Cell, RefCell},
    collections::BTreeSet,
    ffi::c_void,
    ptr::null_mut,
    rc::Rc,
};

use block2::DynBlock;
use browser::{News, Problem, State};
use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    rc::Retained,
    runtime::{AnyObject, NSObject},
};
use objc2_app_kit::NSEventModifierFlags;
use objc2_foundation::{
    NSDictionary, NSError, NSHTTPURLResponse, NSKeyValueChangeKey, NSKeyValueObservingOptions,
    NSObjectNSKeyValueObserverRegistration, NSObjectProtocol, NSString, NSURL, NSURLAuthenticationChallenge,
    NSURLAuthenticationMethodHTTPBasic, NSURLAuthenticationMethodHTTPDigest, NSURLAuthenticationMethodNTLM,
    NSURLAuthenticationMethodServerTrust, NSURLCredential, NSURLRequest, NSURLSessionAuthChallengeDisposition,
    ns_string,
};
use objc2_web_kit::{
    WKDownload, WKNavigation, WKNavigationAction, WKNavigationActionPolicy, WKNavigationDelegate, WKNavigationResponse,
    WKNavigationResponsePolicy, WKNavigationType, WKWebView,
};

use crate::{asker::Asker, downloads::Downloads, private, stage, view::PageView};

/// 変わったら知らせてもらう、WKWebView の項目。
const WATCHED: [&str; 7] =
    ["URL", "title", "loading", "estimatedProgress", "canGoBack", "canGoForward", private::SOUND];

pub struct Watched {
    asker: Retained<Asker>,
    downloads: Retained<Downloads>,
    /// 開こうとしている URL。開けなかったときに見せ、読み直しで開く
    wanted: RefCell<String>,
    problem: RefCell<Option<Problem>>,
    /// 利用者が頼んだ移動
    asked: RefCell<Option<Retained<WKNavigation>>>,
    /// ページが自分で、ほかへ移ろうとしている。その間も、見えているのは前のページ
    leaving: Cell<bool>,
    /// 証明書を確かめないサーバー（`<ホスト>:<ポート>`）。どのページも、同じものを見る
    trusted: Trusted,
}

pub type Trusted = Rc<RefCell<BTreeSet<String>>>;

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
            // SAFETY: WebKit から渡された、生きているもの
            let (saves, request) = unsafe { (action.shouldPerformDownload(), action.request()) };
            let policy = match saves {
                true if address(&request).is_some_and(|url| is_saved(&url)) => WKNavigationActionPolicy::Download,
                false if self.allows(action) => WKNavigationActionPolicy::Allow,
                _ => WKNavigationActionPolicy::Cancel,
            };
            answer.call((policy,));
        }

        #[unsafe(method(webView:decidePolicyForNavigationResponse:decisionHandler:))]
        fn receive(
            &self,
            _: &WKWebView,
            response: &WKNavigationResponse,
            answer: &DynBlock<dyn Fn(WKNavigationResponsePolicy)>,
        ) {
            // SAFETY: WebKit から渡された、生きているもの
            let (shown, response) = unsafe { (response.canShowMIMEType(), response.response()) };
            let kind = response.downcast::<NSHTTPURLResponse>().ok();
            let kind = kind.and_then(|response| response.valueForHTTPHeaderField(ns_string!("Content-Disposition")));
            let saved = kind.is_some_and(|kind| kind.to_string().to_ascii_lowercase().starts_with("attachment"));
            let show = shown && !saved;
            answer.call((if show { WKNavigationResponsePolicy::Allow } else { WKNavigationResponsePolicy::Download },));
        }

        #[unsafe(method(webView:navigationAction:didBecomeDownload:))]
        fn save_link(&self, view: &WKWebView, _: &WKNavigationAction, download: &WKDownload) {
            self.save(view, download);
        }

        #[unsafe(method(webView:navigationResponse:didBecomeDownload:))]
        fn save_page(&self, view: &WKWebView, _: &WKNavigationResponse, download: &WKDownload) {
            self.save(view, download);
        }

        #[unsafe(method(webView:didStartProvisionalNavigation:))]
        fn start(&self, view: &WKWebView, navigation: Option<&WKNavigation>) {
            let Watched { wanted, asked, leaving, .. } = self.ivars();
            leaving.set(asked.take().as_deref() != navigation);
            // SAFETY: WebKit から渡された、生きているもの
            if let Some(url) = unsafe { view.URL() } {
                wanted.replace(text(&url));
            }
        }

        #[unsafe(method(webView:didCommitNavigation:))]
        fn commit(&self, view: &WKWebView, _: Option<&WKNavigation>) {
            self.ivars().leaving.set(false);
            // 前のページのもの
            self.ivars().asker.answer(false, None);
            self.ivars().asker.offer(None);
            if let Some(view) = view.downcast_ref::<PageView>() {
                view.hover(None);
            }
            // 開けなかった理由は、次のものが出るまで見せておく
            self.ivars().problem.take();
            self.changed();
        }

        #[unsafe(method(webView:didFailProvisionalNavigation:withError:))]
        fn fail_to_open(&self, _: &WKWebView, _: Option<&WKNavigation>, error: &NSError) {
            self.ivars().leaving.set(false);
            match problem(error) {
                Some(problem) => self.fail(problem),
                None => self.changed(),
            }
        }

        #[unsafe(method(webView:didReceiveAuthenticationChallenge:completionHandler:))]
        fn challenge(
            &self,
            _: &WKWebView,
            challenge: &NSURLAuthenticationChallenge,
            answer: &DynBlock<dyn Fn(NSURLSessionAuthChallengeDisposition, *mut NSURLCredential)>,
        ) {
            let space = challenge.protectionSpace();
            let (place, method) = (format!("{}:{}", space.host(), space.port()), space.authenticationMethod());
            // SAFETY: Foundation が持つ、変わらない文字列
            let [server, basic, digest, ntlm] = unsafe {
                [
                    NSURLAuthenticationMethodServerTrust,
                    NSURLAuthenticationMethodHTTPBasic,
                    NSURLAuthenticationMethodHTTPDigest,
                    NSURLAuthenticationMethodNTLM,
                ]
            };
            let trusted = self.ivars().trusted.borrow().contains(&place);
            if &*method == server && trusted && let Some(credential) = private::trust(&space) {
                let credential = Retained::as_ptr(&credential).cast_mut();
                return answer.call((NSURLSessionAuthChallengeDisposition::UseCredential, credential));
            }
            // 間違えたら聞き直す。やめるまで続ける
            if [basic, digest, ntlm].contains(&&*method) {
                let realm = space.realm().map(|realm| realm.to_string()).unwrap_or_default();
                return self.ivars().asker.ask_login(&place, &realm, answer.copy());
            }
            answer.call((NSURLSessionAuthChallengeDisposition::PerformDefaultHandling, null_mut()));
        }

        #[unsafe(method(webViewWebContentProcessDidTerminate:))]
        fn crash(&self, view: &WKWebView) {
            // SAFETY: WebKit から渡された、生きているもの
            if let Some(url) = unsafe { view.URL() } {
                self.ivars().wanted.replace(text(&url));
            }
            // 答えを待っているスクリプトは、もう無い
            self.ivars().asker.answer(false, None);
            self.fail(Problem::Crashed);
        }
    }
);

impl Watcher {
    pub fn new(
        asker: Retained<Asker>,
        downloads: Retained<Downloads>,
        trusted: Trusted,
        main: MainThreadMarker,
    ) -> Retained<Self> {
        let (wanted, problem, asked, leaving) = Default::default();
        let watched = Watched { asker, downloads, wanted, problem, asked, leaving, trusted };
        let watcher = Self::alloc(main).set_ivars(watched);
        // SAFETY: NSObject の init
        unsafe { msg_send![super(watcher), init] }
    }

    pub fn want(&self, url: &str) {
        self.ivars().wanted.replace(url.into());
    }

    /// 利用者が頼んだ移動。始まったときから、行き先を見せてよい。
    pub fn expect(&self, navigation: Option<Retained<WKNavigation>>) {
        self.ivars().asked.replace(navigation);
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

    fn fail(&self, problem: Problem) {
        self.ivars().problem.replace(Some(problem));
        self.changed();
    }

    /// 今を、後で 1 回だけ知らせる（続けて変わるので、まとめる）。
    fn changed(&self) {
        if let Some(page) = self.ivars().asker.page() {
            stage::report(page);
        }
    }

    fn save(&self, view: &WKWebView, download: &WKDownload) {
        let Watched { asker, downloads, .. } = self.ivars();
        // SAFETY: 画面のスレッドにいる。読むだけ
        let empty = unsafe { view.backForwardList().currentItem() }.is_none();
        // ダウンロードのために開いた、空のタブ。もう用が無い
        let home = asker.opener().filter(|_| empty);
        downloads.keep(download, home.or(asker.page()));
        if home.is_some() {
            asker.close();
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
                match self.ivars().leaving.get() {
                    // 行き先を見せると、答えないサーバーへ移ろうとし続けて、偽の中身を本物に見せられる
                    true => view.backForwardList().currentItem().map_or("about:blank".into(), |item| text(&item.URL())),
                    false => view.URL().map(|url| text(&url)).unwrap_or_default(),
                },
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
            asking: self.ivars().asker.asking(),
            sound: private::has_sound(view),
            // この 2 つは、`Stage` が知っている
            muted: false,
            apart: false,
        }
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
            // 押したときだけ。開いただけで、ほかのアプリを出させない（`LinkActivated` は、スクリプトの `click()` でも付く）
            if let Some(url) = request.URL().filter(|_| private::is_by_user(action) && is_app(&url)) {
                // SAFETY: 同じ
                self.ivars().asker.ask_app(&url, unsafe { action.sourceFrame() }.as_deref());
            }
            return false;
        }
        // ⌘ を押しながらのクリックと、中ボタン。新しいタブで開くリンクは、`Asker` に届く
        let aside = held.contains(NSEventModifierFlags::Command) || button == MIDDLE;
        if kind != WKNavigationType::LinkActivated || !aside || target.is_none() {
            return true;
        }
        let behind = !held.contains(NSEventModifierFlags::Shift);
        let asker = &self.ivars().asker;
        if let Some(from) = asker.page() {
            asker.tell(News::Open { from, url, behind, made: None });
        }
        false
    }
}

/// 中ボタンの番号（`WKNavigationAction` の `buttonNumber`）。
const MIDDLE: isize = 4;

pub fn text(url: &NSURL) -> String {
    url.absoluteString().map(|url| url.to_string()).unwrap_or_default()
}

pub fn address(request: &NSURLRequest) -> Option<String> {
    request.URL().map(|url| text(&url))
}

fn starts(url: &str, schemes: &[&str]) -> bool {
    url.split_once(':').is_some_and(|(scheme, _)| schemes.contains(&scheme.to_ascii_lowercase().as_str()))
}

/// タブで開いてよいもの。手元のファイル（`file:`）と、ほかのアプリを開くもの（`mailto:` など）は、開かない。
pub fn is_open(url: &str) -> bool {
    starts(url, &["http", "https", "blob"]) || url == "about:blank"
}

/// ほかのアプリで開くもの（`mailto:` など）。中のことば（`javascript:` など）と、手元のファイルは、渡さない。
fn is_app(url: &str) -> bool {
    let own = ["http", "https", "blob", "data", "about", "javascript", "file", "ws", "wss", "tauri", "plugin", "ipc"];
    url.contains(':') && !starts(url, &own)
}

/// ダウンロードしてよいもの。`blob:` と `data:` は、ページが作ったファイル。
fn is_saved(url: &str) -> bool {
    starts(url, &["http", "https", "blob", "data"])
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
            assert!(!is_inner(url) && !is_saved(url), "{url}");
        }
        let apps = ["mailto:a@b", "vscode://file/a", "file:///etc/passwd", "javascript:1", "tauri://localhost", "x"];
        assert_eq!(apps.map(is_app), [true, true, false, false, false, false]);
    }
}
