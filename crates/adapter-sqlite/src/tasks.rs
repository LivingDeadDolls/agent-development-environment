//! プロジェクトとタスクの一覧。

use kernel::{StoreError, TaskId};
use rusqlite::{OptionalExtension, Transaction};
use task::{Board, Place, Plan, Project, ProjectId, Task, TaskRepository};

use crate::{Database, failed};

/// 読めなかった計画の代わり。使えることにすると、プロジェクトのフォルダで動いてしまう。
pub(crate) fn unknown() -> Plan {
    Plan { place: Place::new("", ""), launch: None }
}

fn written(plan: Option<&Plan>) -> Result<Option<String>, StoreError> {
    plan.map(serde_json::to_string).transpose().map_err(failed)
}

/// 下に入れ子になっていたものを、1 つ上のものの下に入れる。
const UP: &str = "UPDATE tasks SET parent = (SELECT parent FROM tasks WHERE id = ?1) WHERE parent = ?1";

/// 一覧の見せ方の、screen の表での名前。
const VIEW: &str = "sidebar";

fn tasks(tx: &Transaction) -> rusqlite::Result<Vec<Task>> {
    let columns = "id, project, title, folder, plan, pinned, archived, snoozed, unread, muted, state, note, active, parent, by_cli, auto";
    tx.prepare(&format!("SELECT {columns} FROM tasks ORDER BY position IS NULL, position, id"))?
        .query_map([], |r| {
            let plan = |plan: String| serde_json::from_str::<Plan>(&plan).unwrap_or_else(|_| unknown()).into();
            Ok(Task {
                id: TaskId(r.get(0)?),
                project: ProjectId(r.get(1)?),
                title: r.get(2)?,
                folder: r.get(3)?,
                making: r.get::<_, Option<String>>(4)?.map(plan),
                pinned: r.get(5)?,
                archived: r.get(6)?,
                snoozed: r.get(7)?,
                unread: r.get(8)?,
                muted: r.get(9)?,
                state: r.get(10)?,
                note: r.get(11)?,
                active: r.get(12)?,
                parent: r.get::<_, Option<i64>>(13)?.map(TaskId),
                by_cli: r.get(14)?,
                auto: r.get(15)?,
            })
        })?
        .collect()
}

impl TaskRepository for Database {
    fn load(&self) -> Result<Board, StoreError> {
        self.run(|tx| {
            let projects = tx
                .prepare("SELECT id, path, name, icon, grouped FROM projects ORDER BY position IS NULL, position, id")?
                .query_map([], |r| {
                    let project = Project::new(ProjectId(r.get(0)?), r.get(1)?, r.get(2)?, r.get(3)?);
                    Ok(Project { group: r.get(4)?, ..project })
                })?
                .collect::<rusqlite::Result<_>>()?;
            let opened = tx.query_row("SELECT id FROM tasks WHERE opened", [], |r| r.get(0)).optional()?.map(TaskId);
            Ok(Board { projects, tasks: tasks(tx)?, opened })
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

    fn group_project(&self, project: ProjectId, group: &str) -> Result<bool, StoreError> {
        self.run(|tx| Ok(tx.execute("UPDATE projects SET grouped = ?2 WHERE id = ?1", (project.0, group))? > 0))
    }

    fn set_project_path(&self, project: ProjectId, path: &str) -> Result<bool, StoreError> {
        self.run(|tx| Ok(tx.execute("UPDATE OR IGNORE projects SET path = ?2 WHERE id = ?1", (project.0, path))? > 0))
    }

    fn rehome_task(&self, task: TaskId, project: ProjectId) -> Result<bool, StoreError> {
        let sql = "UPDATE tasks SET project = ?2, folder = NULL, parent = NULL WHERE id = ?1";
        self.run(|tx| {
            tx.execute(UP, [task.0])?;
            Ok(tx.execute(sql, (task.0, project.0))? > 0)
        })
    }

    fn add_task(&self, project: ProjectId, title: &str, plan: Option<&Plan>) -> Result<TaskId, StoreError> {
        let plan = written(plan)?;
        self.run(|tx| {
            let add = "INSERT INTO tasks (project, title, plan, active) VALUES (?1, ?2, ?3, unixepoch())";
            tx.execute(add, (project.0, title, &plan))?;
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
        let open = "UPDATE tasks SET opened = (id = ?1), unread = (unread AND id != ?1) WHERE opened OR id = ?1";
        self.run(|tx| tx.execute(open, [task.0]).map(drop))
    }

    fn edit_tasks(&self, act: &mut dyn FnMut(&mut Vec<Task>)) -> Result<(), StoreError> {
        self.run(|tx| {
            let before = tasks(tx)?;
            let mut after = before.clone();
            act(&mut after);
            let moved = !after.iter().map(|task| task.id).eq(before.iter().map(|task| task.id));
            let mut save = tx.prepare(
                "UPDATE tasks SET pinned = ?2, archived = ?3, snoozed = ?4, unread = ?5, muted = ?6, state = ?7,
                note = ?8, active = ?9, parent = ?10, by_cli = ?11, auto = ?12, title = ?13 WHERE id = ?1",
            )?;
            let mut place = tx.prepare("UPDATE tasks SET position = ?2 WHERE id = ?1")?;
            for (task, i) in after.iter().zip(0i64..) {
                if !before.contains(task) {
                    let Task { title, pinned, archived, snoozed, unread, muted, state, note, active, .. } = task;
                    let rest = (task.parent.map(|parent| parent.0), task.by_cli, task.auto, title);
                    save.execute(rusqlite::params![
                        task.id.0, pinned, archived, snoozed, unread, muted, state, note, active, rest.0, rest.1,
                        rest.2, rest.3
                    ])?;
                }
                if moved {
                    place.execute((task.id.0, i))?;
                }
            }
            Ok(())
        })
    }

    fn remove_task(&self, task: TaskId) -> Result<(), StoreError> {
        self.run(|tx| {
            tx.execute(UP, [task.0])?;
            tx.execute("DELETE FROM tasks WHERE id = ?1", [task.0]).map(drop)
        })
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

    fn load_view(&self) -> Result<Option<String>, StoreError> {
        self.run(|tx| tx.query_row("SELECT data FROM screen WHERE part = ?1", [VIEW], |r| r.get(0)).optional())
    }

    fn save_view(&self, view: &str) -> Result<(), StoreError> {
        self.run(|tx| tx.execute("INSERT OR REPLACE INTO screen (part, data) VALUES (?1, ?2)", (VIEW, view)).map(drop))
    }
}
