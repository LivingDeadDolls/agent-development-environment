//! ページの中を調べる・撮る。どれも、終わるまで待つ。見せていないページも、使う間は動かしておく（`Stage::wake`）。

use std::{
    sync::mpsc::{Sender, channel},
    time::Duration,
};

use block2::RcBlock;
use browser::{Miss, PageId, Rect, Shot};
use objc2::{
    AnyThread, MainThreadMarker, MainThreadOnly,
    rc::Retained,
    runtime::{AnyObject, ProtocolObject},
};
use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep, NSImage};
use objc2_foundation::{NSCopying, NSDictionary, NSError, NSPoint, NSRect, NSSize, NSString, ns_string};
use objc2_web_kit::{
    WKContentWorld, WKSnapshotConfiguration, WKUserContentController, WKUserScript, WKUserScriptInjectionTime,
};
use serde_json::{Value, json};

use crate::stage::{Stage, later};

/// 返事を待つ時間。
const LONGEST: Duration = Duration::from_secs(15);
/// 中の道具を呼ぶ。結果は JSON の文字で、失敗は「!」の後に理由の名前。
const ASK: &str = "try { return JSON.stringify(await kit[tool](...JSON.parse(args)) ?? null) } catch (e) { if (typeof e === 'string') return '!' + e; throw e }";
/// 撮れる大きさ（ページの px）。大きすぎると、画像のためのメモリが足りなくなる。
const TALLEST: f64 = 16000.0;

/// ページの中の道具を置く、ページからは見えない世界。
fn hidden(main: MainThreadMarker) -> Retained<WKContentWorld> {
    // SAFETY: 画面のスレッドにいる
    unsafe { WKContentWorld::worldWithName(ns_string!("kit"), main) }
}

/// 新しく開くページに、いつも中の道具を入れておく。
pub fn install(scripts: &WKUserContentController, main: MainThreadMarker) {
    // SAFETY: 画面のスレッドにいる
    unsafe {
        let script = WKUserScript::initWithSource_injectionTime_forMainFrameOnly_inContentWorld(
            WKUserScript::alloc(main),
            &NSString::from_str(include_str!("kit.js")),
            WKUserScriptInjectionTime::AtDocumentStart,
            true,
            &hidden(main),
        );
        scripts.addUserScript(&script);
    }
}

/// `act` を画面のスレッドで始め、`done` に返事が届くまで待つ。
pub fn wait<T: Send + 'static>(
    act: impl FnOnce(&mut Stage, Sender<Result<T, Miss>>) + Send + 'static,
) -> Result<T, Miss> {
    // 画面のスレッドで待つと、返事も届かない
    if MainThreadMarker::new().is_some() {
        return Err(Miss::Silent);
    }
    let (done, answer) = channel();
    later(move |stage| act(stage, done));
    answer.recv_timeout(LONGEST).unwrap_or(Err(Miss::Silent))
}

pub fn ask(page: PageId, tool: &str, args: &Value) -> Result<Value, Miss> {
    let given = [("tool", tool.to_owned()), ("args", args.to_string())];
    let answer = wait(move |stage, done| stage.call(page, ASK, &given, true, done))?;
    match answer.strip_prefix('!') {
        Some(why) => Err(miss(why)),
        None => serde_json::from_str(&answer).map_err(|e| Miss::Script(e.to_string())),
    }
}

/// 名前は、kit.js が投げるもの。
fn miss(why: &str) -> Miss {
    match why {
        "gone" => Miss::Gone,
        "none" => Miss::Nothing,
        "selector" => Miss::Selector,
        "hidden" => Miss::Hidden,
        "disabled" => Miss::Disabled,
        "untypable" => Miss::Untypable,
        "option" => Miss::Choice,
        why => Miss::Script(why.into()),
    }
}

/// 式として動かし、式でなければ、文の並び（値は return で返す）として動かす。
pub fn run(page: PageId, script: &str) -> Result<Value, Miss> {
    let finish = "return JSON.stringify(found === undefined ? null : found)";
    let call = |body: String| {
        let answer = wait(move |stage, done| stage.call(page, &body, &[], false, done))?;
        serde_json::from_str(&answer).map_err(|e| Miss::Script(e.to_string()))
    };
    match call(format!("const found = await (\n{script}\n);\n{finish}")) {
        Err(Miss::Script(why)) if why.starts_with("SyntaxError") => {
            call(format!("const found = await (async () => {{\n{script}\n}})();\n{finish}"))
        }
        done => done,
    }
}

