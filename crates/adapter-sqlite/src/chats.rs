//! 会話と、そのやり取り。やり取りは 1 つずつ別の行に持つ（長い会話で、最後のほうだけを読み、変わったものだけを書くため）。

use chat::{Body, Chat, ChatId, ChatRepository, Detail, Item, Notes, Numbered, Written};
use kernel::{StoreError, TaskId};
use rusqlite::OptionalExtension;

use crate::{Database, failed};

fn numbered(rows: &[(u32, String)]) -> Result<Vec<Numbered>, StoreError> {
    let item = |(number, item): &(u32, String)| {
        Ok(Numbered { number: *number, item: serde_json::from_str::<Item>(item).map_err(failed)? })
    };
    rows.iter().rev().map(item).collect()
}

impl ChatRepository for Database {
    fn load(&self) -> Result<Vec<Chat>, StoreError> {
        let last = "SELECT max(number) FROM chat_items WHERE chat = chats.id";
        let all = format!("SELECT id, task, agent, notes, ({last}) FROM chats ORDER BY id");
        let rows: Vec<(i64, i64, String, String, Option<u32>)> = self.run(|tx| {
            let read = |r: &rusqlite::Row| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?));
            tx.prepare(&all)?.query_map([], read)?.collect()
        })?;
        let chat = |(id, task, agent, notes, last): (i64, i64, String, String, Option<u32>)| {
            // 1 つ読めなくても、ほかの会話は開けるようにする
            let notes = serde_json::from_str::<Notes>(&notes);
            let notes = notes.inspect_err(|e| log::error!("chat {id} cannot be read: {e}")).ok()?;
            Some(Chat { id: ChatId(id), task: TaskId(task), agent, notes, last: last.unwrap_or_default() })
        };
        Ok(rows.into_iter().filter_map(chat).collect())
    }

    fn add(&self, task: TaskId, agent: &str) -> Result<ChatId, StoreError> {
        self.run(|tx| {
            tx.execute("INSERT INTO chats (task, agent, notes) VALUES (?1, ?2, '{}')", (task.0, agent))?;
            Ok(ChatId(tx.last_insert_rowid()))
        })
    }

    fn save(&self, chat: ChatId, notes: &Notes, items: &[Written]) -> Result<(), StoreError> {
        let notes = serde_json::to_string(notes).map_err(failed)?;
        let row = |Written { number, item, detail }: &Written| {
            let detail = detail.map(serde_json::to_string).transpose()?;
            Ok((*number, serde_json::to_string(item)?, detail))
        };
        let rows = items.iter().map(row).collect::<serde_json::Result<Vec<_>>>().map_err(failed)?;
        self.run(|tx| {
            if tx.execute("UPDATE chats SET notes = ?2 WHERE id = ?1", (chat.0, notes))? == 0 {
                return Ok(());
            }
            let mut write = tx.prepare(
                "INSERT INTO chat_items (chat, number, item, detail) VALUES (?1, ?2, ?3, ?4)
                ON CONFLICT (chat, number) DO UPDATE SET item = excluded.item, detail = ifnull(excluded.detail, detail)",
            )?;
            rows.iter()
                .try_for_each(|(number, item, detail)| write.execute((chat.0, number, item, detail)).map(drop))
        })
    }

    fn items(&self, chat: ChatId, before: u32, count: u32) -> Result<Vec<Numbered>, StoreError> {
        let last = "SELECT number, item FROM chat_items WHERE chat = ?1 AND number < ?2 ORDER BY number DESC LIMIT ?3";
        let rows: Vec<(u32, String)> = self.run(|tx| {
            tx.prepare(last)?.query_map((chat.0, before, count), |r| Ok((r.get(0)?, r.get(1)?)))?.collect()
        })?;
        numbered(&rows)
    }

    fn detail(&self, chat: ChatId, number: u32) -> Result<Option<Detail>, StoreError> {
        let one = "SELECT detail FROM chat_items WHERE chat = ?1 AND number = ?2";
        let detail: Option<Option<String>> =
            self.run(|tx| tx.query_row(one, (chat.0, number), |r| r.get(0)).optional())?;
        detail.flatten().map(|detail| serde_json::from_str(&detail).map_err(failed)).transpose()
    }

    fn remove(&self, chat: ChatId) -> Result<(), StoreError> {
        self.run(|tx| tx.execute("DELETE FROM chats WHERE id = ?1", [chat.0]).map(drop))
    }

    fn sent(&self, chat: ChatId, before: u32, count: u32) -> Result<Vec<Numbered>, StoreError> {
        let last = "SELECT number, item FROM chat_items
            WHERE chat = ?1 AND number < ?2 AND item ->> 'type' = 'user' ORDER BY number DESC LIMIT ?3";
        let rows: Vec<(u32, String)> = self.run(|tx| {
            tx.prepare(last)?.query_map((chat.0, before, count), |r| Ok((r.get(0)?, r.get(1)?)))?.collect()
        })?;
        numbered(&rows)
    }

    fn put_body(&self, chat: ChatId, id: u32, Body { mime, data, small }: &Body) -> Result<(), StoreError> {
        // 書いた後、番号を保存する前に落ちていれば、同じ番号の古いものが残っている
        let put = "INSERT OR REPLACE INTO chat_bodies (chat, id, mime, small, data) VALUES (?1, ?2, ?3, ?4, ?5)";
        self.run(|tx| tx.execute(put, (chat.0, id, mime, small, data)).map(drop))
    }

    fn body(&self, chat: ChatId, id: u32) -> Result<Option<Body>, StoreError> {
        let one = "SELECT mime, small, data FROM chat_bodies WHERE chat = ?1 AND id = ?2";
        let read = |r: &rusqlite::Row| Ok(Body { mime: r.get(0)?, small: r.get(1)?, data: r.get(2)? });
        self.run(|tx| tx.query_row(one, (chat.0, id), read).optional())
    }

    fn small(&self, chat: ChatId, id: u32) -> Result<Option<String>, StoreError> {
        let one = "SELECT small FROM chat_bodies WHERE chat = ?1 AND id = ?2";
        self.run(|tx| tx.query_row(one, (chat.0, id), |r| r.get(0)).optional())
    }

    fn remove_body(&self, chat: ChatId, id: u32) -> Result<(), StoreError> {
        self.run(|tx| tx.execute("DELETE FROM chat_bodies WHERE chat = ?1 AND id = ?2", (chat.0, id)).map(drop))
    }

    fn move_bodies(&self, from: ChatId, to: ChatId) -> Result<(), StoreError> {
        self.run(|tx| tx.execute("UPDATE chat_bodies SET chat = ?2 WHERE chat = ?1", (from.0, to.0)).map(drop))
    }
}

