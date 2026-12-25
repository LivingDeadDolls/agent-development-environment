//! ページが頼むことと、答え方。許していないことが通らず、利用者の画面に何も出ないこと。

use std::time::Duration;

use browser::{Engine, Gesture, Look, Miss, News, Question, Store};
use serde_json::json;

use crate::{Bench, Site};

const ASKING: &str = "<title>a</title><button id=two onclick=\"done.push(confirm('一'), confirm('二'))\">b</button><script>const done = []</script>";
const MAIL: &str = "<title>m</title><a id=mail href='mailto:a@example.com'>m</a>
<script>onload = () => setTimeout(() => document.querySelector('a').click(), 50)</script>";

pub fn an_answer_goes_only_to_its_question(bench: &Bench) {
    let site = Site::start(&[("/", ASKING), ("/mail", MAIL), ("/next", "<title>次</title>")]);
    let page = bench.open(&site.url("/"));
    let asked = |text: &str| {
        let state = bench.state(page, text, |state| state.asking.as_ref().is_some_and(|asking| asking.text == text));
        state.asking.unwrap().turn
    };
    let (engine, spot) = (bench.engine.clone(), bench.spot(page, "#two"));
    let click = std::thread::spawn(move || engine.gesture(page, spot));
    let first = asked("一");
    // 同じ答えが 2 回届いても、次の問いの答えにはならない
    bench.engine.answer(page, first, true, None);
    bench.engine.answer(page, first, true, None);
    let second = asked("二");
    bench.engine.answer(page, first, true, None);
    bench.engine.answer(page, second, false, None);
    let _ = click.join().unwrap();
    assert_eq!(bench.run(page, "done"), json!([true, false]));
    bench.engine.close(page);

    // ほかのアプリは、利用者が押したときだけ。別のページに移ると、問いも消える
    let page = bench.open(&site.url("/mail"));
    std::thread::sleep(Duration::from_millis(300));
    bench.run(page, "document.title = '後'");
    assert_eq!(bench.state(page, "後", |state| state.title == "後").asking, None, "押していないのに聞かれた");
    let _ = bench.engine.gesture(page, bench.spot(page, "#mail"));
    let asking = bench.state(page, "アプリ", |state| state.asking.is_some()).asking.unwrap();
    assert_eq!((asking.question, asking.usual.as_str()), (Question::App, "mailto:a@example.com"));
    bench.run(page, "void setTimeout(() => location.href = '/next')");
    assert_eq!(bench.state(page, "移った", |state| state.title == "次" && !state.loading).asking, None);
    bench.engine.close(page);
    bench.until("閉じた", |news| matches!(news, News::Gone(id) if *id == page).then_some(()));
}

pub fn nothing_opens_on_the_screen_of_the_user(bench: &Bench) {
    let site = Site::start(&[(
        "/",
        "<body style='margin:0;height:4000px'><input type=file id=a><select id=s><option>1</select><input type=date id=d>
<button id=b onclick='n++'>b</button><button id=far style='position:absolute;top:3500px'>f</button><script>let n = 0</script>",
    )]);
    let page = bench.open(&site.url("/"));
    assert_eq!(bench.engine.gesture(page, bench.spot(page, "#a")), Err(Miss::Filing));
    let native = |target: &str| bench.ask(page, "aim", json!([target]))["native"].clone();
    assert_eq!([native("#s"), native("#d"), native("#a"), native("#b")], [true, true, false, false]);
    let keyed = |target: &str| {
        bench.run(page, &format!("document.querySelector('{target}').focus()"));
        bench.ask(page, "native", json!([]))
    };
    assert_eq!([keyed("#s"), keyed("#b")], [true, false], "キーで開くもの");
    let Gesture::Click { x, y, .. } = bench.spot(page, "#b") else { panic!() };
    bench.engine.gesture(page, Gesture::Click { x, y, count: 1, right: true }).unwrap();

    assert_eq!(bench.engine.ask(page, "drag", json!(["#a", "#far"])), Err(Miss::Far));
    let ends = bench.ask(page, "drag", json!(["#a", "#b"]));
    assert!(ends["to"]["x"].as_f64() > ends["from"]["x"].as_f64(), "{ends}");

    // 動き始めてから失敗したものを、もう一度動かさない
    let failed = bench.engine.run(page, "n++, JSON.parse('<')");
    assert!(matches!(&failed, Err(Miss::Script(why)) if why.starts_with("SyntaxError")), "{failed:?}");
    assert_eq!(bench.run(page, "n"), 1);
    assert_eq!(bench.run(page, "const two = 2; return two + n"), 3);
    bench.engine.close(page);
}

pub fn a_page_starts_with_its_look_and_what_was_typed_is_noticed(bench: &Bench) {
    let site = Site::start(&[
        ("/", "<meta name=viewport content='width=device-width'><p contenteditable id=a>x</p>"),
        ("/form", "<select><option>1<option>2</select>"),
        ("/slow", "~<title>遅い</title>"),
    ]);
    let page = bench.page();
    let look = Look { size: Some((390, 844)), mobile: true, ..Look::default() };
    bench.engine.load(page, &site.url("/slow"), Store::Usual, look);
    assert!(bench.state(page, "初めの知らせ", |_| true).loading, "読み込み始める前のことを、読み終えたと知らせない");
    assert_eq!(bench.engine.ask(page, "size", json!([])), Err(Miss::Silent), "まだ、何も届いていない");
    bench.engine.close(page);

    let page = bench.page();
    bench.engine.load(page, &site.url("/"), Store::Usual, look);
    bench.state(page, "開いた", |state| !state.loading && state.progress == 100);
    let seen = bench.run(page, "[innerWidth, navigator.userAgent.includes('iPhone')]");
    assert_eq!(seen, json!([390, true]), "初めに読み込むときから");
    bench.engine.look(page, Look::default());
    assert_eq!(bench.run(page, "innerWidth"), 1280, "見せていなくても、元の大きさに戻る");

    assert_eq!(bench.ask(page, "unsaved", json!([])), false);
    bench.run(page, "document.querySelector('#a').textContent = 'ページが変えた'");
    assert_eq!(bench.ask(page, "unsaved", json!([])), false);
    bench.ask(page, "ready", json!(["#a", "", true]));
    bench.engine.gesture(page, Gesture::Text("打った".into())).unwrap();
    assert_eq!(bench.ask(page, "unsaved", json!([])), true);
    bench.engine.close(page);

    let page = bench.open(&site.url("/form"));
    assert_eq!(bench.ask(page, "unsaved", json!([])), false);
    bench.ask(page, "choose", json!(["select", "2"]));
    assert_eq!(bench.ask(page, "unsaved", json!([])), true, "CLI で選んだもの");
    bench.engine.close(page);
}
