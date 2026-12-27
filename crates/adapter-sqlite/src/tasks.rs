//! プロジェクトとタスクの一覧。

use std::collections::HashMap;

use kernel::{StoreError, TaskId};
use rusqlite::{OptionalExtension, Row, Transaction};
use task::{Board, Place, Plan, Project, ProjectId, Task, TaskRepository};

use crate::{Database, failed};

/// 読めなかった計画の代わり。使えることにすると、プロジェクトのフォルダで動いてしまう。
pub(crate) fn unknown() -> Plan {
    let place = Place::New { branch: String::new(), base: String::new(), folder: String::new() };
    Plan { place, ..Plan::default() }
}

fn written(plan: Option<&Plan>) -> Result<Option<String>, StoreError> {
    plan.map(serde_json::to_string).transpose().map_err(failed)
}

/// 一覧の見せ方の、screen の表での名前。
const VIEW: &str = "sidebar";

fn projects(tx: &Transaction) -> rusqlite::Result<Vec<Project>> {
    tx.prepare("SELECT id, path, name, icon FROM projects ORDER BY position IS NULL, position, id")?
        .query_map([], read_project)?
        .collect()
}

fn tasks(tx: &Transaction) -> rusqlite::Result<Vec<Task>> {
    tx.prepare(
        "SELECT id, project, title, folder, pinned, archived, plan, home, label FROM tasks ORDER BY position IS NULL, position, id",
    )?
    .query_map([], read_task)?
    .collect()
}

fn read_project(row: &Row<'_>) -> rusqlite::Result<Project> {
    Ok(Project::new(ProjectId(row.get(0)?), row.get(1)?, row.get(2)?, row.get(3)?))
}

fn read_task(row: &Row<'_>) -> rusqlite::Result<Task> {
    let plan = |plan: String| serde_json::from_str::<Plan>(&plan).unwrap_or_else(|_| unknown()).into();
    let making = row.get::<_, Option<String>>(6)?.map(plan);
    let task = Task::new(TaskId(row.get(0)?), ProjectId(row.get(1)?), row.get(2)?, row.get(3)?);
    Ok(Task { pinned: row.get(4)?, archived: row.get(5)?, making, home: row.get(7)?, label: row.get(8)?, ..task })
}

/// プロジェクトと、中のタスクを消す。返すのは、消したタスク。
fn remove(tx: &Transaction, project: ProjectId) -> rusqlite::Result<Vec<TaskId>> {
    let tasks = tx
        .prepare("DELETE FROM tasks WHERE project = ?1 RETURNING id")?
        .query_map([project.0], |r| r.get(0).map(TaskId))?
        .collect::<rusqlite::Result<_>>()?;
    tx.execute("DELETE FROM projects WHERE id = ?1", [project.0])?;
    Ok(tasks)
}

impl TaskRepository for Database {
    fn load(&self) -> Result<Board, StoreError> {
        self.run(|tx| {
            let projects = projects(tx)?;
            let opened = tx.query_row("SELECT id FROM tasks WHERE opened", [], |r| r.get(0)).optional()?.map(TaskId);
            Ok(Board { projects, tasks: tasks(tx)?, opened })
        })
    }

    fn projects(&self) -> Result<Vec<Project>, StoreError> {
        self.run(projects)
    }

    fn project(&self, project: ProjectId) -> Result<Option<Project>, StoreError> {
        self.run(|tx| {
            tx.prepare_cached("SELECT id, path, name, icon FROM projects WHERE id = ?1")?
                .query_row([project.0], read_project)
                .optional()
        })
    }

