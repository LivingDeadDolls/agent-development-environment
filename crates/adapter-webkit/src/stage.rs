//! 動いているページの全部。画面のスレッドにだけある。

use std::{
    cell::RefCell,
    collections::BTreeMap,
    ptr::NonNull,
    sync::mpsc::Sender,
    time::{Duration, Instant},
};

use block2::RcBlock;
use browser::{Act, Hole, News, PageId, Problem, Rect, State};
use dispatch2::{DispatchQueue, DispatchTime};
use objc2::{AnyThread, MainThreadMarker, MainThreadOnly, rc::Retained, runtime::ProtocolObject};
use objc2_app_kit::{
    NSAutoresizingMaskOptions as Sizing, NSView, NSWindowDidBecomeKeyNotification, NSWindowDidResignKeyNotification,
    NSWindowOrderingMode as Order,
};
use objc2_foundation::{
    NSBundle, NSNotification, NSNotificationCenter, NSNumber, NSObjectNSKeyValueCoding, NSPoint, NSRect, NSSize,
    NSString, NSURL, NSURLRequest, NSUUID, ns_string,
};
use objc2_web_kit::{WKNavigation, WKWebView, WKWebViewConfiguration, WKWebsiteDataStore};

use crate::{
    asker::Asker,
    downloads::Downloads,
    tools,
    view::{Door, PageView, cover, has_keyboard},
    watcher::Watcher,
};

/// Cookie などの置き場所の名前。変えると、サインインが全部消える。画面（Tauri の webview）のものとも、普段のブラウザーとも別になる。
const STORE: &str = "C052BD3E-3773-47A1-BD8D-F1B8F3EEE6BA";
/// まだ見せていないページの大きさ。
const USUAL: NSSize = NSSize { width: 1280.0, height: 800.0 };

thread_local! {
    static STAGE: RefCell<Option<Stage>> = const { RefCell::new(None) };
}

/// 見せていないページを、最後に使ってから動かしておく時間。続けて操作している間は、休ませない。
const AWAKE: Duration = Duration::from_secs(60);

pub struct Stage {
    pub main: MainThreadMarker,
    /// 画面（Tauri の webview）
    screen: Retained<WKWebView>,
    /// 画面の親。ページは、この中の、画面より下に置く
    parent: Retained<NSView>,
    pages: BTreeMap<PageId, Page>,
    /// ページが自分で開いた、まだペインに入っていないページ
    spare: BTreeMap<u32, Page>,
    /// 最後に作った、spare の番号
    last: u32,
    downloads: Retained<Downloads>,
    news: Sender<News>,
}

struct Page {
    view: Retained<PageView>,
    /// ページを入れて、窓に置くもの
    frame: Retained<NSView>,
    /// 画面の上に置く扉
    door: Retained<Door>,
    asker: Retained<Asker>,
    watcher: Retained<Watcher>,
    /// 最後に知らせた今
    told: State,
    /// 見せずに動かし始めたか、最後に使ったとき。見せていれば None
    awake: Option<Instant>,
}

impl Drop for Page {
    fn drop(&mut self) {
        self.asker.answer(false, None);
        self.watcher.unwatch(&self.view);
        self.door.removeFromSuperview();
        self.frame.removeFromSuperview();
    }
}

/// 画面のスレッドで、頼まれた順に行う。画面がまだ無ければ、何もしない。
pub fn later(act: impl FnOnce(&mut Stage) + Send + 'static) {
    DispatchQueue::main().exec_async(move || {
        STAGE.with_borrow_mut(|stage| stage.as_mut().map(act));
    });
}

/// ページの今を、変わっていれば知らせる。
pub fn report(page: PageId) {
    later(move |stage| stage.report(page));
}

fn doze_later(page: PageId, after: Duration) {
    let when = DispatchTime::try_from(after).unwrap_or(DispatchTime::FOREVER);
    let _ = DispatchQueue::main().after(when, move || {
        STAGE.with_borrow_mut(|stage| stage.as_mut().map(|stage| stage.doze(page)));
    });
}

