//! プロジェクトとタスクの一覧。

use kernel::{StoreError, TaskId};
use rusqlite::OptionalExtension;
use task::{Board, Project, ProjectId, Task, TaskRepository};

use crate::Database;

impl TaskRepository for Database {
    fn load(&self) -> Result<Board, StoreError> {
        self.run(|tx| {
            let projects = tx
                .prepare("SELECT id, path, name, icon FROM projects ORDER BY position IS NULL, position, id")?
                .query_map([], |r| Ok(Project::new(ProjectId(r.get(0)?), r.get(1)?, r.get(2)?, r.get(3)?)))?
                .collect::<rusqlite::Result<_>>()?;
            let tasks = tx
                .prepare("SELECT id, project, title, folder FROM tasks ORDER BY id")?
                .query_map([], |r| {
                    let (id, project) = (TaskId(r.get(0)?), ProjectId(r.get(1)?));
                    Ok(Task { id, project, title: r.get(2)?, folder: r.get(3)? })
                })?
                .collect::<rusqlite::Result<_>>()?;
            let opened = tx.query_row("SELECT id FROM tasks WHERE opened", [], |r| r.get(0)).optional()?.map(TaskId);
            Ok(Board { projects, tasks, opened })
        })
    }

    fn add_project(&self, path: &str) -> Result<ProjectId, StoreError> {
        self.run(|tx| {
            tx.execute("INSERT INTO projects (path) VALUES (?1) ON CONFLICT (path) DO NOTHING", [path])?;
            tx.query_row("SELECT id FROM projects WHERE path = ?1", [path], |r| r.get(0)).map(ProjectId)
        })
    }

    fn rename_project(&self, project: ProjectId, name: Option<&str>) -> Result<bool, StoreError> {
        self.run(|tx| Ok(tx.execute("UPDATE projects SET name = ?2 WHERE id = ?1", (project.0, name))? > 0))
    }

    fn set_project_icon(&self, project: ProjectId, image: Option<&str>) -> Result<bool, StoreError> {
        self.run(|tx| Ok(tx.execute("UPDATE projects SET icon = ?2 WHERE id = ?1", (project.0, image))? > 0))
    }

    fn add_task(&self, project: ProjectId, title: &str, folder: Option<&str>) -> Result<TaskId, StoreError> {
        self.run(|tx| {
            tx.execute("INSERT INTO tasks (project, title, folder) VALUES (?1, ?2, ?3)", (project.0, title, folder))?;
            Ok(TaskId(tx.last_insert_rowid()))
        })
    }

    fn rename_task(&self, task: TaskId, title: &str) -> Result<bool, StoreError> {
        self.run(|tx| Ok(tx.execute("UPDATE tasks SET title = ?2 WHERE id = ?1", (task.0, title))? > 0))
    }

    fn open_task(&self, task: TaskId) -> Result<(), StoreError> {
        self.run(|tx| tx.execute("UPDATE tasks SET opened = (id = ?1) WHERE opened OR id = ?1", [task.0]).map(drop))
    }

    fn remove_task(&self, task: TaskId) -> Result<(), StoreError> {
        self.run(|tx| tx.execute("DELETE FROM tasks WHERE id = ?1", [task.0]).map(drop))
    }

    fn order_projects(&self, order: &[ProjectId]) -> Result<(), StoreError> {
        self.run(|tx| {
            let mut place = tx.prepare("UPDATE projects SET position = ?2 WHERE id = ?1")?;
            order.iter().zip(0i64..).try_for_each(|(project, i)| place.execute((project.0, i)).map(drop))
        })
    }

    fn remove_project(&self, project: ProjectId) -> Result<Vec<TaskId>, StoreError> {
        self.run(|tx| {
            let tasks = tx
                .prepare("DELETE FROM tasks WHERE project = ?1 RETURNING id")?
                .query_map([project.0], |r| r.get(0).map(TaskId))?
                .collect::<rusqlite::Result<_>>()?;
            tx.execute("DELETE FROM projects WHERE id = ?1", [project.0])?;
            Ok(tasks)
        })
    }
}
