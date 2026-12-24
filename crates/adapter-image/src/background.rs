//! 窓の背景にする、利用者が選んだ画像。

use std::{path::Path, time::Duration};

use crate::{MAX_PIXELS, drawn, url};

/// これより大きい GIF は使わない。読むたびに、全部を画面に渡す。
const MAX_GIF: u64 = 30 * 1024 * 1024;
/// 収める大きさ（px）。大きな画面でも粗く見えず、写真を元の大きさで持つよりずっと軽い。
const SIDE: u32 = 3840;
/// 利用者が選んだ画像の、変換を待つ時間。4800 万画素の写真で 1 秒ほど。
pub(crate) const PATIENCE: Duration = Duration::from_secs(15);

/// 画面に出せる URL。使えないものなら None。GIF は、動くように、そのまま渡す。
pub fn background(path: &Path) -> Option<String> {
    // ふつうのファイルだけ（パイプなどを読むと、終わらない）。場所は、どこから見ても同じ書き方だけ
    let info = std::fs::metadata(path).ok().filter(|info| path.is_absolute() && info.is_file())?;
    if !is_gif(path) {
        return Some(url("image/jpeg", &drawn(path, SIDE, "jpeg", PATIENCE)?));
    }
    let bytes = (info.len() <= MAX_GIF).then(|| std::fs::read(path).ok())??;
    let side = |at: usize| bytes.get(at..at + 2).map_or(u64::MAX, |b| u64::from(u16::from_le_bytes([b[0], b[1]])));
    (side(6).saturating_mul(side(8)) <= MAX_PIXELS).then(|| url("image/gif", &bytes))
}

fn is_gif(path: &Path) -> bool {
    let mut head = [0; 4];
    let read = std::fs::File::open(path).and_then(|mut file| std::io::Read::read_exact(&mut file, &mut head));
    read.is_ok() && head == *b"GIF8"
}

#[cfg(test)]
mod tests {
    use base64::{Engine, engine::general_purpose::STANDARD};

    use super::*;

    /// 1 画素の GIF。`side` は、書いてある大きさ
    fn gif(side: u16) -> Vec<u8> {
        let size = side.to_le_bytes();
        let rest = b"\x80\0\0\xff\0\0\0\0\0,\0\0\0\0\x01\0\x01\0\0\x02\x02D\x01\0;";
        [&b"GIF89a"[..], &size, &size, rest].concat()
    }

    #[test]
    fn a_gif_is_kept_as_is_and_the_others_are_made_into_jpeg() {
        let folder = tempfile::tempdir().unwrap();
        let put = |name: &str, bytes: &[u8]| {
            let path = folder.path().join(name);
            std::fs::write(&path, bytes).unwrap();
            background(&path)
        };
        let moving = put("moving.gif", &gif(1));
        assert_eq!(moving, Some(format!("data:image/gif;base64,{}", STANDARD.encode(gif(1)))));
        let png = drawn(&folder.path().join("moving.gif"), 8, "png", PATIENCE).unwrap();
        // 名前ではなく、中身で見分ける
        assert!(put("still.gif", &png).unwrap().starts_with("data:image/jpeg;base64,/9j/"));
        assert_eq!(put("huge.gif", &gif(30_000)), None);
        assert_eq!(put("cut.gif", b"GIF89a"), None);
        assert_eq!(put("heavy.gif", &[gif(1), vec![0; MAX_GIF as usize]].concat()), None);
        assert_eq!(put("text.png", b"not an image"), None);
        assert_eq!(background(folder.path()), None);
        assert_eq!(background(&folder.path().join("none.png")), None);
        assert_eq!(background(Path::new("Cargo.toml")), None);
    }
}
