//! ダウンロード。ページを閉じても続く。

use std::{
    cell::{Cell, RefCell},
    path::{Path, PathBuf},
    ptr::null_mut,
    sync::mpsc::Sender,
};

use block2::{DynBlock, RcBlock};
use browser::{News, PageId, Progress, Saving};
use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send,
    rc::Retained,
    runtime::{AnyObject, NSObject, ProtocolObject},
};
use objc2_foundation::{
    NSData, NSDictionary, NSError, NSObjectProtocol, NSProgressReporting, NSString, NSURL, NSURLResponse, ns_string,
};
use objc2_web_kit::{WKDownload, WKDownloadDelegate};

use crate::stage;

struct One {
    id: u32,
    download: Retained<WKDownload>,
    page: Option<PageId>,
    /// 置く所。まだ決まっていなければ空
    file: PathBuf,
}

pub struct Going {
    news: Sender<News>,
    all: RefCell<Vec<One>>,
    /// 最後に付けた番号
    last: Cell<u32>,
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
            if let Some(one) = self.take(|one| &*one.download == download) {
                distrust(&one.file);
                self.tell(&one, Progress::Done);
            }
        }

        #[unsafe(method(download:didFailWithError:resumeData:))]
        fn fail(&self, download: &WKDownload, error: &NSError, _: Option<&NSData>) {
            log::error!("could not download: {} {}", error.domain(), error.code());
            if let Some(one) = self.take(|one| &*one.download == download) {
                // 途中までのものには、ネットから来た印も付いていない
                let _ = std::fs::remove_file(&one.file);
                self.tell(&one, Progress::Failed);
            }
        }
    }
);

impl Downloads {
    pub fn new(news: Sender<News>, main: MainThreadMarker) -> Retained<Self> {
        let (all, last) = Default::default();
        let downloads = Self::alloc(main).set_ivars(Going { news, all, last });
        // SAFETY: NSObject の init
        unsafe { msg_send![super(downloads), init] }
    }

    /// 始まったものを受け持つ。
    pub fn keep(&self, download: &WKDownload, page: Option<PageId>) {
        // SAFETY: 画面のスレッドにいる。受け取る側は、アプリが終わるまである
        unsafe { download.setDelegate(Some(ProtocolObject::from_ref(self))) };
        let Going { all, last, .. } = self.ivars();
        last.set(last.get() + 1);
        all.borrow_mut().push(One { id: last.get(), download: download.into(), page, file: PathBuf::new() });
        // 2 つ目からは、もう見張っている
        if all.borrow().len() == 1 {
            stage::watch_downloads();
        }
    }

    fn take(&self, which: impl Fn(&One) -> bool) -> Option<One> {
        let mut all = self.ivars().all.borrow_mut();
        let at = all.iter().position(which)?;
        Some(all.remove(at))
    }

    fn tell(&self, One { id, download, page, file }: &One, now: Progress) {
        let progress = download.progress();
        let percent = (progress.totalUnitCount() > 0).then(|| (progress.fractionCompleted() * 100.0) as u8);
        let saving = Saving { id: *id, file: file.clone(), percent, now };
        // 送れないのは、アプリが終わるとき
        let _ = self.ivars().news.send(News::Saving { page: *page, saving });
    }

    /// 続いているものの進みを知らせる。もう無ければ false。
    pub fn tell_all(&self) -> bool {
        let all = self.ivars().all.borrow();
        all.iter().for_each(|one| self.tell(one, Progress::Going));
        !all.is_empty()
    }

    pub fn stop(&self, id: u32) {
        let Some(one) = self.take(|one| one.id == id) else { return };
        let (download, downloads) = (one.download.clone(), self.retain());
        // 止まりきるのは、後から。待たずに消すと、その後に書かれたものが残る。続きを取っておくことは、しない
        let stopped = RcBlock::new(move |_: *mut NSData| {
            let _ = std::fs::remove_file(&one.file);
            downloads.tell(&one, Progress::Stopped);
        });
        // SAFETY: 画面のスレッドにいる
        unsafe { download.cancel(Some(&stopped)) };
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
