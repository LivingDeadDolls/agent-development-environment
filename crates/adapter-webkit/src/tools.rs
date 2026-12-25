//! ページの中を調べる・撮る。どれも、終わるまで待つ。見せていないページも、使う間は動かしておく（`Stage::wake`）。

use std::{
    ptr::null_mut,
    sync::mpsc::{RecvTimeoutError, Sender, channel},
    time::{Duration, Instant},
};

use block2::RcBlock;
use browser::{Miss, PageId, Rect, Shot};
use objc2::{
    AnyThread, MainThreadMarker, MainThreadOnly,
    rc::{Retained, autoreleasepool},
    runtime::{AnyObject, ProtocolObject},
};
use objc2_app_kit::{
    NSBitmapImageFileType, NSBitmapImageRep, NSDeviceRGBColorSpace, NSGraphicsContext, NSImage, NSView,
};
use objc2_foundation::{NSCopying, NSData, NSDictionary, NSError, NSPoint, NSRect, NSSize, NSString, ns_string};
use objc2_web_kit::{
    WKContentWorld, WKPDFConfiguration, WKSnapshotConfiguration, WKUserContentController, WKUserScript,
    WKUserScriptInjectionTime, WKWebView,
};
use serde_json::{Value, json};

use crate::{
    asker::asking,
    ear::Ear,
    private,
    stage::{Stage, later},
};

/// 返事を待つ時間。
const LONGEST: Duration = Duration::from_secs(15);
/// 中の道具を呼ぶ。結果は JSON の文字で、失敗は「!」の後に理由の名前。
const ASK: &str = "if (!globalThis.kit) return '!silent'; try { return JSON.stringify(await kit[tool](...JSON.parse(args)) ?? null) } catch (e) { if (typeof e === 'string') return '!' + e; throw e }";
/// 撮れる大きさ（ページの px）。大きすぎると、画像のためのメモリが足りなくなる。
const TALLEST: f64 = 16000.0;

/// ページの中の道具を置く、ページからは見えない世界。
fn hidden(main: MainThreadMarker) -> Retained<WKContentWorld> {
    // SAFETY: 画面のスレッドにいる
    unsafe { WKContentWorld::worldWithName(ns_string!("kit"), main) }
}

/// 新しく開くページに、いつも中の道具を入れておく。
pub fn install(scripts: &WKUserContentController, main: MainThreadMarker) {
    add(scripts, include_str!("kit.js"), &hidden(main), main);
    let ear = Ear::new(main);
    // SAFETY: 画面のスレッドにいる。受け取る側は、scripts が持つ
    unsafe {
        scripts.addScriptMessageHandler_contentWorld_name(
            ProtocolObject::from_ref(&*ear),
            &hidden(main),
            ns_string!("kit"),
        );
    }
}

/// これから読み込むページで、初めに動かすもの。
fn add(scripts: &WKUserContentController, source: &str, world: &WKContentWorld, main: MainThreadMarker) {
    // SAFETY: 画面のスレッドにいる
    unsafe {
        let script = WKUserScript::initWithSource_injectionTime_forMainFrameOnly_inContentWorld(
            WKUserScript::alloc(main),
            &NSString::from_str(source),
            WKUserScriptInjectionTime::AtDocumentStart,
            true,
            world,
        );
        scripts.addUserScript(&script);
    }
}

/// `act` を画面のスレッドで始め、`done` に返事が届くまで待つ。ページが確認を出したら、答えるまで届かないので、やめる。
pub fn wait<T: Send + 'static>(
    page: PageId,
    act: impl FnOnce(&mut Stage, Sender<Result<T, Miss>>) + Send + 'static,
) -> Result<T, Miss> {
    // 画面のスレッドで待つと、返事も届かない
    if MainThreadMarker::new().is_some() {
        return Err(Miss::Silent);
    }
    let (done, answer) = channel();
    later(move |stage| act(stage, done));
    let start = Instant::now();
    loop {
        match answer.recv_timeout(Duration::from_millis(100)) {
            Ok(answer) => return answer,
            Err(RecvTimeoutError::Timeout) if start.elapsed() < LONGEST => {
                if let Some(asking) = asking(page) {
                    return Err(Miss::Asking(asking));
                }
            }
            Err(_) => return Err(Miss::Silent),
        }
    }
}

