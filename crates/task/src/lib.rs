//! プロジェクトとタスクの一覧。

mod making;
mod model;
mod repository;
mod worktree;

pub use making::{Finished, Launch, Maker, Making, Place, Plan, Step};
pub use model::{Board, Project, ProjectId, Shelf, Task, TaskChange};
pub use repository::{ProjectImages, TaskRepository};
pub use worktree::{Base, Branch, Known, Listed, Made, Rules, WorktreeError, Worktrees};

use std::path::Path;

use kernel::{Event, StoreError, TaskId};
use making::Jobs;

/// 最初の指示から付ける、タスクの名前の長さ（文字）。
const TITLE: usize = 60;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TaskError {
    BlankTitle,
    UnknownTask,
    UnknownProject(ProjectId),
    /// 一覧に出せない画像
    UnusableImage(String),
    /// メモが長すぎる
    LongNote,
    /// 自分か、自分の下のものか、別のプロジェクトのタスクの下には入れられない
    WrongParent,
    /// 作業する所を、まだ用意している
    Making,
    /// もう worktree（中のフォルダ）で作業している
    Housed(String),
    /// もうプロジェクトになっているフォルダ
    KnownProject(String),
    /// プロジェクトを選ばずに始めたタスクではない
    NotLoose,
    Worktree(WorktreeError),
    Store(StoreError),
}

impl From<StoreError> for TaskError {
    fn from(e: StoreError) -> Self {
        Self::Store(e)
    }
}

impl From<WorktreeError> for TaskError {
    fn from(e: WorktreeError) -> Self {
        Self::Worktree(e)
    }
}

/// メモの文字数の上限。一覧と一緒に、いつも読み書きするため。
const NOTE: usize = 4000;

pub struct Tasks {
    repository: Box<dyn TaskRepository>,
    images: Box<dyn ProjectImages>,
    worktrees: Box<dyn Worktrees>,
    jobs: Jobs,
}

impl Tasks {
    pub fn new(
        repository: Box<dyn TaskRepository>,
        images: Box<dyn ProjectImages>,
        worktrees: Box<dyn Worktrees>,
    ) -> Self {
        Self { repository, images, worktrees, jobs: Jobs::default() }
    }

    pub fn board(&self) -> Result<Board, TaskError> {
        let mut board = self.repository.load()?;
        self.jobs.show(&mut board.tasks);
        Ok(board)
    }

    /// フォルダを一覧に足す。もうあるフォルダなら、そのプロジェクトを返す。
    pub fn add_project(&self, path: &str) -> Result<Project, TaskError> {
        let project = self.repository.add_project(plain(path))?;
        self.project(project)?.ok_or(TaskError::UnknownProject(project))
    }

    /// 表示名を変え、変えた後の一覧を返す。空なら、フォルダの名前に戻す。
    pub fn rename_project(&self, project: ProjectId, name: &str) -> Result<Board, TaskError> {
        let name = Some(name.trim()).filter(|name| !name.is_empty());
        let found = self.repository.rename_project(project, name)?;
        if found { self.board() } else { Err(TaskError::UnknownProject(project)) }
    }

    /// 一覧に出す画像（絶対パス）を決め、変えた後の一覧を返す。空なら、自動で探すものに戻す。
    pub fn set_project_icon(&self, project: ProjectId, image: &str) -> Result<Board, TaskError> {
        let image = Some(image).filter(|image| !image.is_empty());
        if let Some(image) = image.filter(|image| self.images.read(Path::new(image)).is_none()) {
            return Err(TaskError::UnusableImage(image.into()));
        }
        let found = self.repository.set_project_icon(project, image)?;
        if found { self.board() } else { Err(TaskError::UnknownProject(project)) }
    }

    /// プロジェクトのフォルダを付け替え（動かしたか、名前を変えたとき）、変えた後の一覧を返す。
    pub fn relocate_project(&self, project: ProjectId, path: &str) -> Result<Board, TaskError> {
        let before = self.path(project)?;
        let path = plain(path);
        if !self.repository.set_project_path(project, path)? {
            return Err(TaskError::KnownProject(path.into()));
        }
        // 中の画像を一覧に出していたら、新しい所の、同じもの
        let icon = self.project(project)?.and_then(|project| project.icon);
        if let Some(inside) = icon.as_ref().and_then(|icon| Path::new(icon).strip_prefix(&before).ok()) {
            self.repository.set_project_icon(project, Some(&Path::new(path).join(inside).to_string_lossy()))?;
        }
        // 一緒に動いた worktree は、新しい所で作業する
        let inside = self.board()?.tasks.into_iter().filter(|task| task.project == project && task.folder.is_some());
        let inside: Vec<_> = inside.collect();
        let folders: Vec<_> = inside.iter().filter_map(|task| task.folder.clone()).collect();
        let moved = self.worktrees.mend(Path::new(&before), Path::new(path), &folders);
        for (Task { id, making, .. }, new) in inside.into_iter().zip(moved) {
            if let Some(new) = new {
                self.settle(id, Some(&new), &making.map(|making| making.plan).unwrap_or_default())?;
            }
        }
        self.board()
    }

    /// プロジェクトを並べ替え、変えた後の一覧を返す。`index` は、自分を除いた並びでの場所。
    pub fn move_project(&self, project: ProjectId, index: usize) -> Result<Board, TaskError> {
        let mut order: Vec<_> = self.repository.load()?.projects.into_iter().map(|p| p.id).collect();
        if let Some(from) = order.iter().position(|p| *p == project) {
            order.remove(from);
            order.insert(index.min(order.len()), project);
            self.repository.order_projects(&order)?;
        }
        self.board()
    }

    /// 一覧に出す画像の URL。選んだものが使えなければ、フォルダの中から探す。ファイルを読むので、時間がかかることがある。
    pub fn project_image(&self, project: ProjectId) -> Result<Option<String>, TaskError> {
        Ok(self.project(project)?.and_then(|Project { path, icon, .. }| {
            let chosen = icon.and_then(|icon| self.images.read(Path::new(&icon)));
            chosen.or_else(|| self.images.find(Path::new(&path)))
        }))
    }

