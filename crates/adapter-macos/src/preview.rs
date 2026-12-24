//! リンクの先のページの、題と説明と画像。ページを動かさずに、HTML の初めのほうだけを読む。

use std::{
    ptr::NonNull,
    sync::mpsc::{Sender, channel},
    time::Duration,
};

use block2::RcBlock;
use objc2_foundation::{
    NSData, NSError, NSMutableURLRequest, NSString, NSURL, NSURLResponse, NSURLSession, NSURLSessionConfiguration,
    ns_string,
};

/// 1 つを待つ時間。
const PATIENCE: Duration = Duration::from_secs(5);
/// これより大きいものは使わない（バイト）。
const MOST: usize = 2 * 1024 * 1024;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Preview {
    pub title: String,
    pub detail: String,
    /// 種類（`image/png` など）と中身
    pub image: Option<(String, Vec<u8>)>,
}

/// 題が無ければ（ページでないものなど）、None。外のサイトだけ。手元のサーバーには、乗せただけでアクセスを届けない。
pub fn preview(url: &str) -> Option<Preview> {
    if !is_outside(url) {
        return None;
    }
    let (kind, page) = fetch(url)?;
    if !kind.starts_with("text/html") {
        return None;
    }
    let page = String::from_utf8_lossy(&page);
    let title = meta(&page, "og:title").or_else(|| title(&page)).filter(|title| !title.is_empty())?;
    let detail = meta(&page, "og:description").or_else(|| meta(&page, "description")).unwrap_or_default();
    let image = meta(&page, "og:image").and_then(|image| {
        let base = NSURL::URLWithString(&NSString::from_str(url))?;
        let image = NSURL::URLWithString_relativeToURL(&NSString::from_str(&image), Some(&base))?;
        let image = image.absoluteString()?.to_string();
        fetch(&image).filter(|(kind, _)| is_outside(&image) && kind.starts_with("image/") && kind != "image/svg+xml")
    });
    Some(Preview { title, detail, image })
}

/// 名前のある、外のサイトか。
fn is_outside(url: &str) -> bool {
    let Some((_, rest)) = url.split_once("://").filter(|(scheme, _)| ["http", "https"].contains(scheme)) else {
        return false;
    };
    let place = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = place.rsplit('@').next().unwrap_or_default().split(':').next().unwrap_or_default();
    let (_, last) = host.trim_end_matches('.').rsplit_once('.').unwrap_or_default();
    // 数字で終わるものは IP アドレス
    let number = last.is_empty() || last.starts_with(|c: char| c.is_ascii_digit());
    !number && !["local", "localhost", "internal", "home", "lan", "test"].contains(&last)
}

/// 種類と中身。サインインの情報は付けず、残さない。
fn fetch(url: &str) -> Option<(String, Vec<u8>)> {
    let request = NSMutableURLRequest::requestWithURL(&*NSURL::URLWithString(&NSString::from_str(url))?);
    request.setTimeoutInterval(PATIENCE.as_secs_f64());
    // 初めのほうだけを頼む。聞かないサーバーもある
    request.setValue_forHTTPHeaderField(Some(&NSString::from_str(&format!("bytes=0-{MOST}"))), ns_string!("Range"));
    let (done, answer) = channel();
    let finish = RcBlock::new(move |data: *mut NSData, response: *mut NSURLResponse, _: *mut NSError| {
        hear(&done, NonNull::new(data), NonNull::new(response));
    });
    let session = NSURLSession::sessionWithConfiguration(&NSURLSessionConfiguration::ephemeralSessionConfiguration());
    // SAFETY: 渡すものは、どのスレッドから呼ばれてもよい
    let task = unsafe { session.dataTaskWithRequest_completionHandler(&request, &finish) };
    task.resume();
    let found = answer.recv_timeout(PATIENCE).ok().flatten();
    session.invalidateAndCancel();
    found
}

fn hear(
    done: &Sender<Option<(String, Vec<u8>)>>,
    data: Option<NonNull<NSData>>,
    response: Option<NonNull<NSURLResponse>>,
) {
    let found = data.zip(response).and_then(|(data, response)| {
        // SAFETY: Foundation が渡す、呼ばれている間は生きているもの
        let (data, response) = unsafe { (data.as_ref(), response.as_ref()) };
        let kind = response.MIMEType()?.to_string();
        (data.len() <= MOST + 1).then(|| (kind, data.to_vec()))
    });
    // 待つのをやめていれば、届かない
    let _ = done.send(found);
}

/// `<meta property="og:title" content="…">` の中身。属性の順と、引用符の種類は問わない。
fn meta(page: &str, name: &str) -> Option<String> {
    let tags = page.match_indices("<meta").filter_map(|(at, _)| Some(&page[at..at + page[at..].find('>')?]));
    let attribute = |tag: &str, key: &str| {
        let at = tag.match_indices(key).map(|(at, _)| at + key.len()).find(|at| tag[*at..].starts_with('='))?;
        let rest = &tag[at + 1..];
        let quote = rest.chars().next().filter(|c| ['"', '\''].contains(c))?;
        Some(rest[1..].split(quote).next()?.to_owned())
    };
    let named =
        |tag: &&str| [attribute(tag, "property"), attribute(tag, "name")].into_iter().flatten().any(|n| n == name);
    tags.into_iter().find(named).and_then(|tag| attribute(tag, "content")).map(|text| plain(&text))
}

fn title(page: &str) -> Option<String> {
    let start = page.find("<title")?;
    let start = start + page[start..].find('>')? + 1;
    Some(plain(&page[start..start + page[start..].find("</title")?]))
}

/// よく使う文字参照を戻し、空白をまとめ、長すぎるものを切る。
fn plain(text: &str) -> String {
    let mut text = text.to_owned();
    for (written, meant) in [
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&quot;", "\""),
        ("&#39;", "'"),
        ("&#x27;", "'"),
        ("&nbsp;", " "),
        ("&amp;", "&"),
    ] {
        text = text.replace(written, meant);
    }
    let one = text.split(|c: char| c.is_whitespace() || c.is_control()).filter(|word| !word.is_empty());
    one.collect::<Vec<_>>().join(" ").chars().take(300).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_title_and_the_picture_are_read_from_the_head() {
        let page = "<html><head><title>題 &amp;\n名前</title><meta content='説明 &lt;b&gt;' name='description'>
<meta property=\"og:image\" content=\"/a.png\"><meta charset=utf-8></head>";
        assert_eq!(title(page).as_deref(), Some("題 & 名前"));
        assert_eq!(meta(page, "og:title"), None);
        assert_eq!(meta(page, "description").as_deref(), Some("説明 <b>"));
        assert_eq!(meta(page, "og:image").as_deref(), Some("/a.png"));
        assert_eq!([title("<title>"), title(""), meta("<meta", "x")], [None, None, None]);
    }

    #[test]
    fn servers_at_hand_are_not_touched() {
        for url in ["https://a.example/x", "http://a.example.jp:8080?x", "https://u:p@a.example/"] {
            assert!(is_outside(url), "{url}");
        }
        for url in [
            "http://localhost:3000/",
            "http://a.localhost/",
            "http://127.0.0.1/",
            "http://192.168.0.1:80/x",
            "http://[::1]/",
            "http://nas.local/",
            "http://intra/",
            "file:///etc/passwd",
            "ftp://a.example/",
        ] {
            assert!(!is_outside(url), "{url}");
        }
    }
}