/// `opener` のページが開くページを、渡された設定で作る。
pub fn spare(settings: &WKWebViewConfiguration, url: &str, opener: PageId) -> Option<(u32, Retained<WKWebView>)> {
    // ページから頼まれたときは、ほかのことをしている途中ではない
    STAGE.with(|stage| stage.try_borrow_mut().ok()?.as_mut().map(|stage| stage.make_spare(settings, url, opener)))
}

pub fn attach(screen: Retained<WKWebView>, news: Sender<News>, main: MainThreadMarker) {
    // SAFETY: 画面のスレッドにいる。窓に入っている間、親は変わらない
    let Some(parent) = (unsafe { screen.superview() }) else {
        return log::error!("the screen is not in a window");
    };
    // 画面の、何も塗っていない所を透かす。穴を開けてからでは、1 瞬だけ白くなる
    // SAFETY: WebKit が読む、真偽の項目
    unsafe { screen.setValue_forKey(Some(&NSNumber::new_bool(false)), ns_string!("drawsBackground")) };
    watch_window(&screen);
    let ((pages, spare), downloads) = (Default::default(), Downloads::new(news.clone(), main));
    STAGE.set(Some(Stage { main, screen, parent, pages, spare, last: 0, downloads, news }));
}

/// 窓を使い始めたことと、使わなくなったこと（ほかのアプリや、ファイルを選ぶ画面に移った）を受け取る。
fn watch_window(screen: &WKWebView) {
    let window = screen.window();
    // SAFETY: AppKit が持つ、変わらない文字列
    let both = unsafe { [(NSWindowDidBecomeKeyNotification, true), (NSWindowDidResignKeyNotification, false)] };
    for (name, used) in both {
        let told = RcBlock::new(move |_: NonNull<NSNotification>| later(move |stage| stage.use_window(used)));
        let center = NSNotificationCenter::defaultCenter();
        // SAFETY: 窓は、アプリが終わるまである。渡した所（画面のスレッド）で呼ばれる
        unsafe {
            center.addObserverForName_object_queue_usingBlock(
                Some(name),
                window.as_deref().map(|w| w.as_ref()),
                None,
                &told,
            )
        };
    }
}

impl Stage {
    fn settings(&self) -> Retained<WKWebViewConfiguration> {
        // SAFETY: 画面のスレッドにいる。渡すものは、どれも決まった型
        unsafe {
            let settings = WKWebViewConfiguration::new(self.main);
            let name = NSUUID::initWithUUIDString(NSUUID::alloc(), &NSString::from_str(STORE)).expect("a fixed name");
            let store = WKWebsiteDataStore::dataStoreForIdentifier(&name, self.main);
            settings.setWebsiteDataStore(&store);
            // 無いと、Safari ではないものとして断るサイトがある
            let name = format!("Version/{} Safari/605.1.15", safari());
            settings.setApplicationNameForUserAgent(Some(&NSString::from_str(&name)));
            let preferences = settings.preferences();
            // 押してもいないのに開くものを止める
            preferences.setJavaScriptCanOpenWindowsAutomatically(false);
            preferences.setElementFullscreenEnabled(true);
            preferences.setTabFocusesLinks(true);
            tools::install(&settings.userContentController(), self.main);
            settings
        }
    }

    fn make(&self, page: Option<PageId>, opener: Option<PageId>, settings: &WKWebViewConfiguration) -> Page {
        let whole = NSRect::new(NSPoint::ZERO, USUAL);
        let asker = Asker::new(page, opener, self.news.clone(), self.main);
        let watcher = Watcher::new(asker.clone(), self.downloads.clone(), self.main);
        let view = PageView::new(whole, settings, asker.clone(), self.main);
        let frame = NSView::initWithFrame(NSView::alloc(self.main), whole);
        frame.setClipsToBounds(true);
        for one in [&view as &NSView, &frame] {
            // 窓の大きさを変えている間、画面から次の場所が届くまでのすき間を減らす
            one.setAutoresizingMask(Sizing::ViewWidthSizable | Sizing::ViewHeightSizable);
        }
        frame.addSubview(&view);
        let door = Door::new(frame.clone(), self.main);
        door.setAutoresizingMask(Sizing::ViewWidthSizable | Sizing::ViewHeightSizable);
        // SAFETY: 画面のスレッドにいる。watcher と asker は、view より長く `Page` が持つ
        unsafe {
            view.setAllowsBackForwardNavigationGestures(true);
            view.setAllowsMagnification(true);
            view.setNavigationDelegate(Some(ProtocolObject::from_ref(&*watcher)));
            view.setUIDelegate(Some(ProtocolObject::from_ref(&*asker)));
        }
        watcher.watch(&view);
        Page { view, frame, door, asker, watcher, told: State::default(), awake: None }
    }

