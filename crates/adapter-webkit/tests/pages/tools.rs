//! ページを調べる・見え方を変える道具と、Cookie などの分け方。

use browser::{Act, Engine, Gesture, Look, Miss, News, Progress, Question, Scheme, Shot, Store};
use serde_json::json;

use crate::{Bench, Site};

pub fn finding_words(bench: &Bench) {
    let site = Site::start(&[(
        "/",
        "<p>みかん と りんご</p><p>Apple apple <b>ap</b>ple</p><p hidden>apple</p><p>ap</p><p>ple</p>
<div style='height:3000px'></div><p>最後の apple</p><button>押す</button>",
    )]);
    let page = bench.open(&site.url("/"));
    let before = bench.run(page, "document.body.innerHTML");
    let seek = |text: &str, turn: i32| bench.ask(page, "seek", json!([text, turn]));
    assert_eq!(seek("apple", 0), json!({ "count": 4, "index": 1 }), "飾りをまたいでも見つかり、段落はまたがない");
    assert_eq!(seek("apple", 1)["index"], 2);
    assert_eq!(seek("apple", -1)["index"], 1);
    assert_eq!(bench.run(page, "scrollY"), 0);
    assert_eq!(seek("apple", -1)["index"], 4, "前は、最後に回る");
    assert!(bench.run(page, "scrollY").as_f64().unwrap() > 1000.0, "見える所に出す");
    assert_eq!(seek("りん", 0)["count"], 1);
    assert_eq!([seek("zzz", 0), seek("", 0)], [json!({ "count": 0, "index": 0 }), json!({ "count": 0, "index": 0 })]);
    let line = || bench.run(page, "getComputedStyle(document.querySelector('button')).outlineStyle");
    assert_eq!((seek("押す", 0)["count"].as_i64(), line()), (Some(1), json!("solid")), "ボタンの中には、色が付かない");
    assert_eq!((seek("", 0)["count"].as_i64(), line()), (Some(0), json!("none")));
    assert_eq!(bench.run(page, "document.body.innerHTML"), before, "ページの中身は変えない");
    bench.engine.close(page);
}

pub fn choosing_a_file_for_a_page(bench: &Bench) {
    let site = Site::start(&[(
        "/",
        "<input type=file id=a onchange='done.push(this.files[0].name, this.files[0].size)'><button id=b>x</button><script>const done = []</script>",
    )]);
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("表 1.csv");
    std::fs::write(&file, "a,b").unwrap();
    let page = bench.open(&site.url("/"));
    let choose = |target: &str| {
        let Gesture::Click { x, y, .. } = bench.spot(page, target) else { panic!() };
        bench.engine.gesture(page, Gesture::Upload { x, y, files: vec![file.clone()] })
    };
    assert_eq!(choose("#b"), Err(Miss::Fileless));
    choose("#a").unwrap();
    // ページに知らせが届くのは、少し後
    let seen =
        (0..50).map(|_| std::thread::sleep(std::time::Duration::from_millis(20))).map(|()| bench.run(page, "done"));
    assert_eq!(seen.into_iter().find(|done| *done != json!([])), Some(json!(["表 1.csv", 3])));
    bench.engine.close(page);
}

pub fn reading_what_happened_in_a_page(bench: &Bench) {
    let site = Site::start(&[("/", "<title>t</title><img src=/none.png><script>console.log('初め')</script>")]);
    let page = bench.open(&site.url("/"));
    let logs = || bench.ask(page, "logs", json!([])).to_string();
    assert!(logs().contains("could not load") && !logs().contains("初め"), "{}", logs());
    bench.engine.record(page).unwrap();
    bench.engine.record(page).unwrap();
    bench.run(page, "console.warn('後', { a: 1 }), setTimeout(() => { throw new Error('落ちた') }), 0");
    let seen =
        (0..50).map(|_| std::thread::sleep(std::time::Duration::from_millis(20))).find(|()| logs().contains("落ちた"));
    assert!(seen.is_some(), "{}", logs());
    assert_eq!(logs().matches("[warn] 後").count(), 1, "2 回頼んでも、1 回だけ: {}", logs());
    // 読み込み直すと、初めのものから残る
    bench.engine.act(page, Act::Reload);
    bench.state(page, "読み込み直し", |state| state.loading);
    bench.state(page, "読み終えた", |state| !state.loading);
    assert!(logs().contains("[log] 初め"), "{}", logs());
    let loaded = bench.ask(page, "requests", json!([])).to_string();
    assert!(loaded.contains("/none.png"), "{loaded}");
    assert!(bench.engine.shoot(page, Shot::Pdf).unwrap().starts_with(b"%PDF"));
    assert!(bench.engine.shoot(page, Shot::Frame).unwrap().starts_with(b"\xff\xd8"));
    bench.engine.close(page);
}

