//! 会話に付ける画像。

use std::{
    fs::{self, File},
    io::Read,
    path::Path,
    process::Command,
};

use base64::{Engine, engine::general_purpose::STANDARD};

use crate::{background::PATIENCE, run};

const DRAW: &str = include_str!("attached.js");
/// 1 枚の上限（バイト）。base64 にしたときに 5 MB までしか受け取らないサービスがある。
const LARGE: usize = 3_500_000;

/// エージェントに渡せる形にした画像。
pub struct Attached {
    pub mime: &'static str,
    /// base64
    pub data: String,
    /// 小さく見せる JPEG（base64）
    pub small: String,
    pub width: u32,
    pub height: u32,
    pub bytes: u64,
}

/// 中身が、写真や画面の写しか（名前は当てにならない）。PDF や SVG は、エージェントが元のファイルを読むほうがよい。
fn is_image(path: &Path) -> bool {
    let mut head = [0; 12];
    if File::open(path).and_then(|mut file| file.read_exact(&mut head)).is_err() {
        return false;
    }
    let (kind, brand) = (&head[4..8], &head[8..]);
    [&b"\x89PNG"[..], b"\xff\xd8\xff", b"GIF8", b"II*\0", b"MM\0*", b"BM"].iter().any(|start| head.starts_with(start))
        || (head.starts_with(b"RIFF") && brand == b"WEBP")
        || (kind == b"ftyp" && [b"heic", b"heix", b"hevc", b"mif1", b"msf1", b"avif"].iter().any(|one| brand == *one))
}

/// 向きを直して縮め、見えない情報の付いていない、新しい画像にする。`path` は絶対パス。画像でなければ None。動く画像は、1 枚目だけ。
pub fn attached(path: &Path) -> Option<Attached> {
    // ふつうのファイルだけ（パイプなどを読むと、終わらない）
    fs::metadata(path).ok().filter(|info| path.is_absolute() && info.is_file() && is_image(path))?;
    let folder = tempfile::tempdir().ok()?;
    let script = folder.path().join("draw.js");
    fs::write(&script, DRAW).ok()?;
    let mut sips = Command::new("/usr/bin/sips");
    // 終わりの / が無いと、フォルダではなくファイルの名前とみなす
    sips.arg("-j").arg(&script).arg(path).arg("-o").arg(folder.path().join(""));
    run(sips, PATIENCE)?;
    let read = |name: &str| fs::read(folder.path().join(name)).ok();
    let (png, jpeg, small) = (read("image.png")?, read("image.jpg")?, read("small.jpg")?);
    let side = |at: usize| Some(u32::from_be_bytes(png.get(at..at + 4)?.try_into().ok()?));
    let (width, height) = (side(16)?, side(20)?);
    // 画面の写しや図は PNG のほうが読みやすく、写真は JPEG のほうがずっと小さい
    let crisp = png.len() <= LARGE && png.len() <= jpeg.len() * 3;
    let (mime, image) = if crisp { ("image/png", png) } else { ("image/jpeg", jpeg) };
    if image.len() > LARGE {
        return None;
    }
    let bytes = image.len() as u64;
    Some(Attached { mime, data: STANDARD.encode(image), small: STANDARD.encode(small), width, height, bytes })
}

