//! 保存していない、ファイルの直し。

use files::{Draft, Drafts};
use kernel::{StoreError, TaskId};
use rusqlite::OptionalExtension;

use crate::{Database, failed};

impl Drafts for Database {
    fn paths(&self, task: TaskId) -> Result<Vec<String>, StoreError> {
        self.run(|tx| {
            let mut all = tx.prepare("SELECT path FROM drafts WHERE task = ?1 ORDER BY path")?;
            all.query_map([task.0], |r| r.get(0))?.collect()
        })
    }

    fn load(&self, task: TaskId, path: &str) -> Result<Option<Draft>, StoreError> {
        let data: Option<String> = self.run(|tx| {
            tx.query_row("SELECT data FROM drafts WHERE task = ?1 AND path = ?2", (task.0, path), |r| r.get(0))
                .optional()
        })?;
        Ok(data.and_then(|data| serde_json::from_str(&data).ok()))
    }

    fn save(&self, task: TaskId, draft: &Draft) -> Result<(), StoreError> {
        let data = serde_json::to_string(draft).map_err(failed)?;
        self.run(|tx| {
            tx.execute(
                "INSERT OR REPLACE INTO drafts (task, path, data) SELECT id, ?2, ?3 FROM tasks WHERE id = ?1",
                (task.0, &draft.path, data),
            )
            .map(drop)
        })
    }

    fn remove(&self, task: TaskId, path: &str) -> Result<(), StoreError> {
        self.run(|tx| tx.execute("DELETE FROM drafts WHERE task = ?1 AND path = ?2", (task.0, path)).map(drop))
    }
}

#[cfg(test)]
mod tests {
    use files::Format;
    use task::TaskRepository;

    use super::*;

    #[test]
    fn a_draft_is_kept_until_it_is_removed_or_its_task_is() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("state.db");
        let db = Database::open(&path).unwrap();
        let project = db.add_project("/w/web").unwrap();
        let [a, b] = ["a", "b"].map(|title| db.add_task(project, title, None).unwrap());
        let format = Format { encoding: "Shift_JIS".into(), bom: false, crlf: true };
        let draft = |path: &str, text: &str| Draft {
            path: path.into(),
            text: text.into(),
            format: format.clone(),
            version: "1".into(),
        };
        for (task, path, text) in [(a, "x.txt", "1"), (a, "x.txt", "直し\u{0}"), (a, "y.txt", ""), (b, "x.txt", "b")]
        {
            Drafts::save(&db, task, &draft(path, text)).unwrap();
        }
        let db = Database::open(&path).unwrap();
        assert_eq!(db.paths(a).unwrap(), ["x.txt", "y.txt"]);
        assert_eq!(Drafts::load(&db, a, "x.txt").unwrap(), Some(draft("x.txt", "直し\u{0}")));
        assert_eq!(Drafts::load(&db, a, "none"), Ok(None));
        Drafts::remove(&db, a, "x.txt").unwrap();
        assert_eq!(db.paths(a).unwrap(), ["y.txt"]);
        db.remove_task(a).unwrap();
        // 消した後に届いた保存は、残さない
        Drafts::save(&db, a, &draft("x.txt", "1")).unwrap();
        assert_eq!((db.paths(a), db.paths(b).unwrap().len()), (Ok(vec![]), 1));
    }
}