pub fn ask(page: PageId, tool: &str, args: &Value) -> Result<Value, Miss> {
    let given = [("tool", tool.to_owned()), ("args", args.to_string())];
    let answer = wait(page, move |stage, done| stage.call(page, ASK, &given, true, done))?;
    match answer.strip_prefix('!') {
        Some(why) => Err(miss(why)),
        None => serde_json::from_str(&answer).map_err(|e| Miss::Script(e.to_string())),
    }
}

/// 名前は、kit.js が投げるもの。`silent` は、まだ何も読み込んでいなくて、中の道具が無いとき（`ASK`）。
fn miss(why: &str) -> Miss {
    match why {
        "silent" => Miss::Silent,
        "gone" => Miss::Gone,
        "none" => Miss::Nothing,
        "selector" => Miss::Selector,
        "hidden" => Miss::Hidden,
        "disabled" => Miss::Disabled,
        "untypable" => Miss::Untypable,
        "option" => Miss::Choice,
        "far" => Miss::Far,
        why => Miss::Script(why.into()),
    }
}

/// 式として動かし、式でなければ、文の並び（値は return で返す）として動かす。
pub fn run(page: PageId, script: &str) -> Result<Value, Miss> {
    // 動き始めてからの失敗は、「!」の後に返す。WebKit の失敗になるのは、書き方の間違いだけなので、2 回動かすことはない
    let call = |whole: &str| {
        let body = format!(
            "try {{ const $kit = await {whole}; return JSON.stringify($kit === undefined ? null : $kit) ?? 'null' }} catch (e) {{ return '!' + e }}"
        );
        wait(page, move |stage, done| stage.call(page, &body, &[], false, done))
    };
    let answer = match call(&format!("(\n{script}\n)")) {
        Err(Miss::Script(why)) if why.starts_with("SyntaxError") => call(&format!("(async () => {{\n{script}\n}})()"))?,
        answer => answer?,
    };
    match answer.strip_prefix('!') {
        Some(why) => Err(Miss::Script(why.into())),
        None => serde_json::from_str(&answer).map_err(|e| Miss::Script(e.to_string())),
    }
}

/// 今のページと、これから読み込むページの、console に出たものを覚える。
pub fn record(page: PageId) -> Result<(), Miss> {
    const CONSOLE: &str = include_str!("console.js");
    let new = wait(page, move |stage, done| {
        let Some(view) = stage.wake(page) else { return drop(done.send(Err(Miss::Silent))) };
        // SAFETY: 画面のスレッドにいる
        unsafe {
            let scripts = view.configuration().userContentController();
            let had = scripts.userScripts().iter().any(|script| script.source().to_string() == CONSOLE);
            if !had {
                add(&scripts, CONSOLE, &WKContentWorld::pageWorld(stage.main), stage.main);
            }
            let _ = done.send(Ok(!had));
        }
    })?;
    if new { run(page, CONSOLE).map(drop) } else { Ok(()) }
}