/// ファイルになっていない画像（クリップボードのものなど）。`data` は base64。
pub fn attached_data(data: &str) -> Option<Attached> {
    let folder = tempfile::tempdir().ok()?;
    let path = folder.path().join("pasted");
    fs::write(&path, STANDARD.decode(data).ok()?).ok()?;
    attached(&path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drawn;

    /// カメラの名前・位置・向き（6 は、時計回りに 90 度回すと正しい）の入った、JPEG の情報の部分。
    fn exif() -> Vec<u8> {
        let entry = |tag: u16, kind: u16, count: u32, value: [u8; 4]| {
            [&tag.to_be_bytes()[..], &kind.to_be_bytes(), &count.to_be_bytes(), &value].concat()
        };
        let at = |place: u32| place.to_be_bytes();
        let main = [
            &b"MM\0*\0\0\0\x08\0\x03"[..],
            &entry(0x10f, 2, 10, at(50)),
            &entry(0x112, 3, 1, [0, 6, 0, 0]),
            &entry(0x8825, 4, 1, at(60)),
            &[0; 4],
            b"SecretCam\0",
        ];
        let gps = [&b"\0\x02"[..], &entry(1, 2, 2, *b"N\0\0\0"), &entry(2, 5, 3, at(90)), &[0; 4]];
        let degrees: Vec<_> = [35u32, 1, 40, 1, 30, 1].iter().flat_map(|n| n.to_be_bytes()).collect();
        let body = [&b"Exif\0\0"[..], &main.concat(), &gps.concat(), &degrees].concat();
        [&b"\xff\xe1"[..], &(body.len() as u16 + 2).to_be_bytes(), &body].concat()
    }

    fn has(bytes: &[u8], words: &[u8]) -> bool {
        bytes.windows(words.len()).any(|part| part == words)
    }

    #[test]
    fn a_photo_is_turned_upright_and_keeps_no_trace_of_where_it_was_taken() {
        let folder = tempfile::tempdir().unwrap();
        let svg = folder.path().join("a.svg");
        fs::write(
            &svg,
            "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 30 20'><rect width='30' height='20'/></svg>",
        )
        .unwrap();
        let plain = drawn(&svg, 300, "jpeg", PATIENCE).unwrap();
        let photo = folder.path().join("写真.png");
        fs::write(&photo, [&plain[..2], &exif(), &plain[2..]].concat()).unwrap();
        // 変換しただけでは、残る
        let kept = drawn(&photo, 100, "jpeg", PATIENCE).unwrap();
        assert!(has(&kept, b"SecretCam"));

        let made = attached(&photo).unwrap();
        assert_eq!((made.width, made.height, made.mime), (200, 300, "image/png"));
        for data in [&made.data, &made.small] {
            let bytes = STANDARD.decode(data).unwrap();
            for trace in [&b"SecretCam"[..], b"MM\0*\0\0\0\x08\0\x03", b"GPS"] {
                assert!(!has(&bytes, trace));
            }
        }
    }

    #[test]
    fn a_large_image_is_made_small_and_a_photo_becomes_jpeg() {
        // 写真の代わりの、でたらめな色の BMP（2400 × 1200）
        let (width, height) = (2400i32, 1200i32);
        let mut seed = 1u32;
        let mut next = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 24) as u8
        };
        let pixels: Vec<u8> = (0..width * height * 3).map(|_| next()).collect();
        let head = [&b"BM"[..], &(54 + pixels.len() as u32).to_le_bytes(), &[0; 4], &54u32.to_le_bytes()].concat();
        let sizes = [&40u32.to_le_bytes()[..], &width.to_le_bytes(), &height.to_le_bytes(), b"\x01\0\x18\0"].concat();
        let made = attached_data(&STANDARD.encode([head, sizes, vec![0; 24], pixels].concat())).unwrap();
        assert_eq!((made.width, made.height, made.mime), (2000, 1000, "image/jpeg"));
        assert!(made.bytes as usize <= LARGE && made.small.len() < made.data.len());
        assert_eq!(STANDARD.decode(made.data).unwrap().len() as u64, made.bytes);
    }

    #[test]
    fn what_is_not_an_image_is_told_apart_whatever_its_name_is() {
        let folder = tempfile::tempdir().unwrap();
        for (name, bytes) in [
            ("text.png", &b"not an image at all"[..]),
            ("broken.png", b"\x89PNG\r\n\x1a\nxxxxxxxxxxxx"),
            ("words.txt", b"BMW is a car maker"),
            ("a.pdf", b"%PDF-1.7 xxxxxxxxx"),
            ("empty.png", b""),
        ] {
            let path = folder.path().join(name);
            fs::write(&path, bytes).unwrap();
            assert!(attached(&path).is_none(), "{name}");
        }
        assert!(attached(folder.path()).is_none());
        assert!(attached(Path::new("Cargo.toml")).is_none());
    }
}
