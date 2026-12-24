//! レビューの記録。1 つのタスクのものを、まとめて JSON で持つ（いつも丸ごと読み書きし、中を検索しないため）。

use changes::{Review, ReviewRepository};
use kernel::{StoreError, TaskId};
use rusqlite::OptionalExtension;

use crate::{Database, failed};

impl ReviewRepository for Database {
    fn load(&self, task: TaskId) -> Result<Option<Review>, StoreError> {
        let data: Option<String> =
            self.run(|tx| tx.query_row("SELECT data FROM reviews WHERE task = ?1", [task.0], |r| r.get(0)).optional())?;
        data.map(|data| serde_json::from_str(&data).map_err(failed)).transpose()
    }

    fn save(&self, task: TaskId, review: &Review) -> Result<(), StoreError> {
        let data = serde_json::to_string(review).map_err(failed)?;
        let put = "INSERT OR REPLACE INTO reviews (task, data) SELECT id, ?2 FROM tasks WHERE id = ?1";
        self.run(|tx| tx.execute(put, (task.0, data)).map(drop))
    }
}
