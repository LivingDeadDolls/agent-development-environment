//! プロジェクトとタスクの一覧。

mod model;
mod repository;

pub use model::{Board, Project, ProjectId, Task};
pub use repository::{ProjectImages, TaskRepository};

use std::path::Path;

use kernel::{Event, StoreError, TaskId};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TaskError {
    BlankTitle,
    UnknownTask,
    Store(StoreError),
}

impl From<StoreError> for TaskError {
    fn from(e: StoreError) -> Self {
        Self::Store(e)
    }
}

pub struct Tasks {
    repository: Box<dyn TaskRepository>,
    images: Box<dyn ProjectImages>,
}

impl Tasks {
    pub fn new(repository: Box<dyn TaskRepository>, images: Box<dyn ProjectImages>) -> Self {
        Self { repository, images }
    }

    pub fn board(&self) -> Result<Board, TaskError> {
        Ok(self.repository.load()?)
    }

    /// フォルダを一覧に足す。もうあるフォルダなら、そのプロジェクトを返す。
    pub fn add_project(&self, path: &str) -> Result<Project, TaskError> {
        // 末尾の / の有無だけが違うものは、同じフォルダ
        let trimmed = path.trim_end_matches('/');
        let path = if trimmed.is_empty() { path } else { trimmed };
        Ok(Project::new(self.repository.add_project(path)?, path.into()))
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

    /// 一覧に出す画像の URL。フォルダを読むので、時間がかかることがある。
    pub fn project_image(&self, project: ProjectId) -> Result<Option<String>, TaskError> {
        let project = self.repository.load()?.projects.into_iter().find(|p| p.id == project);
        Ok(project.and_then(|p| self.images.find(Path::new(&p.path))))
    }

    pub fn add_task(&self, project: ProjectId, title: &str) -> Result<Task, TaskError> {
        let title = named(title)?;
        Ok(Task { id: self.repository.add_task(project, title)?, project, title: title.into() })
    }

    /// 付けた名前を返す（前後の空白は除く）。
    pub fn rename_task(&self, task: TaskId, title: &str) -> Result<String, TaskError> {
        let title = named(title)?;
        self.repository.rename_task(task, title)?.then(|| title.into()).ok_or(TaskError::UnknownTask)
    }

    /// 最後に開いたタスクとして覚える（`Board::opened`）。
    pub fn open_task(&self, task: TaskId) -> Result<(), TaskError> {
        Ok(self.repository.open_task(task)?)
    }

    /// 一覧から消す。フォルダには触らない。
    pub fn remove_task(&self, task: TaskId) -> Result<Vec<Event>, TaskError> {
        self.repository.remove_task(task)?;
        Ok(vec![Event::TaskRemoved(task)])
    }

    /// 中のタスクと一緒に、一覧から消す。フォルダには触らない。
    pub fn remove_project(&self, project: ProjectId) -> Result<Vec<Event>, TaskError> {
        Ok(self.repository.remove_project(project)?.into_iter().map(Event::TaskRemoved).collect())
    }

    /// タスクの作業フォルダ。
    pub fn folder(&self, task: TaskId) -> Result<String, TaskError> {
        let Board { projects, tasks, .. } = self.repository.load()?;
        let task = tasks.into_iter().find(|t| t.id == task).ok_or(TaskError::UnknownTask)?;
        projects.into_iter().find(|p| p.id == task.project).map(|p| p.path).ok_or(TaskError::UnknownTask)
    }
}

fn named(title: &str) -> Result<&str, TaskError> {
    let title = title.trim();
    if title.is_empty() { Err(TaskError::BlankTitle) } else { Ok(title) }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    #[derive(Default)]
    struct InMemory(Mutex<Board>);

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
            projects.push(Project::new(id, path.into()));
            Ok(id)
        }

        fn add_task(&self, project: ProjectId, title: &str) -> Result<TaskId, StoreError> {
            let tasks = &mut self.0.lock().unwrap().tasks;
            let id = TaskId(tasks.len() as i64 + 1);
            tasks.push(Task { id, project, title: title.into() });
            Ok(id)
        }

        fn rename_task(&self, task: TaskId, title: &str) -> Result<bool, StoreError> {
            let tasks = &mut self.0.lock().unwrap().tasks;
            let found = tasks.iter_mut().find(|t| t.id == task);
            Ok(found.map(|t| t.title = title.into()).is_some())
        }

        fn open_task(&self, task: TaskId) -> Result<(), StoreError> {
            let board = &mut *self.0.lock().unwrap();
            board.opened = board.tasks.iter().map(|t| t.id).find(|id| *id == task);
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
    }

    struct NamedAfterFolder;

    impl ProjectImages for NamedAfterFolder {
        fn find(&self, folder: &Path) -> Option<String> {
            Some(format!("{}.png", folder.display()))
        }
    }

    fn tasks() -> Tasks {
        Tasks::new(Box::<InMemory>::default(), Box::new(NamedAfterFolder))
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
    fn a_task_opens_in_the_folder_of_its_project() {
        let t = tasks();
        t.add_project("/w/web").unwrap();
        let api = t.add_project("/w/api").unwrap().id;
        let task = t.add_task(api, "  fix login ").unwrap();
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
        assert_eq!(t.add_task(p, " \u{3000}"), Err(TaskError::BlankTitle));
        assert_eq!(t.board().unwrap().tasks, []);
        let task = t.add_task(p, "a").unwrap();
        assert_eq!(t.rename_task(task.id, " "), Err(TaskError::BlankTitle));
        assert_eq!(t.board().unwrap().tasks, [task]);
    }

    #[test]
    fn a_renamed_task_keeps_its_place() {
        let t = tasks();
        let p = t.add_project("/w/web").unwrap().id;
        let task = t.add_task(p, "a").unwrap().id;
        t.add_task(p, "b").unwrap();
        assert_eq!(t.rename_task(task, " c "), Ok("c".into()));
        let titles: Vec<_> = t.board().unwrap().tasks.into_iter().map(|t| t.title).collect();
        assert_eq!(titles, ["c", "b"]);
        assert_eq!(t.rename_task(TaskId(99), "x"), Err(TaskError::UnknownTask));
    }

    #[test]
    fn every_task_that_goes_away_is_reported() {
        let t = tasks();
        let web = t.add_project("/w/web").unwrap().id;
        let api = t.add_project("/w/api").unwrap().id;
        let [a, b, c] = [(web, "a"), (web, "b"), (api, "c")].map(|(p, title)| t.add_task(p, title).unwrap());
        assert_eq!(t.remove_task(a.id), Ok(vec![Event::TaskRemoved(a.id)]));
        assert_eq!(t.remove_project(web), Ok(vec![Event::TaskRemoved(b.id)]));
        let board = t.board().unwrap();
        assert_eq!(board.projects.iter().map(|p| p.id).collect::<Vec<_>>(), [api]);
        assert_eq!(board.tasks, [c]);
    }
}
