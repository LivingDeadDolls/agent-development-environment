//! 本物の WebKit で、ページを動かして確かめる。WKWebView は画面のスレッドでしか使えないので、試験の道具（harness）を使わず、
//! ここの main が画面のスレッドになり、試験は別のスレッドで順に動く。窓は、画面に出さない。
//! 1 つだけ動かすなら: cargo test -p adapter-webkit --test pages <名前の一部>
#![allow(clippy::unwrap_used)]

mod asks;
mod tools;
mod trust;
mod using;

use std::{
    cell::Cell,
    io::{BufRead, BufReader, Write},
    net::{TcpListener, TcpStream},
    sync::{
        Arc, Mutex,
        mpsc::{Receiver, channel},
    },
    time::{Duration, Instant},
};

use adapter_webkit::WebKit;
use browser::{Engine, Gesture, Look, News, PageId, State, Store};
use dispatch2::DispatchQueue;
use kernel::TaskId;
use objc2::{MainThreadMarker, MainThreadOnly, rc::Retained};
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSWindow, NSWindowStyleMask};
use objc2_foundation::{NSPoint, NSRect, NSSize};
use objc2_web_kit::{WKWebView, WKWebViewConfiguration};
use serde_json::{Value, json};

/// 開発サーバーのふり。HTML でないものは、「!見出し」の後に、1 行空けて中身を書く。「~」で始めると、しばらく待たせる。
/// 「%」は、途中まで送って止まる。「?」は、ユーザー名 u とパスワード p:1 を聞く。
pub struct Site {
    port: u16,
    /// 届いた頼み（パス）
    asked: Arc<Mutex<Vec<String>>>,
}

impl Site {
    pub fn start(pages: &'static [(&'static str, &'static str)]) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let asked = Arc::new(Mutex::new(vec![]));
        let log = asked.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let log = log.clone();
                std::thread::spawn(move || answer(stream, pages, &log));
            }
        });
        Self { port, asked }
    }

    pub fn url(&self, path: &str) -> String {
        format!("http://localhost:{}{path}", self.port)
    }

    pub fn was_asked(&self, path: &str) -> bool {
        self.asked.lock().unwrap().iter().any(|asked| asked.starts_with(path))
    }
}

pub fn answer(mut stream: TcpStream, pages: &[(&str, &str)], log: &Mutex<Vec<String>>) {
    let mut lines = BufReader::new(stream.try_clone().unwrap()).lines().map_while(Result::ok);
    let path = lines.next().and_then(|line| line.split(' ').nth(1).map(str::to_owned)).unwrap_or_default();
    let headers: Vec<_> = lines.take_while(|line| !line.is_empty()).collect();
    log.lock().unwrap().push(path.clone());
    let found = pages.iter().find(|(name, _)| *name == path.split('?').next().unwrap_or_default());
    let (status, body) = found.map_or(("404 Not Found", ""), |(_, body)| ("200 OK", *body));
    let (stuck, body) = body.strip_prefix('%').map_or((false, body), |body| (true, body));
    let known = headers.iter().any(|line| line.eq_ignore_ascii_case("authorization: basic dTpwOjE="));
    let (status, body) = match body.strip_prefix('?') {
        Some(_) if !known => {
            ("401 Unauthorized", "!Content-Type: text/html\r\nWWW-Authenticate: Basic realm=\"test\"\n\nno")
        }
        body_only => (status, body_only.unwrap_or(body)),
    };
    let body = body.strip_prefix('~').inspect(|_| std::thread::sleep(Duration::from_secs(1))).unwrap_or(body);
    let other = body.strip_prefix('!').and_then(|rest| rest.split_once("\n\n"));
    let (head, body) = other.unwrap_or(("Content-Type: text/html; charset=utf-8", body));
    let length = if stuck { 1_000_000 } else { body.len() };
    let _ =
        write!(stream, "HTTP/1.1 {status}\r\n{head}\r\nConnection: close\r\nContent-Length: {length}\r\n\r\n{body}");
    if stuck {
        std::thread::sleep(Duration::from_secs(10));
    }
}

/// 動いているページと、届いたこと。
pub struct Bench {
    pub engine: WebKit,
    news: Receiver<News>,
    last: Cell<u32>,
    /// 最後に届いた問い
    turn: Cell<u32>,
}