#[cfg(test)]
mod tests {
    use task::TaskRepository;

    use super::*;

    fn said(text: &str) -> Item {
        Item::Agent { text: text.into() }
    }

    #[test]
    fn only_the_end_of_a_long_chat_is_read_and_it_goes_away_with_its_task() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("state.db");
        let db = Database::open(&path).unwrap();
        let project = db.add_project("/w/web").unwrap();
        let [task, other] = ["a", "b"].map(|title| db.add_task(project, title, None).unwrap());
        let [chat, kept] = [task, other].map(|task| ChatRepository::add(&db, task, "x").unwrap());
        let items: Vec<_> = (1..=5000).map(|n| said(&n.to_string())).collect();
        let detail = Detail { input: "in".into(), ..Detail::default() };
        let all: Vec<_> = (1..)
            .zip(&items)
            .map(|(number, item)| Written { number, item, detail: (number == 4999).then_some(&detail) })
            .collect();
        let notes = Notes { title: "題".into(), session: Some("s".into()), ..Notes::default() };
        ChatRepository::save(&db, chat, &notes, &all).unwrap();
        // 中身を渡さずに書いても、前の中身は残る
        let changed = said("変えた");
        ChatRepository::save(&db, chat, &notes, &[Written { number: 4999, item: &changed, detail: None }]).unwrap();
        drop(db);