pub fn shoot(page: PageId, shot: Shot) -> Result<Vec<u8>, Miss> {
    let size = match shot {
        Shot::Whole | Shot::Part(_) => ask(page, "size", &json!([]))?,
        _ => Value::Null,
    };
    let side = |name: &str| size[name].as_f64().unwrap_or_default();
    let whole = Rect { x: 0.0, y: 0.0, width: side("wholeWidth"), height: side("wholeHeight") };
    // 四角が見えている所からはみ出すと、その分が真っ白になる。はみ出すものは、別に撮る。数えるのは、ページの左上から
    let over = match shot {
        Shot::Whole => Some(whole),
        Shot::Part(Rect { x, y, width, height }) => {
            // 端の 1px は、数え方の丸めで、はみ出すことがある
            let within = |from: f64, long: f64, most: f64| from >= -1.0 && from + long <= most + 1.0;
            let inside = within(x, width, side("width")) && within(y, height, side("height"));
            (!inside).then(|| Rect { x: x + side("x"), y: y + side("y"), width, height })
        }
        _ => None,
    };
    wait(page, move |stage, done| match (shot, over) {
        (Shot::Pdf, _) => stage.print(page, None, done),
        (_, Some(Rect { x, y, width, height })) => {
            let part = Rect { x, y, width: width.min(TALLEST), height: height.min(TALLEST) };
            stage.shoot_far(page, part, whole, done);
        }
        (Shot::Part(part), None) => stage.shoot(page, Some(part), false, done),
        _ => stage.shoot(page, None, shot == Shot::Frame, done),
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
        // ページの側で動かしたものは、利用者が押したのと同じことができる
        if !in_hidden {
            view.lead(false);
        }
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

    /// 見えていない所も含む `part`（ページの左上から数えた px）を、画像で。全体（`whole`）を撮ってから、切り取る。
    /// 全体が大きすぎるか、全体を撮る口の無い macOS 14 では、PDF を描く。透けるグラデーションが、透けない色になる。
    fn shoot_far(&mut self, page: PageId, part: Rect, whole: Rect, done: Sender<Result<Vec<u8>, Miss>>) {
        let Some(view) = self.wake(page) else { return drop(done.send(Err(Miss::Silent))) };
        // SAFETY: 画面のスレッドにいる
        let (settings, zoom) = unsafe { (WKSnapshotConfiguration::new(self.main), view.pageZoom()) };
        if whole.width.max(whole.height) <= TALLEST && private::shoot_whole(&settings) {
            let canvas = Canvas { fine: fine(&view), whole: on_view(whole, zoom).size, part: on_view(part, zoom) };
            take(&view, &settings, Some(canvas), false, done);
        } else {
            self.print(page, Some(part), done);
        }
    }

    /// ページの全体を、PDF で。`part`（ページの左上から数えた px）を渡すと、そこだけを、画像で。
    fn print(&mut self, page: PageId, part: Option<Rect>, done: Sender<Result<Vec<u8>, Miss>>) {
        let Some(view) = self.wake(page) else { return drop(done.send(Err(Miss::Silent))) };
        let fine = fine(&view);
        let made = RcBlock::new(move |data: *mut NSData, error: *mut NSError| {
            // SAFETY: WebKit が渡す、呼ばれている間は生きているもの。どちらかは null
            let (data, error) = unsafe { (data.as_ref(), error.as_ref()) };
            let failed = || Miss::Script(error.map(reason).unwrap_or_default());
            let image = data.filter(|_| part.is_some()).and_then(|data| NSImage::initWithData(NSImage::alloc(), data));
            match (image, data) {
                (Some(image), _) => {
                    let whole = image.size();
                    let canvas = Canvas { fine, whole, part: NSRect::new(NSPoint::ZERO, whole) };
                    encode(Taken(image), Some(canvas), false, done.clone());
                }
                (None, Some(data)) if part.is_none() => drop(done.send(Ok(data.to_vec()))),
                _ => drop(done.send(Err(failed()))),
            }
        });
        // SAFETY: 画面のスレッドにいる
        unsafe {
            let settings = WKPDFConfiguration::new(self.main);
            if let Some(part) = part {
                settings.setRect(on_view(part, view.pageZoom()));
            }
            view.createPDFWithConfiguration_completionHandler(Some(&settings), &made);
        }
    }

    /// `part` は、ページの px で。`small` は、JPEG で。
    fn shoot(&mut self, page: PageId, part: Option<Rect>, small: bool, done: Sender<Result<Vec<u8>, Miss>>) {
        let Some(view) = self.wake(page) else { return drop(done.send(Err(Miss::Silent))) };
        // SAFETY: 画面のスレッドにいる
        unsafe {
            let settings = WKSnapshotConfiguration::new(self.main);
            if let Some(part) = part {
                settings.setRect(on_view(part, view.pageZoom()));
            }
            take(&view, &settings, None, small, done);
        }
    }
}

/// 撮って、画像のファイルにする。
fn take(
    view: &WKWebView,
    settings: &WKSnapshotConfiguration,
    canvas: Option<Canvas>,
    small: bool,
    done: Sender<Result<Vec<u8>, Miss>>,
) {
    let taken = RcBlock::new(move |image: *mut NSImage, error: *mut NSError| {
        // SAFETY: WebKit が渡す、呼ばれている間は生きているもの。どちらかは null
        let (image, error) = unsafe { (Retained::retain(image), error.as_ref()) };
        match image {
            Some(image) => encode(Taken(image), canvas, small, done.clone()),
            None => drop(done.send(Err(Miss::Script(error.map(reason).unwrap_or_default())))),
        }
    });
    // SAFETY: 画面のスレッドにいる
    unsafe { view.takeSnapshotWithConfiguration_completionHandler(Some(settings), &taken) };
}

/// 画面の細かさ（1 つの長さに、いくつの点があるか）。見えている所を撮ったものと、そろえる。
fn fine(view: &NSView) -> f64 {
    view.window().map_or(1.0, |window| window.backingScaleFactor())
}

/// ページの px を、`WKWebView` の座標にする。
fn on_view(Rect { x, y, width, height }: Rect, zoom: f64) -> NSRect {
    NSRect::new(NSPoint::new(x * zoom, y * zoom), NSSize::new(width * zoom, height * zoom))
}

/// スクリプトの失敗なら、その文。ほかは、WebKit の説明。
fn reason(error: &NSError) -> String {
    let thrown = error.userInfo().objectForKey(ns_string!("WKJavaScriptExceptionMessage"));
    let thrown = thrown.and_then(|text| text.downcast::<NSString>().ok()).map(|text| text.to_string());
    thrown.unwrap_or_else(|| error.localizedDescription().to_string())
}

/// 撮った画像。
struct Taken(Retained<NSImage>);

// SAFETY: 渡した側は、もう使わない。NSImage は、1 度に 1 つのスレッドからなら、どこで使ってもよい
unsafe impl Send for Taken {}

/// 描き直すときの、大きさと切り取る所。どれも `WKWebView` の長さで、左上から数える。
#[derive(Clone, Copy)]
struct Canvas {
    /// 1 つの長さを、いくつの点で描くか
    fine: f64,
    /// 画像の全体。画像の `size` には頼らない（細かい画面で全体を撮ったものは、点の数になっている）
    whole: NSSize,
    part: NSRect,
}

/// 画像のファイルにする。`canvas` があれば、描き直してから。長いページでは何秒もかかるので、画面のスレッドを使わない。
fn encode(image: Taken, canvas: Option<Canvas>, small: bool, done: Sender<Result<Vec<u8>, Miss>>) {
    std::thread::spawn(move || {
        let Taken(image) = { image };
        let made = autoreleasepool(|_| encoded(&image, canvas, small));
        let _ = done.send(made.ok_or_else(|| Miss::Script(String::new())));
    });
}

fn encoded(image: &NSImage, canvas: Option<Canvas>, small: bool) -> Option<Vec<u8>> {
    let bitmap = match canvas {
        Some(canvas) => drawn(image, canvas)?,
        None => NSBitmapImageRep::imageRepWithData(&*image.TIFFRepresentation()?)?,
    };
    let kind = if small { NSBitmapImageFileType::JPEG } else { NSBitmapImageFileType::PNG };
    // SAFETY: 渡す項目は無い
    let encoded = unsafe { bitmap.representationUsingType_properties(kind, &NSDictionary::new()) }?;
    Some(encoded.to_vec())
}

/// 撮ったものか PDF を描く。PDF の大きさを変えて `TIFFRepresentation` に頼むと、何も描かれないので、じかに描く。
fn drawn(image: &NSImage, Canvas { fine, whole, part }: Canvas) -> Option<Retained<NSBitmapImageRep>> {
    let NSRect { origin, size } = part;
    let bitmap = blank((size.width * fine).round(), (size.height * fine).round())?;
    // 描く先は、左下から数える
    let below = whole.height - origin.y - size.height;
    let corner = NSPoint::new(-origin.x * fine, -below * fine);
    let context = NSGraphicsContext::graphicsContextWithBitmapImageRep(&bitmap)?;
    NSGraphicsContext::saveGraphicsState_class();
    NSGraphicsContext::setCurrentContext(Some(&context));
    image.drawInRect(NSRect::new(corner, NSSize::new(whole.width * fine, whole.height * fine)));
    NSGraphicsContext::restoreGraphicsState_class();
    Some(bitmap)
}

/// 何も描いていない画像。
fn blank(width: f64, height: f64) -> Option<Retained<NSBitmapImageRep>> {
    // SAFETY: 点の置き場所は渡さない（向こうで用意する）
    unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(),
            null_mut(),
            width as isize,
            height as isize,
            8,
            4,
            true,
            false,
            NSDeviceRGBColorSpace,
            0,
            0,
        )
    }
}

