//! 画像のファイルを、画面に出せる形にする。ここは、一覧に出すプロジェクトの画像（フォルダの中から探すものと、利用者が選んだもの）。

mod attached;
mod background;
mod picture;

use std::{
    path::Path,
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

use base64::{Engine, engine::general_purpose::STANDARD};
use task::ProjectImages;

pub use attached::{Attached, attached, attached_data};
pub use background::background;
pub use picture::{Picture, picture};

/// 探す所。先にあるものを使う。
const PLACES: &[&str] = &[
    "favicon",
    "public/favicon",
    "app/favicon",
    "app/icon",
    "src/favicon",
    "src/app/icon",
    "assets/favicon",
    "assets/icon",
    "static/favicon",
    "logo",
    "public/logo",
    "public/icon",
    "src-tauri/icons/icon",
    "app-icon",
    "icon",
];
const TYPES: &[(&str, &str)] =
    &[("svg", "image/svg+xml"), ("png", "image/png"), ("webp", "image/webp"), ("ico", "image/x-icon")];
/// これより大きい画像は使わない。
const MAX_BYTES: u64 = 256 * 1024;
/// 一覧の画像の変換を待つ時間。ふつうは 0.1 秒もかからない。
const PATIENCE: Duration = Duration::from_secs(1);

/// PNG に、これより多くの画素があれば、画面で直に描かない（小さなファイルでも、描くのに何秒もかかる）。
const MAX_PIXELS: u64 = 4096 * 4096;

/// `sips` が正しく描けない SVG か。文字・外観の切り替え・図形より後ろの style・新しい色の書き方などを無視して、透明や黒の絵を作る。
fn is_beyond_sips(svg: &str) -> bool {
    let shapes = ["<path", "<rect", "<circle", "<ellipse", "<polygon", "<polyline", "<line ", "<use"];
    let first = shapes.iter().filter_map(|shape| svg.find(shape)).min().unwrap_or(svg.len());
    let late = svg.rfind("<style").is_some_and(|style| style > first);
    // sips は、透明さで切り抜くマスクを、明るさで切り抜く。全体を切り抜くものは、薄くなるか消える
    let masked =
        svg.contains("mask-type") && svg.contains("alpha") && svg.find("<mask").is_some_and(|mask| mask < first);
    // sips は、隠してある層（Inkscape など）も描き、透明度の付いた色（#rgba・#rrggbbaa）を黒にする
    let tight = svg.replace(char::is_whitespace, "").replace(['"', '\''], "");
    let hidden = ["display:none", "display=none", "visibility:hidden", "visibility=hidden"];
    let digits = |color: &str| color.bytes().take_while(u8::is_ascii_hexdigit).count();
    let clear = svg.split('#').skip(1).any(|color| matches!(digits(color), 4 | 8));
    late || masked
        || clear
        || hidden.iter().any(|part| tight.contains(part))
        || [
            "<text",
            "<foreignObject",
            "<switch",
            "@media",
            "/*",
            "transparent",
            "hsl(",
            "hsla(",
            "oklch(",
            "oklab(",
            "color-mix(",
            "transform-origin",
        ]
        .iter()
        .any(|part| svg.contains(part))
}

/// 中の PNG の、画素の数の一番大きいもの。ICO の中にも入る。
fn pixels(image: &[u8]) -> u64 {
    let side = |at: usize| image.get(at..at + 4).map_or(0, |b| u64::from(u32::from_be_bytes([b[0], b[1], b[2], b[3]])));
    let headers = image.windows(4).enumerate().filter(|(_, name)| name == b"IHDR");
    headers.map(|(at, _)| side(at + 4) * side(at + 8)).max().unwrap_or_default()
}

/// 一覧に出せる形（種類と中身）。
///
/// 細工した画像を画面で直に描くと、1 KB ほどでも、アプリ全体が固まるか、メモリを使い切る。SVG は、危ない書き方を見分けようと
/// しても抜け道が残ったので、直には描かない。ほかも、中身が PNG か ICO で、大きすぎず、動かないものだけを直に渡す。
fn image(path: &Path, mime: &'static str) -> Option<(&'static str, Vec<u8>)> {
    let bytes = std::fs::read(path).ok()?;
    let still = [&b"\x89PNG"[..], b"\0\0\x01\0"].iter().any(|head| bytes.starts_with(head))
        && pixels(&bytes) <= MAX_PIXELS
        && !bytes.windows(4).any(|name| name == b"acTL");
    if still { Some((mime, bytes)) } else { Some(("image/png", small(path, PATIENCE)?)) }
}

/// 一覧に出す大きさ（拡大して表示しても、ぼやけない）の PNG にする。
fn small(path: &Path, patience: Duration) -> Option<Vec<u8>> {
    let svg = path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("svg"));
    let beyond = svg && is_beyond_sips(&std::fs::read_to_string(path).ok()?);
    if beyond { None } else { drawn(path, 128, "png", patience) }
}

