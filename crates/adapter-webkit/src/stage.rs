//! 動いているページの全部。画面のスレッドにだけある。

use std::{
    cell::RefCell,
    collections::BTreeMap,
    path::PathBuf,
    ptr::{NonNull, null_mut},
    sync::mpsc::Sender,
    time::{Duration, Instant},
};

use block2::RcBlock;
use browser::{Act, Hole, Look, News, PageId, Problem, Rect, Scheme, State, Store};
use dispatch2::{DispatchQueue, DispatchTime};
use objc2::{MainThreadMarker, MainThreadOnly, rc::Retained, runtime::ProtocolObject};
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua, NSAppearanceNameDarkAqua,
    NSAutoresizingMaskOptions as Sizing, NSPrintInfo, NSView, NSWindowDidBecomeKeyNotification,
    NSWindowDidResignKeyNotification, NSWindowOrderingMode as Order,
};
use objc2_foundation::{
    NSNotification, NSNotificationCenter, NSNumber, NSObjectNSKeyValueCoding, NSPoint, NSRect, NSSize, NSString, NSURL,
    NSURLRequest, ns_string,
};
use objc2_web_kit::{WKDownload, WKNavigation, WKWebView, WKWebViewConfiguration};

use crate::{
    apart::{self, Apart},
    asker::Asker,
    downloads::Downloads,
    private,
    settings::{phone, settings},
    view::{Door, PageView, cover, has_keyboard},
    watcher::{Trusted, Watcher},
};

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
    pub downloads: Retained<Downloads>,
    trusted: Trusted,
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
    look: Look,
    muted: bool,
    /// 最後に知らせた今
    told: State,
    /// 見せずに動かし始めたか、最後に使ったとき。見せていれば None
    awake: Option<Instant>,
    /// 別の窓に出していれば、それ
    window: Option<Retained<Apart>>,
}