impl Bench {
    pub fn page(&self) -> PageId {
        self.last.set(self.last.get() + 1);
        PageId { task: TaskId(1), pane: self.last.get() }
    }

    /// 条件に合うものが届くまで待つ。
    pub fn until<T>(&self, what: &str, found: impl Fn(&News) -> Option<T>) -> T {
        let end = Instant::now() + Duration::from_secs(20);
        let mut seen = vec![];
        while Instant::now() < end {
            let Ok(news) = self.news.recv_timeout(Duration::from_secs(1)) else {
                // 窓を画面に出していないので、機械が混んでいると、ページのプロセスが後回しにされて止まる。頼みごとをすると動く
                let last = PageId { task: TaskId(1), pane: self.last.get() };
                let _ = self.engine.ask(last, "pressed", json!([]));
                continue;
            };
            if let Some(found) = found(&news) {
                return found;
            }
            seen.push(news);
        }
        panic!("{what} が届かない: {seen:#?}");
    }

    pub fn state(&self, page: PageId, what: &str, found: impl Fn(&State) -> bool) -> State {
        let state = self.until(what, |news| match news {
            News::State(id, state) if *id == page && found(state) => Some(state.clone()),
            _ => None,
        });
        state.asking.iter().for_each(|asking| self.turn.set(asking.turn));
        state
    }

    /// 最後に届いた問いに答える。
    pub fn answer(&self, page: PageId, yes: bool, text: Option<&str>) {
        self.engine.answer(page, self.turn.get(), yes, text.map(str::to_owned));
    }

    pub fn go(&self, page: PageId, url: &str) {
        self.engine.load(page, url, Store::Usual, Look::default());
    }

    /// 開いて、読み終えるまで待つ。
    pub fn open(&self, url: &str) -> PageId {
        let page = self.page();
        self.go(page, url);
        self.state(page, url, |state| !state.loading && state.progress == 100);
        page
    }

    pub fn ask(&self, page: PageId, tool: &str, args: Value) -> Value {
        self.engine.ask(page, tool, args).unwrap_or_else(|e| panic!("{tool}: {e:?}"))
    }

    pub fn run(&self, page: PageId, script: &str) -> Value {
        self.engine.run(page, script).unwrap_or_else(|e| panic!("{script}: {e:?}"))
    }

    /// 要素の真ん中。
    pub fn spot(&self, page: PageId, target: &str) -> Gesture {
        let spot = self.ask(page, "aim", json!([target]));
        let (x, y) = (spot["x"].as_f64().unwrap(), spot["y"].as_f64().unwrap());
        Gesture::Click { x, y, count: 1, right: false }
    }

    pub fn click(&self, page: PageId, target: &str) {
        self.engine.gesture(page, self.spot(page, target)).unwrap();
    }