    fn task_with_project_folder(&self, task: TaskId) -> Result<Option<(Task, String)>, StoreError> {
        self.run(|tx| {
            tx.prepare_cached(
                "SELECT t.id, t.project, t.title, t.folder, t.pinned, t.archived, t.plan, t.home, t.label, p.path
                 FROM tasks t JOIN projects p ON p.id = t.project WHERE t.id = ?1",
            )?
            .query_row([task.0], |row| Ok((read_task(row)?, row.get(9)?)))
            .optional()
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

    fn home_task(&self, project: ProjectId) -> Result<TaskId, StoreError> {
        self.run(|tx| {
            let known = "SELECT id FROM tasks WHERE project = ?1 AND home";
            if let Some(home) = tx.query_row(known, [project.0], |r| r.get(0)).optional()? {
                return Ok(TaskId(home));
            }
            tx.execute("INSERT INTO tasks (project, title, home) VALUES (?1, '', 1)", [project.0])?;
            Ok(TaskId(tx.last_insert_rowid()))
        })
    }

    fn settle_task(&self, task: TaskId, folder: Option<&str>, plan: Option<&Plan>) -> Result<bool, StoreError> {
        let (plan, sql) = (written(plan)?, "UPDATE tasks SET folder = ?2, plan = ?3 WHERE id = ?1");
        self.run(|tx| Ok(tx.execute(sql, (task.0, folder, &plan))? > 0))
    }

    fn rename_task(&self, task: TaskId, title: &str) -> Result<bool, StoreError> {
        self.run(|tx| Ok(tx.execute("UPDATE tasks SET title = ?2 WHERE id = ?1 AND NOT home", (task.0, title))? > 0))
    }

    fn open_task(&self, task: TaskId) -> Result<(), StoreError> {
        self.run(|tx| tx.execute("UPDATE tasks SET opened = (id = ?1) WHERE opened OR id = ?1", [task.0]).map(drop))
    }

    fn edit_tasks(&self, act: &mut dyn FnMut(&mut Vec<Task>)) -> Result<(), StoreError> {
        self.run(|tx| {
            let before = tasks(tx)?;
            let mut after = before.clone();
            act(&mut after);
            let moved = !after.iter().map(|task| task.id).eq(before.iter().map(|task| task.id));
            // 並びが同じなら同じ位置を比べる。並べ替えたときだけ、主キーで元のタスクを引けるようにする。
            let by_id = moved.then(|| before.iter().map(|task| (task.id.0, task)).collect::<HashMap<_, _>>());
            let mut save = tx.prepare("UPDATE tasks SET pinned = ?2, archived = ?3, label = ?4 WHERE id = ?1")?;
            let mut place = tx.prepare("UPDATE tasks SET position = ?2 WHERE id = ?1")?;
            for (task, i) in after.iter().zip(0i64..) {
                let old = match &by_id {
                    Some(index) => index.get(&task.id.0).copied(),
                    None => before.get(i as usize),
                };
                if old != Some(task) {
                    save.execute((task.id.0, task.pinned, task.archived, &task.label))?;
                }
                if moved {
                    place.execute((task.id.0, i))?;
                }
            }
            Ok(())
        })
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

    fn remove_empty_project(&self, project: ProjectId) -> Result<Result<Vec<TaskId>, i64>, StoreError> {
        self.run(|tx| {
            // IMMEDIATE の中で数えるので、消すまでに別の接続から追加されない
            let count = "SELECT count(*) FROM tasks WHERE project = ?1 AND NOT home";
            match tx.query_row(count, [project.0], |r| r.get(0))? {
                0 => remove(tx, project).map(Ok),
                count => Ok(Err(count)),
            }
        })
    }

    fn remove_project(&self, project: ProjectId) -> Result<Vec<TaskId>, StoreError> {
        self.run(|tx| remove(tx, project))
    }

    fn load_view(&self) -> Result<Option<String>, StoreError> {
        self.run(|tx| tx.query_row("SELECT data FROM screen WHERE part = ?1", [VIEW], |r| r.get(0)).optional())
    }

    fn save_view(&self, view: &str) -> Result<(), StoreError> {
        self.run(|tx| tx.execute("INSERT OR REPLACE INTO screen (part, data) VALUES (?1, ?2)", (VIEW, view)).map(drop))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removing_an_empty_project_cannot_take_a_task_added_since_the_last_read() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("state.db");
        let db = Database::open(&path).unwrap();
        let other = Database::open(&path).unwrap();
        let web = db.add_project("/w/web").unwrap();
        assert!(db.load().unwrap().tasks.is_empty());
        let task = other.add_task(web, "added", None).unwrap();
        assert_eq!(db.remove_empty_project(web), Ok(Err(1)));
        assert_eq!(db.load().unwrap().tasks[0].id, task);
        other.remove_task(task).unwrap();
        // プロジェクトのフォルダそのものは、何度開いても 1 つで、数えず、一緒に消える
        let home = db.home_task(web).unwrap();
        assert_eq!(other.home_task(web), Ok(home));
        assert_eq!(db.rename_task(home, "x"), Ok(false));
        let shown = Task { home: true, ..Task::new(home, web, String::new(), None) };
        assert_eq!(db.load().unwrap().tasks, std::slice::from_ref(&shown));
        assert_eq!(db.task_with_project_folder(home), Ok(Some((shown, "/w/web".into()))));
        assert_eq!(db.remove_empty_project(web), Ok(Ok(vec![home])));
        assert_eq!(other.project(web), Ok(None));
    }

    #[test]
    fn editing_tasks_only_writes_changed_states_even_when_the_order_changes() {
        let folder = tempfile::tempdir().unwrap();
        let db = Database::open(&folder.path().join("state.db")).unwrap();
        let project = db.add_project("/w/web").unwrap();
        let [a, b, c] = ["a", "b", "c"].map(|title| db.add_task(project, title, None).unwrap());
        let writes = || db.0.lock().unwrap().total_changes();

        let before = writes();
        db.edit_tasks(&mut |all| {
            all[0].pinned = true;
            all[2].archived = Some(7);
        })
        .unwrap();
        assert_eq!(writes() - before, 2);

        let before = writes();
        db.edit_tasks(&mut |all| {
            all.rotate_right(1);
            all[0].pinned = true;
        })
        .unwrap();
        assert_eq!(writes() - before, 4, "位置が 3 件とピン留めが 1 件");
        let tasks = db.load().unwrap().tasks;
        let states: Vec<_> = tasks.iter().map(|t| (t.id, t.pinned, t.archived)).collect();
        assert_eq!(states, [(c, true, Some(7)), (a, true, None), (b, false, None)]);

        let before = writes();
        db.edit_tasks(&mut |all| all.reverse()).unwrap();
        assert_eq!(writes() - before, 3, "位置だけ");
    }

    #[test]
    fn failing_to_save_the_order_rolls_back_task_states_and_positions_together() {
        let folder = tempfile::tempdir().unwrap();
        let db = Database::open(&folder.path().join("state.db")).unwrap();
        let project = db.add_project("/w/web").unwrap();
        db.add_task(project, "a", None).unwrap();
        db.add_task(project, "b", None).unwrap();
        let before = db.load().unwrap();
        db.run(|tx| {
            tx.execute_batch(
                "CREATE TEMP TRIGGER fail_second BEFORE UPDATE OF position ON tasks
                 WHEN NEW.position = 1 BEGIN SELECT RAISE(ABORT, 'stop'); END",
            )
        })
        .unwrap();
        let result = db.edit_tasks(&mut |all| {
            all.reverse();
            all[0].pinned = true;
        });
        assert!(matches!(result, Err(StoreError::Failed(_))));
        assert_eq!(db.load().unwrap(), before);
    }

    #[test]
    fn looking_up_one_entry_does_not_read_the_rest_of_the_board() {
        let folder = tempfile::tempdir().unwrap();
        let db = Database::open(&folder.path().join("state.db")).unwrap();
        let web = db.add_project("/w/web").unwrap();
        let other = db.add_project("/w/other").unwrap();
        let broken = db.add_task(other, "a", None).unwrap();
        let task = db.add_task(web, "b", None).unwrap();
        db.settle_task(task, Some("/w/tree"), Some(&unknown())).unwrap();
        assert_ne!(task.0, web.0);
        db.rename_project(web, Some("site")).unwrap();
        db.set_project_icon(web, Some("/w/icon.png")).unwrap();
        let board = db.load().unwrap();

        // 別の行に、文字列として読めないデータを入れる。一覧全体を読んでいれば失敗する。
        db.run(|tx| {
            tx.execute("UPDATE projects SET name = x'ff' WHERE id = ?1", [other.0])?;
            tx.execute("UPDATE tasks SET title = x'ff' WHERE id = ?1", [broken.0])?;
            Ok(())
        })
        .unwrap();
        assert!(matches!(db.load(), Err(StoreError::Failed(_))));
        assert!(matches!(db.project(other), Err(StoreError::Failed(_))));
        assert!(matches!(db.task_with_project_folder(broken), Err(StoreError::Failed(_))));
        assert_eq!(db.project(web), Ok(Some(board.projects[0].clone())));
        assert_eq!(db.task_with_project_folder(task), Ok(Some((board.tasks[1].clone(), "/w/web".into()))));

        db.remove_project(web).unwrap();
        assert_eq!(db.project(web), Ok(None));
        assert_eq!(db.task_with_project_folder(task), Ok(None));
    }
}