impl Page {
    /// 置いた所と見え方に合わせて、ページの 1px の大きさを決める。
    fn fit(&self) {
        let zoom = match self.look.size {
            Some((width, _)) => self.frame.frame().size.width / f64::from(width.max(1)),
            None => f64::from(self.look.zoom) / 100.0,
        };
        // SAFETY: 画面のスレッドにいる
        unsafe {
            if (self.view.pageZoom() - zoom).abs() > 0.001 {
                self.view.setPageZoom(zoom);
            }
        }
    }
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

/// 続いているダウンロードの進みを、終わるまで知らせ続ける。
pub fn watch_downloads() {
    let when = DispatchTime::try_from(Duration::from_millis(300)).unwrap_or(DispatchTime::FOREVER);
    let _ = DispatchQueue::main().after(when, || {
        let downloads = STAGE.with_borrow(|stage| stage.as_ref().map(|stage| stage.downloads.clone()));
        if downloads.is_some_and(|downloads| downloads.tell_all()) {
            watch_downloads();
        }
    });
}

/// 右クリックのメニューから始まったダウンロードを、受け持つ。
pub fn keep_download(download: &WKDownload, page: Option<PageId>) {
    let downloads = STAGE.with(|stage| stage.try_borrow().ok()?.as_ref().map(|stage| stage.downloads.clone()));
    downloads.into_iter().for_each(|downloads| downloads.keep(download, page));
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
    let (pages, spare, trusted) = Default::default();
    let downloads = Downloads::new(news.clone(), main);
    STAGE.set(Some(Stage { main, screen, parent, pages, spare, last: 0, downloads, trusted, news }));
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
    fn make(&self, page: Option<PageId>, opener: Option<PageId>, settings: &WKWebViewConfiguration) -> Page {
        let whole = NSRect::new(NSPoint::ZERO, USUAL);
        let asker = Asker::new(page, opener, self.news.clone(), self.main);
        let watcher = Watcher::new(asker.clone(), self.downloads.clone(), self.trusted.clone(), self.main);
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
        let (look, muted, told, awake, window) = Default::default();
        Page { view, frame, door, asker, watcher, look, muted, told, awake, window }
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

    pub fn load(&mut self, id: PageId, url: &str, store: &Store, look: Look) {
        if !self.pages.contains_key(&id) {
            let page = self.make(Some(id), None, &settings(store, self.main));
            self.pages.insert(id, page);
            // 名乗り方は、読み込み始めるときに決まる。今を知らせるのは、読み込み始めてから（読み終えたと間違われる）
            self.dress(id, look);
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
        let state = State { muted: page.muted, apart: page.window.is_some(), ..page.watcher.state(&page.view) };
        if let Some(window) = &page.window {
            window.setTitle(&NSString::from_str(if state.title.is_empty() { &state.url } else { &state.title }));
        }
        if state != page.told {
            page.told = state.clone();
            page.asker.tell(News::State(id, state));
        }
    }

    /// 変わっていなくても、今を知らせる。
    fn retell(&mut self, id: PageId) {
        if let Some(page) = self.pages.get_mut(&id) {
            page.told = State::default();
        }
        self.report(id);
    }

    pub fn act(&mut self, id: PageId, act: Act) {
        match act {
            Act::Apart => return self.apart(id),
            Act::Together => return self.together(id),
            _ => {}
        }
        if let Act::Mute | Act::Unmute = act {
            if let Some(page) = self.pages.get_mut(&id) {
                page.muted = private::mute(&page.view, act == Act::Mute) && act == Act::Mute;
            }
            return self.report(id);
        }
        let Some(Page { view, asker, watcher, .. }) = self.pages.get(&id) else { return };
        if !matches!(act, Act::Inspect | Act::Print) {
            // 答えを待っている間は、移れない
            asker.answer(false, None);
        }
        let problem = watcher.problem();
        // SAFETY: 画面のスレッドにいる
        unsafe {
            // まだ何も出ていないものは、開き直す
            let failed = problem.is_some() || view.URL().is_none();
            match act {
                Act::Mute | Act::Unmute | Act::Apart | Act::Together => {}
                Act::Inspect => private::inspect(view),
                Act::Print => self.print_out(view),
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
        self.retell(id);
    }

    /// 別の窓に出す。
    fn apart(&mut self, id: PageId) {
        if let Some(window) = self.pages.get(&id).and_then(|page| page.window.as_ref()) {
            return window.orderFront(None);
        }
        self.hide(id);
        let Some(page) = self.pages.get_mut(&id) else { return };
        page.awake = None;
        page.frame.setAlphaValue(1.0);
        page.window = Some(apart::open(id, &page.frame, self.screen.window().as_deref(), self.main));
        page.fit();
        self.report(id);
    }

    /// 別の窓に出していたものを、タブに戻す。
    pub fn together(&mut self, id: PageId) {
        let Some(window) = self.pages.get_mut(&id).and_then(|page| page.window.take()) else { return };
        // 入れ物まで捨てられないように、先に外す
        window.setContentView(None);
        window.orderOut(None);
        self.report(id);
    }

    /// 開けなかったページのサーバーを、確かめないことにして、開き直す。
    pub fn trust(&mut self, id: PageId) {
        let Some(Page { view, watcher, .. }) = self.pages.get(&id) else { return };
        let url = NSURL::URLWithString(&NSString::from_str(&watcher.wanted()));
        if let Some((url, host)) = url.and_then(|url| url.host().map(|host| (url, host))) {
            let port = url.port().map_or(443, |port| port.integerValue());
            self.trusted.borrow_mut().insert(format!("{host}:{port}"));
            watcher.expect(open(view, &watcher.wanted()));
        }
        self.retell(id);
    }

    /// 印刷の画面を、窓に付けて出す。
    fn print_out(&self, view: &PageView) {
        let Some(window) = view.window() else { return };
        // SAFETY: 画面のスレッドにいる。終わったことは、聞かない
        unsafe {
            let printing = view.printOperationWithPrintInfo(&NSPrintInfo::sharedPrintInfo());
            // 大きさが無いと、何も描かれない
            if let Some(paper) = printing.view() {
                paper.setFrame(view.bounds());
            }
            printing.runOperationModalForWindow_delegate_didRunSelector_contextInfo(&window, None, None, null_mut());
        }
    }

    pub fn look(&mut self, id: PageId, look: Look) {
        self.dress(id, look);
        // 拡大率も、ページの今と一緒に、画面に届く
        self.retell(id);
    }

    fn dress(&mut self, id: PageId, look: Look) {
        let Some(page) = self.pages.get_mut(&id) else { return };
        let before = std::mem::replace(&mut page.look, look);
        // SAFETY: 画面のスレッドにいる
        let shown = page.awake.is_none() && unsafe { page.frame.superview() }.is_some();
        match look.size {
            _ if shown => {}
            Some((width, height)) => page.frame.setFrameSize(NSSize::new(width.into(), height.into())),
            None if before.size.is_some() => page.frame.setFrameSize(USUAL),
            None => {}
        }
        let agent = look.mobile.then(|| NSString::from_str(&phone()));
        let scheme = match look.scheme {
            Scheme::System => None,
            // SAFETY: AppKit が持つ、変わらない文字列
            Scheme::Light => NSAppearance::appearanceNamed(unsafe { NSAppearanceNameAqua }),
            // SAFETY: 同じ
            Scheme::Dark => NSAppearance::appearanceNamed(unsafe { NSAppearanceNameDarkAqua }),
        };
        page.view.setAppearance(scheme.as_deref());
        // SAFETY: 画面のスレッドにいる
        unsafe { page.view.setCustomUserAgent(agent.as_deref()) };
        page.fit();
    }

    pub fn tell(&self, id: PageId, news: News) {
        if let Some(page) = self.pages.get(&id) {
            page.asker.tell(news);
        }
    }

    /// `Asker::offer` と同じ。
    pub fn offer(&self, id: PageId, files: Vec<PathBuf>) {
        if let Some(page) = self.pages.get(&id) {
            page.asker.offer(Some(files));
        }
    }

    /// `offer` したものを、取り下げる。もう使われていたら true。
    pub fn took(&self, id: PageId) -> bool {
        self.pages.get(&id).is_some_and(|page| !page.asker.offer(None))
    }

    pub fn answer(&self, id: PageId, turn: u32, yes: bool, text: Option<String>) {
        if let Some(page) = self.pages.get(&id) {
            page.asker.answer_to(turn, yes, text);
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
            let gone = page.awake.is_none() && page.window.is_none() && holes.iter().all(|hole| hole.page() != *id);
            gone.then_some(*id)
        };
        let hidden: Vec<_> = self.pages.iter().filter_map(left).collect();
        hidden.iter().for_each(|id| self.hide(*id));
        for hole in holes {
            let Some(page) = self.pages.get_mut(&hole.page()).filter(|page| page.window.is_none()) else { continue };
            if page.awake.take().is_some() {
                page.frame.removeFromSuperview();
                page.frame.setAlphaValue(1.0);
            }
            let (Page { frame, door, .. }, at) = (&*page, at(&hole.at));
            frame.setFrame(at);
            door.setFrame(at);
            page.fit();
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
        self.together(id);
        self.hide(id);
        self.pages.remove(&id);
        // 送れないのは、アプリが終わるとき
        let _ = self.news.send(News::Gone(id));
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
