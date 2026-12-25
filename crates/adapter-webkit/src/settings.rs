//! 新しいページの設定: Cookie などの置き場所と、名乗り方。

use block2::RcBlock;
use browser::Store;
use objc2::{AnyThread, MainThreadMarker, rc::Retained};
use objc2_foundation::{NSBundle, NSDate, NSError, NSString, NSUUID, ns_string};
use objc2_web_kit::{WKWebViewConfiguration, WKWebsiteDataStore};

use crate::{private, tools};

/// Cookie などの置き場所の名前。変えると、サインインが全部消える。画面（Tauri の webview）のものとも、普段のブラウザーとも別になる。
const STORE: &str = "C052BD3E-3773-47A1-BD8D-F1B8F3EEE6BA";

/// Cookie などの置き場所。ID が読めなければ（設定ファイルを手で直したなど）、残さないものにする。ほかの置き場所と、混ざらないように。
fn store(store: &Store, main: MainThreadMarker) -> Retained<WKWebsiteDataStore> {
    // SAFETY: 画面のスレッドにいる
    match name_of(store) {
        Some(name) => unsafe { WKWebsiteDataStore::dataStoreForIdentifier(&name, main) },
        None => unsafe { WKWebsiteDataStore::nonPersistentDataStore(main) },
    }
}

pub fn clear(store: &Store, whole: bool, main: MainThreadMarker) {
    let Some(name) = name_of(store) else { return };
    // SAFETY: 画面のスレッドにいる
    unsafe {
        let all = WKWebsiteDataStore::allWebsiteDataTypes(main);
        // 使っているタブがある間は、置き場所ごとは消せないので、先に中身を消す
        let cleared = RcBlock::new(move || {
            let done = RcBlock::new(|error: *mut NSError| {
                if let Some(error) = error.as_ref() {
                    log::error!("could not remove a profile: {}", error.localizedDescription());
                }
            });
            if whole {
                WKWebsiteDataStore::removeDataStoreForIdentifier_completionHandler(&name, &done, main);
            }
        });
        let ever = NSDate::distantPast();
        self::store(store, main).removeDataOfTypes_modifiedSince_completionHandler(&all, &ever, &cleared);
    }
}

pub fn settings(from: &Store, main: MainThreadMarker) -> Retained<WKWebViewConfiguration> {
    // SAFETY: 画面のスレッドにいる。渡すものは、どれも決まった型
    unsafe {
        let settings = WKWebViewConfiguration::new(main);
        settings.setWebsiteDataStore(&store(from, main));
        // 無いと、Safari ではないものとして断るサイトがある
        let name = format!("Version/{} Safari/605.1.15", safari());
        settings.setApplicationNameForUserAgent(Some(&NSString::from_str(&name)));
        let preferences = settings.preferences();
        // 押してもいないのに開くものを止める
        preferences.setJavaScriptCanOpenWindowsAutomatically(false);
        preferences.setElementFullscreenEnabled(true);
        preferences.setTabFocusesLinks(true);
        private::allow_inspector(&preferences);
        tools::install(&settings.userContentController(), main);
        settings
    }
}

fn name_of(store: &Store) -> Option<Retained<NSUUID>> {
    let name = match store {
        Store::Usual => STORE,
        Store::Own(name) => name,
        Store::Private => return None,
    };
    NSUUID::initWithUUIDString(NSUUID::alloc(), &NSString::from_str(name))
}

/// スマートフォンの名乗り方。
pub fn phone() -> String {
    let version = safari();
    let system = version.replace('.', "_");
    format!(
        "Mozilla/5.0 (iPhone; CPU iPhone OS {system} like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/{version} Mobile/15E148 Safari/604.1"
    )
}

/// Safari の版。名乗り方を、この Mac の Safari とそろえる。
fn safari() -> String {
    let app = NSBundle::bundleWithPath(ns_string!("/Applications/Safari.app"));
    let version = app.and_then(|app| app.objectForInfoDictionaryKey(ns_string!("CFBundleShortVersionString")));
    let version = version.and_then(|version| version.downcast::<NSString>().ok());
    version.map_or_else(|| "18.0".into(), |version| version.to_string())
}
