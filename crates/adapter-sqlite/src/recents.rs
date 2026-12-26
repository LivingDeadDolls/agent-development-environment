//! 最近開いたファイル。

use files::Recents;
use kernel::{StoreError, TaskId};

use crate::Database;

/// 1 つのタスクで覚える数。
const MOST: u32 = 50;

impl Recents for Database {
    fn note(&self, task: TaskId, path: &str) -> Result<(), StoreError> {
        self.run(|tx| {
            tx.execute(
                "INSERT OR REPLACE INTO recent_files (task, path, turn)
                SELECT id, ?2, (SELECT coalesce(max(turn), 0) + 1 FROM recent_files WHERE task = ?1) FROM tasks WHERE id = ?1",
                (task.0, path),
            )?;
            let old = "SELECT max(turn) - ?2 FROM recent_files WHERE task = ?1";
            tx.execute(&format!("DELETE FROM recent_files WHERE task = ?1 AND turn <= ({old})"), (task.0, MOST)).map(drop)
        })
    }

    fn list(&self, task: TaskId) -> Result<Vec<String>, StoreError> {
        self.run(|tx| {
            let mut all = tx.prepare("SELECT path FROM recent_files WHERE task = ?1 ORDER BY turn DESC")?;
            all.query_map([task.0], |r| r.get(0))?.collect()
        })
    }
}

#[cfg(test)]
mod tests {
    use task::TaskRepository;

    use super::*;

    #[test]
    fn the_newest_are_kept_in_order_until_their_task_is_removed() {
        let folder = tempfile::tempdir().unwrap();
        let db = Database::open(&folder.path().join("state.db")).unwrap();
        let project = db.add_project("/w/web").unwrap();
        let [a, b] = ["a", "b"].map(|title| db.add_task(project, title, None).unwrap());
        for path in ["x", "y", "x", "z"] {
            db.note(a, path).unwrap();
        }
        db.note(b, "only").unwrap();
        assert_eq!(
            (db.list(a).unwrap(), db.list(b).unwrap()),
            (vec!["z".into(), "x".into(), "y".into()], vec!["only".into()])
        );
        for i in 0..60 {
            db.note(a, &format!("{i}")).unwrap();
        }
        let all = db.list(a).unwrap();
        assert_eq!((all.len(), &*all[0], &*all[49]), (50, "59", "10"));
        db.remove_task(a).unwrap();
        db.note(a, "late").unwrap();
        assert_eq!((db.list(a), db.list(b).unwrap().len()), (Ok(vec![]), 1));
    }
}