pub fn shoot(page: PageId, shot: Shot) -> Result<Vec<u8>, Miss> {
    let whole = if shot == Shot::Whole { Some(ask(page, "size", &json!([]))?) } else { None };
    wait(move |stage, done| {
        let part = match (shot, whole) {
            (Shot::Part(part), _) => Some(part),
            (_, Some(size)) => {
                let side = |name: &str| size["whole"][name].as_f64().unwrap_or_default().min(TALLEST);
                Some(Rect { x: 0.0, y: 0.0, width: side("width"), height: side("height") })
            }
            _ => None,
        };
        stage.shoot(page, part, shot == Shot::Whole, done);
    })
}

impl Stage {
    /// ページで、関数の中身 `body` を動かす。`hidden` なら、中の道具のある世界で。返すのは、文字だけ。
    fn call(
        &mut self,
        page: PageId,
        body: &str,
        args: &[(&str, String)],
        in_hidden: bool,
        done: Sender<Result<String, Miss>>,
    ) {
        let Some(view) = self.wake(page) else { return drop(done.send(Err(Miss::Silent))) };
        let names: Vec<_> = args.iter().map(|(name, _)| NSString::from_str(name)).collect();
        let keys: Vec<&ProtocolObject<dyn NSCopying>> =
            names.iter().map(|name| ProtocolObject::from_ref(&**name)).collect();
        let values: Vec<Retained<AnyObject>> = args.iter().map(|(_, text)| NSString::from_str(text).into()).collect();
        let values: Vec<&AnyObject> = values.iter().map(|value| &**value).collect();
        let answer = RcBlock::new(move |value: *mut AnyObject, error: *mut NSError| {
            // SAFETY: WebKit が渡す、呼ばれている間は生きているもの。どちらかは null
            let (value, error) = unsafe { (value.as_ref(), error.as_ref()) };
            let text = value.and_then(|value| value.downcast_ref::<NSString>()).map(|text| text.to_string());
            // 待つのをやめていれば、届かない
            let _ = done.send(text.ok_or_else(|| Miss::Script(error.map(reason).unwrap_or_default())));
        });
        // SAFETY: 画面のスレッドにいる。渡す値は、どれも文字
        unsafe {
            let given: Retained<NSDictionary<NSString, AnyObject>> =
                Retained::cast_unchecked(NSDictionary::<ProtocolObject<dyn NSCopying>, AnyObject>::from_slices(
                    &keys, &values,
                ));
            let world = if in_hidden { hidden(self.main) } else { WKContentWorld::pageWorld(self.main) };
            view.callAsyncJavaScript_arguments_inFrame_inContentWorld_completionHandler(
                &NSString::from_str(body),
                Some(&given),
                None,
                &world,
                Some(&answer),
            );
        }
    }

    /// `part` は、ページの px で。`whole` なら、見えていない所まで。
    fn shoot(&mut self, page: PageId, part: Option<Rect>, whole: bool, done: Sender<Result<Vec<u8>, Miss>>) {
        let Some(view) = self.wake(page) else { return drop(done.send(Err(Miss::Silent))) };
        let _ = whole;
        // SAFETY: 画面のスレッドにいる
        unsafe {
            let settings = WKSnapshotConfiguration::new(self.main);
            if let Some(Rect { x, y, width, height }) = part {
                let zoom = view.pageZoom();
                let size = NSSize::new(width * zoom, height * zoom);
                settings.setRect(NSRect::new(NSPoint::new(x * zoom, y * zoom), size));
            }
            let taken = RcBlock::new(move |image: *mut NSImage, error: *mut NSError| {
                let png = image.as_ref().and_then(png);
                let failed = || Miss::Script(error.as_ref().map(reason).unwrap_or_default());
                let _ = done.send(png.ok_or_else(failed));
            });
            view.takeSnapshotWithConfiguration_completionHandler(Some(&settings), &taken);
        }
    }
}

/// スクリプトの失敗なら、その文。ほかは、WebKit の説明。
fn reason(error: &NSError) -> String {
    let thrown = error.userInfo().objectForKey(ns_string!("WKJavaScriptExceptionMessage"));
    let thrown = thrown.and_then(|text| text.downcast::<NSString>().ok()).map(|text| text.to_string());
    thrown.unwrap_or_else(|| error.localizedDescription().to_string())
}

fn png(image: &NSImage) -> Option<Vec<u8>> {
    let bitmap = NSBitmapImageRep::imageRepWithData(&*image.TIFFRepresentation()?)?;
    // SAFETY: 渡す項目は無い
    let png = unsafe { bitmap.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new()) }?;
    Some(png.to_vec())
}
