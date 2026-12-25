//! 差分で見せる画像。作業フォルダの中のものなので、誰が作ったか分からない。

use std::{
    path::Path,
    process::{Command, Stdio},
    time::Duration,
};

use serde::Serialize;

use crate::{drawn, ended, is_beyond_sips, url};

/// 見せる大きさ（px）。これより大きいものは縮める。
const SIDE: u32 = 1600;
/// 変換を待つ時間。
const PATIENCE: Duration = Duration::from_secs(10);

/// 画面に出せる画像。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Picture {
    /// PNG にしたもの
    pub url: String,
    /// 元の大きさ（px）
    pub width: u32,
    pub height: u32,
}

/// `name` という名前の、中身が `bytes` の画像。使えないものなら None。
/// 細工した画像を画面で直に描くと、アプリ全体が固まることがあるので、どれも別のプロセスで PNG にする。
pub fn picture(name: &str, bytes: &[u8]) -> Option<Picture> {
    let folder = tempfile::tempdir().ok()?;
    // 種類は、名前の終わりで見分けられる
    let extension = Path::new(name).extension()?;
    let path = folder.path().join("image").with_extension(extension);
    std::fs::write(&path, bytes).ok()?;
    if extension.eq_ignore_ascii_case("svg") && is_beyond_sips(std::str::from_utf8(bytes).ok()?) {
        return None;
    }
    let (width, height) = size(&path, PATIENCE)?;
    // 小さいものは、拡大させない
    let png = drawn(&path, SIDE.min(width.max(height)), "png", PATIENCE)?;
    Some(Picture { url: url("image/png", &png), width, height })
}

/// 縦と横の画素の数。聞くだけでも、終わらない画像がある。
fn size(path: &Path, patience: Duration) -> Option<(u32, u32)> {
    let mut sips = Command::new("/usr/bin/sips");
    sips.args(["-g", "pixelWidth", "-g", "pixelHeight"]).arg(path);
    let sips = sips.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let said = String::from_utf8(ended(sips, patience)?.wait_with_output().ok()?.stdout).ok()?;
    // SVG の大きさは、小数で返る
    let side = |name: &str| said.lines().find_map(|line| line.trim().strip_prefix(name)?.trim().parse::<f64>().ok());
    let side = |name: &str| side(name).map(|side| side.round() as u32);
    Some((side("pixelWidth:")?, side("pixelHeight:")?)).filter(|(width, height)| *width > 0 && *height > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><rect width="40" height="20" fill="#f00"/></svg>"##;

    #[test]
    fn a_picture_keeps_its_size_and_a_broken_one_is_not_shown() {
        let shown = picture("a/logo.svg", SVG.as_bytes()).unwrap();
        assert_eq!((shown.width, shown.height), (40, 20));
        assert!(shown.url.starts_with("data:image/png;base64,iVBOR"));
        for (name, bytes) in [("a.png", &b"not a picture"[..]), ("a", SVG.as_bytes()), ("a.png", b"")] {
            assert_eq!(picture(name, bytes), None, "{name}");
        }
        let text = SVG.replace("</svg>", "<text>a</text></svg>");
        assert_eq!(picture("a.svg", text.as_bytes()), None, "sips が正しく描けないもの");

        // 大きさを聞くだけでも終わらないもの
        let nested = |i: usize| format!("<g id='a{}'>{}</g>", i + 1, format!("<use href='#a{i}'/>").repeat(10));
        let nested: String = (0..12).map(nested).collect();
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("a.svg");
        std::fs::write(&path, SVG.replace("<rect", "<rect id='a0'").replace("</svg>", &format!("{nested}</svg>")))
            .unwrap();
        assert_eq!(size(&path, Duration::from_millis(500)), None);
    }
}
