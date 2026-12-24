//! 出力にあるリンクの開き方。

use std::path::{Path, PathBuf};

/// 開く先の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Folder,
    File,
    /// 既定のアプリで開くと実行される（設定を変える、別の所へつなぐものも）が、中身は文字なので読める
    Script,
    /// 既定のアプリで開くと実行されるもの
    Program,
}

/// 開くことと、ファイルを調べること。失敗は、開発者向けの説明。
pub trait System: Send + Sync {
    /// 無ければ None。リンクは、たどった先を見る。
    fn kind(&self, path: &Path) -> Option<Kind>;
    /// `kind` があるか。中身は読まない（クラウドにだけあるファイルを、ダウンロードさせない）。
    fn exists(&self, path: &Path) -> bool;
    /// 既定のアプリで開く。`what` は URL か絶対パス。
    fn open(&self, what: &str) -> Result<(), String>;
    /// 文字を編集するアプリで開く。
    fn edit(&self, path: &Path) -> Result<(), String>;
    /// Finder で場所を示す。
    fn reveal(&self, path: &Path) -> Result<(), String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpenError {
    /// 開かない種類の URL か、もう無いファイル
    Unknown,
    Failed(String),
}

pub struct Links {
    system: Box<dyn System>,
    home: PathBuf,
}

impl Links {
    pub fn new(system: Box<dyn System>, home: PathBuf) -> Self {
        Self { system, home }
    }

    /// 出力に書かれた `text` が指す、本当にあるもの。相対パスは `folders` から順に見る。
    pub fn find(&self, folders: &[PathBuf], text: &str) -> Option<PathBuf> {
        folders.iter().filter_map(|folder| self.path(folder, text)).find(|path| self.system.exists(path))
    }

    fn path(&self, folder: &Path, text: &str) -> Option<PathBuf> {
        Some(match (file_url(text), text.strip_prefix("~/")) {
            (Some(path), _) => path,
            (None, Some(rest)) => self.home.join(rest),
            (None, None) => folder.join(text),
        })
    }

    /// `chosen` は、利用者が決めたアプリで、ファイルを開くもの。開けなければ（決めていないときも）false を返し、既定のアプリで開く。
    /// 既定のアプリで開くと実行されるものは、中身が文字のものだけを渡す。`chosen` は、中身を見せるだけで、動かさない。
    pub fn open(&self, folders: &[PathBuf], link: &str, chosen: impl FnOnce(&Path) -> bool) -> Result<(), OpenError> {
        let scheme = link.split_once("://").map(|(scheme, _)| scheme.to_ascii_lowercase());
        if matches!(scheme.as_deref(), Some("http" | "https")) && !link.contains(char::is_control) {
            return self.system.open(link).map_err(OpenError::Failed);
        }
        let path = self.find(folders, link).ok_or(OpenError::Unknown)?;
        let readable = matches!(self.system.kind(&path), Some(Kind::File | Kind::Script));
        if readable && chosen(&path) { Ok(()) } else { self.open_path(&path) }
    }

    /// Web のページを、既定のブラウザーで開く。ほかの種類の URL は、アプリを動かせるので開かない。
    pub fn open_url(&self, url: &str) -> Result<(), OpenError> {
        let scheme = url.split_once(':').map(|(scheme, _)| scheme.to_ascii_lowercase());
        if !matches!(scheme.as_deref(), Some("http" | "https" | "mailto")) || url.contains(char::is_control) {
            return Err(OpenError::Unknown);
        }
        self.system.open(url).map_err(OpenError::Failed)
    }

    /// 場所の決まっているもの（ファイルの一覧など）を、既定のアプリで開く。実行されるものの扱いは、`open` と同じ。
    pub fn open_path(&self, path: &Path) -> Result<(), OpenError> {
        let whole = path.to_string_lossy();
        let opened = match self.system.kind(path).ok_or(OpenError::Unknown)? {
            Kind::Folder => self.system.open(&whole),
            // 開くアプリが決まっていない種類（.svelte など）は、文字として開く
            Kind::File => self.system.open(&whole).or_else(|_| self.system.edit(path)),
            Kind::Script => self.system.edit(path),
            Kind::Program => self.system.reveal(path),
        };
        opened.map_err(OpenError::Failed)
    }

