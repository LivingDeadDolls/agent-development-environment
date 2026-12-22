//! 一覧を SQLite に保存する。

use std::{path::Path, sync::Mutex};

use kernel::TaskId;
use rusqlite::{Connection, Transaction, TransactionBehavior};
use task::{Board, Project, ProjectId, StoreError, Task, TaskRepository};

/// 表を今の形にする手順。`PRAGMA user_version` は、済んだ手順の数。
/// AUTOINCREMENT は、消した番号を使い回さないため。
const STEPS: &[&str] = &["
    CREATE TABLE projects (id INTEGER PRIMARY KEY AUTOINCREMENT, path TEXT NOT NULL UNIQUE);
    CREATE TABLE tasks (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        project INTEGER NOT NULL REFERENCES projects(id),
        title TEXT NOT NULL
    );
"];

pub struct SqliteTaskRepository {
    connection: Mutex<Connection>,
}

fn failed(e: impl std::fmt::Display) -> StoreError {
    StoreError::Failed(e.to_string())
}

impl SqliteTaskRepository {
    /// DB を開き、無ければ作る。
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder).map_err(failed)?;
        }
        let mut connection = Connection::open(path).map_err(failed)?;
        connection.pragma_update(None, "foreign_keys", true).map_err(failed)?;
        migrate(&mut connection)?;
        Ok(Self { connection: Mutex::new(connection) })
    }

    /// 版を確かめてから、1 つのトランザクションで読み書きする。開いた後に、新しい版のアプリが表を変えていることがある。
    fn run<T>(&self, act: impl FnOnce(&Transaction) -> rusqlite::Result<T>) -> Result<T, StoreError> {
        let mut connection = self.connection.lock().unwrap_or_else(|e| e.into_inner());
        let tx = connection.transaction_with_behavior(TransactionBehavior::Immediate).map_err(failed)?;
        if version(&tx)? != STEPS.len() {
            return Err(StoreError::Newer);
        }
        let result = act(&tx).map_err(failed)?;
        tx.commit().map_err(failed)?;
        Ok(result)
    }
}

/// 済んだ手順の数。
fn version(tx: &Transaction) -> Result<usize, StoreError> {
    tx.query_row("PRAGMA user_version", [], |r| r.get::<_, u32>(0)).map(|v| v as usize).map_err(failed)
}

fn migrate(connection: &mut Connection) -> Result<(), StoreError> {
    // 版を読む前にロックを取る（同時に起動した 2 つのアプリが、同じ手順を 2 回当てないように）
    let tx = connection.transaction_with_behavior(TransactionBehavior::Immediate).map_err(failed)?;
    for step in STEPS.get(version(&tx)?..).ok_or(StoreError::Newer)? {
        tx.execute_batch(step).map_err(failed)?;
    }
    tx.pragma_update(None, "user_version", STEPS.len() as u32).map_err(failed)?;
    tx.commit().map_err(failed)
}

impl TaskRepository for SqliteTaskRepository {
    fn load(&self) -> Result<Board, StoreError> {
        self.run(|tx| {
            let projects = tx
                .prepare("SELECT id, path FROM projects ORDER BY id")?
                .query_map([], |r| Ok(Project::new(ProjectId(r.get(0)?), r.get(1)?)))?
                .collect::<rusqlite::Result<_>>()?;
            let tasks = tx
                .prepare("SELECT id, project, title FROM tasks ORDER BY id")?
                .query_map([], |r| Ok(Task { id: TaskId(r.get(0)?), project: ProjectId(r.get(1)?), title: r.get(2)? }))?
                .collect::<rusqlite::Result<_>>()?;
            Ok(Board { projects, tasks })
        })
    }

    fn add_project(&self, path: &str) -> Result<ProjectId, StoreError> {
        self.run(|tx| {
            tx.execute("INSERT INTO projects (path) VALUES (?1) ON CONFLICT (path) DO NOTHING", [path])?;
            tx.query_row("SELECT id FROM projects WHERE path = ?1", [path], |r| r.get(0)).map(ProjectId)
        })
    }

    fn add_task(&self, project: ProjectId, title: &str) -> Result<TaskId, StoreError> {
        self.run(|tx| {
            tx.execute("INSERT INTO tasks (project, title) VALUES (?1, ?2)", (project.0, title))?;
            Ok(TaskId(tx.last_insert_rowid()))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_added_is_there_after_reopening() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("new/state.db");
        let db = SqliteTaskRepository::open(&path).unwrap();
        assert_eq!(db.load().unwrap(), Board::default());
        let web = db.add_project("/w/web").unwrap();
        let api = db.add_project("/w/api").unwrap();
        assert_eq!(db.add_project("/w/web").unwrap(), web);
        let task = db.add_task(api, "ログインを直す").unwrap();
        drop(db);
        assert_eq!(
            SqliteTaskRepository::open(&path).unwrap().load().unwrap(),
            Board {
                projects: vec![Project::new(web, "/w/web".into()), Project::new(api, "/w/api".into())],
                tasks: vec![Task { id: task, project: api, title: "ログインを直す".into() }],
            }
        );
    }

    #[test]
    fn a_database_from_a_newer_version_is_left_alone() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("state.db");
        Connection::open(&path).unwrap().pragma_update(None, "user_version", 99).unwrap();
        assert_eq!(SqliteTaskRepository::open(&path).err(), Some(StoreError::Newer));
        let version: i64 = Connection::open(&path).unwrap().query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(version, 99);
    }

    #[test]
    fn a_newer_app_changing_the_tables_later_stops_this_one() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("state.db");
        let db = SqliteTaskRepository::open(&path).unwrap();
        let web = db.add_project("/w/web").unwrap();
        Connection::open(&path).unwrap().pragma_update(None, "user_version", 99).unwrap();
        assert_eq!(db.load(), Err(StoreError::Newer));
        assert_eq!(db.add_task(web, "a"), Err(StoreError::Newer));
    }
}
