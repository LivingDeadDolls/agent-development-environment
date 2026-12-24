//! プロジェクトとタスクの一覧。

use kernel::{StoreError, TaskId};
use rusqlite::OptionalExtension;
use task::{Board, Place, Plan, Project, ProjectId, Task, TaskRepository};

use crate::{Database, failed};

/// 読めなかった計画の代わり。使えることにすると、プロジェクトのフォルダで動いてしまう。
pub(crate) fn unknown() -> Plan {
    Plan { place: Place::New { branch: String::new(), base: String::new() }, launch: None }
}

fn written(plan: Option<&Plan>) -> Result<Option<String>, StoreError> {
    plan.map(serde_json::to_string).transpose().map_err(failed)
}

impl TaskRepository for Database {
    fn load(&self) -> Result<Board, StoreError> {
        self.run(|tx| {
            let projects = tx
                .prepare("SELECT id, path, name, icon FROM projects ORDER BY position IS NULL, position, id")?
                .query_map([], |r| Ok(Project::new(ProjectId(r.get(0)?), r.get(1)?, r.get(2)?, r.get(3)?)))?
                .collect::<rusqlite::Result<_>>()?;
            let tasks = tx
                .prepare("SELECT id, project, title, folder, plan FROM tasks ORDER BY id")?
                .query_map([], |r| {
                    let plan = |plan: String| serde_json::from_str::<Plan>(&plan).unwrap_or_else(|_| unknown()).into();
                    let task = Task::new(TaskId(r.get(0)?), ProjectId(r.get(1)?), r.get(2)?, r.get(3)?);
                    Ok(Task { making: r.get::<_, Option<String>>(4)?.map(plan), ..task })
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

    fn add_task(&self, project: ProjectId, title: &str, plan: Option<&Plan>) -> Result<TaskId, StoreError> {
        let plan = written(plan)?;
        self.run(|tx| {
            tx.execute("INSERT INTO tasks (project, title, plan) VALUES (?1, ?2, ?3)", (project.0, title, &plan))?;
            Ok(TaskId(tx.last_insert_rowid()))
        })
    }

    fn settle_task(&self, task: TaskId, folder: Option<&str>, plan: Option<&Plan>) -> Result<bool, StoreError> {
        let (plan, sql) = (written(plan)?, "UPDATE tasks SET folder = ?2, plan = ?3 WHERE id = ?1");
        self.run(|tx| Ok(tx.execute(sql, (task.0, folder, &plan))? > 0))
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
