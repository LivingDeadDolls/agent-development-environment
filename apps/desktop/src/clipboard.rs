//! macOS のクリップボードと、画面に落とされたファイル。
//! 画面（WebKit）からは、押した直後でないと書けず、読むと「ペースト」のボタンが出て、もう 1 回押すことになる。

use std::{
    collections::HashMap,
    fs, io,
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
};

use objc2::{
    AnyThread, ClassType, MainThreadMarker,
    rc::Retained,
    runtime::{AnyObject, ProtocolObject},
    sel,
};
use objc2_app_kit::{
    NSApplication, NSBitmapImageFileType, NSBitmapImageRep, NSImage, NSPasteboard, NSPasteboardTypePNG,
    NSPasteboardTypeString, NSPasteboardTypeTIFF,
};
use objc2_foundation::{NSArray, NSData, NSDictionary, NSString, NSURL};

pub fn copy(text: &str) {
    let board = NSPasteboard::generalPasteboard();
    board.clearContents();
    // SAFETY: AppKit が持つ、変わらない文字列
    board.setString_forType(&NSString::from_str(text), unsafe { NSPasteboardTypeString });
}

/// ファイルそのものを入れる。`files` は絶対パス。Finder などに貼り付けられる。
pub fn copy_files(files: &[String]) {
    let board = NSPasteboard::generalPasteboard();
    board.clearContents();
    let url = |file: &String| ProtocolObject::from_retained(NSURL::fileURLWithPath(&NSString::from_str(file)));
    board.writeObjects(&NSArray::from_retained_slice(&files.iter().map(url).collect::<Vec<_>>()));
}

/// 画像を入れる。画像として読めなければ false。
pub fn copy_image(file: &Path) -> bool {
    let path = NSString::from_str(&file.to_string_lossy());
    let Some(image) = NSImage::initWithContentsOfFile(NSImage::alloc(), &path) else { return false };
    let board = NSPasteboard::generalPasteboard();
    board.clearContents();
    board.writeObjects(&NSArray::from_retained_slice(&[ProtocolObject::from_retained(image)]))
}

/// PNG の画像を入れる。
pub fn copy_png(png: &[u8]) {
    let board = NSPasteboard::generalPasteboard();
    board.clearContents();
    // SAFETY: AppKit が持つ、変わらない文字列
    board.setData_forType(Some(&NSData::with_bytes(png)), unsafe { NSPasteboardTypePNG });
}

/// 入っているファイルの、絶対パス。ファイルが入っていなければ、空。
pub fn files() -> Vec<String> {
    let board = NSPasteboard::generalPasteboard();
    // SAFETY: NSURL は、クリップボードから読める型（NSPasteboardReading）
    let found = unsafe { board.readObjectsForClasses_options(&NSArray::from_slice(&[NSURL::class()]), None) };
    let path = |item: Retained<AnyObject>| Some(item.downcast::<NSURL>().ok()?.filePathURL()?.path()?.to_string());
    found.iter().flat_map(|items| items.iter()).filter_map(path).collect()
}

/// メニューの「ペースト」と同じことをする。メインスレッドで呼ぶ。
pub fn paste() {
    if let Some(main) = MainThreadMarker::new() {
        // SAFETY: `paste:` は、送り手だけを受け取る標準の操作
        unsafe { NSApplication::sharedApplication(main).sendAction_to_from(sel!(paste:), None, None) };
    }
}

/// クリップボードにある、文字のほかのもの。
pub enum Held {
    /// ファイルの絶対パス
    Files(Vec<String>),
    Png(Vec<u8>),
    /// PNG ではない画像
    Image(Vec<u8>),
}

/// クリップボードにあるファイルか、文字が無いときの画像。メインスレッドで呼ぶ。
pub fn read() -> Option<Held> {
    let files = files();
    if !files.is_empty() {
        return Some(Held::Files(files));
    }
    let board = NSPasteboard::generalPasteboard();
    // SAFETY: AppKit が持つ、変わらない文字列
    let (text, png, tiff) = unsafe { (NSPasteboardTypeString, NSPasteboardTypePNG, NSPasteboardTypeTIFF) };
    // 表計算ソフトなどは、文字と一緒に、その絵も入れる
    if board.stringForType(text).is_some_and(|text| !text.is_empty()) {
        return None;
    }
    let data = |kind| board.dataForType(kind).map(|data| data.to_vec());
    data(png).map(Held::Png).or_else(|| data(tiff).map(Held::Image))
}