    /// そのページを、2 本の指で広げる。
    pub fn spread(&self, page: PageId, url: &str, by: f64) {
        // 使うまでは、窓に置かれていない
        self.run(page, "0");
        let url = url.to_owned();
        DispatchQueue::main().exec_sync(move || {
            let windows = NSApplication::sharedApplication(MainThreadMarker::new().unwrap()).windows();
            let mut views: Vec<_> = windows.iter().filter_map(|window| window.contentView()).collect();
            while let Some(view) = views.pop() {
                views.extend(view.subviews().iter());
                let Ok(view) = view.downcast::<WKWebView>() else { continue };
                // SAFETY: 画面のスレッドにいる
                unsafe {
                    if view.URL().and_then(|at| at.absoluteString()).is_some_and(|at| at.to_string() == url) {
                        view.setMagnification_centeredAtPoint(by, NSPoint::ZERO);
                    }
                }
            }
        });
        let end = Instant::now() + Duration::from_secs(10);
        while self.run(page, "visualViewport.scale").as_f64() != Some(by) {
            assert!(Instant::now() < end, "広がらない");
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// `from` のページが開いたタブを、ペインに入れる。
    pub fn opened(&self, from: PageId) -> (PageId, String) {
        let (url, made) = self.until("新しいタブ", |news| match news {
            News::Open { from: opener, url, made, .. } if *opener == from => Some((url.clone(), made.unwrap())),
            _ => None,
        });
        let page = self.page();
        self.engine.adopt(made, Some(page));
        (page, url)
    }
}

/// 名前と、することの組。
type Test = (&'static str, fn(&Bench));
const TESTS: &[Test] = &[
    ("開く・戻る・失敗する", using::opening_going_back_and_failing),
    ("読む・押す・打つ・選ぶ", using::reading_and_using_a_page_like_a_person),
    ("撮る", using::taking_pictures),
    ("指で広げたページを使う", using::using_a_page_spread_by_two_fingers),
    ("聞かれたことに答える", using::answering_what_a_page_asks),
    ("ダウンロードする", using::saving_files),
    ("ダウンロードを止める", tools::stopping_a_download),
    ("探す", tools::finding_words),
    ("ファイルを選ぶ", tools::choosing_a_file_for_a_page),
    ("起きたことを読む", tools::reading_what_happened_in_a_page),
    ("画面の大きさと明暗", tools::looking_like_another_screen),
    ("プロファイルを分ける", tools::keeping_profiles_apart),
    ("ログインする", tools::logging_in_to_a_server),
    ("答えは、その問いにだけ届く", asks::an_answer_goes_only_to_its_question),
    ("利用者の画面に、何も出さない", asks::nothing_opens_on_the_screen_of_the_user),
    ("初めから、残してある見え方で開く", asks::a_page_starts_with_its_look_and_what_was_typed_is_noticed),
    ("悪意のあるページ", trust::a_malicious_page_reaches_nothing),
    ("見えているページの URL を出す", trust::the_address_is_of_the_page_on_the_screen),
    ("自分で開いて閉じる", trust::a_page_closes_only_what_it_opened),
    ("取り消しを分ける", trust::typing_in_a_page_is_undone_only_there),
];

fn main() {
    let home = tempfile::tempdir().unwrap();
    // Cookie などの置き場所と、ダウンロードの行き先。利用者のフォルダに、何も残さない
    for name in ["HOME", "CFFIXED_USER_HOME"] {
        // SAFETY: まだ、ほかのスレッドは無い
        unsafe { std::env::set_var(name, home.path()) };
    }
    let main = MainThreadMarker::new().unwrap();
    let app = NSApplication::sharedApplication(main);
    app.setActivationPolicy(NSApplicationActivationPolicy::Prohibited);
    let whole = NSRect::new(NSPoint::ZERO, NSSize::new(1280.0, 800.0));
    let (style, store) = (NSWindowStyleMask::Titled, NSBackingStoreType::Buffered);
    // SAFETY: 決まった初期化。閉じても解放させない
    let window = unsafe {
        let window =
            NSWindow::initWithContentRect_styleMask_backing_defer(NSWindow::alloc(main), whole, style, store, false);
        window.setReleasedWhenClosed(false);
        window
    };
    // SAFETY: 画面のスレッドにいる
    let screen = unsafe {
        WKWebView::initWithFrame_configuration(WKWebView::alloc(main), whole, &WKWebViewConfiguration::new(main))
    };
    window.contentView().unwrap().addSubview(&screen);
    let (sender, news) = channel();
    let engine = WebKit::new(sender);
    // SAFETY: 上で、窓に入れた
    unsafe { engine.attach(Retained::as_ptr(&screen).cast_mut().cast()) };
    let only = std::env::args().nth(1).filter(|arg| !arg.starts_with('-'));
    // 画面のスレッドで落ちたら、続けられない
    std::panic::set_hook(Box::new(|info| {
        eprintln!("{info}");
        if MainThreadMarker::new().is_some() {
            std::process::exit(1);
        }
    }));
    std::thread::spawn(move || {
        let bench = Bench { engine, news, last: Cell::new(0), turn: Cell::new(0) };
        let mut failed = 0;
        for (name, test) in TESTS.iter().filter(|(name, _)| only.as_ref().is_none_or(|only| name.contains(only))) {
            let start = Instant::now();
            let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| test(&bench)));
            println!(
                "{} {name}（{:.1} 秒）",
                if done.is_ok() { "ok" } else { "FAILED" },
                start.elapsed().as_secs_f32()
            );
            failed += i32::from(done.is_err());
        }
        // すぐ終わるので、片付けは、ここでする
        let _ = home.close();
        std::process::exit(failed);
    });
    app.run();
}