/// 別のプロセスで、縦も横も `side` に収まる `format` の画像にする。画面で描くと固まるものも、時間がかかれば止められる。
fn drawn(image: &Path, side: u32, format: &str, patience: Duration) -> Option<Vec<u8>> {
    let folder = tempfile::tempdir().ok()?;
    let made = folder.path().join("image");
    let mut sips = Command::new("/usr/bin/sips");
    sips.args(["-Z", &side.to_string(), "-s", "format", format]).arg(image).arg("--out").arg(&made);
    run(sips, patience)?;
    std::fs::read(&made).ok()
}

/// 終わるまで待つ。時間がかかりすぎれば、止めて None。
fn run(mut sips: Command, patience: Duration) -> Option<()> {
    let sips = sips.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().ok()?;
    ended(sips, patience).map(drop)
}

/// 終わったもの。`patience` を過ぎても終わらなければ、止める。
fn ended(mut sips: Child, patience: Duration) -> Option<Child> {
    let start = Instant::now();
    while sips.try_wait().ok()?.is_none() {
        if start.elapsed() > patience {
            let _ = sips.kill();
            let _ = sips.wait();
            return None;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    Some(sips)
}

/// 画面に出せる URL。
pub fn url(mime: &str, bytes: &[u8]) -> String {
    format!("data:{mime};base64,{}", STANDARD.encode(bytes))
}

pub struct FolderImages;

impl ProjectImages for FolderImages {
    fn find(&self, folder: &Path) -> Option<String> {
        PLACES.iter().find_map(|place| {
            TYPES.iter().find_map(|(extension, mime)| {
                let path = folder.join(format!("{place}.{extension}"));
                // ふつうのファイルだけ（パイプなどを読むと、終わらない）
                std::fs::metadata(&path).ok().filter(|m| m.is_file() && m.len() <= MAX_BYTES)?;
                let (mime, bytes) = image(&path, mime)?;
                Some(url(mime, &bytes))
            })
        })
    }

    /// 写真などの大きなものも選べるように、いつも小さくする。
    fn read(&self, image: &Path) -> Option<String> {
        // ふつうのファイルだけ（パイプなどを読むと、終わらない）。場所は、どこから見ても同じ書き方だけ
        std::fs::metadata(image).ok().filter(|info| image.is_absolute() && info.is_file())?;
        Some(url("image/png", &small(image, background::PATIENCE)?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_usable_image_in_the_known_places_is_used() {
        let folder = tempfile::tempdir().unwrap();
        let put = |path: &str, bytes: &[u8]| {
            let path = folder.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, bytes).unwrap();
        };
        let image = || FolderImages.find(folder.path());
        let png =
            |side: u32| [&b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR"[..], &side.to_be_bytes(), &side.to_be_bytes()].concat();
        put("docs/favicon.png", b"elsewhere");
        put("logo.txt", b"not an image");
        std::fs::create_dir(folder.path().join("favicon.png")).unwrap();
        assert_eq!(image(), None);
        put("src-tauri/icons/icon.png", &png(9));
        assert_eq!(image(), Some(format!("data:image/png;base64,{}", STANDARD.encode(png(9)))));
        // 画素の多すぎるもの。変換もできないので、次の候補を使う
        put("logo.png", &png(30_000));
        assert_eq!(image(), Some(format!("data:image/png;base64,{}", STANDARD.encode(png(9)))));
        let ico = b"\0\0\x01\0web";
        let web = Some(format!("data:image/x-icon;base64,{}", STANDARD.encode(ico)));
        put("public/favicon.ico", ico);
        assert_eq!(image(), web);
        put("favicon.ico", &vec![0; MAX_BYTES as usize + 1]);
        assert_eq!(image(), web);

        // 描き終わらない SVG は止めて、次の候補を使う
        let nested = |i: usize| format!("<g id='a{}'>{}</g>", i + 1, format!("<use href='#a{i}'/>").repeat(10));
        let nested: String = (0..12).map(nested).collect();
        let svg = |body: &str| format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 9 9'>{body}</svg>");
        put("favicon.svg", svg(&format!("<rect id='a0' width='9' height='9'/>{nested}")).as_bytes());
        let start = Instant::now();
        assert_eq!(image(), web);
        assert!(start.elapsed() < PATIENCE * 10);
        // sips では正しく描けないもの
        let shape = "<rect class='a' width='9' height='9'/>";
        let mask = "<mask id='m' style='mask-type:alpha'><rect width='9' height='9'/></mask>";
        for body in [
            format!("{mask}<g mask='url(#m)'>{shape}</g>"),
            "<text>x</text>".into(),
            format!("{shape}<style>.a{{fill:red}}</style>"),
            format!("<g style=\"display: none\">{shape}</g>{shape}"),
            format!("<g display='none'>{shape}</g>{shape}"),
            format!("<switch><g>{shape}</g></switch>"),
            shape.replace("class='a'", "fill='#ff0000cc'"),
        ] {
            put("favicon.svg", svg(&body).as_bytes());
            assert_eq!(image(), web, "{body}");
        }
        for body in [
            format!("{shape}{mask}<g mask='url(#m)'>{shape}</g>"),
            shape.into(),
            format!("<style><![CDATA[.a{{fill:#f00}}]]></style>{shape}"),
        ] {
            put("favicon.svg", svg(&body).as_bytes());
            assert!(image().unwrap().starts_with("data:image/png;base64,iVBOR"), "{body}");
        }
        // 名前と違う中身と、動くもの。直には渡さず、変換もできないので、次の候補を使う
        std::fs::remove_file(folder.path().join("favicon.svg")).unwrap();
        std::fs::remove_dir(folder.path().join("favicon.png")).unwrap();
        for bytes in [b"GIF89a".to_vec(), [&png(9)[..], b"acTL"].concat()] {
            put("favicon.png", &bytes);
            assert_eq!(image(), web);
        }
    }

    #[test]
    fn a_chosen_image_is_made_small_whatever_its_type_and_size_are() {
        let folder = tempfile::tempdir().unwrap();
        let put = |name: &str, bytes: &[u8]| {
            let path = folder.path().join(name);
            std::fs::write(&path, bytes).unwrap();
            path
        };
        let svg = |body: &str| format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 9 9'>{body}</svg>");
        let shape = put("shape.SVG", svg("<rect width='9' height='9' fill='red'/>").as_bytes());
        let mut chosen = vec![shape.clone()];
        for format in ["bmp", "jpeg", "gif", "ico"] {
            let side = if format == "ico" { 64 } else { 1000 };
            // 名前の付け方は、人によって違う
            chosen.push(put(&format!("{format}.x"), &drawn(&shape, side, format, background::PATIENCE).unwrap()));
        }
        assert!(std::fs::metadata(&chosen[1]).unwrap().len() > MAX_BYTES);
        for path in chosen {
            let url = FolderImages.read(&path).unwrap_or_else(|| panic!("{path:?}"));
            let png = STANDARD.decode(url.strip_prefix("data:image/png;base64,").unwrap()).unwrap();
            assert_eq!(pixels(&png), 128 * 128, "{path:?}");
        }
        for unusable in [
            put("text.png", b"not an image"),
            put("words.svg", svg("<text>x</text>").as_bytes()),
            folder.path().join("none.png"),
            folder.path().into(),
            "Cargo.toml".into(),
        ] {
            assert_eq!(FolderImages.read(&unusable), None, "{unusable:?}");
        }
    }
}