/// ターミナルに渡すパス。画像は、一時ファイルにする。`app` は、アプリの ID。
pub fn paths(app: &str, held: Held) -> Vec<String> {
    let image = match held {
        Held::Files(files) => return files,
        Held::Png(image) => Some(image),
        Held::Image(image) => png(&image),
    };
    let save = |image: Vec<u8>| {
        let path = room(app)?.join("image.png");
        fs::write(&path, image).map(|()| path.to_string_lossy().into_owned())
    };
    match image.map(save) {
        Some(Ok(path)) => vec![path],
        Some(Err(e)) => {
            log::error!("could not save the pasted image: {e}");
            vec![]
        }
        None => vec![],
    }
}

fn png(image: &[u8]) -> Option<Vec<u8>> {
    let image = NSBitmapImageRep::imageRepWithData(&NSData::with_bytes(image))?;
    // SAFETY: 何も指定しない
    let png = unsafe { image.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new()) };
    png.map(|png| png.to_vec())
}

/// 一時ファイルを置く、新しいフォルダ。macOS が、しばらく使われないものを消す。
fn room(app: &str) -> io::Result<PathBuf> {
    let all = std::env::temp_dir().join(app);
    fs::create_dir_all(&all)?;
    tempfile::Builder::new().prefix("").tempdir_in(all).map(tempfile::TempDir::keep)
}

/// 写しておく、落とされたファイルの大きさの上限（バイト）。写す間、画面が止まる
const LARGEST: u64 = 64 * 1024 * 1024;

/// 落とされたファイルのうち、写しておいたもの（元のパス → 写し）。次に落とされるまで持つ。
#[derive(Default)]
pub struct Dropped(Mutex<HashMap<String, String>>);

impl Dropped {
    /// 一時フォルダの中のものを写しておく。撮ったばかりのスクリーンショットの札などは、落とした直後に消える。
    pub fn keep(&self, app: &str, paths: &[PathBuf]) {
        let whole = |path: &Path| path.to_string_lossy().into_owned();
        let kept = paths.iter().filter_map(|path| Some((whole(path), whole(&copied(app, path)?))));
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = kept.collect();
    }

    /// 使うパス。
    pub fn paths(&self, paths: Vec<String>) -> Vec<String> {
        let kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        paths.into_iter().map(|path| kept.get(&path).cloned().unwrap_or(path)).collect()
    }
}

/// 消えうるファイルの写し。消えないもの、フォルダ、大きすぎるものなら None。
fn copied(app: &str, path: &Path) -> Option<PathBuf> {
    let (real, temporary) = (path.canonicalize().ok()?, std::env::temp_dir().canonicalize().ok()?);
    let vanishes = real.starts_with(&temporary) && !real.starts_with(temporary.join(app));
    fs::metadata(&real).ok().filter(|file| vanishes && file.is_file() && file.len() <= LARGEST)?;
    let copy = room(app).ok()?.join(real.file_name()?);
    fs::copy(&real, &copy).ok().map(|_| copy)
}

#[cfg(test)]
mod tests {
    use super::*;

    const APP: &str = "local.test.clipboard";

    #[test]
    fn a_dropped_file_that_vanishes_is_kept_and_the_others_stay_where_they_are() {
        let folder = tempfile::tempdir().unwrap();
        let shot = folder.path().join("スクリーンショット 1.png");
        fs::write(&shot, "x").unwrap();
        let stays = PathBuf::from("/etc/hosts");
        let dropped = Dropped::default();
        dropped.keep(APP, &[shot.clone(), stays.clone(), folder.path().into()]);
        fs::remove_file(&shot).unwrap();
        let used = [&shot, &stays].map(|path| path.to_string_lossy().into_owned());
        let paths = dropped.paths(used.to_vec());
        assert!(paths[0].ends_with("/スクリーンショット 1.png") && paths[0] != used[0], "{paths:?}");
        assert_eq!((fs::read_to_string(&paths[0]).unwrap().as_str(), &paths[1]), ("x", &used[1]));
        // 写したものを落としても、もう写さない
        dropped.keep(APP, &[PathBuf::from(&paths[0])]);
        assert_eq!(dropped.paths(vec![paths[0].clone()]), [paths[0].clone()]);
        fs::remove_dir_all(std::env::temp_dir().join(APP)).unwrap();
    }

    #[test]
    fn an_image_that_is_not_png_becomes_one() {
        // 1 画素の GIF
        let gif = b"GIF89a\x01\0\x01\0\x80\0\0\xff\0\0\0\0\0,\0\0\0\0\x01\0\x01\0\0\x02\x02D\x01\0;";
        assert!(png(gif).unwrap().starts_with(b"\x89PNG"));
        assert_eq!(png(b"not an image"), None);
    }
}
