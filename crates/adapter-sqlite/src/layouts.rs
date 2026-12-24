//! タブと分割の並び。1 つのタスクの並びを、まとめて JSON で持つ（いつも丸ごと読み書きし、中を検索しないため）。

use kernel::{StoreError, TaskId};
use layout::{Layout, LayoutRepository, Panel};
use rusqlite::OptionalExtension;

use crate::{Database, failed};

/// サイドパネルの、screen の表での名前。
const PANEL: &str = "panel";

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
    fn load_panel(&self) -> Result<Option<Panel>, StoreError> {
        let data: Option<String> =
            self.run(|tx| tx.query_row("SELECT data FROM screen WHERE part = ?1", [PANEL], |r| r.get(0)).optional())?;
        Ok(data.and_then(|data| serde_json::from_str(&data).ok()))
    }

    fn save_panel(&self, panel: &Panel) -> Result<(), StoreError> {
        let data = serde_json::to_string(panel).map_err(failed)?;
        self.run(|tx| tx.execute("INSERT OR REPLACE INTO screen (part, data) VALUES (?1, ?2)", (PANEL, data)).map(drop))
    }
}
