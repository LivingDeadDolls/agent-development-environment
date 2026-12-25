//! 作業フォルダの中のファイルを、そのままの形で画面に見せる（`work://<タスク>/<パス>`。配るのは apps/desktop の work.rs）。

use std::{
    fs,
    path::{Component, Path, PathBuf},
    sync::PoisonError,
};

use adapter_files::part;
use files::{FileError, mime, range};
use kernel::{Message, TaskId};
use serde::Serialize;

use crate::{
    Core,
    contents::Content,
    documents::files_in,
    errors::{file_error, open_error},
    phrases,
};

/// `work://` の、タスクの番号の代わりに書く名前。作り直した文書の置き場所
const CONVERTED: &str = "converted";
/// 一度に渡す量。動画は、見る所だけを少しずつ頼んでくる
const CHUNK: u64 = 4 << 20;
/// 範囲を書かずに頼まれたとき（画像や PDF）は、全部を渡す。これより大きいものは渡さない
const WHOLE: u64 = 256 << 20;

/// ファイルの一部。
#[derive(Debug, PartialEq, Eq)]
pub struct Part {
    pub bytes: Vec<u8>,
    /// 何バイト目からか。全部なら None
    pub from: Option<u64>,
    /// ファイル全部の大きさ
    pub size: u64,
    pub mime: &'static str,
    /// 外の読み込みを許した
    pub online: bool,
}

/// 画面で見せられる形に作り直した文書。
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Converted {
    pub url: String,
    /// 中に動くものの無い種類（PDF など）
    pub plain: bool,
}

impl Core {
    /// `host` はタスクの番号。`path` は URL のパス（`/` で始まる。外のファイルなら `//` で始まる）。`asked` は `Range` の中身。
    /// 見せてよいのは、作業フォルダの中のものと、そのタスクで開いているものだけ。無いか、見せられなければ None。
    pub fn view_part(&self, host: &str, path: &str, asked: Option<&str>) -> Option<Part> {
        let path = path.strip_prefix('/')?;
        let content = if host == CONVERTED {
            let within = Path::new(path).components().all(|part| matches!(part, Component::Normal(_)));
            within.then(|| Content::File(self.previews.join(path)))?
        } else {
            self.view_content(TaskId(host.parse().ok()?), path).ok()?
        };
        let size = match &content {
            Content::File(file) => file.metadata().ok().filter(|info| info.is_file())?.len(),
            Content::Inside(bytes) => bytes.len() as u64,
        };
        let (from, start, end) = match asked.and_then(|asked| range(asked, size)) {
            Some((from, to)) => (Some(from), from, to.min(from + CHUNK)),
            None if size > WHOLE => return None,
            None => (None, 0, size),
        };
        let bytes = match content {
            Content::File(file) => {
                part(&file, start, end).map_err(|e| log::warn!("could not read {path}: {e}")).ok()?
            }
            Content::Inside(bytes) => bytes[start as usize..end as usize].to_vec(),
        };
        let online = host.parse().is_ok_and(|task| self.is_online(TaskId(task), path));
        Some(Part { bytes, from, size, mime: mime(path), online })
    }

    fn is_online(&self, task: TaskId, path: &str) -> bool {
        self.online.lock().unwrap_or_else(PoisonError::into_inner).contains(&(task, path.into()))
    }

    /// HTML のページに、外（CDN など）の読み込みを許す。アプリを終えるまで。`allow` でなければ、聞くだけ。許しているかを返す。
    pub fn page_online(&self, task: TaskId, path: &str, allow: bool) -> bool {
        if allow {
            self.online.lock().unwrap_or_else(PoisonError::into_inner).insert((task, path.into()));
        }
        self.is_online(task, path)
    }

    /// 見せてよいファイルの、絶対パス。
    pub(crate) fn viewable(&self, task: TaskId, path: &str) -> Result<PathBuf, Message> {
        let root = self.work_folder(task)?;
        // エージェントは、中のものも絶対パスで書く
        let path = Path::new(path).strip_prefix(&root).ok().and_then(Path::to_str).unwrap_or(path);
        let within = self.files.target(&root, path);
        // 外のファイルと、外を指すリンクは、利用者が開いたものだけ
        let open = |_| {
            let open = files_in(&self.layout(task)?).iter().any(|(_, file)| file.path == path);
            open.then(|| root.join(Path::new(path))).ok_or_else(|| file_error(FileError::Outside(path.into())))
        };
        within.or_else(open)
    }

    /// 中身の全部。フォントや、ZIP の中のもののように、画面が自分で読むもの。
    pub fn view_bytes(&self, task: TaskId, path: &str) -> Result<Vec<u8>, Message> {
        let failed = |e| file_error(FileError::new(path, &e));
        let file = match self.view_content(task, path)? {
            Content::File(file) => file,
            Content::Inside(bytes) => return Ok(bytes),
        };
        let size = file.metadata().map_err(failed)?.len();
        if size > WHOLE {
            return Err(phrases::error_view_large());
        }
        part(&file, 0, size).map_err(failed)
    }