    /// タスクだけの作業フォルダ（worktree）を作れるプロジェクトか。
    pub fn can_have_worktrees(&self, project: ProjectId) -> Result<bool, TaskError> {
        Ok(self.worktrees.available(Path::new(&self.path(project)?)))
    }

    /// worktree の起点に選べるブランチ。
    pub fn branches(&self, project: ProjectId) -> Result<Vec<Known>, TaskError> {
        Ok(self.worktrees.branches(Path::new(&self.path(project)?))?)
    }

    /// 一覧に足す。`plan` があれば、それが済むまで使えない（続きは `make`）。名前が空なら、最初の指示の 1 行目から付ける。
    pub fn add_task(&self, project: ProjectId, title: &str, plan: Plan) -> Result<Task, TaskError> {
        let prompt = plan.launch.as_ref().map_or("", |launch| &launch.prompt);
        let first = prompt.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or_default();
        let first: String = first.chars().take(TITLE).collect();
        let title = named(title).or_else(|_| named(&first))?;
        self.worktrees.check_place(Path::new(&self.path(project)?), &plan.place)?;
        let plan = Some(plan).filter(|plan| !plan.is_done());
        let id = self.repository.add_task(project, title, plan.as_ref())?;
        Ok(Task { making: plan.map(Into::into), ..Task::new(id, project, title.into(), None) })
    }

    /// 今ある worktree の `folder` で作業するタスクを足す。
    pub fn add_task_in(
        &self,
        project: ProjectId,
        title: &str,
        folder: &str,
        launch: Option<Launch>,
    ) -> Result<Task, TaskError> {
        let folder = self.worktrees.adopt(Path::new(&self.path(project)?), Path::new(folder))?;
        self.add_task_at(project, title, folder, launch)
    }

    /// `folder` で作業するタスクを足す。
    pub fn add_task_at(
        &self,
        project: ProjectId,
        title: &str,
        folder: String,
        launch: Option<Launch>,
    ) -> Result<Task, TaskError> {
        let plan = Plan { place: Place::Project, launch };
        let task = self.add_task(project, title, plan.clone())?;
        self.settle(task.id, Some(&folder), &plan)?;
        Ok(Task { folder: Some(folder), ..task })
    }

    /// タスクのフォルダ（プロジェクトを選ばずに始めたもの）を、プロジェクトにする。タスクは、その中のものになる。
    pub fn promote(&self, task: TaskId) -> Result<Project, TaskError> {
        let (task, project) = self.find(task)?;
        let loose = task.folder.as_deref().filter(|_| self.worktree_of(&task, &project).is_none());
        let new = self.add_project(loose.ok_or(TaskError::NotLoose)?)?;
        self.repository.rehome_task(task.id, new.id)?;
        Ok(new)
    }

