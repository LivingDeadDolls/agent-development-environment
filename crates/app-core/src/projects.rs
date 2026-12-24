//! プロジェクトのフォルダを、取ってくる・新しく作る・探す。

use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use adapter_git_worktree::{CloneError, clone, init, name_of, repositories};
use kernel::{Arg, Message};
use task::Project;

use crate::{Core, phrases};

/// 裏で進めているクローンの、番号（頼んだ側が決める）と、やめさせるときに立てる印。
#[derive(Default)]
pub(crate) struct Cloning(Mutex<Vec<(u32, Arc<AtomicBool>)>>);

impl Cloning {
    fn lock(&self) -> MutexGuard<'_, Vec<(u32, Arc<AtomicBool>)>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `only` が無ければ、全部をやめさせて、片付くまで少し待つ。
    pub fn stop(&self, only: Option<u32>) {
        let all = self.lock();
        let mine = all.iter().filter(|(id, _)| only.is_none_or(|only| only == *id));
        mine.for_each(|(_, stop)| stop.store(true, Ordering::Relaxed));
        drop(all);
        let start = Instant::now();
        while only.is_none() && !self.lock().is_empty() && start.elapsed() < Duration::from_secs(8) {
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

/// `parent`（`~` で始まってもよい）の中の、`name` という名前の、まだ無いフォルダ。
fn inside(parent: &Path, name: &str) -> Result<PathBuf, Message> {
    let home = || std::env::home_dir().unwrap_or_default();
    let parent = parent.strip_prefix("~").map_or_else(|_| parent.to_path_buf(), |rest| home().join(rest));
    // 打ち間違えた所に、新しく作らない
    if !(parent.is_absolute() && parent.is_dir()) {
        return Err(phrases::error_folder_missing(Arg::Text(parent.display().to_string())));
    }
    if name.is_empty() || name.contains('/') || [".", ".."].contains(&name) {
        return Err(phrases::error_folder_name(Arg::Text(name.into())));
    }
    let folder = parent.join(name);
    if folder.symlink_metadata().is_ok() { Err(exists(&folder)) } else { Ok(folder) }
}

fn exists(folder: &Path) -> Message {
    phrases::error_folder_exists(Arg::Text(folder.display().to_string()))
}

fn clone_error(e: CloneError, folder: &Path) -> Message {
    match e {
        CloneError::Stopped => phrases::error_clone_stopped(),
        CloneError::Exists => exists(folder),
        CloneError::Refused => phrases::error_clone_refused(),
        CloneError::Unreachable => phrases::error_clone_unreachable(),
        CloneError::Failed(detail) => {
            log::error!("could not clone: {detail}");
            phrases::error_clone_failed()
        }
    }
}

impl Core {
    /// 新しいプロジェクトを置く所の、初めの候補。最後に足したプロジェクトの隣で、まだ無ければホーム。
    pub fn usual_place(&self) -> Result<String, Message> {
        let last = self.board()?.projects.into_iter().max_by_key(|project| project.id.0);
        let beside = last.and_then(|project| Path::new(&project.path).parent().map(Path::to_path_buf));
        let place = beside.filter(|place| place.is_dir()).or_else(std::env::home_dir).unwrap_or_default();
        Ok(place.display().to_string())
    }

    /// `url` のリポジトリを `parent` の中に取ってくるときの、フォルダ。`name` が空なら、リポジトリの名前にする。
    pub fn clone_target(&self, url: &str, parent: &Path, name: &str) -> Result<String, Message> {
        // 一覧を開けないなら、取ってくる前に知らせる
        self.board()?;
        let name = Some(name.trim()).filter(|name| !name.is_empty()).or_else(|| name_of(url));
        Ok(inside(parent, name.ok_or_else(phrases::error_clone_address)?)?.display().to_string())
    }

    /// `url` のリポジトリを `folder` に取ってきて、一覧に足す。`tell` には、済んだ割合（%）が渡る。
    /// 長くかかるので、別のスレッドで呼ぶ。`id` は、`cancel_clone` でやめるときの番号。
    pub fn clone_project(&self, id: u32, url: &str, folder: &str, tell: impl Fn(u8)) -> Result<Project, Message> {
        let stop = Arc::<AtomicBool>::default();
        self.cloning.lock().push((id, stop.clone()));
        let done = clone(url, Path::new(folder), &stop, tell);
        self.cloning.lock().retain(|(_, one)| !Arc::ptr_eq(one, &stop));
        done.map_err(|e| clone_error(e, Path::new(folder)))?;
        self.add_project(folder)
    }

    pub fn cancel_clone(&self, id: u32) {
        self.cloning.stop(Some(id));
    }

    /// `parent` の中に新しいフォルダを作り、一覧に足す。`repository` なら、git のリポジトリにする。
    pub fn create_project(&self, parent: &Path, name: &str, repository: bool) -> Result<Project, Message> {
        self.board()?;
        let folder = inside(parent, name.trim())?;
        let failed = |detail: String| {
            log::error!("could not make a project: {detail}");
            phrases::error_folder_make(Arg::Text(folder.display().to_string()))
        };
        std::fs::create_dir(&folder).map_err(|e| failed(e.to_string()))?;
        if repository && let Err(detail) = init(&folder) {
            // 上で作ったばかりのもの。中に何かできていれば、消えずに残る
            let _ = std::fs::remove_dir(&folder);
            return Err(failed(detail));
        }
        self.add_project(&folder.display().to_string())
    }

    /// `folder` の中にあるリポジトリ。`folder` がリポジトリの中なら、探さない。
    pub fn find_repositories(&self, folder: &Path) -> Vec<String> {
        let own = folder.ancestors().any(|folder| folder.join(".git").exists());
        let found = if own { vec![] } else { repositories(folder) };
        found.into_iter().map(|found| found.display().to_string()).collect()
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    #[test]
    fn a_project_is_made_from_nothing_or_from_somewhere_else() {
        let data = tempfile::tempdir().unwrap();
        let core = Core::open(data.path(), "/no/such/program".into(), "".into());
        let place = data.path().canonicalize().unwrap().join("work");
        std::fs::create_dir(&place).unwrap();
        let run = |id: &str, args: Value| core.run(id, args).map_err(|e| e.key);
        let paths = || core.board().unwrap().projects.into_iter().map(|p| p.path).collect::<Vec<_>>();
        let made = run("project.new", json!({ "name": " web ", "folder": place })).unwrap();
        assert!(place.join("web/.git").is_dir());
        run("project.new", json!({ "name": "メモ", "folder": place, "plain": true })).unwrap();
        assert!(place.join("メモ").is_dir() && !place.join("メモ/.git").exists());
        assert_eq!(core.usual_place(), Ok(place.display().to_string()), "最後に足したものの隣");
        let from = place.join("web").display().to_string();
        let copied = run("project.clone", json!({ "url": from, "folder": place, "name": "copy" })).unwrap();
        assert_ne!(copied, made);
        assert_eq!(paths(), ["web", "メモ", "copy"].map(|name| place.join(name).display().to_string()));
        let found = run("project.find", json!({ "folder": place })).unwrap();
        assert_eq!(found, json!([{ "folder": place.join("copy") }, { "folder": place.join("web") }]));
        for (id, args, expected) in [
            ("project.new", json!({ "name": "web", "folder": place }), "error-folder-exists"),
            ("project.new", json!({ "name": "a/b", "folder": place }), "error-folder-name"),
            ("project.new", json!({ "name": " ", "folder": place }), "error-folder-name"),
            ("project.new", json!({ "name": "x", "folder": place.join("typo") }), "error-folder-missing"),
            ("project.new", json!({ "name": "x", "folder": "typo" }), "error-folder-missing"),
            // 名前を書かなければ、リポジトリの名前
            ("project.clone", json!({ "url": from, "folder": place }), "error-folder-exists"),
            ("project.clone", json!({ "url": " ", "folder": place }), "error-clone-address"),
            ("project.clone", json!({ "url": "/no/such/x", "folder": place }), "error-clone-refused"),
        ] {
            assert_eq!(run(id, args.clone()), Err(expected.into()), "{args}");
        }
        assert_eq!((paths().len(), place.join("x").exists()), (3, false));
    }
}
