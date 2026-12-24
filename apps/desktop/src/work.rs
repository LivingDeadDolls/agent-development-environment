//! 作業フォルダの中のファイル（`work://<タスク>/<パス>`）を、そのままの形で配る。画像・動画・PDF と、HTML のページ。
//! 本体（`tauri://localhost`）とは別のオリジンになる。同じにすると、HTML から本体の画面とアプリの操作に触れる（ARCHITECTURE.md §3）。

use app_core::{Core, Part};
use percent_encoding::percent_decode_str;
use tauri::http::{Request, Response, StatusCode, header};

/// 変えるときは、CSP（tauri.conf.template.json）と、画面の側（ui/src/domain/view.ts）も。
pub const SCHEME: &str = "work";

/// HTML の中のスクリプトは動かすが、どのオリジンのものでもないことにする。作業フォルダのほかのファイル（鍵など）の中身を読んで、
/// 外へ送れないようにするため。`Access-Control-Allow-Origin` も付けない。`sandbox` は、画面の iframe にも付けてある。
const POLICY: &str = "sandbox allow-scripts";
/// 読み込めるのは、同じ作業フォルダのものと、直に書いたものだけ。開いただけで、外へつながらないように（開いたことも伝わる）。
/// 利用者が許したページ（`Part::online`）には、付けない。
const CLOSED: &str = "default-src work: data: blob: 'unsafe-inline' 'unsafe-eval'; form-action 'none'; base-uri 'none'";

pub fn answer(core: &Core, request: &Request<Vec<u8>>) -> Response<Vec<u8>> {
    let uri = request.uri();
    let path = percent_decode_str(uri.path()).decode_utf8_lossy();
    let range = request.headers().get(header::RANGE).and_then(|range| range.to_str().ok());
    let found = uri.host().and_then(|host| core.view_part(host, &path, range));
    let answer = Response::builder()
        .header("Cross-Origin-Resource-Policy", "cross-origin")
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        // 書き換えられたら、すぐに変わるように
        .header(header::CACHE_CONTROL, "no-store");
    let answer = match found {
        None => answer.status(StatusCode::NOT_FOUND).body(vec![]),
        Some(Part { bytes, from, size, mime, online }) => {
            let answer = answer.header(header::CONTENT_TYPE, mime).header(header::ACCEPT_RANGES, "bytes");
            // PDF は、sandbox を付けると、WebKit が表示しない
            let policy = match mime {
                "application/pdf" => None,
                _ if online => Some(POLICY.to_owned()),
                _ => Some(format!("{CLOSED}; {POLICY}")),
            };
            let answer = policy
                .into_iter()
                .fold(answer, |answer, policy| answer.header(header::CONTENT_SECURITY_POLICY, policy));
            let answer = match from {
                None => answer,
                // 終わりを越えた所を頼まれた
                Some(_) if bytes.is_empty() => answer
                    .status(StatusCode::RANGE_NOT_SATISFIABLE)
                    .header(header::CONTENT_RANGE, format!("bytes */{size}")),
                Some(from) => {
                    let to = from + bytes.len() as u64 - 1;
                    answer
                        .status(StatusCode::PARTIAL_CONTENT)
                        .header(header::CONTENT_RANGE, format!("bytes {from}-{to}/{size}"))
                }
            };
            answer.body(bytes)
        }
    };
    answer.expect("the headers are always valid")
}
