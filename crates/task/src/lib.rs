//! プロジェクトとタスクの一覧。

mod model;
mod repository;

pub use model::{Board, Project, ProjectId, Task};
pub use repository::{StoreError, TaskRepository};

use kernel::TaskId;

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
}

impl Tasks {
    pub fn new(repository: Box<dyn TaskRepository>) -> Self {
        Self { repository }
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

    pub fn add_task(&self, project: ProjectId, title: &str) -> Result<Task, TaskError> {
        let title = title.trim();
        if title.is_empty() {
            return Err(TaskError::BlankTitle);
        }
        Ok(Task { id: self.repository.add_task(project, title)?, project, title: title.into() })
    }

    /// タスクの作業フォルダ。
    pub fn folder(&self, task: TaskId) -> Result<String, TaskError> {
        let Board { projects, tasks } = self.repository.load()?;
        let task = tasks.into_iter().find(|t| t.id == task).ok_or(TaskError::UnknownTask)?;
        projects.into_iter().find(|p| p.id == task.project).map(|p| p.path).ok_or(TaskError::UnknownTask)
    }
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
    }

    fn tasks() -> Tasks {
        Tasks::new(Box::<InMemory>::default())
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
    }
}
