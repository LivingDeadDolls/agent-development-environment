//! アプリの中のブラウザーで見たページと、サイトごとに覚えること。

use browser::{Records, Site, Visit};
use kernel::StoreError;
use rusqlite::OptionalExtension;

use crate::{Database, failed};

/// 残しておく、見たページの数。
const KEPT: u32 = 5000;

impl Records for Database {
    fn visit(&self, url: &str, title: &str, at: i64) -> Result<(), StoreError> {
        self.run(|tx| {
            tx.execute(
                "INSERT INTO visits (url, title, count, last) VALUES (?1, ?2, 1, ?3)
                ON CONFLICT (url) DO UPDATE SET title = excluded.title, last = excluded.last,
                    count = count + (excluded.last - last > 10)",
                (url, title, at),
            )?;
            let old = "SELECT url FROM visits ORDER BY last DESC LIMIT -1 OFFSET ?1";
            tx.execute(&format!("DELETE FROM visits WHERE url IN ({old})"), [KEPT]).map(drop)
        })
    }

    fn visits(&self, most: u32) -> Result<Vec<Visit>, StoreError> {
        let all = "SELECT url, title, count, last FROM visits ORDER BY last DESC LIMIT ?1";
        let read =
            |r: &rusqlite::Row| Ok(Visit { url: r.get(0)?, title: r.get(1)?, count: r.get(2)?, last: r.get(3)? });
        self.run(|tx| tx.prepare(all)?.query_map([most], read)?.collect())
    }

    fn forget_visits(&self, since: i64, url: Option<&str>) -> Result<(), StoreError> {
        let gone = "DELETE FROM visits WHERE last >= ?1 AND (?2 IS NULL OR url = ?2)";
        self.run(|tx| tx.execute(gone, (since, url)).map(drop))
    }

    fn site(&self, origin: &str) -> Result<Site, StoreError> {
        let one = "SELECT data FROM sites WHERE origin = ?1";
        let data: Option<String> = self.run(|tx| tx.query_row(one, [origin], |r| r.get(0)).optional())?;
        // 読めないもの（手で書き換えたなど）は、覚えていないことにする
        Ok(data.and_then(|data| serde_json::from_str(&data).ok()).unwrap_or_default())
    }

    fn save_site(&self, origin: &str, site: &Site) -> Result<(), StoreError> {
        if *site == Site::default() {
            return self.run(|tx| tx.execute("DELETE FROM sites WHERE origin = ?1", [origin]).map(drop));
        }
        let data = serde_json::to_string(site).map_err(failed)?;
        let write =
            "INSERT INTO sites (origin, data) VALUES (?1, ?2) ON CONFLICT (origin) DO UPDATE SET data = excluded.data";
        self.run(|tx| tx.execute(write, (origin, data)).map(drop))
    }

    fn sites(&self) -> Result<Vec<(String, Site)>, StoreError> {
        let rows: Vec<(String, String)> = self.run(|tx| {
            let read = |r: &rusqlite::Row| Ok((r.get(0)?, r.get(1)?));
            tx.prepare("SELECT origin, data FROM sites ORDER BY origin")?.query_map([], read)?.collect()
        })?;
        Ok(rows.into_iter().filter_map(|(origin, data)| Some((origin, serde_json::from_str(&data).ok()?))).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visits_are_merged_by_address_and_forgotten_by_time() {
        let folder = tempfile::tempdir().unwrap();
        let db = Database::open(&folder.path().join("state.db")).unwrap();
        for (url, title, at) in [("a", "", 100), ("b", "B", 101), ("a", "A", 102), ("a", "A", 200)] {
            db.visit(url, title, at).unwrap();
        }
        let seen = |db: &Database| -> Vec<_> {
            db.visits(9).unwrap().into_iter().map(|one| (one.url, one.title, one.count, one.last)).collect()
        };
        let a = ("a".into(), "A".into(), 2, 200);
        assert_eq!(seen(&db), [a.clone(), ("b".into(), "B".into(), 1, 101)], "題が後から届いても、1 回");
        db.forget_visits(150, None).unwrap();
        assert_eq!(seen(&db).len(), 1);
        db.forget_visits(0, Some("x")).unwrap();
        db.forget_visits(0, Some("b")).unwrap();
        assert_eq!(seen(&db), []);
    }

    #[test]
    fn what_is_remembered_about_a_site_goes_away_when_it_is_emptied() {
        let folder = tempfile::tempdir().unwrap();
        let db = Database::open(&folder.path().join("state.db")).unwrap();
        assert_eq!(db.site("https://a.example"), Ok(Site::default()));
        let mut site = Site { zoom: Some(150), ..Site::default() };
        site.allows.insert("camera".into(), false);
        db.save_site("https://a.example", &site).unwrap();
        assert_eq!(db.sites(), Ok(vec![("https://a.example".into(), site)]));
        db.save_site("https://a.example", &Site::default()).unwrap();
        assert_eq!(db.sites(), Ok(vec![]));
    }
}