    fn make_spare(
        &mut self,
        settings: &WKWebViewConfiguration,
        url: &str,
        opener: PageId,
    ) -> (u32, Retained<WKWebView>) {
        let page = self.make(None, Some(opener), settings);
        page.watcher.want(url);
        let view = page.view.clone().into_super();
        self.last += 1;
        self.spare.insert(self.last, page);
        (self.last, view)
    }

    pub fn adopt(&mut self, made: u32, id: Option<PageId>) {
        let (Some(page), Some(id)) = (self.spare.remove(&made), id) else { return };
        page.asker.belong(id);
        self.pages.insert(id, page);
        self.report(id);
    }

    pub fn load(&mut self, id: PageId, url: &str) {
        if !self.pages.contains_key(&id) {
            let page = self.make(Some(id), None, &self.settings());
            self.pages.insert(id, page);
        }
        let Page { view, asker, watcher, .. } = &self.pages[&id];
        // 答えを待っている間は、移れない
        asker.answer(false, None);
        watcher.want(url);
        watcher.expect(open(view, url));
        self.report(id);
    }

    fn report(&mut self, id: PageId) {
        let Some(page) = self.pages.get_mut(&id) else { return };
        let state = page.watcher.state(&page.view);
        if state != page.told {
            page.told = state.clone();
            page.asker.tell(News::State(id, state));
        }
    }

    pub fn act(&mut self, id: PageId, act: Act) {
        let Some(Page { view, asker, watcher, .. }) = self.pages.get(&id) else { return };
        // 答えを待っている間は、移れない
        asker.answer(false, None);
        let problem = watcher.problem();
        // SAFETY: 画面のスレッドにいる
        unsafe {
            // まだ何も出ていないものは、開き直す
            let failed = problem.is_some() || view.URL().is_none();
            match act {
                Act::Stop => view.stopLoading(),
                // 開けなかったものは、まだ「前のページ」の一覧に入っていない。隠れている前のページを出すだけ
                Act::Back if problem.is_some_and(|problem| problem != Problem::Crashed) => watcher.forget(),
                Act::Back => watcher.expect(view.goBack()),
                Act::Forward => watcher.expect(view.goForward()),
                Act::Reload | Act::Refresh if failed => watcher.expect(open(view, &watcher.wanted())),
                Act::Reload => watcher.expect(view.reload()),
                Act::Refresh => watcher.expect(view.reloadFromOrigin()),
            }
        }
    }

    pub fn answer(&self, id: PageId, yes: bool, text: Option<String>) {
        if let Some(page) = self.pages.get(&id) {
            page.asker.answer(yes, text);
        }
    }

    /// 窓を使っていない間は、打ったものはページに届かない。
    fn use_window(&self, used: bool) {
        if let Some((id, page)) = self.pages.iter().find(|(_, page)| has_keyboard(&page.frame)) {
            page.asker.tell(News::Focus(used.then_some(*id)));
        }
    }