pub fn looking_like_another_screen(bench: &Bench) {
    let site = Site::start(&[("/", "<meta name=viewport content='width=device-width'><body style='margin:0'>")]);
    let page = bench.open(&site.url("/"));
    let now = || bench.run(page, "[innerWidth, innerHeight, matchMedia('(prefers-color-scheme: dark)').matches]");
    let usual = Look::default();
    bench.engine.look(page, Look { size: Some((390, 844)), scheme: Scheme::Dark, mobile: true, ..usual });
    assert_eq!(now(), json!([390, 844, true]));
    bench.engine.act(page, Act::Refresh);
    bench.state(page, "読み込み直し", |state| state.loading);
    bench.state(page, "読み終えた", |state| !state.loading);
    assert!(bench.run(page, "navigator.userAgent").as_str().unwrap().contains("iPhone"));
    // 押す所は、縮めても拡大しても、ページの px で合う
    bench.run(page, "document.body.innerHTML = '<button style=\"position:fixed;left:300px;top:700px\" onclick=\"this.textContent=1\">0</button>', 0");
    bench.click(page, "button");
    assert_eq!(bench.run(page, "document.querySelector('button').textContent"), "1");
    bench.engine.look(page, Look { scheme: Scheme::Light, zoom: 200, ..usual });
    assert_eq!(now(), json!([640, 400, false]), "大きさを決めなければ、元の大きさに戻して拡大する");
    // 横にはみ出したページが収まる割合
    bench.engine.look(page, usual);
    assert_eq!(bench.ask(page, "size", json!([]))["fits"], 1.0);
    let wide = "document.body.innerHTML = '<div style=\"width:3000px\">x</div>', document.scrollingElement.clientWidth";
    let shown = bench.run(page, wide).as_f64().unwrap();
    assert_eq!(bench.ask(page, "size", json!([]))["fits"], shown / 3000.0);
    bench.engine.close(page);
}

pub fn keeping_profiles_apart(bench: &Bench) {
    let site = Site::start(&[("/", "<title>t</title>")]);
    let [work, home] = [browser::new_store(), browser::new_store()].map(Store::Own);
    let open = |store: &Store| {
        let page = bench.page();
        bench.engine.load(page, &site.url("/"), store.clone(), Look::default());
        bench.state(page, "開いた", |state| !state.loading && state.progress == 100);
        page
    };
    let first = open(&work);
    bench.run(first, "document.cookie = 'who=work; max-age=600', localStorage.a = 'work', 0");
    let kept = |store: &Store| {
        let page = open(store);
        let seen = bench.run(page, "[document.cookie, localStorage.a ?? null]");
        bench.engine.close(page);
        seen
    };
    assert_eq!(kept(&work), json!(["who=work", "work"]));
    for other in [&home, &Store::Usual, &Store::Private] {
        assert_eq!(kept(other), json!(["", null]), "{other:?}");
    }
    // 消すと、開いてあるタブからも無くなる
    bench.engine.clear(&work, false);
    let gone = (0..100).map(|_| std::thread::sleep(std::time::Duration::from_millis(30)));
    assert!(gone.into_iter().any(|()| bench.run(first, "document.cookie") == ""));
    bench.engine.close(first);
}

pub fn logging_in_to_a_server(bench: &Bench) {
    let site = Site::start(&[("/", "?<title>入れた</title>")]);
    let page = bench.page();
    bench.go(page, &site.url("/"));
    let asked = || bench.state(page, "ログイン", |state| state.asking.is_some()).asking.unwrap();
    let asking = asked();
    assert_eq!((asking.question, asking.text.as_str()), (Question::Login, "test"));
    bench.answer(page, true, Some("u\nちがう"));
    bench.state(page, "聞き終えた", |state| state.asking.is_none());
    assert_eq!(asked().question, Question::Login, "間違えたら、聞き直す");
    bench.answer(page, true, Some("u\np:1"));
    bench.state(page, "入れた", |state| state.title == "入れた");
    bench.engine.close(page);
}

pub fn stopping_a_download(bench: &Bench) {
    let site = Site::start(&[
        ("/", "<a id=a href=/slow>a</a>"),
        ("/slow", "%!Content-Type: application/zip\nContent-Disposition: attachment; filename=\"slow.zip\"\n\nPK"),
    ]);
    let page = bench.open(&site.url("/"));
    bench.click(page, "#a");
    let id = bench.until("始まる", |news| match news {
        News::Saving { saving, .. } if !saving.file.as_os_str().is_empty() => Some(saving.id),
        _ => None,
    });
    bench.engine.stop_saving(id);
    let file = bench.until("止まる", |news| match news {
        News::Saving { saving, .. } if saving.now == Progress::Stopped => Some(saving.file.clone()),
        _ => None,
    });
    assert!(!file.exists(), "途中のものは残さない");
    bench.engine.close(page);
}
