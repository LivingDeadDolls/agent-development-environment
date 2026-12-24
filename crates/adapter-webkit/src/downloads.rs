//! ダウンロード。ページを閉じても続く。

use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    ptr::null_mut,
    sync::mpsc::Sender,
};

use block2::DynBlock;
use browser::{News, PageId};
use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    rc::Retained,
    runtime::{AnyObject, NSObject, ProtocolObject},
};
use objc2_foundation::{NSData, NSDictionary, NSError, NSObjectProtocol, NSString, NSURL, NSURLResponse, ns_string};
use objc2_web_kit::{WKDownload, WKDownloadDelegate};

struct One {
    download: Retained<WKDownload>,
    page: Option<PageId>,
    /// 置く所。まだ決まっていなければ空
    file: PathBuf,
}

pub struct Going {
    news: Sender<News>,
    all: RefCell<Vec<One>>,
}

define_class!(
    // SAFETY: NSObject の子クラスにするのに、ほかの決まりは無い
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Going]
    pub struct Downloads;

    // SAFETY: NSObject が実装している
    unsafe impl NSObjectProtocol for Downloads {}

    // SAFETY: 引数と返す値の型は、WKDownloadDelegate の宣言と同じ
    unsafe impl WKDownloadDelegate for Downloads {
        #[unsafe(method(download:decideDestinationUsingResponse:suggestedFilename:completionHandler:))]
        fn decide(
            &self,
            download: &WKDownload,
            _: &NSURLResponse,
            name: &NSString,
            answer: &DynBlock<dyn Fn(*mut NSURL)>,
        ) {
            let folder = std::env::home_dir().unwrap_or_default().join("Downloads");
            let file = place(&folder, &safe(&name.to_string()));
            let url = NSURL::fileURLWithPath(&NSString::from_str(&file.to_string_lossy()));
            let ready = std::fs::create_dir_all(&folder).is_ok();
            let mut all = self.ivars().all.borrow_mut();
            all.iter_mut().filter(|one| &*one.download == download).for_each(|one| one.file = file.clone());
            drop(all);
            answer.call((if ready { Retained::as_ptr(&url).cast_mut() } else { null_mut() },));
        }

        #[unsafe(method(downloadDidFinish:))]
        fn finish(&self, download: &WKDownload) {
            if let Some(One { page, file, .. }) = self.take(download) {
                distrust(&file);
                self.tell(News::Downloaded { page, file, done: true });
            }
        }

        #[unsafe(method(download:didFailWithError:resumeData:))]
        fn fail(&self, download: &WKDownload, error: &NSError, _: Option<&NSData>) {
            log::error!("could not download: {} {}", error.domain(), error.code());
            if let Some(One { page, file, .. }) = self.take(download) {
                self.tell(News::Downloaded { page, file, done: false });
            }
        }
    }
);

impl Downloads {
    pub fn new(news: Sender<News>, main: MainThreadMarker) -> Retained<Self> {
        let downloads = Self::alloc(main).set_ivars(Going { news, all: RefCell::default() });
        // SAFETY: NSObject の init
        unsafe { msg_send![super(downloads), init] }
    }

    /// 始まったものを受け持つ。
    pub fn keep(&self, download: &WKDownload, page: Option<PageId>) {
        // SAFETY: 画面のスレッドにいる。受け取る側は、アプリが終わるまである
        unsafe { download.setDelegate(Some(ProtocolObject::from_ref(self))) };
        self.ivars().all.borrow_mut().push(One { download: download.into(), page, file: PathBuf::new() });
    }

    fn take(&self, download: &WKDownload) -> Option<One> {
        let mut all = self.ivars().all.borrow_mut();
        let at = all.iter().position(|one| &*one.download == download)?;
        Some(all.remove(at))
    }

    fn tell(&self, news: News) {
        // 送れないのは、アプリが終わるとき
        let _ = self.ivars().news.send(news);
    }
}

/// サイトが付けた名前から、ほかの場所を指すもの・隠れるもの・見た目を偽るもの（拡張子の並びを逆に見せる文字など）を除く。
fn safe(name: &str) -> String {
    let deceiving = |c: char| {
        c.is_control()
            || matches!(c, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
    };
    let last = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let clean: String = last.replace(':', "-").chars().filter(|c| !deceiving(*c)).collect();
    let clean = clean.trim().trim_start_matches('.');
    if clean.is_empty() { "download".into() } else { clean.into() }
}

/// 同じ名前があれば、番号を付ける。前のものを、上書きしない。長すぎる名前は、切る。
fn place(folder: &Path, name: &str) -> PathBuf {
    let (stem, extension) = match name.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() && extension.len() < 20 => (stem, format!(".{extension}")),
        _ => (name, String::new()),
    };
    let stem: String = stem.chars().take(80).collect();
    let numbered = |n: u32| folder.join(format!("{stem} ({n}){extension}"));
    let first = folder.join(format!("{stem}{extension}"));
    // リンク切れのシンボリックリンクも、あるものとして数える
    let free = |file: &PathBuf| file.symlink_metadata().is_err();
    if free(&first) { first } else { (1..).map(numbered).find(free).unwrap_or(first) }
}

/// ネットから来たものという印を付ける。開くときに、macOS が中身を確かめる（アプリやスクリプトを、尋ねずに動かさない）。
fn distrust(file: &Path) {
    let url = NSURL::fileURLWithPath(&NSString::from_str(&file.to_string_lossy()));
    let kind: Retained<AnyObject> = ns_string!("LSQuarantineTypeWebDownload").copy_object();
    let marks = NSDictionary::from_slices(&[ns_string!("LSQuarantineType")], &[&*kind]);
    // SAFETY: 値は、この項目の決まった形（文字の辞書）
    let marked = unsafe { url.setResourceValue_forKey_error(Some(&marks), ns_string!("NSURLQuarantinePropertiesKey")) };
    if let Err(e) = marked {
        log::error!("could not mark a download: {}", e.localizedDescription());
    }
}

trait CopyObject {
    fn copy_object(&self) -> Retained<AnyObject>;
}

impl CopyObject for NSString {
    fn copy_object(&self) -> Retained<AnyObject> {
        NSString::from_str(&self.to_string()).into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_from_a_site_stays_in_the_folder_and_does_not_overwrite() {
        for (name, expected) in [
            ("report.csv", "report.csv"),
            ("../../.zshrc", "zshrc"),
            ("a/b\\c.txt", "c.txt"),
            ("..", "download"),
            ("", "download"),
            ("cod\u{202e}fdp.app", "codfdp.app"),
            ("日本語 メモ.md", "日本語 メモ.md"),
        ] {
            assert_eq!(safe(name), expected, "{name:?}");
        }
        let folder = tempfile::tempdir().unwrap();
        let take = |name: &str| {
            let file = place(folder.path(), name);
            std::fs::write(&file, "").unwrap();
            file.file_name().unwrap().to_str().unwrap().to_owned()
        };
        assert_eq!(
            [take("a.tar.gz"), take("a.tar.gz"), take("a"), take("a")],
            ["a.tar.gz", "a.tar (1).gz", "a", "a (1)"]
        );
        assert_eq!(take(&format!("{}.pdf", "長".repeat(300))), format!("{}.pdf", "長".repeat(80)));
    }
}
