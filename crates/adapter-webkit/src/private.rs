//! Apple の文書に無い WKWebView の口。どれも Safari が使っているもので、無ければ何もしない。

use objc2::{
    class,
    encode::{Encoding, RefEncode},
    msg_send,
    rc::Retained,
    runtime::AnyObject,
    sel,
};
use objc2_foundation::{
    NSNumber, NSObjectNSKeyValueCoding, NSObjectProtocol, NSURLCredential, NSURLProtectionSpace, ns_string,
};
use objc2_web_kit::{WKNavigationAction, WKPreferences, WKSnapshotConfiguration, WKWebView};

/// 音を出しているかの、見張る項目の名前（`WKWebView` の KVO）。
pub const SOUND: &str = "_isPlayingAudio";

/// 開発者ツールと、右クリックの「要素の詳細を表示」を使えるようにする。
pub fn allow_inspector(preferences: &WKPreferences) {
    let name = ns_string!("developerExtrasEnabled");
    if preferences.respondsToSelector(sel!(_developerExtrasEnabled)) {
        // SAFETY: 真偽の項目。あることを確かめた
        unsafe { preferences.setValue_forKey(Some(&NSNumber::new_bool(true)), name) };
    }
}

/// 開発者ツールを開く。
pub fn inspect(view: &WKWebView) {
    if !view.respondsToSelector(sel!(_inspector)) {
        return;
    }
    // SAFETY: 引数の無い口。あることを確かめた
    let inspector: Option<Retained<AnyObject>> = unsafe { msg_send![view, _inspector] };
    if let Some(inspector) = inspector {
        // SAFETY: `_WKInspector` の、引数の無い口
        unsafe { msg_send![&*inspector, show] }
    }
}

pub fn has_sound(view: &WKWebView) -> bool {
    // SAFETY: 引数の無い、真偽を返す口。あることを確かめてから呼ぶ
    view.respondsToSelector(sel!(_isPlayingAudio)) && unsafe { msg_send![view, _isPlayingAudio] }
}

/// 見えていない所も含む、ページの全体を撮るようにする（四角は見なくなる）。できたら true。macOS 15 から。
pub fn shoot_whole(settings: &WKSnapshotConfiguration) -> bool {
    let can = settings.respondsToSelector(sel!(_setUsesContentsRect:));
    if can {
        // SAFETY: 真偽を 1 つ取る口。あることを確かめた
        unsafe { msg_send![settings, _setUsesContentsRect: true] }
    }
    can
}

/// 利用者が押したことで始まった移動か（スクリプトを通しても分かる）。
pub fn is_by_user(action: &WKNavigationAction) -> bool {
    // SAFETY: 引数の無い、真偽を返す口。あることを確かめてから呼ぶ
    action.respondsToSelector(sel!(_isUserInitiated)) && unsafe { msg_send![action, _isUserInitiated] }
}

/// サーバーの証明書を、確かめずに受け入れるもの。`Security` の型を 1 つだけ使うので、crate を足さずに、じかに呼ぶ。
pub fn trust(space: &NSURLProtectionSpace) -> Option<Retained<NSURLCredential>> {
    #[repr(C)]
    struct SecTrust([u8; 0]);
    // SAFETY: `SecTrustRef` の、Objective-C から見た型
    unsafe impl RefEncode for SecTrust {
        const ENCODING_REF: Encoding = Encoding::Pointer(&Encoding::Struct("__SecTrust", &[]));
    }
    // SAFETY: 証明書を確かめるときだけ、値がある。渡す先は、それを取る決まった口
    unsafe {
        let trust: *const SecTrust = msg_send![space, serverTrust];
        if trust.is_null() { None } else { msg_send![class!(NSURLCredential), credentialForTrust: trust] }
    }
}

/// 音を消す・戻す。できたら true。
pub fn mute(view: &WKWebView, on: bool) -> bool {
    let can = view.respondsToSelector(sel!(_setPageMuted:));
    if can {
        // SAFETY: `_WKMediaMutedState`（NSUInteger。1 が音）を 1 つ取る口。あることを確かめた
        unsafe { msg_send![view, _setPageMuted: usize::from(on)] }
    }
    can
}
