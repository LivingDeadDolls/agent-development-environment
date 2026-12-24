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
    &[("svg", "image/svg+xml"), ("png", "image/png"), ("webp", "image/webp"), ("ico", "image/x-icon")];
/// これより大きい画像は使わない。
const MAX_BYTES: u64 = 256 * 1024;
/// 変換を待つ時間。ふつうは 0.1 秒もかからない。
const PATIENCE: Duration = Duration::from_secs(1);

/// 画面で直に描く SVG の、大きさの上限。style があると、選び方と部品の数の掛け算で手間が増えるので、小さくする。
const MAX_PLAIN: usize = 64 * 1024;
const MAX_STYLED: usize = 8 * 1024;
/// 描く手間が、書いてある長さで決まる部品。使い回し（use）などは、1 KB でもアプリ全体を固まらせられる。
const PLAIN: &[&str] = &[
    "svg",
    "g",
    "defs",
    "title",
    "desc",
    "style",
    "path",
    "rect",
    "circle",
    "ellipse",
    "line",
    "polyline",
    "polygon",
    "lineargradient",
    "radialgradient",
    "stop",
    "text",
    "tspan",
];
/// PNG に、これより多くの画素があれば、画面で直に描かない（小さなファイルでも、描くのに何秒もかかる）。
const MAX_PIXELS: u64 = 4096 * 4096;

/// 画面で直に描いてよい SVG か。危ないものを数え上げると漏れるので、知っている形だけを通す。
fn is_plain(svg: &str) -> bool {
    let svg = svg.to_ascii_lowercase();
    let known = |tag: &str| {
        let name = tag.trim_start_matches('/').split(|c: char| c.is_whitespace() || "/>".contains(c)).next();
        tag.starts_with("?xml ") || tag.starts_with("!--") || name.is_some_and(|name| PLAIN.contains(&name))
    };
    // 値だけで手間が増えるもの。& は、ほかの文字を隠せる
    let heavy = ["filter", "dash", "shadow", "var(", "&"].iter().any(|word| svg.contains(word));
    // 絵の外を読むもの。中に、別の SVG を書ける
    let inside = svg.split("url").skip(1).all(|rest| rest.starts_with("(#"));
    // style が出てくるのは、部品か、属性か、名前（font-style: など）
    let styles = svg.match_indices("style").all(|(at, word)| {
        let rest = &svg[at + word.len()..];
        let css = |end: &str| rest[1..].split(end).next().is_some_and(is_simple);
        match rest.bytes().next() {
            Some(b'>') if svg[..at].ends_with('<') => css("</style>"),
            Some(b'>') => svg[..at].ends_with("</"),
            Some(b'=') if rest.starts_with("=\"") => rest[2..].split('"').next().is_some_and(is_simple),
            next => next == Some(b':'),
        }
    });
    let max = if svg.contains("<style") { MAX_STYLED } else { MAX_PLAIN };
    svg.len() <= max && !heavy && inside && styles && svg.split('<').skip(1).all(known)
}

/// `sips` が正しく描けない SVG か。文字・外観の切り替え・図形より後ろの style などを無視して、透明や黒の絵を作る。
fn is_beyond_sips(svg: &str) -> bool {
    let shapes = ["<path", "<rect", "<circle", "<ellipse", "<polygon", "<polyline", "<line ", "<use"];
    let first = shapes.iter().filter_map(|shape| svg.find(shape)).min().unwrap_or(svg.len());
    let late = svg.rfind("<style").is_some_and(|style| style > first);
    late || ["<text", "<foreignObject", "@media", "/*"].iter().any(|part| svg.contains(part))
}

/// 名前とクラスで選ぶだけの規則と、外観の切り替えだけの CSS か。規則の入れ子や `:has` は、数百文字でも画面を固まらせられる。
fn is_simple(css: &str) -> bool {
    // 引用符・コメント・\\ などで、ほかのものを隠せないように
    if !css.chars().all(|c| c.is_ascii_alphanumeric() || c.is_ascii_whitespace() || ".,:;#%()-_*{}@!".contains(c)) {
        return false;
    }
    let (mut rule, mut media) = (false, false);
    css.split_inclusive(['{', '}']).all(|part| {
        if let Some(head) = part.strip_suffix('{') {
            let head: String = head.split_whitespace().collect();
            let scheme = ["@media(prefers-color-scheme:dark)", "@media(prefers-color-scheme:light)"];
            let named = head.chars().all(|c| c.is_ascii_alphanumeric() || ".#,-_*".contains(c));
            let opens = if scheme.contains(&head.as_str()) { &mut media } else { &mut rule };
            return (named || scheme.contains(&head.as_str())) && !std::mem::replace(opens, true) && (!rule || named);
        }
        !part.ends_with('}') || std::mem::take(&mut rule) || std::mem::take(&mut media)
    })
}