    /// Finder で場所を示す。
    pub fn reveal(&self, path: &Path) -> Result<(), OpenError> {
        self.system.kind(path).ok_or(OpenError::Unknown)?;
        self.system.reveal(path).map_err(OpenError::Failed)
    }
}

/// `file://<ホスト>/<パス>` のパス。ホストは見ない（この Mac に同じパスがあるときだけ開く）。
fn file_url(url: &str) -> Option<PathBuf> {
    let (_, path) = url.strip_prefix("file://")?.split_once('/')?;
    let mut bytes = vec![b'/'];
    let mut rest = path.bytes();
    while let Some(byte) = rest.next() {
        bytes.push(match byte {
            b'%' => {
                let mut digit = || char::from(rest.next()?).to_digit(16);
                (digit()? * 16 + digit()?) as u8
            }
            byte => byte,
        });
    }
    String::from_utf8(bytes).ok().map(PathBuf::from)
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    /// 名前で種類が決まる、1 つのフォルダ `/w` と、ホーム `/h`。
    #[derive(Clone, Default)]
    struct Fake(Arc<Mutex<Vec<String>>>);

    impl Fake {
        fn did(&self, what: String) -> Result<(), String> {
            self.0.lock().unwrap().push(what);
            Ok(())
        }
    }

    impl System for Fake {
        fn kind(&self, path: &Path) -> Option<Kind> {
            match path.to_str()? {
                "/w/src" => Some(Kind::Folder),
                "/w/src/a.rs" | "/w/a.svelte" | "/h/メモ 1.md" => Some(Kind::File),
                "/w/run.sh" => Some(Kind::Script),
                "/w/X.app" => Some(Kind::Program),
                _ => None,
            }
        }
        fn exists(&self, path: &Path) -> bool {
            self.kind(path).is_some()
        }
        fn open(&self, what: &str) -> Result<(), String> {
            // 開くアプリが決まっていない種類
            if what.ends_with(".svelte") {
                return Err("no application".into());
            }
            self.did(format!("open {what}"))
        }
        fn edit(&self, path: &Path) -> Result<(), String> {
            self.did(format!("edit {}", path.display()))
        }
        fn reveal(&self, path: &Path) -> Result<(), String> {
            self.did(format!("reveal {}", path.display()))
        }
    }

    #[test]
    fn what_could_run_is_shown_instead_of_opened() {
        let system = Fake::default();
        let links = Links::new(Box::new(system.clone()), "/h".into());
        for link in ["src", "src/a.rs", "/w/src/a.rs", "run.sh", "X.app", "~/メモ 1.md", "HTTPS://a.example/?q=1"] {
            links.open(&["/w".into()], link, |_| false).unwrap();
        }
        links.open(&["/w".into()], "file://mac.local/h/%E3%83%A1%E3%83%A2%201.md", |_| false).unwrap();
        links.open(&["/w".into()], "a.svelte", |_| false).unwrap();
        assert_eq!(
            *system.0.lock().unwrap(),
            [
                "open /w/src",
                "open /w/src/a.rs",
                "open /w/src/a.rs",
                "edit /w/run.sh",
                "reveal /w/X.app",
                "open /h/メモ 1.md",
                "open HTTPS://a.example/?q=1",
                "open /h/メモ 1.md",
                "edit /w/a.svelte",
            ]
        );
    }

    #[test]
    fn only_pages_and_mails_open_by_url() {
        let system = Fake::default();
        let links = Links::new(Box::new(system.clone()), "/h".into());
        for url in ["https://a.example/?q=1", "MAILTO:a@example.com"] {
            assert_eq!(links.open_url(url), Ok(()));
        }
        for url in ["file:///w/X.app", "javascript:1", "x-apple:1", "/w/src", "http://a\n"] {
            assert_eq!(links.open_url(url), Err(OpenError::Unknown), "{url}");
        }
        assert_eq!(*system.0.lock().unwrap(), ["open https://a.example/?q=1", "open MAILTO:a@example.com"]);
    }

    #[test]
    fn only_files_that_can_be_read_go_to_the_chosen_application() {
        let system = Fake::default();
        let links = Links::new(Box::new(system.clone()), "/h".into());
        let asked = Mutex::new(vec![]);
        for link in ["src/a.rs", "run.sh", "~/メモ 1.md", "src", "X.app", "https://a.example"] {
            let chosen = |path: &Path| {
                asked.lock().unwrap().push(path.display().to_string());
                true
            };
            links.open(&["/w".into()], link, chosen).unwrap();
        }
        assert_eq!(*asked.lock().unwrap(), ["/w/src/a.rs", "/w/run.sh", "/h/メモ 1.md"]);
        assert_eq!(*system.0.lock().unwrap(), ["open /w/src", "reveal /w/X.app", "open https://a.example"]);
    }

    #[test]
    fn a_known_place_opens_in_the_same_way() {
        let system = Fake::default();
        let links = Links::new(Box::new(system.clone()), "/h".into());
        for path in ["/w/src", "/w/a.svelte", "/w/run.sh", "/w/X.app"] {
            assert_eq!(links.open_path(path.as_ref()), Ok(()));
        }
        assert_eq!(links.open_path("/w/none".as_ref()), Err(OpenError::Unknown));
        assert_eq!(*system.0.lock().unwrap(), ["open /w/src", "edit /w/a.svelte", "edit /w/run.sh", "reveal /w/X.app"]);
    }

    #[test]
    fn other_schemes_and_missing_files_are_refused() {
        let system = Fake::default();
        let links = Links::new(Box::new(system.clone()), "/h".into());
        for link in
            ["javascript:1", "x-app://a", "ssh://a", "file:///w/none", "file:///%zz", "none.rs", "http://a\u{1b}b"]
        {
            assert_eq!(links.open(&["/w".into()], link, |_| true), Err(OpenError::Unknown), "{link}");
        }
        assert_eq!(*system.0.lock().unwrap(), Vec::<String>::new());
        assert_eq!(links.find(&["/w".into()], "src/a.rs"), Some("/w/src/a.rs".into()));
        assert_eq!(links.find(&["/w".into()], "none.rs"), None);
        // 初めのフォルダにあれば、そちら
        assert_eq!(links.find(&["/w/src".into(), "/w".into()], "a.rs"), Some("/w/src/a.rs".into()));
        assert_eq!(links.find(&["/w/src".into(), "/w".into()], "run.sh"), Some("/w/run.sh".into()));
    }
}
