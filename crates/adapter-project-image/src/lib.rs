//! プロジェクトのフォルダの中から、一覧に出す画像を探す。

use std::{
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

use base64::{Engine, engine::general_purpose::STANDARD};
use task::ProjectImages;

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
    &[("svg", "image/png"), ("png", "image/png"), ("webp", "image/webp"), ("ico", "image/x-icon")];
/// これより大きい画像は使わない。
const MAX_BYTES: u64 = 256 * 1024;
/// 変換を待つ時間。ふつうは 0.1 秒もかからない。
const PATIENCE: Duration = Duration::from_secs(1);

/// SVG を PNG にする。画面で直に描くと、細工したもの（1 KB の入れ子でも）で、アプリ全体が固まる。別のプロセスなら、
/// 時間がかかれば止められる。
fn drawn(svg: &Path) -> Option<Vec<u8>> {
    let folder = tempfile::tempdir().ok()?;
    let png = folder.path().join("image.png");
    let mut sips = Command::new("/usr/bin/sips");
    // 拡大して表示しても、ぼやけない大きさ
    sips.args(["-Z", "128", "-s", "format", "png"]).arg(svg).arg("--out").arg(&png);
    let mut sips = sips.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().ok()?;
    let start = Instant::now();
    while sips.try_wait().ok()?.is_none() {
        if start.elapsed() > PATIENCE {
            let _ = sips.kill();
            let _ = sips.wait();
            return None;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    std::fs::read(&png).ok()
}

pub struct FolderImages;

impl ProjectImages for FolderImages {
    fn find(&self, folder: &Path) -> Option<String> {
        PLACES.iter().find_map(|place| {
            TYPES.iter().find_map(|(extension, mime)| {
                let path = folder.join(format!("{place}.{extension}"));
                // ふつうのファイルだけ（パイプなどを読むと、終わらない）
                std::fs::metadata(&path).ok().filter(|m| m.is_file() && m.len() <= MAX_BYTES)?;
                let image = if *extension == "svg" { drawn(&path) } else { std::fs::read(&path).ok() };
                Some(format!("data:{mime};base64,{}", STANDARD.encode(image?)))
            })
        })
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
        put("docs/favicon.png", b"elsewhere");
        put("logo.txt", b"not an image");
        std::fs::create_dir(folder.path().join("favicon.png")).unwrap();
        assert_eq!(image(), None);
        put("src-tauri/icons/icon.png", b"app");
        assert_eq!(image().as_deref(), Some("data:image/png;base64,YXBw"));
        put("public/favicon.ico", b"web");
        assert_eq!(image().as_deref(), Some("data:image/x-icon;base64,d2Vi"));
        put("favicon.ico", &vec![0; MAX_BYTES as usize + 1]);
        assert_eq!(image().as_deref(), Some("data:image/x-icon;base64,d2Vi"));

        // 描き終わらない SVG は止めて、次の候補を使う
        let nested = |i: usize| format!("<g id='a{}'>{}</g>", i + 1, format!("<use href='#a{i}'/>").repeat(10));
        let nested: String = (0..12).map(nested).collect();
        let svg = |body: &str| format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 9 9'>{body}</svg>");
        put("favicon.svg", svg(&format!("<rect id='a0' width='9' height='9'/>{nested}")).as_bytes());
        let start = Instant::now();
        assert_eq!(image().as_deref(), Some("data:image/x-icon;base64,d2Vi"));
        assert!(start.elapsed() < PATIENCE * 10);
        put("favicon.svg", svg("<rect width='9' height='9'/>").as_bytes());
        assert!(image().unwrap().starts_with("data:image/png;base64,iVBOR"));
    }
}
