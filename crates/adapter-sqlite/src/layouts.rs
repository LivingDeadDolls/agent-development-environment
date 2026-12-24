//! タブと分割の並び。1 つのタスクの並びを、まとめて JSON で持つ（いつも丸ごと読み書きし、中を検索しないため）。

use kernel::{StoreError, TaskId};
use layout::{Layout, LayoutRepository};
use rusqlite::OptionalExtension;

use crate::{Database, failed};

impl LayoutRepository for Database {
    fn load(&self, task: TaskId) -> Result<Option<Layout>, StoreError> {
        let data: Option<String> =
            self.run(|tx| tx.query_row("SELECT data FROM layouts WHERE task = ?1", [task.0], |r| r.get(0)).optional())?;
        data.map(|data| serde_json::from_str(&data).map_err(failed)).transpose()
    }

    fn save(&self, task: TaskId, layout: &Layout) -> Result<(), StoreError> {
        let data = serde_json::to_string(layout).map_err(failed)?;
        // 分割が深すぎると、書けても読めず、そのタスクを開けなくなる
        serde_json::from_str::<Layout>(&data).map_err(failed)?;
        self.run(|tx| {
            tx.execute(
                "INSERT OR REPLACE INTO layouts (task, data) SELECT id, ?2 FROM tasks WHERE id = ?1",
                (task.0, data),
            )
            .map(drop)
        })
    }
}