    /// タスクの worktree。プロジェクトのフォルダの中の、ただのフォルダ（プロジェクトを選ばずに始めたもの）なら None。
    fn worktree_of<'a>(&self, task: &'a Task, project: &str) -> Option<&'a Path> {
        let folder = Path::new(task.folder.as_deref()?);
        Some(folder).filter(|folder| !self.worktrees.is_plain(Path::new(project), folder))
    }

    /// 今ある worktree。
    pub fn worktrees(&self, project: ProjectId) -> Result<Vec<Listed>, TaskError> {
        Ok(self.worktrees.list(Path::new(&self.path(project)?))?)
    }

    /// タスクの worktree は、このアプリが作ったものか。worktree が無ければ None。
    pub fn made_worktree(&self, task: TaskId) -> Result<Option<bool>, TaskError> {
        let (task, project) = self.find(task)?;
        Ok(self.worktree_of(&task, &project).map(|folder| self.worktrees.made(Path::new(&project), folder)))
    }

    /// タスクの worktree を消すと失うものを、後で取り出せる所に移す。
    pub fn save_worktree(&self, task: TaskId) -> Result<(), TaskError> {
        let (task, project) = self.find(task)?;
        let Some(folder) = task.folder else { return Ok(()) };
        Ok(self.worktrees.save(Path::new(&project), Path::new(&folder))?)
    }

    /// `folder` は、worktree の一番上か（中のフォルダや、worktree ではないものなら false）。
    pub fn is_worktree(&self, project: ProjectId, folder: &str) -> Result<bool, TaskError> {
        Ok(self.worktrees.is_whole(Path::new(&self.path(project)?), Path::new(folder)))
    }

    /// どのタスクのものでもない worktree を消す。`save` なら、失うものを移してから。
    pub fn discard_worktree(&self, project: ProjectId, folder: &str, save: bool) -> Result<(), TaskError> {
        let (project, folder) = (self.path(project)?, Path::new(folder));
        if save {
            // 移した後で断られると、変更だけが消えたように見える
            self.worktrees.check(Path::new(&project), folder, true)?;
            self.worktrees.save(Path::new(&project), folder)?;
        }
        Ok(self.worktrees.remove(Path::new(&project), folder)?)
    }

    /// 付けた名前を返す（前後の空白は除く）。
    pub fn rename_task(&self, task: TaskId, title: &str) -> Result<String, TaskError> {
        let title = named(title)?;
        self.repository.rename_task(task, title)?.then(|| title.into()).ok_or(TaskError::UnknownTask)
    }

    /// ピン留めなどを変え、変えた後の一覧を返す。もう無いタスクは飛ばす。
    pub fn change_tasks(&self, tasks: &[TaskId], change: &TaskChange) -> Result<Board, TaskError> {
        if change.note.as_ref().is_some_and(|note| note.chars().count() > NOTE) {
            return Err(TaskError::LongNote);
        }
        if let Some(Some(parent)) = change.parent {
            let all = self.board()?.tasks;
            let of = |id| all.iter().find(|task| task.id == id);
            // 親をたどった先に自分がいると、どちらも一覧から消える
            let above: Vec<_> = std::iter::successors(of(parent), |task| of(task.parent?)).take(all.len()).collect();
            let fits = |task: &Task| {
                above.first().is_some_and(|p| p.project == task.project) && above.iter().all(|p| p.id != task.id)
            };
            if !tasks.iter().filter_map(|id| of(*id)).all(fits) {
                return Err(TaskError::WrongParent);
            }
        }
        self.repository.edit_tasks(&mut |all| {
            all.iter_mut().filter(|task| tasks.contains(&task.id)).for_each(|task| change.apply(task));
        })?;
        self.board()
    }

    /// それぞれのタスクの作業フォルダで、今選んでいるブランチ。無いものと、作業フォルダを用意している途中のものは飛ばす。
    pub fn task_branches(&self) -> Result<Vec<(TaskId, String)>, TaskError> {
        let Board { projects, tasks, .. } = self.board()?;
        let branch = |task: &Task| {
            let own = projects.iter().find(|project| project.id == task.project).map(|project| &project.path);
            self.worktrees.branch(Path::new(task.folder.as_ref().or(own)?))
        };
        let ready = tasks.iter().filter(|task| task.making.is_none());
        Ok(ready.filter_map(|task| Some((task.id, branch(task)?))).collect())
    }

    /// 空なら、グループから外す。変えた後の一覧を返す。
    /// 並びでは、入ったグループ（外したなら、前のグループ）の最後のもののすぐ後ろに置く。同じグループのものが離れていると、
    /// 1 つ目の所に集めて見せている並びと食い違い、見えているとおりには動かせない。
    pub fn group_project(&self, project: ProjectId, group: &str) -> Result<Board, TaskError> {
        let group = group.trim();
        let before = self.project(project)?.ok_or(TaskError::UnknownProject(project))?.group;
        self.repository.group_project(project, group)?;
        let near = if group.is_empty() { before.as_str() } else { group };
        let others = self.repository.load()?.projects.into_iter().filter(|other| other.id != project);
        match others.collect::<Vec<_>>().iter().rposition(|other| !near.is_empty() && other.group == near) {
            Some(last) => self.move_project(project, last + 1),
            None => self.board(),
        }
    }

    /// 決まりに沿って、自動で変える。`act` は、全部のタスクを受け取る。
    pub fn tidy(&self, mut act: impl FnMut(&mut Task)) -> Result<(), TaskError> {
        Ok(self.repository.edit_tasks(&mut |all| all.iter_mut().for_each(&mut act))?)
    }

    /// 並んでいる順のまま、`before` の前（無ければ、最後）に動かし、変えた後の一覧を返す。
    pub fn move_tasks(&self, tasks: &[TaskId], before: Option<TaskId>) -> Result<Board, TaskError> {
        self.repository.edit_tasks(&mut |all| {
            let moving: Vec<_> = all.extract_if(.., |task| tasks.contains(&task.id)).collect();
            let at = all.iter().position(|task| Some(task.id) == before).unwrap_or(all.len());
            all.splice(at..at, moving);
        })?;
        self.board()
    }

    /// 同じ段の中の `index` 番目（自分を除いて数える）に動かし、変えた後の一覧を返す。
    pub fn place_task(&self, task: TaskId, index: usize) -> Result<Board, TaskError> {
        let board = self.board()?;
        let own = board.tasks.iter().find(|one| one.id == task).ok_or(TaskError::UnknownTask)?;
        let rest: Vec<_> = board.tasks.iter().filter(|one| one.id != task).collect();
        let peers: Vec<_> = (0..rest.len()).filter(|&at| rest[at].beside(own)).collect();
        // 数が多すぎれば、段の最後のもののすぐ次
        match peers.get(index).copied().or(peers.last().map(|last| last + 1)) {
            Some(at) => self.move_tasks(&[task], rest.get(at).map(|next| next.id)),
            None => Ok(board),
        }
    }

    /// 一覧の見せ方（幅、たたんだ段など）。まだ覚えていなければ None。
    pub fn view(&self) -> Result<Option<String>, TaskError> {
        Ok(self.repository.load_view()?)
    }

    pub fn save_view(&self, view: &str) -> Result<(), TaskError> {
        Ok(self.repository.save_view(view)?)
    }

    /// 最後に開いたタスクとして覚える（`Board::opened`）。
    pub fn open_task(&self, task: TaskId) -> Result<(), TaskError> {
        Ok(self.repository.open_task(task)?)
    }

    /// 消してよい worktree があるか。あっても、失うものがあれば断る。`save` なら、`save_worktree` で移せるものは数えない。
    pub fn check_worktree(&self, task: TaskId, save: bool) -> Result<bool, TaskError> {
        let (task, project) = match self.find(task) {
            // もう無いタスクは、消すものも無い
            Err(TaskError::UnknownTask) => return Ok(false),
            found => found?,
        };
        let Some(folder) = self.worktree_of(&task, &project) else { return Ok(false) };
        Ok(self.worktrees.check(Path::new(&project), folder, save).map(|()| true)?)
    }

    /// タスクの worktree を消す。中のターミナルを止めてから呼ぶ。
    pub fn remove_worktree(&self, task: TaskId) -> Result<(), TaskError> {
        let (task, project) = self.find(task)?;
        let Some(folder) = task.folder else { return Ok(()) };
        self.worktrees.remove(Path::new(&project), Path::new(&folder))?;
        // 中の画像を一覧に出していたら、プロジェクトのフォルダの、同じ所のものにする
        let icon = self.project(task.project)?.and_then(|project| project.icon);
        if let Some(inside) = icon.as_ref().and_then(|icon| Path::new(icon).strip_prefix(folder).ok()) {
            let image = Path::new(&project).join(inside);
            self.repository.set_project_icon(task.project, Some(&image.to_string_lossy()))?;
        }
        Ok(())
    }

    /// 一覧から消す。フォルダには触らない。
    pub fn remove_task(&self, task: TaskId) -> Result<Vec<Event>, TaskError> {
        self.repository.remove_task(task)?;
        self.forget(task);
        Ok(vec![Event::TaskRemoved(task)])
    }

    /// 中のタスクと一緒に、一覧から消す。フォルダには触らない（作っている途中の worktree は、残さない）。
    pub fn remove_project(&self, project: ProjectId) -> Result<Vec<Event>, TaskError> {
        let inside = self.repository.load()?.tasks.into_iter().filter(|task| task.project == project);
        inside.for_each(|task| self.stop_making(Some(task.id)));
        let removed = self.repository.remove_project(project)?;
        removed.iter().for_each(|task| self.forget(*task));
        Ok(removed.into_iter().map(Event::TaskRemoved).collect())
    }

    /// タスクの作業フォルダ。まだ決まっていなければ断る（プロジェクトのフォルダで、別の作業に混ざって動いてしまう）。
    pub fn folder(&self, task: TaskId) -> Result<String, TaskError> {
        let (task, project) = self.find(task)?;
        if task.making.is_some_and(|making| making.plan.place != Place::Project) {
            return Err(TaskError::Making);
        }
        Ok(task.folder.unwrap_or(project))
    }

    /// タスクの入っているプロジェクトのフォルダ。プロジェクトごとの設定は、これで引く。
    pub fn project_folder(&self, task: TaskId) -> Result<String, TaskError> {
        self.find(task).map(|(_, project)| project)
    }

    /// タスクと、プロジェクトのフォルダ。
    fn find(&self, task: TaskId) -> Result<(Task, String), TaskError> {
        let Board { projects, tasks, .. } = self.repository.load()?;
        let task = tasks.into_iter().find(|t| t.id == task).ok_or(TaskError::UnknownTask)?;
        let project = projects.into_iter().find(|p| p.id == task.project).ok_or(TaskError::UnknownTask)?;
        Ok((task, project.path))
    }

    fn project(&self, project: ProjectId) -> Result<Option<Project>, TaskError> {
        Ok(self.repository.load()?.projects.into_iter().find(|p| p.id == project))
    }

    fn path(&self, project: ProjectId) -> Result<String, TaskError> {
        self.project(project)?.map(|p| p.path).ok_or(TaskError::UnknownProject(project))
    }
}

