//! ファイルを、そのままの形で画面に配るときの、種類と範囲。

/// 拡張子 → 種類。文字のものは、文字コードを書かないと、日本語が化ける。
const KINDS: &[(&[&str], &str)] = &[
    (&["html", "htm"], "text/html; charset=utf-8"),
    (&["xhtml", "xht"], "application/xhtml+xml"),
    (&["css"], "text/css; charset=utf-8"),
    (&["js", "mjs"], "text/javascript; charset=utf-8"),
    (&["json", "map"], "application/json"),
    (&["png"], "image/png"),
    (&["jpg", "jpeg", "jfif"], "image/jpeg"),
    (&["gif"], "image/gif"),
    (&["webp"], "image/webp"),
    (&["avif"], "image/avif"),
    (&["heic", "heif"], "image/heic"),
    (&["bmp"], "image/bmp"),
    (&["ico"], "image/x-icon"),
    (&["icns"], "image/icns"),
    (&["tif", "tiff"], "image/tiff"),
    (&["jxl"], "image/jxl"),
    (&["svg"], "image/svg+xml"),
    (&["pdf"], "application/pdf"),
    (&["mp4", "m4v"], "video/mp4"),
    (&["mov"], "video/quicktime"),
    (&["webm"], "video/webm"),
    (&["mkv"], "video/x-matroska"),
    (&["mp3"], "audio/mpeg"),
    (&["m4a"], "audio/mp4"),
    (&["aac"], "audio/aac"),
    (&["wav"], "audio/wav"),
    (&["aif", "aiff"], "audio/aiff"),
    (&["flac"], "audio/flac"),
    (&["ogg", "oga", "opus"], "audio/ogg"),
    (&["ttf"], "font/ttf"),
    (&["otf"], "font/otf"),
    (&["woff"], "font/woff"),
    (&["woff2"], "font/woff2"),
    (&["txt", "md", "csv"], "text/plain; charset=utf-8"),
];

const UNKNOWN: &str = "application/octet-stream";

/// 知らないものは、画面が中身から推測して動かさないように、ただのバイト列とする。
pub fn mime(path: &str) -> &'static str {
    let name = path.rsplit('/').next().unwrap_or(path).to_ascii_lowercase();
    let extension = name.rsplit_once('.').map_or("", |(_, extension)| extension);
    let known = KINDS.iter().find(|(names, _)| names.contains(&extension));
    known.map_or(UNKNOWN, |(_, kind)| kind)
}

/// 文字のファイルでなくても、画面で見せられるもののうち、`KINDS` に無いもの。
const OTHERS: &[&str] = &[
    "docx", "doc", "docm", "odt", "xlsx", "xls", "xlsm", "pptx", "ppt", "pptm", "pages", "numbers", "key", "zip",
    "jar", "war", "apk", "aar", "ipa", "whl", "vsix", "xpi", "crx", "nupkg", "cbz", "epub", "db", "db3", "sqlite",
    "sqlite3",
];

/// 文字のファイルでなくても、画面で見せられる種類か。見せ方は、ui/src/domain/view.ts が決める。
pub fn viewable(path: &str) -> bool {
    let extension = path.rsplit_once('.').map_or(String::new(), |(_, extension)| extension.to_ascii_lowercase());
    mime(path) != UNKNOWN || OTHERS.contains(&extension.as_str())
}

/// `Range: bytes=…` の範囲（始まりと、終わりの次）。範囲が無いか、読めなければ None。始まりが終わりを越えていれば、空。
/// いくつも書いてあれば、1 つ目だけにする。
pub fn range(header: &str, size: u64) -> Option<(u64, u64)> {
    let first = header.trim().strip_prefix("bytes=")?.split(',').next()?;
    let (from, to) = first.trim().split_once('-')?;
    let end =
        |to: &str| if to.is_empty() { Some(size) } else { Some(to.parse::<u64>().ok()?.saturating_add(1).min(size)) };
    // 「-500」は、終わりの 500 バイト
    let (from, to) =
        if from.is_empty() { (size.saturating_sub(to.parse().ok()?), size) } else { (from.parse().ok()?, end(to)?) };
    Some((from.min(size), to.max(from).min(size)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_kind_follows_the_extension() {
        assert_eq!(mime("a/b.v2.PNG"), "image/png");
        assert_eq!(mime("a.b/index.html"), "text/html; charset=utf-8");
        for path in ["a.exe", "Makefile", "png", ".env", "a.png/raw"] {
            assert_eq!(mime(path), "application/octet-stream", "{path}");
        }
    }

    #[test]
    fn everything_the_screen_can_show_is_known() {
        let table = include_str!("../../../ui/src/domain/view.ts");
        let table = table.split("const EXTENSIONS").nth(1).unwrap().split("};").next().unwrap();
        let mut count = 0;
        for line in table.lines().filter(|line| line.contains(": '")) {
            let (viewer, names) = line.trim().split_once(": '").unwrap();
            // 中の文字を見せるもの。文字のファイルでなければ、見せられない
            if ["markdown", "table", "diagram", "notebook", "rtf"].contains(&viewer) {
                continue;
            }
            for name in names.trim_end_matches("',").split(' ') {
                assert!(viewable(&format!("a.{name}")), "{name}");
                count += 1;
            }
        }
        assert!(count > 60 && !viewable("a.exe") && !viewable("zip"));
    }

    #[test]
    fn a_range_stays_within_the_file() {
        for (header, expected) in [
            ("bytes=0-1", Some((0, 2))),
            ("bytes=5-", Some((5, 10))),
            ("bytes=-3", Some((7, 10))),
            ("bytes=-30", Some((0, 10))),
            ("bytes=2-99, 0-1", Some((2, 10))),
            ("bytes=20-30", Some((10, 10))),
            ("bytes=5-2", Some((5, 5))),
            ("items=0-1", None),
            ("bytes=a-b", None),
        ] {
            assert_eq!(range(header, 10), expected, "{header}");
        }
    }
}