        let db = Database::open(&path).unwrap();
        let loaded = ChatRepository::load(&db).unwrap();
        assert_eq!(loaded[0], Chat { id: chat, task, agent: "x".into(), notes, last: 5000 });
        assert_eq!((loaded[1].id, loaded[1].last), (kept, 0));
        let numbers = |before, count| -> Vec<_> {
            db.items(chat, before, count).unwrap().into_iter().map(|one| one.number).collect()
        };
        assert_eq!((numbers(u32::MAX, 2), numbers(3, 10)), (vec![4999, 5000], vec![1, 2]));
        assert_eq!(db.items(chat, 5000, 1).unwrap()[0].item, changed);
        assert_eq!((db.detail(chat, 4999), db.detail(chat, 1)), (Ok(Some(detail)), Ok(None)));
        db.remove_task(task).unwrap();
        assert_eq!(ChatRepository::load(&db).unwrap().len(), 1);
        assert_eq!(db.items(chat, u32::MAX, 10), Ok(vec![]));
        // 消した後に届いた保存は、残さない
        ChatRepository::save(&db, chat, &Notes::default(), &[Written { number: 1, item: &said("x"), detail: None }])
            .unwrap();
        assert_eq!(db.items(chat, u32::MAX, 10), Ok(vec![]));
        ChatRepository::remove(&db, kept).unwrap();
        assert!(ChatRepository::load(&db).unwrap().is_empty());
    }

    #[test]
    fn what_is_attached_belongs_to_one_chat_and_goes_away_with_it() {
        let folder = tempfile::tempdir().unwrap();
        let db = Database::open(&folder.path().join("state.db")).unwrap();
        let project = db.add_project("/w/web").unwrap();
        let task = db.add_task(project, "a", None).unwrap();
        let [one, two] = ["x", "y"].map(|agent| ChatRepository::add(&db, task, agent).unwrap());
        let body = |data: &str| Body { mime: "image/png".into(), data: data.into(), small: "s".into() };
        for (id, data) in [(1, "old"), (1, "new"), (2, "b")] {
            db.put_body(one, id, &body(data)).unwrap();
        }
        assert_eq!((db.body(one, 1), db.body(two, 1)), (Ok(Some(body("new"))), Ok(None)));
        assert_eq!((db.small(one, 1), db.small(two, 1)), (Ok(Some("s".into())), Ok(None)));
        db.remove_body(one, 2).unwrap();
        db.move_bodies(one, two).unwrap();
        assert_eq!([db.body(one, 1), db.body(two, 1), db.body(two, 2)], [Ok(None), Ok(Some(body("new"))), Ok(None)]);
        ChatRepository::remove(&db, two).unwrap();
        assert_eq!(db.body(two, 1), Ok(None));
    }

    #[test]
    fn only_what_the_user_asked_is_found() {
        let folder = tempfile::tempdir().unwrap();
        let db = Database::open(&folder.path().join("state.db")).unwrap();
        let project = db.add_project("/w/web").unwrap();
        let task = db.add_task(project, "a", None).unwrap();
        let chat = ChatRepository::add(&db, task, "x").unwrap();
        let asked = |text: &str| Item::User { text: text.into(), attachments: vec![] };
        let items = [asked("1"), said("user"), asked("2"), said("x"), asked("3")];
        let all: Vec<_> = (1..).zip(&items).map(|(number, item)| Written { number, item, detail: None }).collect();
        ChatRepository::save(&db, chat, &Notes::default(), &all).unwrap();
        let numbers = |before, count| -> Vec<_> {
            db.sent(chat, before, count).unwrap().into_iter().map(|one| one.number).collect()
        };
        assert_eq!((numbers(u32::MAX, 2), numbers(3, 9), numbers(1, 9)), (vec![3, 5], vec![1], vec![]));
    }

    #[test]
    fn a_chat_that_cannot_be_read_does_not_hide_the_others() {
        let folder = tempfile::tempdir().unwrap();
        let db = Database::open(&folder.path().join("state.db")).unwrap();
        let project = db.add_project("/w/web").unwrap();
        let task = db.add_task(project, "a", None).unwrap();
        let [broken, fine] = ["x", "y"].map(|agent| ChatRepository::add(&db, task, agent).unwrap());
        let cut = "UPDATE chats SET notes = '{' WHERE id = ?1";
        db.0.lock().unwrap().execute(cut, [broken.0]).unwrap();
        let loaded = ChatRepository::load(&db).unwrap();
        assert_eq!(loaded.iter().map(|chat| chat.id).collect::<Vec<_>>(), [fine]);
    }
}
