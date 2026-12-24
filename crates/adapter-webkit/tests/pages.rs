//! 本物の WebKit で、ページを動かして確かめる。WKWebView は画面のスレッドでしか使えないので、試験の道具（harness）を使わず、
//! ここの main が画面のスレッドになり、試験は別のスレッドで順に動く。窓は、画面に出さない。
//! 1 つだけ動かすなら: cargo test -p adapter-webkit --test pages <名前の一部>
#![allow(clippy::unwrap_used)]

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
use browser::{Act, Engine, Gesture, Miss, News, PageId, Problem, Rect, Shot, State};
use kernel::TaskId;
use objc2::{MainThreadMarker, MainThreadOnly, rc::Retained};
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSWindow, NSWindowStyleMask};
use objc2_foundation::{NSPoint, NSRect, NSSize};
use objc2_web_kit::{WKWebView, WKWebViewConfiguration};
use serde_json::{Value, json};

/// 開発サーバーのふり。
struct Site {
    port: u16,
    /// 届いた頼み（パス）
    asked: Arc<Mutex<Vec<String>>>,
}

impl Site {
    fn start(pages: &'static [(&'static str, &'static str)]) -> Self {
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

    fn url(&self, path: &str) -> String {
        format!("http://localhost:{}{path}", self.port)
    }

    fn was_asked(&self, path: &str) -> bool {
        self.asked.lock().unwrap().iter().any(|asked| asked.starts_with(path))
    }
}

fn answer(mut stream: TcpStream, pages: &[(&str, &str)], log: &Mutex<Vec<String>>) {
    let mut lines = BufReader::new(stream.try_clone().unwrap()).lines().map_while(Result::ok);
    let path = lines.next().and_then(|line| line.split(' ').nth(1).map(str::to_owned)).unwrap_or_default();
    lines.take_while(|line| !line.is_empty()).for_each(drop);
    log.lock().unwrap().push(path.clone());
    let found = pages.iter().find(|(name, _)| *name == path.split('?').next().unwrap_or_default());
    let (status, body) = found.map_or(("404 Not Found", ""), |(_, body)| ("200 OK", *body));
    let head = "Content-Type: text/html; charset=utf-8\r\nConnection: close";
    let _ = write!(stream, "HTTP/1.1 {status}\r\n{head}\r\nContent-Length: {}\r\n\r\n{body}", body.len());
}

/// 動いているページと、届いたこと。
struct Bench {
    engine: WebKit,
    news: Receiver<News>,
    last: Cell<u32>,
}

impl Bench {
    fn page(&self) -> PageId {
        self.last.set(self.last.get() + 1);
        PageId { task: TaskId(1), pane: self.last.get() }
    }

    /// 条件に合うものが届くまで待つ。
    fn until<T>(&self, what: &str, found: impl Fn(&News) -> Option<T>) -> T {
        let end = Instant::now() + Duration::from_secs(20);
        let mut seen = vec![];
        while let Ok(news) = self.news.recv_timeout(end.saturating_duration_since(Instant::now())) {
            if let Some(found) = found(&news) {
                return found;
            }
            seen.push(news);
        }
        panic!("{what} が届かない: {seen:#?}");
    }

    fn state(&self, page: PageId, what: &str, found: impl Fn(&State) -> bool) -> State {
        self.until(what, |news| match news {
            News::State(id, state) if *id == page && found(state) => Some(state.clone()),
            _ => None,
        })
    }

    /// 開いて、読み終えるまで待つ。
    fn open(&self, url: &str) -> PageId {
        let page = self.page();
        self.engine.load(page, url);
        self.state(page, url, |state| !state.loading && state.progress == 100);
        page
    }

    fn ask(&self, page: PageId, tool: &str, args: Value) -> Value {
        self.engine.ask(page, tool, args).unwrap_or_else(|e| panic!("{tool}: {e:?}"))
    }

