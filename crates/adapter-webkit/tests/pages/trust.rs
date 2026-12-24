//! 開いたページを信用しない: 届かないこと、偽れないこと、ほかを巻き込まないこと。

use std::time::Duration;

use browser::{Engine, Gesture, Miss, News};
use dispatch2::DispatchQueue;
use objc2::{MainThreadMarker, rc::Retained};
use objc2_app_kit::{NSApplication, NSView};
use objc2_web_kit::WKWebView;
use serde_json::json;

use crate::{Bench, Site};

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

pub fn a_malicious_page_reaches_nothing(bench: &Bench) {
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

pub fn the_address_is_of_the_page_on_the_screen(bench: &Bench) {
    let site = Site::start(&[("/", "<title>今</title>"), ("/slow", "~<title>後</title>")]);
    let page = bench.open(&site.url("/"));
    bench.run(page, "location.href = '/slow'");
    let state = bench.state(page, "移る途中", |state| state.loading);
    assert_eq!((state.url, state.title), (site.url("/"), "今".into()), "ページが自分で移る間は、見えているもの");
    let state = bench.state(page, "移った", |state| !state.loading && state.title == "後");
    assert_eq!(state.url, site.url("/slow"));
    // 利用者が開いたときは、すぐに行き先を見せる
    bench.engine.load(page, &site.url("/"));
    bench.state(page, "戻った", |state| !state.loading && state.title == "今");
    bench.engine.load(page, &site.url("/slow"));
    assert_eq!(bench.state(page, "開く途中", |state| state.loading).url, site.url("/slow"));
    bench.engine.close(page);
}

const OPENER: &str = "<title>元</title><a id=a href=/new target=_blank>a</a>
<button id=b onclick=\"const w = open(); w.document.write('<title>空</title>中身'); w.document.close()\">b</button>";

pub fn a_page_closes_only_what_it_opened(bench: &Bench) {
    let site = Site::start(&[("/", OPENER), ("/new", "<title>新</title>")]);
    let page = bench.open(&site.url("/"));
    bench.click(page, "#a");
    let (new, url) = bench.opened(page);
    assert_eq!(url, site.url("/new"));
    bench.state(new, "新しいタブ", |state| state.title == "新" && !state.loading);
    bench.run(new, "void setTimeout(() => close())");
    let closed = |news: &News| match news {
        News::Closed { page, opener } => Some((*page, *opener)),
        _ => None,
    };
    assert_eq!(bench.until("閉じる", closed), (new, page));
    bench.engine.close(new);

    // 空の窓を開いて、中身を書く
    bench.click(page, "#b");
    let (new, url) = bench.opened(page);
    assert_eq!(url, "about:blank");
    assert_eq!(bench.state(new, "書いた中身", |state| state.title == "空").url, "about:blank");
    bench.engine.close(new);

    // 利用者が開いたタブは、閉じられない
    bench.run(page, "void setTimeout(() => { close(); document.title = '後' })");
    bench.until("閉じようとした後", |news| {
        assert_eq!(closed(news), None);
        matches!(news, News::State(id, state) if *id == page && state.title == "後").then_some(())
    });
    bench.engine.close(page);
}

pub fn typing_in_a_page_is_undone_only_there(bench: &Bench) {
    let site = Site::start(&[("/", "<input id=a>")]);
    let page = bench.open(&site.url("/"));
    bench.ask(page, "ready", json!(["#a", "", true]));
    bench.engine.gesture(page, Gesture::Text("あ".into())).unwrap();
    assert_eq!(bench.run(page, "document.querySelector('#a').value"), "あ");
    DispatchQueue::main().exec_sync(|| {
        let app = NSApplication::sharedApplication(MainThreadMarker::new().unwrap());
        let mut left = vec![app.windows().firstObject().unwrap().contentView().unwrap()];
        let mut undoable = vec![];
        while let Some(view) = left.pop() {
            left.extend(view.subviews());
            let kind = view.class().name().to_string_lossy().into_owned();
            let web: Result<Retained<WKWebView>, Retained<NSView>> = view.downcast();
            undoable.extend(web.map(|web| (kind.contains("PageView"), web.undoManager().unwrap().canUndo())));
        }
        undoable.sort();
        assert_eq!(undoable, [(false, false), (true, true)], "画面の取り消しに、ページのものが入らない");
    });
    bench.engine.close(page);
}
