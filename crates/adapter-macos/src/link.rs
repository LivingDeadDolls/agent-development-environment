//! リンクの先のページの、題と説明と画像。ページを動かさずに、HTML の初めのほうだけを読む。

use std::{
    net::{IpAddr, ToSocketAddrs},
    ptr::{NonNull, from_ref, null_mut},
    sync::mpsc::{Sender, channel},
    time::Duration,
};

use block2::{DynBlock, RcBlock};
use objc2::{
    AnyThread, define_class, msg_send,
    rc::Retained,
    runtime::{NSObject, NSObjectProtocol, ProtocolObject},
};
use objc2_foundation::{
    NSData, NSError, NSHTTPURLResponse, NSMutableURLRequest, NSString, NSURL, NSURLRequest, NSURLResponse,
    NSURLSession, NSURLSessionConfiguration, NSURLSessionDelegate, NSURLSessionTask, NSURLSessionTaskDelegate,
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

/// 題が無ければ（ページでないものなど）、None。外のサイトの https だけ。手元のサーバーには、乗せただけでアクセスを届けない。
pub fn link_preview(url: &str) -> Option<Preview> {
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
        if !is_outside(&image) {
            return None;
        }
        fetch(&image).filter(|(kind, _)| kind.starts_with("image/") && kind != "image/svg+xml")
    });
    Some(Preview { title, detail, image })
}

/// 外のサイトか。外の名前が、手元や社内のアドレスを指していることもあるので、引いて確かめる。
fn is_outside(url: &str) -> bool {
    let found = named(url).and_then(|host| (host, 443).to_socket_addrs().ok());
    found.is_some_and(|mut all| all.all(|at| is_public(at.ip())))
}

fn is_public(at: IpAddr) -> bool {
    match at.to_canonical() {
        // 100.64.0.0/10 は、VPN や回線の事業者の中で使うもの
        IpAddr::V4(at) => {
            let shared = at.octets()[0] == 100 && (64..128).contains(&at.octets()[1]);
            !(at.is_loopback() || at.is_private() || at.is_link_local() || at.is_unspecified() || shared)
        }
        IpAddr::V6(at) => {
            !(at.is_loopback() || at.is_unspecified() || at.is_unique_local() || at.is_unicast_link_local())
        }
    }
}

/// 外のサイトらしい、ホストの名前。https だけにする（確かめた後に、名前の指す先を手元に替えられても、証明書が合わない）。
fn named(url: &str) -> Option<&str> {
    let (_, rest) = url.split_once("://").filter(|(scheme, _)| *scheme == "https")?;
    let place = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = place.rsplit('@').next().unwrap_or_default().split(':').next().unwrap_or_default();
    let (_, last) = host.trim_end_matches('.').rsplit_once('.').unwrap_or_default();
    // 数字で終わるものは IP アドレス
    let number = last.is_empty() || last.starts_with(|c: char| c.is_ascii_digit());
    let inside = number || ["local", "localhost", "internal", "home", "lan", "test"].contains(&last);
    (!inside).then_some(host)
}

define_class!(
    /// 転送された先も、外のサイトのときだけたどる。
    // SAFETY: NSObject は、継承するものに条件を付けていない。Drop は無い
    #[unsafe(super(NSObject))]
    struct Guard;

    unsafe impl NSObjectProtocol for Guard {}

    unsafe impl NSURLSessionDelegate for Guard {}

    // SAFETY: 引数の型は、NSURLSessionTaskDelegate の宣言と同じ
    unsafe impl NSURLSessionTaskDelegate for Guard {
        #[unsafe(method(URLSession:task:willPerformHTTPRedirection:newRequest:completionHandler:))]
        fn redirect(
            &self,
            _: &NSURLSession,
            _: &NSURLSessionTask,
            _: &NSHTTPURLResponse,
            request: &NSURLRequest,
            follow: &DynBlock<dyn Fn(*mut NSURLRequest)>,
        ) {
            let url = request.URL().and_then(|url| url.absoluteString()).map(|url| url.to_string());
            let outside = url.is_some_and(|url| is_outside(&url));
            follow.call((if outside { from_ref(request).cast_mut() } else { null_mut() },));
        }
    }
);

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
    let settings = NSURLSessionConfiguration::ephemeralSessionConfiguration();
    // SAFETY: NSObject の init。渡すものは、どのスレッドから呼ばれてもよい
    let (session, task) = unsafe {
        let guard: Retained<Guard> = msg_send![Guard::alloc(), init];
        let guard = ProtocolObject::from_ref(&*guard);
        let session = NSURLSession::sessionWithConfiguration_delegate_delegateQueue(&settings, Some(guard), None);
        let task = session.dataTaskWithRequest_completionHandler(&request, &finish);
        (session, task)
    };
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
    use std::{
        io::{Read, Write},
        net::TcpListener,
        sync::mpsc::Receiver,
    };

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
        for (url, host) in [
            ("https://a.example/x", "a.example"),
            ("https://a.example.jp:8080?x", "a.example.jp"),
            ("https://u:p@a.example/", "a.example"),
        ] {
            assert_eq!(named(url), Some(host), "{url}");
        }
        for url in [
            "http://a.example/",
            "https://localhost:3000/",
            "https://a.localhost/",
            "https://127.0.0.1/",
            "https://192.168.0.1:80/x",
            "https://[::1]/",
            "https://nas.local/",
            "https://intra/",
            "file:///etc/passwd",
            "ftp://a.example/",
        ] {
            assert_eq!(named(url), None, "{url}");
        }
        let public = |at: &str| is_public(at.parse().unwrap());
        assert!(["93.184.215.14", "100.128.0.1", "2606:2800:21f::1"].iter().all(|at| public(at)));
        for at in
            ["127.0.0.1", "10.0.0.1", "192.168.1.1", "169.254.1.1", "100.64.0.1", "::1", "fd00::1", "::ffff:10.0.0.1"]
        {
            assert!(!public(at), "{at}");
        }
    }

    /// 1 つの答えだけを返すサーバーの URL と、頼みが届いたことを受け取る口。
    fn server(answer: String) -> (String, Receiver<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        let (asked, reached) = channel();
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let _ = stream.read(&mut [0; 4096]);
                let _ = stream.write_all(answer.as_bytes());
                let _ = asked.send(());
            }
        });
        (url, reached)
    }

    #[test]
    fn a_site_cannot_send_the_preview_to_a_server_at_hand() {
        let plain = "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok";
        let (inside, reached) = server(plain.into());
        assert_eq!(fetch(&inside), Some(("text/html".into(), b"ok".to_vec())));
        reached.recv().unwrap();
        let turned = "HTTP/1.1 302 Found\r\nContent-Length: 0\r\nConnection: close\r\nLocation: ";
        let (outside, _) = server(format!("{turned}{inside}\r\n\r\n"));
        assert_ne!(fetch(&outside).map(|(_, body)| body), Some(b"ok".to_vec()));
        assert!(reached.try_recv().is_err(), "転送された先に届いた");
    }
}
