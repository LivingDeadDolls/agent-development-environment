//! SQLite のファイルを見る。書き込まず、横に別のファイルも作らない。

use std::{
    path::Path,
    time::{Duration, Instant},
};

use rusqlite::{Connection, OpenFlags, Result, types::ValueRef};
use serde::Serialize;

/// これより長くかかる問い合わせは、やめる（重いビューなど）
const LIMIT: Duration = Duration::from_secs(5);
/// 1 つの値で返す長さ（文字の数）
const WIDE: usize = 1000;

/// 表かビュー。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DataTable {
    pub name: String,
    pub view: bool,
}

/// 値 1 つ。文字でないものは、大きさだけ。
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Cell {
    Text(String),
    Null,
    Blob { bytes: usize },
}

/// 続いた行。
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DataRows {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<Cell>>,
}

fn open(file: &Path) -> Result<Connection> {
    // 書き込み中のもの（-wal）があれば、それも合わせて読む。無ければ、ロックも、横のファイルも作らせない
    let writing = |suffix: &str| {
        let mut name = file.as_os_str().to_owned();
        name.push(suffix);
        Path::new(&name).metadata().is_ok_and(|info| info.len() > 0)
    };
    let how = if writing("-wal") { "mode=ro" } else { "immutable=1" };
    let path = file.to_string_lossy().replace('%', "%25").replace('?', "%3f").replace('#', "%23");
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let connection = Connection::open_with_flags(format!("file:{path}?{how}"), flags)?;
    // 誰が作ったか分からないファイル。中に書かれた式に、勝手なことをさせない
    connection.execute_batch("PRAGMA trusted_schema = OFF; PRAGMA query_only = ON; PRAGMA cell_size_check = ON")?;
    let start = Instant::now();
    connection.progress_handler(10_000, Some(move || start.elapsed() > LIMIT))?;
    Ok(connection)
}

/// 表の一覧（名前の順）。
pub fn tables(file: &Path) -> Result<Vec<DataTable>> {
    let connection = open(file)?;
    let mut all = connection.prepare(
        "SELECT name, type = 'view' FROM sqlite_schema WHERE type IN ('table', 'view') AND name NOT LIKE 'sqlite\\_%' ESCAPE '\\' ORDER BY name",
    )?;
    all.query_map([], |row| Ok(DataTable { name: row.get(0)?, view: row.get(1)? }))?.collect()
}

/// 表の、`from`（0 から）からの行。
pub fn rows(file: &Path, table: &str, from: usize, count: usize) -> Result<DataRows> {
    let connection = open(file)?;
    let name = table.replace('"', "\"\"");
    let mut asked = connection.prepare(&format!("SELECT * FROM \"{name}\" LIMIT ?1 OFFSET ?2"))?;
    let columns: Vec<String> = asked.column_names().into_iter().map(str::to_owned).collect();
    let width = columns.len();
    let cell = |value: ValueRef| match value {
        ValueRef::Null => Cell::Null,
        ValueRef::Integer(number) => Cell::Text(number.to_string()),
        ValueRef::Real(number) => Cell::Text(number.to_string()),
        ValueRef::Text(text) => Cell::Text(String::from_utf8_lossy(text).chars().take(WIDE).collect()),
        ValueRef::Blob(bytes) => Cell::Blob { bytes: bytes.len() },
    };
    let row = |row: &rusqlite::Row| (0..width).map(|i| row.get_ref(i).map(cell)).collect::<Result<Vec<_>>>();
    let rows = asked.query_map((count as i64, from as i64), row)?.collect::<Result<Vec<_>>>()?;
    Ok(DataRows { columns, rows })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn tables_are_read_without_leaving_anything_beside_the_file() {
        let folder = tempfile::tempdir().unwrap();
        let at = folder.path().join("a b?.db");
        let own = Connection::open(&at).unwrap();
        own.execute_batch(
            "CREATE TABLE \"変な\"\"名前\" (id INTEGER PRIMARY KEY, name TEXT, data BLOB, size REAL);
            INSERT INTO \"変な\"\"名前\" VALUES (1, 'a', x'0102', 1.5), (2, NULL, NULL, NULL), (3, 'c', x'', 2);
            CREATE VIEW names AS SELECT name FROM \"変な\"\"名前\";",
        )
        .unwrap();
        drop(own);
        let names = ["names", "変な\"名前"].map(str::to_owned);
        let found = tables(&at).unwrap();
        assert_eq!(
            found,
            [(&names[0], true), (&names[1], false)].map(|(name, view)| DataTable { name: name.clone(), view })
        );
        let text = |text: &str| Cell::Text(text.into());
        let read = rows(&at, &names[1], 0, 2).unwrap();
        assert_eq!(read.columns, ["id", "name", "data", "size"]);
        assert_eq!(
            read.rows,
            [
                vec![text("1"), text("a"), Cell::Blob { bytes: 2 }, text("1.5")],
                vec![text("2"), Cell::Null, Cell::Null, Cell::Null]
            ]
        );
        assert_eq!(rows(&at, "names", 2, 9).unwrap().rows, [[text("c")]]);
        assert!(rows(&at, "none", 0, 1).is_err());
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);
        fs::write(folder.path().join("text.db"), "not a database").unwrap();
        assert!(tables(&folder.path().join("text.db")).is_err());
    }

    #[test]
    fn what_is_still_being_written_is_read_too() {
        let folder = tempfile::tempdir().unwrap();
        let at = folder.path().join("a.db");
        let own = Connection::open(&at).unwrap();
        own.execute_batch("PRAGMA journal_mode = WAL; CREATE TABLE a (x); INSERT INTO a VALUES (1)").unwrap();
        assert_eq!(rows(&at, "a", 0, 9).unwrap().rows.len(), 1);
        own.execute_batch("INSERT INTO a VALUES (2)").unwrap();
        assert_eq!(rows(&at, "a", 0, 9).unwrap().rows.len(), 2);
    }

    #[test]
    fn a_view_that_never_ends_is_given_up() {
        let folder = tempfile::tempdir().unwrap();
        let at = folder.path().join("a.db");
        let own = Connection::open(&at).unwrap();
        own.execute_batch(
            "CREATE VIEW slow AS WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n) SELECT max(i) FROM n",
        )
        .unwrap();
        drop(own);
        assert!(rows(&at, "slow", 0, 1).is_err());
    }
}