    pub fn place(&mut self, holes: &[Hole], over: &[Rect], covered: bool) {
        // SAFETY: 画面のスレッドにいる
        let zoom = unsafe { self.screen.pageZoom() };
        let height = self.parent.frame().size.height;
        // 画面は左上から数え、窓は左下から数える
        let at = |Rect { x, y, width, height: tall }: &Rect| {
            let (width, tall) = (width * zoom, tall * zoom);
            NSRect::new(NSPoint::new(x * zoom, height - y * zoom - tall), NSSize::new(width, tall))
        };
        cover(covered, over.iter().map(at).collect());
        // 見せずに動かしているもの（CLI が操作している）は、そのまま
        let left = |(id, page): (&PageId, &Page)| {
            let gone = page.awake.is_none() && holes.iter().all(|hole| hole.page() != *id);
            gone.then_some(*id)
        };
        let hidden: Vec<_> = self.pages.iter().filter_map(left).collect();
        hidden.iter().for_each(|id| self.hide(*id));
        for hole in holes {
            let Some(Page { frame, door, awake, .. }) = self.pages.get_mut(&hole.page()) else { continue };
            if awake.take().is_some() {
                frame.removeFromSuperview();
                frame.setAlphaValue(1.0);
            }
            let at = at(&hole.at);
            frame.setFrame(at);
            door.setFrame(at);
            // SAFETY: 画面のスレッドにいる
            if unsafe { frame.superview() }.is_none() {
                self.parent.addSubview_positioned_relativeTo(frame, Order::Below, Some(&self.screen));
                self.parent.addSubview_positioned_relativeTo(door, Order::Above, Some(&self.screen));
            }
        }
    }

    /// 使うページ。見せていなければ、窓の一番下に、見えない形で置いて動かす（窓に無いページは、WebKit が休ませる）。
    pub fn wake(&mut self, id: PageId) -> Option<Retained<PageView>> {
        let Page { view, frame, awake, .. } = self.pages.get_mut(&id)?;
        // SAFETY: 画面のスレッドにいる
        if awake.is_some() || unsafe { frame.superview() }.is_none() {
            if awake.replace(Instant::now()).is_none() {
                frame.setAlphaValue(0.0);
                self.parent.addSubview_positioned_relativeTo(frame, Order::Below, None);
            }
            doze_later(id, AWAKE);
        }
        Some(view.clone())
    }

    /// しばらく使っていなければ、休ませる。
    fn doze(&mut self, id: PageId) {
        let Some(page) = self.pages.get_mut(&id) else { return };
        match page.awake.map(|since| AWAKE.checked_sub(since.elapsed()).filter(|left| !left.is_zero())) {
            Some(Some(left)) => doze_later(id, left),
            Some(None) => {
                page.awake = None;
                page.frame.removeFromSuperview();
                page.frame.setAlphaValue(1.0);
            }
            None => {}
        }
    }

    fn hide(&self, id: PageId) {
        let Some(Page { frame, door, .. }) = self.pages.get(&id) else { return };
        if has_keyboard(frame) {
            self.enter_screen();
        }
        // 窓から外すと、WebKit は、中の処理を休ませる
        door.removeFromSuperview();
        frame.removeFromSuperview();
    }

    fn enter_screen(&self) {
        if let Some(window) = self.screen.window() {
            window.makeFirstResponder(Some(&self.screen));
        }
    }

    pub fn focus(&self, id: Option<PageId>) {
        match id {
            // ほかの所で打っているものを、奪わない
            None if self.pages.values().any(|page| has_keyboard(&page.frame)) => self.enter_screen(),
            None => {}
            Some(id) => {
                let view = self.pages.get(&id).map(|page| &page.view);
                if let Some((view, window)) = view.and_then(|view| Some((view, view.window()?))) {
                    window.makeFirstResponder(Some(view));
                }
            }
        }
    }

    pub fn close(&mut self, id: PageId) {
        self.hide(id);
        self.pages.remove(&id);
    }
}

fn open(view: &WKWebView, url: &str) -> Option<Retained<WKNavigation>> {
    let Some(url) = NSURL::URLWithString(&NSString::from_str(url)) else {
        log::error!("cannot read an address");
        return None;
    };
    // SAFETY: 画面のスレッドにいる
    unsafe { view.loadRequest(&NSURLRequest::requestWithURL(&url)) }
}

/// Safari の版。名乗り方を、この Mac の Safari とそろえる。
fn safari() -> String {
    let app = NSBundle::bundleWithPath(ns_string!("/Applications/Safari.app"));
    let version = app.and_then(|app| app.objectForInfoDictionaryKey(ns_string!("CFBundleShortVersionString")));
    let version = version.and_then(|version| version.downcast::<NSString>().ok());
    version.map_or_else(|| "18.0".into(), |version| version.to_string())
}