/// 末尾の / の有無だけが違うものは、同じフォルダ。
fn plain(path: &str) -> &str {
    let trimmed = path.trim_end_matches('/');
    if trimmed.is_empty() { path } else { trimmed }
}

fn named(title: &str) -> Result<&str, TaskError> {
    let title = title.trim();
    if title.is_empty() { Err(TaskError::BlankTitle) } else { Ok(title) }
}

#[cfg(test)]
mod tests {
    use std::sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    };

    use super::*;

    #[derive(Default)]
    struct InMemory(Mutex<Board>, Mutex<Option<String>>);

    impl TaskRepository for InMemory {
        fn load(&self) -> Result<Board, StoreError> {
            Ok(self.0.lock().unwrap().clone())
        }

        fn add_project(&self, path: &str) -> Result<ProjectId, StoreError> {
            let projects = &mut self.0.lock().unwrap().projects;
            if let Some(p) = projects.iter().find(|p| p.path == path) {
                return Ok(p.id);
            }
            let id = ProjectId(projects.len() as i64 + 1);
            projects.push(Project::new(id, path.into(), None, None));
            Ok(id)
        }

        fn rename_project(&self, project: ProjectId, name: Option<&str>) -> Result<bool, StoreError> {
            let projects = &mut self.0.lock().unwrap().projects;
            let found = projects.iter_mut().find(|p| p.id == project);
            Ok(found.map(|p| p.name = name.unwrap_or(&p.folder_name).into()).is_some())
        }

        fn set_project_icon(&self, project: ProjectId, image: Option<&str>) -> Result<bool, StoreError> {
            let projects = &mut self.0.lock().unwrap().projects;
            let found = projects.iter_mut().find(|p| p.id == project);
            Ok(found.map(|p| p.icon = image.map(Into::into)).is_some())
        }

        fn group_project(&self, project: ProjectId, group: &str) -> Result<bool, StoreError> {
            let projects = &mut self.0.lock().unwrap().projects;
            let found = projects.iter_mut().find(|p| p.id == project);
            Ok(found.map(|p| p.group = group.into()).is_some())
        }

        fn set_project_path(&self, project: ProjectId, path: &str) -> Result<bool, StoreError> {
            let projects = &mut self.0.lock().unwrap().projects;
            if projects.iter().any(|p| p.path == path && p.id != project) {
                return Ok(false);
            }
            let found = projects.iter_mut().find(|p| p.id == project);
            let moved = |p: &Project| Project {
                group: p.group.clone(),
                ..Project::new(p.id, path.into(), None, p.icon.clone())
            };
            Ok(found.map(|p| *p = moved(p)).is_some())
        }

        fn rehome_task(&self, task: TaskId, project: ProjectId) -> Result<bool, StoreError> {
            let tasks = &mut self.0.lock().unwrap().tasks;
            let found = tasks.iter_mut().find(|t| t.id == task);
            Ok(found.map(|t| (t.project, t.folder, t.parent) = (project, None, None)).is_some())
        }

        fn add_task(&self, project: ProjectId, title: &str, plan: Option<&Plan>) -> Result<TaskId, StoreError> {
            let tasks = &mut self.0.lock().unwrap().tasks;
            let id = TaskId(tasks.len() as i64 + 1);
            tasks.push(Task { making: plan.cloned().map(Into::into), ..Task::new(id, project, title.into(), None) });
            Ok(id)
        }

        fn settle_task(&self, task: TaskId, folder: Option<&str>, plan: Option<&Plan>) -> Result<bool, StoreError> {
            let tasks = &mut self.0.lock().unwrap().tasks;
            let Some(task) = tasks.iter_mut().find(|t| t.id == task) else { return Ok(false) };
            if task.title == "full" {
                return Err(StoreError::Full);
            }
            (task.folder, task.making) = (folder.map(Into::into), plan.cloned().map(Into::into));
            Ok(true)
        }

        fn rename_task(&self, task: TaskId, title: &str) -> Result<bool, StoreError> {
            let tasks = &mut self.0.lock().unwrap().tasks;
            let found = tasks.iter_mut().find(|t| t.id == task);
            Ok(found.map(|t| t.title = title.into()).is_some())
        }

        fn open_task(&self, task: TaskId) -> Result<(), StoreError> {
            let board = &mut *self.0.lock().unwrap();
            board.opened = board.tasks.iter().map(|t| t.id).find(|id| *id == task);
            board.tasks.iter_mut().filter(|t| t.id == task).for_each(|t| t.unread = false);
            Ok(())
        }

        fn edit_tasks(&self, act: &mut dyn FnMut(&mut Vec<Task>)) -> Result<(), StoreError> {
            act(&mut self.0.lock().unwrap().tasks);
            Ok(())
        }

        fn remove_task(&self, task: TaskId) -> Result<(), StoreError> {
            self.0.lock().unwrap().tasks.retain(|t| t.id != task);
            Ok(())
        }

        fn order_projects(&self, order: &[ProjectId]) -> Result<(), StoreError> {
            let place = |p: &Project| order.iter().position(|id| *id == p.id).unwrap_or(order.len());
            self.0.lock().unwrap().projects.sort_by_key(place);
            Ok(())
        }

        fn remove_project(&self, project: ProjectId) -> Result<Vec<TaskId>, StoreError> {
            let board = &mut *self.0.lock().unwrap();
            board.projects.retain(|p| p.id != project);
            Ok(board.tasks.extract_if(.., |t| t.project == project).map(|t| t.id).collect())
        }

        fn load_view(&self) -> Result<Option<String>, StoreError> {
            Ok(self.1.lock().unwrap().clone())
        }

        fn save_view(&self, view: &str) -> Result<(), StoreError> {
            *self.1.lock().unwrap() = Some(view.into());
            Ok(())
        }
    }

    /// フォルダの中の画像は、いつもある。選んで使えるのは、並べてあるものだけ。
    #[derive(Default, Clone)]
    struct Images(Arc<Mutex<Vec<&'static str>>>);

    impl ProjectImages for Images {
        fn find(&self, folder: &Path) -> Option<String> {
            Some(format!("{}.png", folder.display()))
        }

        fn read(&self, image: &Path) -> Option<String> {
            let usable = self.0.lock().unwrap().iter().any(|path| Path::new(path) == image);
            usable.then(|| format!("read {}", image.display()))
        }
    }

    /// 作った worktree のフォルダを並べるだけのもの。ブランチの名前が slow なら、やめさせるまで終わらない。
    #[derive(Default, Clone)]
    pub(crate) struct Shelf(pub(crate) Arc<Mutex<Vec<String>>>);

    impl Worktrees for Shelf {
        fn save(&self, _: &Path, _: &Path) -> Result<(), WorktreeError> {
            Ok(())
        }

        fn mend(&self, before: &Path, project: &Path, folders: &[String]) -> Vec<Option<String>> {
            self.0.lock().unwrap().push(format!("mended {}", project.display()));
            let [before, now] = [before, project].map(|path| path.display().to_string());
            folders.iter().map(|folder| folder.strip_prefix(&before).map(|rest| now.clone() + rest)).collect()
        }

        fn is_whole(&self, _: &Path, _: &Path) -> bool {
            true
        }

        fn list(&self, _: &Path) -> Result<Vec<Listed>, WorktreeError> {
            Ok(vec![])
        }

        fn made(&self, _: &Path, _: &Path) -> bool {
            true
        }

        fn adopt(&self, _: &Path, folder: &Path) -> Result<String, WorktreeError> {
            Ok(folder.display().to_string())
        }

        fn available(&self, project: &Path) -> bool {
            project != Path::new("/w/plain")
        }

        fn branches(&self, _: &Path) -> Result<Vec<Known>, WorktreeError> {
            Ok(vec![])
        }

        fn check_place(&self, _: &Path, place: &Place) -> Result<(), WorktreeError> {
            match place {
                Place::New { branch, .. } if branch == "taken" => Err(WorktreeError::BranchTaken(branch.clone())),
                _ => Ok(()),
            }
        }

        fn is_plain(&self, project: &Path, folder: &Path) -> bool {
            project == Path::new("/w/plain") && folder.starts_with(project)
        }

        fn base(&self, _: &Path, from: &str, _: &[String], _: &AtomicBool) -> Result<Base, WorktreeError> {
            let gone = || WorktreeError::UnknownBase(from.into());
            (from != "gone").then(|| Base::one(from.into(), from.is_empty())).ok_or_else(gone)
        }

        fn create(
            &self,
            project: &Path,
            base: &Base,
            branch: Branch,
            _: &Rules,
            stop: &AtomicBool,
        ) -> Result<Made, WorktreeError> {
            while branch == Branch::Exact("slow") {
                if stop.load(Ordering::Relaxed) {
                    return Err(WorktreeError::Stopped);
                }
                std::thread::yield_now();
            }
            let folder = format!("{} {branch:?}{}", project.display(), base.commits[0].1);
            self.0.lock().unwrap().push(folder.clone());
            Ok(Made { folder, incomplete: true })
        }

        fn check(&self, _: &Path, folder: &Path, save: bool) -> Result<(), WorktreeError> {
            let folder = folder.display().to_string();
            if folder.contains("dirty") && !save { Err(WorktreeError::Changed(folder)) } else { Ok(()) }
        }

        fn branch(&self, folder: &Path) -> Option<String> {
            (folder != Path::new("/w/plain")).then(|| format!("on {}", folder.display()))
        }

        fn remove(&self, project: &Path, folder: &Path) -> Result<(), WorktreeError> {
            self.check(project, folder, false)?;
            self.0.lock().unwrap().retain(|made| Path::new(made) != folder);
            Ok(())
        }
    }

    pub(crate) fn tasks_on(shelf: &Shelf) -> Tasks {
        Tasks::new(Box::<InMemory>::default(), Box::<Images>::default(), Box::new(shelf.clone()))
    }

    fn tasks() -> Tasks {
        tasks_on(&Shelf::default())
    }

    fn add(t: &Tasks, project: ProjectId, title: &str) -> Task {
        t.add_task(project, title, Plan::default()).unwrap()
    }

    /// worktree を、作り終わるまで。`branch` が空なら、名前から付ける。
    pub(crate) fn add_made(t: &Tasks, project: ProjectId, title: &str, branch: &str) -> Task {
        let place = Place::new(branch, "");
        let task = t.add_task(project, title, Plan { place, launch: None }).unwrap().id;
        t.make(task).unwrap().unwrap().make_worktree(&Rules::default(), |_| None, || {}).unwrap();
        t.board().unwrap().tasks.into_iter().find(|t| t.id == task).unwrap()
    }

    #[test]
    fn a_task_can_have_a_folder_of_its_own_and_keeps_the_settings_of_its_project() {
        let shelf = Shelf::default();
        let t = tasks_on(&shelf);
        let [web, plain] = ["/w/web", "/w/plain"].map(|path| t.add_project(path).unwrap().id);
        assert_eq!([web, plain].map(|p| t.can_have_worktrees(p)), [Ok(true), Ok(false)]);
        let task = add_made(&t, web, " a ", " ").id;
        assert_eq!(t.folder(task).unwrap(), r#"/w/web Near("a")"#);
        assert_eq!(t.project_folder(task).unwrap(), "/w/web");
        let dirty = add_made(&t, web, "b", " dirty ");
        assert_eq!(dirty.folder.as_deref(), Some(r#"/w/web Exact("dirty")"#));
        assert!(matches!(t.check_worktree(dirty.id, false), Err(TaskError::Worktree(WorktreeError::Changed(_)))));
        assert_eq!([t.check_worktree(dirty.id, true), t.check_worktree(task, false)], [Ok(true), Ok(true)]);
        t.remove_worktree(task).unwrap();
        assert_eq!(*shelf.0.lock().unwrap(), [dirty.folder.unwrap()]);
        // 自分のフォルダの無いタスクでは、何もしない
        let plain = add(&t, web, "d").id;
        t.remove_worktree(plain).unwrap();
        assert_eq!([plain, TaskId(99)].map(|task| t.check_worktree(task, false)), [Ok(false), Ok(false)]);
    }

    #[test]
    fn the_image_of_a_project_is_looked_up_in_its_folder() {
        let t = tasks();
        t.add_project("/w/web").unwrap();
        let api = t.add_project("/w/api").unwrap().id;
        assert_eq!(t.project_image(api), Ok(Some("/w/api.png".into())));
        assert_eq!(t.project_image(ProjectId(99)), Ok(None));
    }

    #[test]
    fn the_chosen_image_is_used_while_it_can_be_read() {
        let images = Images::default();
        let t = Tasks::new(Box::<InMemory>::default(), Box::new(images.clone()), Box::<Shelf>::default());
        t.add_project("/w/web").unwrap();
        let api = t.add_project("/w/api").unwrap().id;
        let icons = |board: Board| board.projects.into_iter().map(|p| p.icon).collect::<Vec<_>>();
        images.0.lock().unwrap().push("/a.png");
        assert_eq!(icons(t.set_project_icon(api, "/a.png").unwrap()), [None, Some("/a.png".into())]);
        assert_eq!(t.project_image(api), Ok(Some("read /a.png".into())));
        // 使えないものを選んでも、前のものが残る
        assert_eq!(t.set_project_icon(api, "/b.png"), Err(TaskError::UnusableImage("/b.png".into())));
        assert_eq!(t.project_image(api), Ok(Some("read /a.png".into())));
        images.0.lock().unwrap().clear();
        assert_eq!(t.project_image(api), Ok(Some("/w/api.png".into())), "後から消えた");
        assert_eq!(icons(t.set_project_icon(api, "").unwrap()), [None, None]);
        assert_eq!(t.set_project_icon(ProjectId(99), ""), Err(TaskError::UnknownProject(ProjectId(99))));
    }

    #[test]
    fn a_project_can_be_pointed_at_where_its_folder_went() {
        let images = Images::default();
        let shelf = Shelf::default();
        let t = Tasks::new(Box::<InMemory>::default(), Box::new(images.clone()), Box::new(shelf.clone()));
        let [web, api] = ["/w/web", "/w/api"].map(|path| t.add_project(path).unwrap().id);
        images.0.lock().unwrap().push("/w/web/docs/logo.png");
        t.set_project_icon(web, "/w/web/docs/logo.png").unwrap();
        assert_eq!(t.relocate_project(web, "/w/api/"), Err(TaskError::KnownProject("/w/api".into())));
        let task = add_made(&t, web, "a", "").id;
        shelf.0.lock().unwrap().clear();
        let project = t.relocate_project(web, "/x/site/").unwrap().projects.remove(0);
        assert_eq!((project.path.as_str(), project.icon.as_deref()), ("/x/site", Some("/x/site/docs/logo.png")));
        assert_eq!(*shelf.0.lock().unwrap(), ["mended /x/site"], "worktree にも知らせる");
        assert_eq!(t.folder(task).unwrap(), r#"/x/site Near("a")"#, "一緒に動いた worktree で、続きを作業する");
        assert_eq!(t.relocate_project(ProjectId(99), "/y"), Err(TaskError::UnknownProject(ProjectId(99))));
        assert!(t.relocate_project(api, "/w/api").is_ok(), "同じ所");
    }

    #[test]
    fn a_task_started_without_a_project_keeps_its_folder_and_can_become_one() {
        let t = tasks();
        let scratch = t.add_project("/w/plain").unwrap().id;
        let add = |title: &str| t.add_task_at(scratch, title, format!("/w/plain/{title}"), None).unwrap().id;
        let [a, b] = ["a", "b"].map(add);
        assert_eq!((t.check_worktree(a, false), t.made_worktree(a)), (Ok(false), Ok(None)), "消すものは無い");
        let new = t.promote(a).unwrap();
        assert_eq!((new.path.as_str(), t.folder(a)), ("/w/plain/a", Ok("/w/plain/a".into())));
        let homes = t.board().unwrap().tasks.into_iter().map(|t| (t.id, t.project, t.folder)).collect::<Vec<_>>();
        assert_eq!(homes, [(a, new.id, None), (b, scratch, Some("/w/plain/b".into()))]);
        assert_eq!(t.promote(a), Err(TaskError::NotLoose));
    }

    #[test]
    fn an_image_chosen_in_a_worktree_is_replaced_by_the_one_in_the_project_when_it_goes_away() {
        let images = Images::default();
        let t = Tasks::new(Box::<InMemory>::default(), Box::new(images.clone()), Box::<Shelf>::default());
        let web = t.add_project("/w/web").unwrap().id;
        let [a, b] = ["a", "b"].map(|title| add_made(&t, web, title, ""));
        assert_eq!(a.folder.as_deref(), Some(r#"/w/web Near("a")"#));
        images.0.lock().unwrap().push(r#"/w/web Near("a")/docs/logo.png"#);
        t.set_project_icon(web, r#"/w/web Near("a")/docs/logo.png"#).unwrap();
        let icon = || t.board().unwrap().projects.remove(0).icon.unwrap();
        t.remove_worktree(b.id).unwrap();
        assert_eq!(icon(), r#"/w/web Near("a")/docs/logo.png"#, "ほかのタスクのもの");
        t.remove_worktree(a.id).unwrap();
        assert_eq!(icon(), "/w/web/docs/logo.png");
    }

    #[test]
    fn a_project_is_shown_by_the_name_given_to_it_until_it_is_blank() {
        let t = tasks();
        let [a, b] = ["/a/web", "/b/web"].map(|path| t.add_project(path).unwrap().id);
        let names = |board: Board| board.projects.into_iter().map(|p| p.name).collect::<Vec<_>>();
        assert_eq!(names(t.rename_project(a, " site ").unwrap()), ["site", "web"]);
        assert_eq!(t.add_project("/a/web/").unwrap().name, "site", "同じフォルダを足し直した");
        assert_eq!(names(t.rename_project(b, "site").unwrap()), ["site", "site"]);
        // 全角の空白だけの名前も、空とみなす
        assert_eq!(names(t.rename_project(a, "\u{3000}").unwrap()), ["web", "site"]);
        assert_eq!(t.rename_project(ProjectId(99), "x"), Err(TaskError::UnknownProject(ProjectId(99))));
    }

    #[test]
    fn the_same_folder_is_one_project_with_or_without_a_trailing_slash() {
        let t = tasks();
        let a = t.add_project("/w/web").unwrap();
        assert_eq!(t.add_project("/w/web/").unwrap(), a);
        assert_ne!(t.add_project("/").unwrap(), a);
        let paths: Vec<_> = t.board().unwrap().projects.into_iter().map(|p| (p.name, p.path)).collect();
        assert_eq!(paths, [("web".into(), "/w/web".into()), ("/".into(), "/".to_string())]);
    }

    #[test]
    fn a_project_moves_to_the_place_counted_without_itself() {
        let t = tasks();
        let [a, b, c] = ["/a", "/b", "/c"].map(|path| t.add_project(path).unwrap().id);
        let moved = |project, index| {
            t.move_project(project, index).unwrap().projects.into_iter().map(|p| p.id).collect::<Vec<_>>()
        };
        assert_eq!(moved(c, 0), [c, a, b]);
        assert_eq!(moved(c, 1), [a, c, b]);
        assert_eq!(moved(a, 99), [c, b, a]);
        assert_eq!(moved(ProjectId(99), 0), [c, b, a], "もう無いもの");
    }

    #[test]
    fn projects_of_a_group_stay_next_to_each_other() {
        let t = tasks();
        let [a, b, c, d] = ["/a", "/b", "/c", "/d"].map(|path| t.add_project(path).unwrap().id);
        let put = |project, group| {
            t.group_project(project, group).unwrap().projects.into_iter().map(|p| p.id).collect::<Vec<_>>()
        };
        assert_eq!(put(a, "g"), [a, b, c, d], "1 つ目は、動かない");
        assert_eq!(put(c, " g "), [a, c, b, d]);
        assert_eq!(put(d, "g"), [a, c, d, b]);
        assert_eq!(put(c, ""), [a, d, c, b], "真ん中から外すと、グループの後ろ");
        assert_eq!(put(b, ""), [a, d, c, b], "入っていないもの");
        assert_eq!(t.group_project(ProjectId(99), "g"), Err(TaskError::UnknownProject(ProjectId(99))));
    }

    #[test]
    fn a_task_opens_in_the_folder_of_its_project() {
        let t = tasks();
        t.add_project("/w/web").unwrap();
        let api = t.add_project("/w/api").unwrap().id;
        let task = add(&t, api, "  fix login ");
        assert_eq!(task.title, "fix login");
        assert_eq!(t.board().unwrap().tasks, std::slice::from_ref(&task));
        assert_eq!(t.folder(task.id).unwrap(), "/w/api");
        assert_eq!(t.folder(TaskId(99)), Err(TaskError::UnknownTask));
    }

    #[test]
    fn a_blank_title_is_refused() {
        let t = tasks();
        let p = t.add_project("/w/web").unwrap().id;
        // 全角の空白だけの名前も断る
        assert_eq!(t.add_task(p, " \u{3000}", Plan::default()), Err(TaskError::BlankTitle));
        assert_eq!(t.board().unwrap().tasks, []);
        let task = add(&t, p, "a");
        assert_eq!(t.rename_task(task.id, " "), Err(TaskError::BlankTitle));
        assert_eq!(t.board().unwrap().tasks, [task]);
    }

    #[test]
    fn a_renamed_task_keeps_its_place() {
        let t = tasks();
        let p = t.add_project("/w/web").unwrap().id;
        let task = add(&t, p, "a").id;
        add(&t, p, "b");
        assert_eq!(t.rename_task(task, " c "), Ok("c".into()));
        let titles: Vec<_> = t.board().unwrap().tasks.into_iter().map(|t| t.title).collect();
        assert_eq!(titles, ["c", "b"]);
        assert_eq!(t.rename_task(TaskId(99), "x"), Err(TaskError::UnknownTask));
    }

    #[test]
    fn a_change_touches_only_what_is_written_and_the_tasks_named() {
        let t = tasks();
        let p = t.add_project("/w/web").unwrap().id;
        let [a, b, c] = ["a", "b", "c"].map(|title| add(&t, p, title));
        let change = |json: &str| serde_json::from_str::<TaskChange>(json).unwrap();
        t.change_tasks(&[a.id, c.id, TaskId(99)], &change(r#"{ "archived": 7 }"#)).unwrap();
        let after = t.change_tasks(&[c.id], &change(r#"{ "pinned": true }"#)).unwrap().tasks;
        let away = |task: &Task| Task { archived: Some(7), ..task.clone() };
        assert_eq!(after, [away(&a), b.clone(), Task { pinned: true, ..away(&c) }]);
        let after = t.change_tasks(&[a.id, c.id], &change(r#"{ "archived": null }"#)).unwrap().tasks;
        assert_eq!(after, [a.clone(), b, Task { pinned: true, ..c }]);
        assert!(serde_json::from_str::<TaskChange>(r#"{ "title": "x" }"#).is_err());
        let rest = r#"{ "snoozed": 0, "unread": true, "muted": true, "state": "todo", "note": " 1\n2\n " }"#;
        let after = t.change_tasks(&[a.id], &change(rest)).unwrap().tasks;
        let (state, note) = ("todo".into(), " 1\n2".into());
        assert_eq!(after[0], Task { snoozed: Some(0), unread: true, muted: true, state, note, ..a.clone() });
        t.open_task(a.id).unwrap();
        assert!(!t.board().unwrap().tasks[0].unread, "開くと、未読でなくなる");
        let long = TaskChange { note: Some("あ".repeat(NOTE + 1)), ..TaskChange::default() };
        assert_eq!(t.change_tasks(&[a.id], &long), Err(TaskError::LongNote));
    }

    #[test]
    fn a_task_goes_under_another_of_the_same_project_but_never_under_itself() {
        let t = tasks();
        let [web, api] = ["/w/web", "/w/plain"].map(|path| t.add_project(path).unwrap().id);
        let [a, b, c, x] = [(web, "a"), (web, "b"), (web, "c"), (api, "x")].map(|(p, title)| add(&t, p, title).id);
        let under = |tasks: &[TaskId], parent| {
            let change = TaskChange { parent: Some(parent), ..TaskChange::default() };
            t.change_tasks(tasks, &change).map(|board| board.tasks.iter().map(|t| t.parent).collect::<Vec<_>>())
        };
        assert_eq!(under(&[b], Some(a)).unwrap(), [None, Some(a), None, None]);
        assert_eq!(under(&[c], Some(b)).unwrap(), [None, Some(a), Some(b), None]);
        for (task, parent) in [(a, a), (a, c), (x, a), (a, TaskId(99))] {
            assert_eq!(under(&[task], Some(parent)), Err(TaskError::WrongParent), "{task:?} {parent:?}");
        }
        assert_eq!(under(&[b, c], None).unwrap(), [None; 4]);
        let place = Place::New { branch: String::new(), base: String::new() };
        t.add_task(web, "d", Plan { place, launch: None }).unwrap();
        let on = |id| (id, "on /w/web".to_owned());
        assert_eq!(
            t.task_branches().unwrap(),
            [a, b, c].map(on),
            "用意の途中のものに、プロジェクトのブランチを出さない"
        );
    }

    #[test]
    fn tasks_move_together_in_their_order_or_to_a_place_among_those_shown_together() {
        let t = tasks();
        let [web, api] = ["/w/web", "/w/api"].map(|path| t.add_project(path).unwrap().id);
        let [a, x, b, y, c] =
            [(web, "a"), (api, "x"), (web, "b"), (api, "y"), (web, "c")].map(|(p, title)| add(&t, p, title).id);
        let ids = |board: Result<Board, _>| board.unwrap().tasks.into_iter().map(|t| t.id).collect::<Vec<_>>();
        assert_eq!(ids(t.move_tasks(&[c, a], Some(b))), [x, a, c, b, y], "選んだ順ではなく、並んでいた順");
        assert_eq!(ids(t.move_tasks(&[x, TaskId(99)], None)), [a, c, b, y, x]);
        // 数えるのは、同じプロジェクトのものだけ
        assert_eq!(ids(t.place_task(a, 1)), [c, a, b, y, x]);
        assert_eq!(ids(t.place_task(c, 99)), [a, b, c, y, x]);
        assert_eq!(ids(t.place_task(y, 99)), [a, b, c, x, y]);
        // ピン留めの段は、プロジェクトをまたぐ。片付けたものは数えない
        t.change_tasks(&[b, y], &TaskChange { pinned: Some(true), ..TaskChange::default() }).unwrap();
        assert_eq!(ids(t.place_task(y, 0)), [a, y, b, c, x]);
        t.change_tasks(&[a], &TaskChange { archived: Some(Some(1)), ..TaskChange::default() }).unwrap();
        assert_eq!(ids(t.place_task(c, 0)), [a, y, b, c, x], "段に 1 つだけなら、動かない");
        assert_eq!(t.place_task(TaskId(99), 0), Err(TaskError::UnknownTask));
    }

    #[test]
    fn every_task_that_goes_away_is_reported() {
        let t = tasks();
        let web = t.add_project("/w/web").unwrap().id;
        let api = t.add_project("/w/api").unwrap().id;
        let [a, b, c] = [(web, "a"), (web, "b"), (api, "c")].map(|(p, title)| add(&t, p, title));
        assert_eq!(t.remove_task(a.id), Ok(vec![Event::TaskRemoved(a.id)]));
        assert_eq!(t.remove_project(web), Ok(vec![Event::TaskRemoved(b.id)]));
        let board = t.board().unwrap();
        assert_eq!(board.projects.iter().map(|p| p.id).collect::<Vec<_>>(), [api]);
        assert_eq!(board.tasks, [c]);
    }
}
