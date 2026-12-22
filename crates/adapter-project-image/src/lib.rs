//! プロジェクトのフォルダの中から、一覧に出す画像を探す。

use std::path::Path;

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
    &[("svg", "image/svg+xml"), ("png", "image/png"), ("webp", "image/webp"), ("ico", "image/x-icon")];
/// これより大きい画像は使わない。
const MAX_BYTES: u64 = 256 * 1024;

pub struct FolderImages;

impl ProjectImages for FolderImages {
    fn find(&self, folder: &Path) -> Option<String> {
        PLACES.iter().find_map(|place| {
            TYPES.iter().find_map(|(extension, mime)| {
                let path = folder.join(format!("{place}.{extension}"));
                // ふつうのファイルだけ（パイプなどを読むと、終わらない）
                std::fs::metadata(&path).ok().filter(|m| m.is_file() && m.len() <= MAX_BYTES)?;
                Some(format!("data:{mime};base64,{}", STANDARD.encode(std::fs::read(&path).ok()?)))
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
        put("public/favicon.svg", b"web");
        assert_eq!(image().as_deref(), Some("data:image/svg+xml;base64,d2Vi"));
        put("favicon.ico", &vec![0; MAX_BYTES as usize + 1]);
        assert_eq!(image().as_deref(), Some("data:image/svg+xml;base64,d2Vi"));
    }
}
