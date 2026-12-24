//! プラグインのページ（`plugin://<プラグイン>/<ファイル>`）を配る。
//! 本体（`tauri://localhost`）とは別のオリジンになる。同じにすると、ページから本体の画面とアプリの操作に触れる（ARCHITECTURE.md §3）。

use app_core::Core;
use percent_encoding::percent_decode_str;
use tauri::{
    Wry,
    http::{Response, StatusCode, Uri, header},
    plugin::{Builder, TauriPlugin},
    utils::mime_type::MimeType,
};

/// 変えるときは、CSP（tauri.conf.template.json の frame-src）と、画面の側（ui/src/domain/plugin.ts）も。
pub const SCHEME: &str = "plugin";

/// 使えるのは、自分のフォルダのものと、ページに直に書いたものだけ（ほかのプラグインのファイルも、外のサイトも読めない）。
/// `sandbox` は、画面の iframe にも付けてある。どちらかを付け忘れても、効くように。
const POLICY: &str = "default-src 'self' 'unsafe-inline' data: blob:; base-uri 'none'; form-action 'none'; sandbox allow-scripts allow-same-origin";

/// ページの中で起きたことを、本体に知らせるスクリプトを入れる。
pub fn listener() -> TauriPlugin<Wry> {
    Builder::new("pages").js_init_script_on_all_frames(include_str!("in-page.js")).build()
}

/// `uri` の指すファイル。
pub fn answer(core: &Core, uri: &Uri) -> Response<Vec<u8>> {
    let path = percent_decode_str(uri.path()).decode_utf8_lossy();
    let found = uri.host().and_then(|plugin| core.page_file(plugin, &path));
    let status = if found.is_some() { StatusCode::OK } else { StatusCode::NOT_FOUND };
    let body = found.unwrap_or_default();
    let mut kind = MimeType::parse_with_fallback(&body, &path, MimeType::OctetStream);
    // 書いていないと、日本語が化ける
    if kind.starts_with("text/") {
        kind.push_str("; charset=utf-8");
    }
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, kind)
        .header(header::CONTENT_SECURITY_POLICY, POLICY)
        .header("Cross-Origin-Resource-Policy", "same-origin")
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        // 直したら、開き直すだけで変わるように
        .header(header::CACHE_CONTROL, "no-store")
        .body(body)
        .expect("the headers are always valid")
}
