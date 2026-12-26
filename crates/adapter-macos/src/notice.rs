//! macOS の通知。`.app` で動いているときだけ使える（実行ファイルだけだと、頼んだ時点で落ちる）。
//! `.app` の全体に署名が無いと断られる（tauri.conf.template.json の signingIdentity）。

use std::{
    process::Command,
    sync::{Mutex, PoisonError},
};

use block2::{DynBlock, RcBlock};
use objc2::{
    AnyThread, DefinedClass, define_class, msg_send,
    rc::Retained,
    runtime::{Bool, NSObject, NSObjectProtocol, ProtocolObject},
};
use objc2_foundation::{NSArray, NSBundle, NSError, NSString};
use objc2_user_notifications::{
    UNAuthorizationOptions, UNMutableNotificationContent, UNNotification, UNNotificationPresentationOptions,
    UNNotificationRequest, UNNotificationResponse, UNNotificationSound, UNUserNotificationCenter,
    UNUserNotificationCenterDelegate,
};

/// 1 件の通知。同じ `id` のものは、前のものと入れ替わる。
pub struct Notice<'a> {
    pub id: &'a str,
    pub title: &'a str,
    pub subtitle: &'a str,
    pub body: &'a str,
    pub sound: bool,
}

type OnOpen = Box<dyn Fn(String)>;

define_class!(
    // SAFETY: NSObject は、継承するものに条件を付けていない。Drop は無い
    #[unsafe(super(NSObject))]
    #[ivars = OnOpen]
    struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    unsafe impl UNUserNotificationCenterDelegate for Delegate {
        /// これが無いと、アプリを使っている間は出ない。
        #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
        fn will_present(
            &self,
            _: &UNUserNotificationCenter,
            _: &UNNotification,
            show: &DynBlock<dyn Fn(UNNotificationPresentationOptions)>,
        ) {
            type How = UNNotificationPresentationOptions;
            show.call((How::Banner | How::List | How::Sound,));
        }

        #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
        fn did_receive(
            &self,
            _: &UNUserNotificationCenter,
            response: &UNNotificationResponse,
            done: &DynBlock<dyn Fn()>,
        ) {
            self.ivars()(response.notification().request().identifier().to_string());
            done.call(());
        }
    }
);

/// 許可の返事を待っている通知の、番号と `Notice::id`。
#[derive(Default)]
struct Waiting(Mutex<(u64, Vec<(u64, String)>)>);

impl Waiting {
    /// 同じ `id` の前のものは、外れる。
    fn add(&self, id: &str) -> u64 {
        let (last, all) = &mut *self.0.lock().unwrap_or_else(PoisonError::into_inner);
        *last += 1;
        all.retain(|(_, one)| one != id);
        all.push((*last, id.into()));
        *last
    }

    /// 許可・拒否のどちらでも待ちから外す。取り消されずに許可されたときだけ出す。
    fn answered(&self, number: u64, allowed: bool) -> bool {
        let (_, all) = &mut *self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let waiting = all.extract_if(.., |(one, _)| *one == number).count() > 0;
        waiting && allowed
    }

    fn drop(&self, ids: &[String]) {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).1.retain(|(_, one)| !ids.contains(one));
    }
}

/// 許可を後から押すと、もう済んだものまで出てしまうため。
static WAITING: Waiting = Waiting(Mutex::new((0, vec![])));

fn center() -> Option<Retained<UNUserNotificationCenter>> {
    NSBundle::mainBundle().bundleIdentifier().map(|_| UNUserNotificationCenter::currentNotificationCenter())
}

fn log_error(what: &str, error: *mut NSError) {
    // SAFETY: 呼び戻しの間は、macOS が持っている。失敗していなければ null
    if let Some(error) = unsafe { error.as_ref() } {
        log::warn!("cannot {what} a notification: {error}");
    }
}

