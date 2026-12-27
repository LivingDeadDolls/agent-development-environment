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
    check_gif(&bytes)?;
    Some(url("image/gif", &bytes))
}

/// 画素を展開せずに、色の表とデータの長さをたどる。画像が 1 枚もないもの、途中で切れたものは使わない。
fn check_gif(bytes: &[u8]) -> Option<()> {
    let fits = |size: &[u8]| {
        let side = |at: usize| u64::from(u16::from_le_bytes([size[at], size[at + 1]]));
        (1..=MAX_PIXELS).contains(&(side(0) * side(2)))
    };
    let palette = |flags: u8| if flags & 0x80 == 0 { 0 } else { 3 * (2 << (flags & 7)) };
    let (header, rest) = bytes.split_first_chunk::<13>()?;
    if !matches!(&header[..6], b"GIF87a" | b"GIF89a") || !fits(&header[6..10]) {
        return None;
    }
    let mut next = rest.get(palette(header[10])..)?;
    let mut has_frame = false;
    loop {
        let (&kind, rest) = next.split_first()?;
        next = match kind {
            b';' => return has_frame.then_some(()),
            b'!' => rest.get(1..)?, // 拡張の種類
            b',' => {
                let (frame, rest) = rest.split_first_chunk::<9>()?;
                let (&bits, blocks) = rest.get(palette(frame[8])..)?.split_first()?;
                if !fits(&frame[4..8]) || !(2..=8).contains(&bits) || *blocks.first()? == 0 {
                    return None;
                }
                has_frame = true;
                blocks
            }
            _ => return None,
        };
        // 画像も拡張も、先頭に長さを持つブロックが続き、0 で終わる。
        loop {
            let (&len, rest) = next.split_first()?;
            next = rest.get(usize::from(len)..)?;
            if len == 0 {
                break;
            }
        }
    }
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
    fn a_gif_needs_a_complete_frame_even_after_an_extension() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("movie.gif");
        let dot = gif(1);
        let (header, body) = dot.split_at(19);
        let frame = &body[..body.len() - 1];
        let control = b"!\xf9\x04\x01\x0a\0\0\0";
        let movie = [header, control, frame, control, frame, b";"].concat();
        std::fs::write(&path, &movie).unwrap();
        assert_eq!(background(&path), Some(url("image/gif", &movie)));
        for bytes in [&dot, &movie] {
            for end in 19..bytes.len() {
                assert_eq!(check_gif(&bytes[..end]), None, "end={end}");
            }
        }
        assert_eq!(check_gif(&[header, control, b";"].concat()), None);
    }

    #[test]
    fn a_gif_is_kept_as_is_and_the_others_are_made_into_jpeg() {
        let here = std::env::current_dir().unwrap();
        let folder = tempfile::tempdir_in(&here).unwrap();
        let put = |name: &str, bytes: &[u8]| {
            let path = folder.path().join(name);
            std::fs::write(&path, bytes).unwrap();
            background(&path)
        };
        let moving = put("moving.gif", &gif(1));
        assert_eq!(moving, Some(format!("data:image/gif;base64,{}", STANDARD.encode(gif(1)))));
        let path = folder.path().join("moving.gif");
        assert_eq!(background(path.strip_prefix(&here).unwrap()), None);
        let png = drawn(&path, 8, "png", PATIENCE).unwrap();
        // 名前ではなく、中身で見分ける
        assert!(put("still.gif", &png).unwrap().starts_with("data:image/jpeg;base64,/9j/"));
        assert_eq!(put("huge.gif", &gif(30_000)), None);
        for bytes in [b"GIF89a".as_slice(), b"GIF89a\0\0", b"GIF89a\x01\0\x01\0"] {
            assert_eq!(put("cut.gif", bytes), None);
        }
        for index in [6, 8] {
            let mut zero = gif(1);
            zero[index] = 0;
            assert_eq!(put("zero.gif", &zero), None);
        }
        let mut old = gif(1);
        old[4] = b'7';
        assert_eq!(put("old.gif", &old), Some(url("image/gif", &old)));
        assert_eq!(put("heavy.gif", &[gif(1), vec![0; MAX_GIF as usize]].concat()), None);
        assert_eq!(put("text.png", b"not an image"), None);
        assert_eq!(background(folder.path()), None);
        assert_eq!(background(&folder.path().join("none.png")), None);
    }
}
