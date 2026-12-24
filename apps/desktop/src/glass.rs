//! 窓の後ろを、ぼかして透かす。

use std::sync::atomic::{AtomicBool, Ordering};

use objc2_app_kit::NSWindow;
use tauri::{
    WebviewWindow,
    window::{Color, Effect, EffectState, EffectsBuilder},
};

/// 今、透かしているか。
static ON: AtomicBool = AtomicBool::new(false);

/// 透かすか、透かさないかを切り替える。どれだけ透けるかは、画面が塗る色の濃さで決まる。
/// 使わない間は、ふつうの透けない窓のままにする（透ける窓は、後ろと重ねる分、描くのが重い）。
pub fn set(window: &WebviewWindow, on: bool) -> tauri::Result<()> {
    // 設定は、窓に戻るたびに読み直される。同じなら、ぼかしを作り直さない（ちらつく）
    if ON.swap(on, Ordering::Relaxed) == on {
        return Ok(());
    }
    let native = window.clone();
    window.run_on_main_thread(move || match native.ns_window() {
        // SAFETY: Tauri が作った NSWindow で、窓がある間は生きている。メインスレッドで使っている
        Ok(pointer) => unsafe { pointer.cast::<NSWindow>().as_ref() }.into_iter().for_each(|w| w.setOpaque(!on)),
        Err(e) => log::error!("no window to change: {e}"),
    })?;
    window.set_background_color(on.then_some(Color(0, 0, 0, 0)))?;
    // ほかのアプリを使っている間も、同じ見た目にする（既定では、灰色で塗られて透けなくなる）
    let blur = EffectsBuilder::new().effect(Effect::UnderWindowBackground).state(EffectState::Active).build();
    window.set_effects(on.then_some(blur))
}