/// 押されたときにすることを決める。渡るのは `Notice::id`。
pub fn on_open(act: impl Fn(String) + 'static) {
    let Some(center) = center() else { return };
    let this = Delegate::alloc().set_ivars(Box::new(act));
    // SAFETY: NSObject の init
    let delegate: Retained<Delegate> = unsafe { msg_send![super(this), init] };
    center.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    // center は弱い参照で持つので、アプリが終わるまで手放さない
    std::mem::forget(delegate);
}

/// 出す。
pub fn show(notice: &Notice) {
    let Some(center) = center() else { return };
    let content = UNMutableNotificationContent::new();
    content.setTitle(&NSString::from_str(notice.title));
    content.setSubtitle(&NSString::from_str(notice.subtitle));
    content.setBody(&NSString::from_str(notice.body));
    if notice.sound {
        content.setSound(Some(&UNNotificationSound::defaultSound()));
    }
    let id = NSString::from_str(notice.id);
    let request = UNNotificationRequest::requestWithIdentifier_content_trigger(&id, &content, None);
    let number = WAITING.add(notice.id);
    request_permission(&center, move |allowed| {
        if !WAITING.answered(number, allowed) {
            return;
        }
        let added = RcBlock::new(|error: *mut NSError| log_error("show", error));
        UNUserNotificationCenter::currentNotificationCenter()
            .addNotificationRequest_withCompletionHandler(&request, Some(&added));
    });
}

/// 許可されていれば `then` を行う。まだ聞いていなければ、macOS が利用者に聞く。Dock のアイコンの件数も、許可が無いと出ない。
pub fn ask(then: impl Fn() + 'static) {
    let Some(center) = center() else { return };
    request_permission(&center, move |allowed| {
        if allowed {
            then();
        }
    });
}

fn request_permission(center: &UNUserNotificationCenter, then: impl Fn(bool) + 'static) {
    let answered = RcBlock::new(move |allowed: Bool, error: *mut NSError| {
        log_error("ask to show", error);
        then(allowed.as_bool() && error.is_null());
    });
    let options = UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound | UNAuthorizationOptions::Badge;
    center.requestAuthorizationWithOptions_completionHandler(options, &answered);
}

/// 出したものと、これから出すものを片付ける。
pub fn withdraw(ids: &[String]) {
    WAITING.drop(ids);
    if let Some(center) = center().filter(|_| !ids.is_empty()) {
        let ids: Vec<_> = ids.iter().map(|id| NSString::from_str(id)).collect();
        center.removeDeliveredNotificationsWithIdentifiers(&NSArray::from_retained_slice(&ids));
    }
}

/// 通知を出さずに、音だけを鳴らす。
pub fn chime() {
    start("/usr/bin/afplay", "/System/Library/Sounds/Glass.aiff");
}

/// 通知の許可を変える、システム設定の画面を開く。
pub fn open_settings() {
    start("/usr/bin/open", "x-apple.systempreferences:com.apple.Notifications-Settings.extension");
}

fn start(program: &str, argument: &str) {
    match Command::new(program).arg(argument).spawn() {
        // 待たないと、終わった後もプロセスの記録が残る
        Ok(mut child) => drop(std::thread::spawn(move || child.wait())),
        Err(e) => log::warn!("cannot start {program}: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_settled_while_waiting_for_the_permission_is_not_shown() {
        let waiting = Waiting::default();
        let [old, other, new] = ["1.1", "1.2", "1.1"].map(|id| waiting.add(id));
        assert!(!waiting.answered(old, true), "新しいものに替わった");
        waiting.drop(&["1.2".into()]);
        assert!(!waiting.answered(other, true));
        assert!(waiting.answered(new, true) && !waiting.answered(new, true));
    }

    #[test]
    fn denied_notifications_do_not_keep_waiting() {
        let waiting = Waiting::default();
        let [old, other, new] = ["a", "b", "a"].map(|id| waiting.add(id));
        assert!(!waiting.answered(old, false));
        assert!(!waiting.answered(other, false));
        assert!(!waiting.answered(other, true));
        assert!(waiting.answered(new, true), "前の返事で新しい通知を外さない");
    }
}