    /// Word や Excel などの文書を、HTML か PDF に作り直す。
    pub fn convert_file(&self, task: TaskId, path: &str) -> Result<Converted, Message> {
        let file = self.viewable(task, path)?;
        // 前に作ったものは、もう見ていない。残すと、文書の中身が溜まる
        let mut kept = self.converted.lock().unwrap_or_else(PoisonError::into_inner);
        if kept.is_empty() {
            let _ = fs::remove_dir_all(&self.previews);
        }
        let turn = kept.last().map_or(1, |last| last + 1);
        let folder = self.previews.join(turn.to_string());
        kept.push(turn);
        if kept.len() > 20 {
            let _ = fs::remove_dir_all(self.previews.join(kept.remove(0).to_string()));
        }
        // 作るのには時間がかかる。ほかの文書を待たせない
        drop(kept);
        let failed = |detail: String| {
            log::warn!("could not convert {path}: {detail}");
            phrases::error_view_convert()
        };
        fs::create_dir_all(&folder).map_err(|e| failed(e.to_string()))?;
        let made = adapter_macos::preview(&file, &folder).map_err(failed)?;
        let at = made.strip_prefix(&self.previews).unwrap_or(&made).to_string_lossy().into_owned();
        let plain = made.extension().is_some_and(|kind| kind != "html");
        Ok(Converted { url: format!("work://{CONVERTED}/{}", encoded(&at)), plain })
    }

    /// 外のページを、既定のブラウザーで開く。
    pub fn open_url(&self, url: &str) -> Result<(), Message> {
        self.links.open_url(url).map_err(open_error)
    }

    /// 画像を、クリップボードに入れられる形で読む。
    pub fn image_file(&self, task: TaskId, path: &str) -> Result<PathBuf, Message> {
        self.viewable(task, path)
    }
}

/// URL のパスに使えない文字を逃がす。
fn encoded(path: &str) -> String {
    let plain = |byte: u8| byte.is_ascii_alphanumeric() || b"/-_.~".contains(&byte);
    path.bytes().map(|b| if plain(b) { char::from(b).to_string() } else { format!("%{b:02X}") }).collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use std::os::unix::fs::symlink;

    use super::*;
    use crate::Place;

    /// 空の作業フォルダと、そのタスク。
    pub(crate) fn opened() -> (tempfile::TempDir, Core, TaskId, PathBuf) {
        let data = tempfile::tempdir().unwrap();
        let work = data.path().canonicalize().unwrap().join("work");
        fs::create_dir(&work).unwrap();
        let core = Core::open(data.path(), "/no/such/program".into(), "".into());
        let project = core.add_project(work.to_str().unwrap()).unwrap();
        let task = core.add_task(project.id, "a", None).unwrap().task.id;
        (data, core, task, work)
    }

    #[test]
    fn only_files_of_the_task_and_open_ones_can_be_viewed() {
        let (_data, core, task, work) = opened();
        fs::create_dir(work.join("src")).unwrap();
        let outside = work.with_file_name("secret.png");
        fs::write(&outside, "secret").unwrap();
        fs::write(work.join("src/a.png"), "0123456789").unwrap();
        symlink(&outside, work.join("link.png")).unwrap();
        let host = task.0.to_string();
        let view = |path: &str, asked: Option<&str>| {
            let Part { bytes, from, size, mime, .. } = core.view_part(&host, path, asked)?;
            Some((String::from_utf8(bytes).unwrap(), from, size, mime))
        };
        assert_eq!(view("/src/a.png", None), Some(("0123456789".into(), None, 10, "image/png")));
        assert_eq!(view("/src/a.png", Some("bytes=2-4")), Some(("234".into(), Some(2), 10, "image/png")));
        assert_eq!(view("/src/a.png", Some("bytes=99-")), Some((String::new(), Some(10), 10, "image/png")));
        let absolute = format!("/{}", outside.display());
        let own = format!("/{}", work.join("src/a.png").display());
        assert_eq!(view(&own, None).unwrap().0, "0123456789", "中のものは、絶対パスでも見せる");
        for path in
            ["/none", "/../secret.png", "/src/../../secret.png", "/link.png", &absolute, "src/a.png", "/src", "/"]
        {
            assert_eq!(view(path, None), None, "{path}");
        }
        for (host, path) in [("99", "/src/a.png"), ("x", "/src/a.png"), (CONVERTED, "/../secret.png")] {
            assert_eq!(core.view_part(host, path, None), None, "{host}{path}");
        }
        // 利用者が開いたものは、外にあっても見せる
        for path in ["link.png", outside.to_str().unwrap()] {
            core.show_file(task, path, Place::default(), false, true).unwrap();
        }
        assert_eq!(view("/link.png", None).unwrap().0, "secret");
        assert_eq!(view(&absolute, None).unwrap().0, "secret");
        assert_eq!(core.view_bytes(task, "src/a.png").unwrap().len(), 10);
        assert_eq!(core.view_bytes(task, "../secret.png").unwrap_err().key, "error-file-outside");
    }

    #[test]
    fn a_document_becomes_a_page() {
        let (_data, core, task, work) = opened();
        fs::write(work.join("表 1.csv"), "名前,数\nりんご,3\n").unwrap();
        fs::write(work.join("empty.docx"), "").unwrap();
        let Converted { url, plain } = core.convert_file(task, "表 1.csv").unwrap();
        assert!(!plain && url.starts_with("work://converted/1/%E8"), "{url}");
        assert_eq!(core.convert_file(task, "empty.docx").unwrap_err().key, "error-view-convert");
    }
}
