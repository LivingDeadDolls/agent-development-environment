//! プロジェクトのフォルダを、取ってくる・新しく作る・探す。

use std::{
    path::{Path, PathBuf},
    process::Command,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use adapter_git_worktree::{CloneError, clone, init, is_managed, name_of, repositories, slug};
use kernel::{Arg, Message, TaskId};
use task::{Board, Launch, Project, ProjectId, Task};

use crate::{Core, errors::task_error, events::By, phrases};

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

/// 今日の日付（`2031-01-03`）。
fn today() -> String {
    let said = Command::new("/bin/date").arg("+%F").output();
    said.map(|said| String::from_utf8_lossy(&said.stdout).trim().to_owned()).unwrap_or_default()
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

    /// プロジェクトのフォルダを付け替え、変えた後の一覧を返す。プロジェクトごとの設定も移す。
    pub fn relocate_project(&self, project: ProjectId, folder: &str) -> Result<Board, Message> {
        if !(Path::new(folder).is_absolute() && Path::new(folder).is_dir()) {
            return Err(phrases::error_folder_missing(Arg::Text(folder.into())));
        }
        let _turn = self.changing.lock().unwrap_or_else(PoisonError::into_inner);
        // 設定を読めないなら、付け替える前に知らせる
        let mut config = self.config_now()?;
        let before = self.project_path(project)?;
        let board = self.tasks()?.relocate_project(project, folder).map_err(task_error)?;
        if let Some(own) = config.projects.remove(&before) {
            config.projects.insert(self.project_path(project)?, own);
            self.save_config(config)?;
        }
        Ok(board)
    }

    /// プロジェクトを選ばずに始めたものを並べる所。アプリのデータの隣（ほかのアプリやデスクトップを散らかさない）。
    fn scratch_place(&self) -> PathBuf {
        self.plugin_folders[1].with_file_name("scratch")
    }

    pub(crate) fn is_scratch(&self, project: ProjectId) -> Result<bool, Message> {
        Ok(Path::new(&self.project_path(project)?) == self.scratch_place())
    }

    /// プロジェクトを選ばずに始めたものを並べるプロジェクトと、そのフォルダ。無ければ作る。
    fn scratch(&self) -> Result<(ProjectId, PathBuf), Message> {
        let place = self.scratch_place();
        let path = place.display().to_string();
        std::fs::create_dir_all(&place).map_err(|_| phrases::error_folder_make(Arg::Text(path.clone())))?;
        let known = self.board()?.projects.into_iter().find(|project| project.path == path);
        let project = match known {
            Some(project) => project.id,
            None => {
                let new = self.add_project(&path)?.id;
                self.rename_project(new, &self.text(&phrases::project_scratch()))?;
                new
            }
        };
        Ok((project, place))
    }

    /// プロジェクトを選ばずに、`<日付>-<名前>` という空のフォルダで始めるタスクを足す。続けて、別のスレッドで `make_task` を呼ぶ。
    pub fn new_scratch_task(&self, title: &str, launch: Option<Launch>) -> Result<Task, Message> {
        if let Some(launch) = &launch {
            self.check_launch(launch)?;
        }
        let (project, place) = self.scratch()?;
        let named = title.trim().is_empty().then(|| launch.as_ref().map(|launch| launch.prompt.as_str())).flatten();
        let name = format!("{}-{}", today(), slug(named.unwrap_or(title).lines().next().unwrap_or_default()));
        let names = std::iter::once(name.clone()).chain((2..).map(|n| format!("{name}-{n}")));
        let folder = names.map(|name| place.join(name)).find(|folder| !folder.exists()).unwrap_or_default();
        let shown = folder.display().to_string();
        std::fs::create_dir(&folder).map_err(|_| phrases::error_folder_make(Arg::Text(shown.clone())))?;
        let tasks = self.tasks()?;
        let added = self.add_titled(title, launch, |title, launch| tasks.add_task_at(project, title, shown, launch));
        let task = added.inspect_err(|_| drop(std::fs::remove_dir(&folder)))?;
        drop(self.route_added(task.id, &By::default()));
        Ok(task)
    }

    /// プロジェクトを選ばずに始めたタスクのフォルダを、プロジェクトにする。
    pub fn promote_task(&self, task: TaskId) -> Result<Project, Message> {
        self.tasks()?.promote(task).map_err(task_error)
    }

    /// `folder` の中にあるリポジトリ。`folder` 自身を、リポジトリで管理していれば、探さない。
    pub fn find_repositories(&self, folder: &Path) -> Vec<String> {
        let found = if is_managed(folder) { vec![] } else { repositories(folder) };
        found.into_iter().map(|found| found.display().to_string()).collect()
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    #[test]
    fn work_can_start_without_a_project_and_become_one_later() {
        let data = tempfile::tempdir().unwrap();
        let core = Core::open(data.path(), "/no/such/program".into(), "".into());
        let run = |id: &str, args: Value| core.run(id, args).map_err(|e| e.key);
        let [a, b] = [(); 2].map(|()| run("task.add", json!({ "title": "try it", "scratch": true })).unwrap());
        let folders = || core.board().unwrap().tasks.into_iter().map(|task| task.folder).collect::<Vec<_>>();
        let place =
            |name: &str| Some(data.path().join("scratch").join(format!("{}-{name}", today())).display().to_string());
        assert_eq!(folders(), [place("try-it"), place("try-it-2")]);
        run("task.promote", json!({ "task": a })).unwrap();
        assert_eq!(folders(), [None, place("try-it-2")]);
        let paths: Vec<_> = core.board().unwrap().projects.into_iter().map(|p| Some(p.path)).collect();
        assert_eq!(paths, [Some(data.path().join("scratch").display().to_string()), place("try-it")]);
        assert_eq!(run("task.promote", json!({ "task": a })), Err("error-task-not-scratch".into()));
        let both = run("task.add", json!({ "title": "x", "scratch": true, "worktree": true }));
        assert_eq!(both, Err("error-command-arguments".into()));
        // 並べているプロジェクトに足しても、1 つずつフォルダができる
        let scratch = core.board().unwrap().projects[0].id;
        assert_eq!(core.can_have_worktrees(scratch), Ok(false));
        let c = run("task.add", json!({ "title": "c", "project": scratch })).unwrap();
        assert_eq!(core.board().unwrap().tasks.last().unwrap().folder, place("c"));
        // 消しても、フォルダは残る
        for task in [b, c] {
            run("task.remove", json!({ "task": task })).unwrap();
        }
        assert!(std::path::Path::new(&place("try-it-2").unwrap()).is_dir());
    }

    #[test]
    fn a_moved_folder_keeps_the_settings_of_its_project() {
        let data = tempfile::tempdir().unwrap();
        let core = Core::open(data.path(), "/no/such/program".into(), "".into());
        let run = |id: &str, args: Value| core.run(id, args).map_err(|e| e.key);
        let place = data.path().canonicalize().unwrap();
        std::fs::create_dir(place.join("old")).unwrap();
        let project = run("project.add", json!({ "folder": place.join("old") })).unwrap();
        run("config.set", json!({ "key": "worktree.base", "value": "dev", "project": project })).unwrap();
        std::fs::rename(place.join("old"), place.join("new")).unwrap();
        let to = |name: &str| json!({ "project": project, "folder": place.join(name) });
        assert_eq!(run("project.relocate", to("old")), Err("error-folder-missing".into()));
        run("project.relocate", to("new")).unwrap();
        let path = place.join("new").display().to_string();
        assert_eq!(core.board().unwrap().projects[0].path, path);
        assert_eq!(core.load_config().config.worktree_in(&path).base, "dev");
    }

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
