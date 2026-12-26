//! ページを使う: 開く、読む、押す、打つ、撮る、答える、ダウンロードする。

use std::{cell::Cell, net::TcpListener, path::PathBuf, process::Command, ptr::NonNull};

use browser::{Act, Asking, Engine, Gesture, Miss, News, PageId, Problem, Progress, Question, Rect, Shot};
use objc2_app_kit::NSBitmapImageRep;
use objc2_foundation::NSData;
use serde_json::{Value, json};

use crate::{Bench, Site};

pub fn opening_going_back_and_failing(bench: &Bench) {
    let site = Site::start(&[("/", "<title>一</title><a href=/two>two</a>"), ("/two", "<title>二</title>")]);
    let page = bench.open(&site.url("/"));
    bench.go(page, &site.url("/two"));
    let state = bench.state(page, "二つ目", |state| state.title == "二" && !state.loading);
    assert_eq!((state.url, state.back, state.forward), (site.url("/two"), true, false));
    bench.engine.act(page, Act::Back);
    let state = bench.state(page, "戻る", |state| state.title == "一" && !state.loading);
    assert_eq!((state.back, state.forward), (false, true));

    // 動いていないサーバー。前のページに戻れる
    let dead = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let dead = format!("http://localhost:{dead}/");
    bench.go(page, &dead);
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

pub fn reading_and_using_a_page_like_a_person(bench: &Bench) {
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

/// 撮った画像の、その場所（左上から、割合で）の色を、赤・緑・青のうちの、いちばん強いもので。何も写っていなければ「無」。
fn color(png: &[u8], x: f64, y: f64) -> char {
    let bitmap = NSBitmapImageRep::imageRepWithData(&NSData::with_bytes(png)).unwrap();
    let at = |side: isize, share: f64| (side as f64 * share) as isize;
    let mut pixel = [0_usize; 5];
    // SAFETY: 1 つの点の色は、5 つまで
    unsafe {
        let into = NonNull::from(&mut pixel).cast();
        bitmap.getPixel_atX_y(into, at(bitmap.pixelsWide(), x), at(bitmap.pixelsHigh(), y));
    }
    if pixel[0] == pixel[1] && pixel[1] == pixel[2] {
        return '無';
    }
    let strongest = (0..3).max_by_key(|one| pixel[*one]).unwrap();
    ['赤', '緑', '青'][strongest]
}

/// 要素だけを撮る。
fn shoot(bench: &Bench, page: PageId, target: &str) -> Vec<u8> {
    let spot = bench.ask(page, "aim", json!([target]));
    let side = |name: &str| spot["box"][name].as_f64().unwrap();
    let part = Rect { x: side("x"), y: side("y"), width: side("width"), height: side("height") };
    bench.engine.shoot(page, Shot::Part(part)).unwrap()
}

/// 画像の幅と高さ。
fn sides(png: &[u8]) -> (u32, u32) {
    assert!(png.starts_with(b"\x89PNG"));
    let side = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap());
    (side(16), side(20))
}

pub fn taking_pictures(bench: &Bench) {
    let site = Site::start(&[(
        "/",
        "<style>body{margin:0;height:2000px;background:linear-gradient(red 1000px,blue 1000px)}
        #tall{position:absolute;top:100px;width:200px;height:1800px;background:linear-gradient(lime 900px,blue 900px)}
        #thin{position:absolute;top:1500px;left:600px;width:400px;height:400px;background:linear-gradient(transparent 50%,lime)}</style><div id=tall></div><div id=thin></div>",
    )]);
    let page = bench.open(&site.url("/"));
    let size = |shot| sides(&bench.engine.shoot(page, shot).unwrap());
    let (width, height) = size(Shot::View);
    let scale = width / 1280;
    assert_eq!((width, height), (1280 * scale, 800 * scale));
    // スクロールバーをいつも出す設定の Mac では、その分だけ狭い
    let wide = bench.run(page, "document.documentElement.scrollWidth").as_u64().unwrap() as u32;
    assert_eq!(size(Shot::Whole), (wide * scale, 2000 * scale));
    assert_eq!(size(Shot::Part(Rect { x: 10.0, y: 10.0, width: 100.0, height: 50.0 })), (100 * scale, 50 * scale));
    // 見えていない所も写る。送ってあっても、初めから
    for top in [0, 900] {
        bench.run(page, &format!("scrollTo(0, {top})"));
        let whole = bench.engine.shoot(page, Shot::Whole).unwrap();
        assert_eq!([color(&whole, 0.9, 0.1), color(&whole, 0.9, 0.9)], ['赤', '青'], "{top}");
        let tall = shoot(bench, page, "#tall");
        assert_eq!(sides(&tall), (200 * scale, 1800 * scale));
        assert_eq!([color(&tall, 0.5, 0.1), color(&tall, 0.5, 0.9)], ['緑', '青'], "{top}");
        assert_eq!([color(&whole, 0.6, 0.8), color(&whole, 0.6, 0.94)], ['青', '緑'], "透けるグラデーション {top}");
    }
    bench.engine.close(page);
}

pub fn using_a_page_spread_by_two_fingers(bench: &Bench) {
    let site = Site::start(&[(
        "/",
        "<style>body{margin:0;height:3000px;background:red}button{position:absolute;left:500px;top:1200px;width:100px;height:40px;border:0;background:lime}</style>
        <button id=go onclick='done.push(event.isTrusted)'></button><script>const done=[]</script>",
    )]);
    let url = site.url("/");
    let page = bench.open(&url);
    bench.spread(page, &url, 2.0);
    bench.click(page, "#go");
    assert_eq!(bench.run(page, "done"), json!([true]), "見える所に出して、そこを押す");
    let spot = bench.ask(page, "aim", json!(["#go"]));
    assert_eq!(spot["box"]["width"], 200.0, "見えている大きさで数える");
    assert_eq!(bench.ask(page, "at", json!([spot["x"], spot["y"]]))["ref"], spot["ref"]);
    assert_eq!(bench.ask(page, "boxes", json!([[spot["ref"]]]))[0], spot["box"]);
    let size = bench.ask(page, "size", json!([]));
    assert_eq!(size["wholeHeight"], 6000.0, "全体は、広げた大きさ");
    assert!(size["height"].as_f64().unwrap() <= 800.0, "見えている範囲は、広げても変わらない: {size}");
    let picture = shoot(bench, page, "#go");
    assert_eq!([color(&picture, 0.1, 0.1), color(&picture, 0.9, 0.9)], ['緑', '緑'], "そこだけが写る");
    bench.engine.close(page);
}

const ASKING: &str = "<title>a</title><button id=go onclick=\"done.push(confirm('消しますか？'), prompt('名前', '山田'), prompt('もう一度'), alert('終わり'))\">go</button>
<script>const done = []</script>";

pub fn answering_what_a_page_asks(bench: &Bench) {
    let site = Site::start(&[("/", ASKING)]);
    let page = bench.open(&site.url("/"));
    let asked = |text: &str| {
        let state = bench.state(page, text, |state| state.asking.as_ref().is_some_and(|asking| asking.text == text));
        state.asking.unwrap()
    };
    let (engine, spot) = (bench.engine.clone(), bench.spot(page, "#go"));
    // 押したことの返事が遅れると、確認が出ていると返る（`tools::wait`）
    let click = std::thread::spawn(move || engine.gesture(page, spot));
    let origin = site.url("/").trim_end_matches('/').to_owned();
    let first = Asking {
        turn: 1,
        question: Question::Confirm,
        site: origin.trim_start_matches("http://").into(),
        origin,
        text: "消しますか？".into(),
        usual: "".into(),
    };
    assert_eq!(asked("消しますか？"), first);
    bench.answer(page, true, None);
    assert_eq!(asked("名前").usual, "山田");
    bench.answer(page, true, None);
    assert_eq!(asked("もう一度").question, Question::Prompt);
    bench.answer(page, false, Some("x"));
    assert_eq!(asked("終わり").question, Question::Alert);
    bench.answer(page, true, None);
    let clicked = click.join().unwrap();
    assert!(matches!(clicked, Ok(()) | Err(Miss::Asking(_))), "{clicked:?}");
    assert_eq!(bench.run(page, "done.splice(0)"), json!([true, "山田", null, null]));

    // 答えを待っている間に、ほかへ移る・閉じる
    bench.run(page, "void setTimeout(() => confirm('移る前'), 300)");
    asked("移る前");
    bench.go(page, &site.url("/?next"));
    bench.state(page, "移った", |state| state.url.ends_with("?next") && !state.loading && state.asking.is_none());
    bench.run(page, "void setTimeout(() => confirm('閉じる前'), 300)");
    asked("閉じる前");
    bench.engine.close(page);
}

const FILES: &str = "<title>d</title><a id=a href=/file>a</a> <a id=b href=/file target=_blank>b</a>
<a id=c download='../../メモ.txt' href='data:text/plain,hello'>c</a>";

pub fn saving_files(bench: &Bench) {
    let site = Site::start(&[
        ("/", FILES),
        ("/file", "!Content-Type: text/plain\r\nContent-Disposition: attachment; filename=\"a.txt\"\n\nPK"),
    ]);
    let folder = PathBuf::from(std::env::var("HOME").unwrap()).join("Downloads");
    let page = bench.open(&site.url("/"));
    let saved = |news: &News| match news {
        News::Saving { page: from, saving } if saving.now != Progress::Going => {
            Some((*from, saving.file.clone(), saving.now == Progress::Done))
        }
        _ => None,
    };
    bench.click(page, "#a");
    assert_eq!(bench.until("ダウンロード", saved), (Some(page), folder.join("a.txt"), true));
    assert_eq!(std::fs::read(folder.join("a.txt")).unwrap(), b"PK");
    let mark = Command::new("xattr").args(["-p", "com.apple.quarantine"]).arg(folder.join("a.txt")).output().unwrap();
    assert!(mark.status.success(), "ネットから来たものの印が無い");

    // 新しいタブで開くリンクなら、空のタブは要らなくなる
    bench.click(page, "#b");
    let (empty, _) = bench.opened(page);
    let (closed, done): (Cell<Option<PageId>>, Cell<_>) = Default::default();
    bench.until("空のタブを閉じる", |news| {
        if let News::Closed { page, opener } = news {
            assert_eq!(*page, empty);
            closed.set(Some(*opener));
        }
        done.set(saved(news).or(done.take()));
        (closed.get().is_some() && unsafe { (*done.as_ptr()).is_some() }).then_some(())
    });
    assert_eq!((closed.get(), done.take()), (Some(page), Some((Some(page), folder.join("a (1).txt"), true))));
    bench.engine.close(empty);

    // ページが作ったファイル。名前で、ほかの場所を指せない
    bench.click(page, "#c");
    let (_, file, _) = bench.until("ページが作ったファイル", saved);
    assert_eq!(
        (file.parent(), std::fs::read(&file).unwrap().as_slice()),
        (Some(folder.as_path()), b"hello".as_slice())
    );
    assert_eq!(bench.ask(page, "outline", json!([]))["cut"], false, "前のページは、そのまま");
    bench.engine.close(page);
}