/// 中の PNG の、画素の数の一番大きいもの。ICO の中にも入る。
fn pixels(image: &[u8]) -> u64 {
    let side = |at: usize| image.get(at..at + 4).map_or(0, |b| u64::from(u32::from_be_bytes([b[0], b[1], b[2], b[3]])));
    let headers = image.windows(4).enumerate().filter(|(_, name)| name == b"IHDR");
    headers.map(|(at, _)| side(at + 4) * side(at + 8)).max().unwrap_or_default()
}

/// 一覧に出せる形（種類と中身）。
fn image(path: &Path, extension: &str, mime: &'static str) -> Option<(&'static str, Vec<u8>)> {
    let bytes = std::fs::read(path).ok()?;
    let direct = match extension {
        "svg" => {
            let svg = str::from_utf8(&bytes).ok()?;
            if !is_plain(svg) && is_beyond_sips(svg) {
                return None;
            }
            is_plain(svg)
        }
        _ => pixels(&bytes) <= MAX_PIXELS,
    };
    if direct { Some((mime, bytes)) } else { Some(("image/png", drawn(path)?)) }
}

/// 別のプロセスで PNG にする。画面で描くと固まるものも、時間がかかれば止められる。
fn drawn(image: &Path) -> Option<Vec<u8>> {
    let folder = tempfile::tempdir().ok()?;
    let png = folder.path().join("image.png");
    let mut sips = Command::new("/usr/bin/sips");
    // 拡大して表示しても、ぼやけない大きさ
    sips.args(["-Z", "128", "-s", "format", "png"]).arg(image).arg("--out").arg(&png);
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
                let (mime, bytes) = image(&path, extension, mime)?;
                Some(format!("data:{mime};base64,{}", STANDARD.encode(bytes)))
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
        // sips では正しく描けないもの
        put("favicon.svg", svg("<use href='#a'/><text id='a'>x</text>").as_bytes());
        assert_eq!(image().as_deref(), Some("data:image/x-icon;base64,d2Vi"));
        put("favicon.svg", svg("<clipPath id='a'/><rect width='9' height='9'/>").as_bytes());
        assert!(image().unwrap().starts_with("data:image/png;base64,iVBOR"));
        // 画面が固まる書き方は、SVG のまま渡さない
        let raw = |text: String| {
            put("favicon.svg", text.as_bytes());
            image().is_some_and(|image| image.starts_with("data:image/svg"))
        };
        for css in [
            "g:has(g) { }",
            "g { g { } }",
            "g { @media (prefers-color-scheme: dark) { } }",
            "@import 'a'; g:not(g) { }",
            "g{}<!-- -->g{g{}}",
            "g&#123;g&#123;}}",
            "g { background: url(data:image/svg+xml,a) }",
            "g { STROKE-DASHARRAY: .001 }",
            "/**/ g { }",
        ] {
            assert!(!raw(svg(&format!("<style>{css}</style><g/>"))), "{css}");
        }
        for body in [
            "<g style=\"background:url(data:,a)\"/>",
            "<g STYLE = \"a\"/>",
            "<g fill='URL( data:,a)'/>",
            "<use href='#a'/>",
            "<svg:use/>",
        ] {
            assert!(!raw(svg(body)), "{body}");
        }
        assert!(!raw(format!("<?xml-stylesheet href='data:text/css,a'?>{}", svg("<g/>"))));
        assert!(raw(format!("<?xml version='1.0' encoding='UTF-8'?>{}", svg("<g/>"))));
        // 先頭の style は、sips でも描ける
        put(
            "favicon.svg",
            svg("<style><![CDATA[.a{fill:#f00}]]></style><rect class='a' width='9' height='9'/>").as_bytes(),
        );
        assert!(image().unwrap().starts_with("data:image/png;base64,iVBOR"));
        // 画面で直に描けるもの
        for body in [
            "<path d='M0 0h9v9z'/><style> path, .a #b { fill: red } @media (prefers-color-scheme: dark) { path { fill: #fff } } g { }</style>",
            "<!-- a --><text y='.9em' style=\"font-style:italic;fill:url(#a)\">🎯</text>",
        ] {
            put("favicon.svg", svg(body).as_bytes());
            assert!(image().unwrap().starts_with("data:image/svg+xml;base64,"), "{body}");
        }
    }
}