#[cfg(test)]
mod tests {
    use std::ptr::NonNull;

    use super::*;

    /// 試験の窓は、細かくない画面で動くことがあるので、細かい画面で撮ったものを、ここで作って確かめる。
    #[test]
    fn a_picture_taken_on_a_fine_screen_is_drawn_and_cut_in_its_real_size() {
        const RED: [usize; 5] = [255, 0, 0, 255, 0];
        const LIME: [usize; 5] = [0, 255, 0, 255, 0];
        const BLUE: [usize; 5] = [0, 0, 255, 255, 0];
        // 20×10 の長さのページ。左上が赤、右上が緑、下が青。画像の大きさは、点の数（2 倍）になっている
        let dots = blank(40.0, 20.0).unwrap();
        for (x, y) in (0..40).flat_map(|x| (0..20).map(move |y| (x, y))) {
            let mut color = if y >= 10 {
                BLUE
            } else if x < 20 {
                RED
            } else {
                LIME
            };
            // SAFETY: 1 つの点の色は、5 つまで
            unsafe { dots.setPixel_atX_y(NonNull::from(&mut color).cast(), x, y) };
        }
        let image = NSImage::initWithSize(NSImage::alloc(), NSSize::new(40.0, 20.0));
        image.addRepresentation(&dots);
        let whole = NSSize::new(20.0, 10.0);
        let draw = |x: f64, y: f64, width: f64, height: f64| {
            let part = NSRect::new(NSPoint::new(x, y), NSSize::new(width, height));
            drawn(&image, Canvas { fine: 2.0, whole, part }).unwrap()
        };
        let color = |bitmap: &NSBitmapImageRep, x: isize, y: isize| {
            let mut color = [0_usize; 5];
            // SAFETY: 同じ
            unsafe { bitmap.getPixel_atX_y(NonNull::from(&mut color).cast(), x, y) };
            color
        };
        let all = draw(0.0, 0.0, 20.0, 10.0);
        assert_eq!((all.pixelsWide(), all.pixelsHigh()), (40, 20));
        assert_eq!([color(&all, 5, 5), color(&all, 35, 5), color(&all, 35, 15)], [RED, LIME, BLUE]);
        let part = draw(12.0, 1.0, 6.0, 3.0);
        assert_eq!((part.pixelsWide(), part.pixelsHigh()), (12, 6));
        assert_eq!([color(&part, 2, 2), color(&part, 9, 4)], [LIME, LIME], "右上だけを切り取る");
    }
}