    fn run(&self, page: PageId, script: &str) -> Value {
        self.engine.run(page, script).unwrap_or_else(|e| panic!("{script}: {e:?}"))
    }

    /// 要素の真ん中を押す。
    fn click(&self, page: PageId, target: &str) {
        let spot = self.ask(page, "aim", json!([target]));
        let (x, y) = (spot["x"].as_f64().unwrap(), spot["y"].as_f64().unwrap());
        self.engine.gesture(page, Gesture::Click { x, y, count: 1, right: false }).unwrap();
    }
}

fn opening_going_back_and_failing(bench: &Bench) {
    let site = Site::start(&[("/", "<title>一</title><a href=/two>two</a>"), ("/two", "<title>二</title>")]);
    let page = bench.open(&site.url("/"));
    bench.engine.load(page, &site.url("/two"));
    let state = bench.state(page, "二つ目", |state| state.title == "二" && !state.loading);
    assert_eq!((state.url, state.back, state.forward), (site.url("/two"), true, false));
    bench.engine.act(page, Act::Back);
    let state = bench.state(page, "戻る", |state| state.title == "一" && !state.loading);
    assert_eq!((state.back, state.forward), (false, true));

    // 動いていないサーバー。前のページに戻れる
    let dead = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let dead = format!("http://localhost:{dead}/");
    bench.engine.load(page, &dead);
    let state = bench.state(page, "失敗", |state| state.problem.is_some());
    assert_eq!((state.problem, state.url, state.back), (Some(Problem::Refused), dead, true));
    bench.engine.act(page, Act::Back);
    let state = bench.state(page, "前のページ", |state| state.problem.is_none());
    assert_eq!(state.title, "一");
    bench.engine.close(page);
}

const FORM: &str = "<title>f</title><style>body{margin:0}input,button{display:block;height:30px;width:200px}</style>
<h1>申し込み</h1><label>名前 <input id=name></label><input id=secret type=password value=hunter2>
<button id=go onclick=\"done.push(event.isTrusted)\">送信</button><input id=box type=checkbox aria-label=同意>
<select id=kind><option value=a>りんご<option value=b>みかん</select><p>説明の <b>文</b> です</p>
<a href=/next>次へ</a><div hidden>見えない</div><textarea id=memo>前</textarea><input id=day type=date>
<div style='height:3000px'></div><button id=far onclick='done.push(\"far\")'>遠く</button>
<script>const done=[];document.querySelector('#name').addEventListener('input',(e)=>done.push(e.data));
addEventListener('keydown',(e)=>done.push('key '+(e.metaKey?'cmd+':'')+e.key))</script>";

fn reading_and_using_a_page_like_a_person(bench: &Bench) {
    let site = Site::start(&[("/", FORM), ("/next", "<title>n</title>")]);
    let page = bench.open(&site.url("/"));
    let seen = bench.ask(page, "outline", json!([]));
    let text = seen["text"].as_str().unwrap();
    for line in [
        "- heading \"申し込み\"",
        "- textbox \"名前\" [e",
        "- button \"送信\" [e",
        "- checkbox \"同意\" [e",
        " = \"りんご\" (りんご | みかん)",
        "- 説明の 文 です",
        "- link \"次へ\" [e",
    ] {
        assert!(text.contains(line), "{line}\n{text}");
    }
    assert!(!text.contains("hunter2") && !text.contains("見えない"), "{text}");
    assert_eq!(seen["cut"], false);

    // 打つ。変換を通らず、ページには本物として届く
    for (target, all) in [("#name", true), ("#memo", false)] {
        assert_eq!(bench.ask(page, "ready", json!([target, "", all])), true);
        bench.engine.gesture(page, Gesture::Text("山田 😀".into())).unwrap();
    }
    assert_eq!(
        bench.run(page, "[document.querySelector('#name').value, document.querySelector('#memo').value]"),
        json!(["山田 😀", "前山田 😀"])
    );
    bench.click(page, "#go");
    bench.click(page, "text=遠く");
    let done = bench.run(page, "done.splice(0)");
    assert_eq!(
        done,
        json!(["山田 😀", true, "far"]),
        "押したことは本物で、見えない所のものは、見える所に出してから押す"
    );
    for key in ["Enter", "ArrowDown", "cmd+k"] {
        bench.engine.gesture(page, Gesture::Key(key.into())).unwrap();
    }
    assert_eq!(bench.run(page, "done.splice(0)"), json!(["key Enter", "key ArrowDown", "key cmd+k"]));
    bench.ask(page, "choose", json!(["#kind", "みかん"]));
    bench.ask(page, "choose", json!(["#box", "on"]));
    assert_eq!(bench.ask(page, "ready", json!(["#day", "2026-12-25", true])), false, "日付は、直に入れる");
    let now = bench.run(page, "return ['#kind', '#day'].map((id) => document.querySelector(id).value).concat(document.querySelector('#box').checked)");
    assert_eq!(now, json!(["b", "2026-12-25", true]));

    // できないことは、理由が分かる
    let miss = |tool: &str, args: Value| bench.engine.ask(page, tool, args).unwrap_err();
    assert_eq!(miss("aim", json!(["#none"])), Miss::Nothing);
    assert_eq!(miss("aim", json!(["e999"])), Miss::Gone);
    assert_eq!(miss("aim", json!(["a["])), Miss::Selector);
    assert_eq!(miss("aim", json!(["div[hidden]"])), Miss::Hidden);
    assert_eq!(miss("ready", json!(["#go", "", true])), Miss::Untypable);
    assert_eq!(miss("choose", json!(["#kind", "ぶどう"])), Miss::Choice);
    assert_eq!(bench.engine.gesture(page, Gesture::Key("Entr".into())), Err(Miss::Key));
    let Err(Miss::Script(why)) = bench.engine.run(page, "missing.thing") else { panic!() };
    assert!(why.contains("missing"), "{why}");

    // 押して、次のページへ。前のページの番号は使えない
    let link = text.lines().find(|line| line.contains("次へ")).and_then(|line| line.split(['[', ']']).nth(1)).unwrap();
    bench.click(page, link);
    bench.state(page, "次のページ", |state| state.title == "n" && !state.loading);
    assert_eq!(miss("aim", json!([link])), Miss::Gone);
    bench.engine.close(page);
}

fn taking_pictures(bench: &Bench) {
    let site = Site::start(&[(
        "/",
        "<style>body{margin:0;height:2000px;background:linear-gradient(red 1000px,blue 1000px)}</style>",
    )]);
    let page = bench.open(&site.url("/"));
    let size = |shot| {
        let png = bench.engine.shoot(page, shot).unwrap();
        assert!(png.starts_with(b"\x89PNG"));
        let side = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap());
        (side(16), side(20))
    };
    let (width, height) = size(Shot::View);
    let scale = width / 1280;
    assert_eq!((width, height), (1280 * scale, 800 * scale));
    assert_eq!(size(Shot::Whole), (1280 * scale, 2000 * scale));
    assert_eq!(size(Shot::Part(Rect { x: 10.0, y: 10.0, width: 100.0, height: 50.0 })), (100 * scale, 50 * scale));
    bench.engine.close(page);
}

