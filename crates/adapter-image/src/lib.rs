//! 画像のファイルを、画面に出せる形にする。ここは、一覧に出すプロジェクトの画像（フォルダの中から探すものと、利用者が選んだもの）。

mod background;

use std::{
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

use base64::{Engine, engine::general_purpose::STANDARD};
use task::ProjectImages;

pub use background::background;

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

/// PNG を直に描けるか。壊れていれば None。画素を展開せずに、ヘッダーから画像データ・終端まで確かめる。
fn direct_png(image: &[u8]) -> Option<bool> {
    let mut decoder =
        png::Decoder::new_with_limits(std::io::Cursor::new(image), png::Limits { bytes: MAX_BYTES as usize });
    decoder.set_ignore_text_chunk(true);
    decoder.set_ignore_iccp_chunk(true);
    let mut reader = match decoder.read_info() {
        Ok(reader) => reader,
        Err(png::DecodingError::LimitsExceeded) => return Some(false),
        Err(_) => return None,
    };
    reader.finish().ok()?;
    let info = reader.info();
    let pixels = u64::from(info.width) * u64::from(info.height);
    Some(info.animation_control.is_none() && (1..=MAX_PIXELS).contains(&pixels))
}

/// ICO は、複数の PNG やビットマップを収められる。画像ごとに、目次の指す範囲だけを調べる。
fn direct_icon(icon: &[u8]) -> Option<bool> {
    let count = u16::from_le_bytes(icon.get(4..6)?.try_into().ok()?) as usize;
    if count == 0 {
        return None;
    }
    let start = 6 + 16 * count;
    let (entries, _) = icon.get(6..start)?.as_chunks::<16>();
    let mut remaining = icon.len() - start;
    let mut direct = true;
    for entry in entries {
        let size = u32::from_le_bytes(entry[8..12].try_into().ok()?) as usize;
        let offset = u32::from_le_bytes(entry[12..16].try_into().ok()?) as usize;
        if offset < start {
            return None;
        }
        let data = icon.get(offset..)?.get(..size)?;
        // 複数の項目が同じ画像を指すこともある。元のファイルの大きさを超えて調べる分は、時間を限った変換に任せる。
        if size > remaining {
            return Some(false);
        }
        remaining -= size;
        if data.starts_with(b"\x89PNG") {
            direct &= direct_png(data)?;
        } else {
            // BITMAPINFOHEADER の高さには、透過のマスクも含まれる。
            let number = |at| data.get(at..at + 4)?.try_into().ok().map(u32::from_le_bytes);
            let header = number(0)? as usize;
            if header >= data.len() {
                return None;
            }
            direct &= header >= 40 && (1..=MAX_PIXELS).contains(&(u64::from(number(4)?) * u64::from(number(8)? / 2)));
        }
    }
    Some(direct)
}

/// 一覧に出せる形（種類と中身）。
///
/// 細工した画像を画面で直に描くと、1 KB ほどでも、アプリ全体が固まるか、メモリを使い切る。SVG は、危ない書き方を見分けようと
/// しても抜け道が残ったので、直には描かない。ほかも、中身が PNG か ICO で、大きすぎず、動かないものだけを直に渡す。
fn image(path: &Path, mime: &'static str) -> Option<(&'static str, Vec<u8>)> {
    let bytes = std::fs::read(path).ok()?;
    let still = if bytes.starts_with(b"\x89PNG") {
        direct_png(&bytes)?
    } else if bytes.starts_with(b"\0\0\x01\0") {
        direct_icon(&bytes)?
    } else {
        false
    };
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
    let mut sips = sips.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().ok()?;
    let start = Instant::now();
    while sips.try_wait().ok()?.is_none() {
        if start.elapsed() > patience {
            let _ = sips.kill();
            let _ = sips.wait();
            return None;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    std::fs::read(&made).ok()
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

    // 赤い 1 画素。ICO は PNG を含まないビットマップ。
    const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGP4z8AAAAMBAQDJ/pLvAAAAAElFTkSuQmCC";
    const ICO: &str =
        "AAABAAEAAQEAAAEAIAAwAAAAFgAAACgAAAABAAAAAgAAAAEAIAAAAAAABAAAAAAAAAAAAAAAAAAAAAAAAAAAAP//AAAAAA==";

    #[test]
    fn a_broken_favicon_does_not_hide_a_later_logo() {
        let folder = tempfile::tempdir().unwrap();
        let png = STANDARD.decode(PNG).unwrap();
        let ico = STANDARD.decode(ICO).unwrap();
        std::fs::write(folder.path().join("logo.png"), &png).unwrap();
        let mut bad_crc = png.clone();
        bad_crc[53] ^= 1; // IDAT
        for (name, bytes) in [
            ("favicon.png", &png[..4]),
            ("favicon.png", &png[..24]),
            ("favicon.png", &png[..33]),
            ("favicon.png", &bad_crc),
            ("favicon.ico", &ico[..4]),
            ("favicon.ico", &ico[..22]),
        ] {
            let path = folder.path().join(name);
            std::fs::write(&path, bytes).unwrap();
            assert_eq!(FolderImages.find(folder.path()), Some(format!("data:image/png;base64,{PNG}")));
            std::fs::remove_file(path).unwrap();
        }
    }

    #[test]
    fn two_icon_entries_can_share_the_same_image() {
        let mut ico = STANDARD.decode(ICO).unwrap();
        ico[4] = 2;
        ico[18..22].copy_from_slice(&38u32.to_le_bytes());
        ico.splice(22..22, ico[6..22].to_vec());
        assert_eq!(direct_icon(&ico), Some(false));
        ico.pop();
        assert_eq!(direct_icon(&ico), None);
    }

    #[test]
    fn even_inside_an_icon_only_small_still_pngs_are_drawn_directly() {
        let icon = |png: &[u8]| {
            let mut ico = STANDARD.decode(ICO).unwrap();
            ico.truncate(22);
            ico[14..18].copy_from_slice(&(png.len() as u32).to_le_bytes());
            ico.extend_from_slice(png);
            direct_icon(&ico)
        };
        let dot = STANDARD.decode(PNG).unwrap();
        assert_eq!(icon(&dot), Some(true));
        assert_eq!(icon(&dot[..33]), None);

        for (width, height, frames) in [(1u32, 1, 2), (4096, 4097, 1)] {
            let mut png = vec![];
            let mut encoder = png::Encoder::new(&mut png, width, height);
            encoder.set_depth(png::BitDepth::One);
            if frames > 1 {
                encoder.set_animated(frames, 0).unwrap();
            }
            let mut writer = encoder.write_header().unwrap();
            for _ in 0..frames {
                writer.write_image_data(&vec![0; (width.div_ceil(8) * height) as usize]).unwrap();
            }
            writer.finish().unwrap();
            assert_eq!(direct_png(&png), Some(false));
            assert_eq!(icon(&png), Some(false));
        }
    }

    #[test]
    fn the_first_usable_image_in_the_known_places_is_used() {
        let folder = tempfile::tempdir().unwrap();
        let put = |path: &str, bytes: &[u8]| {
            let path = folder.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, bytes).unwrap();
        };
        let image = || FolderImages.find(folder.path());
        let dot = STANDARD.decode(PNG).unwrap();
        put("docs/favicon.png", &dot);
        put("logo.txt", &dot);
        std::fs::create_dir(folder.path().join("favicon.png")).unwrap();
        assert_eq!(image(), None);
        put("src-tauri/icons/icon.png", &dot);
        assert_eq!(image(), Some(format!("data:image/png;base64,{PNG}")));
        let mut ico = STANDARD.decode(ICO).unwrap();
        let web = Some(format!("data:image/x-icon;base64,{ICO}"));
        put("public/favicon.ico", &ico);
        assert_eq!(image(), web);
        ico.resize(MAX_BYTES as usize + 1, 0);
        put("favicon.ico", &ico);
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
        // 名前と違う中身。変換もできないので、次の候補を使う
        std::fs::remove_file(folder.path().join("favicon.svg")).unwrap();
        std::fs::remove_dir(folder.path().join("favicon.png")).unwrap();
        put("favicon.png", b"GIF89a");
        assert_eq!(image(), web);
    }

    #[test]
    fn a_chosen_image_is_made_small_whatever_its_type_and_size_are() {
        let here = std::env::current_dir().unwrap();
        let folder = tempfile::tempdir_in(&here).unwrap();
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
            let mut decoder = png::Decoder::new(std::io::Cursor::new(&png));
            assert_eq!(decoder.read_header_info().unwrap().size(), (128, 128), "{path:?}");
        }
        for unusable in [
            put("text.png", b"not an image"),
            put("words.svg", svg("<text>x</text>").as_bytes()),
            folder.path().join("none.png"),
            folder.path().into(),
            shape.strip_prefix(&here).unwrap().to_owned(),
        ] {
            assert_eq!(FolderImages.read(&unusable), None, "{unusable:?}");
        }
    }
}