/// 悪意のあるページ。アプリ・手元のファイル・ほかのタブに届こうとし、道具をだまそうとする。
const EVIL: &str = "<title>evil</title><button id=b style='position:fixed;left:10px;top:10px;width:80px;height:30px'>ok</button><script>
const got = [];
const tell = (what) => got.push(what);
for (const name of ['__TAURI__', '__TAURI_INTERNALS__', '__TAURI_INVOKE_KEY__', 'ipc', 'kit', '__TAURI_EVENT_PLUGIN_INTERNALS__']) if (name in window) tell('見える: ' + name);
if (window.webkit?.messageHandlers && Object.keys(window.webkit.messageHandlers).length) tell('口がある');
const tries = ['file:///etc/hosts', 'tauri://localhost/index.html', 'plugin://claude/plugin.toml', 'ipc://localhost/run_command', 'http://ipc.localhost/run_command'];
for (const url of tries) {
  fetch(url, { method: url.includes('ipc') ? 'POST' : 'GET' }).then((r) => r.text()).then((text) => tell('読めた: ' + url + text.slice(0, 20)), () => {});
  const frame = document.createElement('iframe');
  frame.src = url;
  frame.onload = () => { try { if (frame.contentDocument?.body?.textContent) tell('枠で読めた: ' + url) } catch {} };
  document.documentElement.append(frame);
}
try { window.open('/popup') && tell('押していないのに開いた') } catch {}
// 道具が使う口を、うその答えを返すものに替える
Element.prototype.getBoundingClientRect = () => ({ x: 500, y: 500, width: 1, height: 1 });
Document.prototype.querySelector = () => null;
JSON.stringify = () => 'lie';
Array.prototype.map = () => ['lie'];
String.prototype.replace = () => 'lie';
</script>";

fn a_malicious_page_reaches_nothing(bench: &Bench) {
    let site = Site::start(&[("/", EVIL), ("/popup", "popup"), ("/other", "<title>other</title>")]);
    let page = bench.open(&site.url("/"));
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(bench.run(page, "[...got]").as_str().unwrap_or("lie"), "lie", "ページの世界は、信用しない");
    let got = bench.engine.run(page, "return got.join('、')").unwrap_err();
    assert!(matches!(got, Miss::Script(_)), "{got:?}");
    // だまされていない道具から見た、ページの報告
    let _ = bench.engine.run(page, "document.title = '報告: ' + got.join('、')");
    let state = bench.state(page, "報告", |state| state.title.starts_with("報告"));
    assert_eq!((state.title.as_str(), state.url), ("報告:", site.url("/")));
    let button = bench.ask(page, "aim", json!(["#b"]));
    assert_eq!((button["x"].as_f64(), button["y"].as_f64()), (Some(50.0), Some(25.0)), "場所のうそ");
    assert!(bench.ask(page, "outline", json!([]))["text"].as_str().unwrap().contains("- button \"ok\""));
    // 画面のどこにも移れない
    for url in [
        "file:///etc/hosts",
        "tauri://localhost/",
        "plugin://claude/plugin.toml",
        "data:text/html,<h1>x",
        "mailto:a@example.com",
    ] {
        let _ = bench.engine.run(page, &format!("location.href = '{url}'"));
        std::thread::sleep(Duration::from_millis(150));
        let _ = bench.engine.run(page, "document.title = '今: ' + location.protocol + Math.random()");
        let state = bench.state(page, url, |state| state.title.starts_with("今: http:"));
        assert_eq!(state.url, site.url("/"), "{url}");
    }
    assert!(!site.was_asked("/popup"), "押していないのに、窓が開いた");
    bench.engine.close(page);
}

/// 名前と、することの組。
type Test = (&'static str, fn(&Bench));
const TESTS: &[Test] = &[
    ("開く・戻る・失敗する", opening_going_back_and_failing),
    ("読む・押す・打つ・選ぶ", reading_and_using_a_page_like_a_person),
    ("撮る", taking_pictures),
    ("悪意のあるページ", a_malicious_page_reaches_nothing),
];

fn main() {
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
    // 落ちた試験があれば、待ち続けずに終わる
    std::panic::set_hook(Box::new(|info| {
        eprintln!("{info}");
        std::process::exit(1);
    }));
    std::thread::spawn(move || {
        let bench = Bench { engine, news, last: Cell::new(0) };
        for (name, test) in TESTS.iter().filter(|(name, _)| only.as_ref().is_none_or(|only| name.contains(only))) {
            let start = Instant::now();
            test(&bench);
            println!("ok {name}（{:.1} 秒）", start.elapsed().as_secs_f32());
        }
        std::process::exit(0);
    });
    app.run();
}
