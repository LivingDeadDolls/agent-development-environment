//! 一覧と並びを SQLite に保存する。

mod chats;
mod drafts;
mod layouts;
mod pages;
mod recents;
mod reviews;
mod tasks;

use std::{
    fs::{File, TryLockError},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use kernel::StoreError;
use rusqlite::{Connection, ErrorCode, Transaction, TransactionBehavior};

/// 表を今の形にする手順。`PRAGMA user_version` は、済んだ手順の数。
/// AUTOINCREMENT は、消した番号を使い回さないため。position は、並べ替えた後に足したものでは NULL。
const STEPS: &[&str] = &[
    "
    CREATE TABLE projects (id INTEGER PRIMARY KEY AUTOINCREMENT, path TEXT NOT NULL UNIQUE);
    CREATE TABLE tasks (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        project INTEGER NOT NULL REFERENCES projects(id),
        title TEXT NOT NULL
    );
",
    "
    CREATE TABLE layouts (task INTEGER PRIMARY KEY REFERENCES tasks(id) ON DELETE CASCADE, data TEXT NOT NULL);
",
    "ALTER TABLE projects ADD COLUMN position INTEGER",
    // 表は変わらず、layouts.data の形が変わった（読むときに直す。`layout` の saved.rs）。前の版は、新しい形を空の並びと読んで
    // 上書きするので、開かせない
    "",
    // 最後に開いたタスクだけが 1
    "ALTER TABLE tasks ADD COLUMN opened INTEGER NOT NULL DEFAULT 0",
    // タスクだけの作業フォルダ。NULL なら、プロジェクトのフォルダ
    "ALTER TABLE tasks ADD COLUMN folder TEXT",
    // 利用者が決めた表示名と、一覧に出す画像の絶対パス。NULL なら、自動
    "ALTER TABLE projects ADD COLUMN name TEXT; ALTER TABLE projects ADD COLUMN icon TEXT",
    // 表は変わらず、layouts.data のペインに、ターミナルでない種類と、見せているもの（data）が入るようになった。
    // 前の版は、知らない種類のタブを描けず、そのタスクの画面が出なくなるので、開かせない
    "",
    // どのタスクでも同じ、画面の部分ごとの状態（右のサイドパネル、一覧の見せ方など）。data は JSON
    "CREATE TABLE screen (part TEXT PRIMARY KEY, data TEXT NOT NULL)",
    // 会話。detail は大きいことがあるので、一覧を読むときに触らないように、後ろの列に分ける
    "
    CREATE TABLE chats (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        task INTEGER NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
        agent TEXT NOT NULL,
        notes TEXT NOT NULL
    );
    CREATE TABLE chat_items (
        chat INTEGER NOT NULL REFERENCES chats(id) ON DELETE CASCADE,
        number INTEGER NOT NULL,
        item TEXT NOT NULL,
        detail TEXT,
        PRIMARY KEY (chat, number)
    );
",
    // タスクの並び・ピン留め・片付けた時刻（UNIX 秒）
    "ALTER TABLE tasks ADD COLUMN position INTEGER;
    ALTER TABLE tasks ADD COLUMN pinned INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE tasks ADD COLUMN archived INTEGER",
    // 差分のレビューの記録（メモなど）。data は JSON
    "CREATE TABLE reviews (task INTEGER PRIMARY KEY REFERENCES tasks(id) ON DELETE CASCADE, data TEXT NOT NULL)",
    // 保存していない、ファイルの直し（data は JSON）と、最近開いたファイル（turn の大きいほうが新しい）
    "CREATE TABLE drafts (
        task INTEGER NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
        path TEXT NOT NULL,
        data TEXT NOT NULL,
        PRIMARY KEY (task, path)
    );
    CREATE TABLE recent_files (
        task INTEGER NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
        path TEXT NOT NULL,
        turn INTEGER NOT NULL,
        PRIMARY KEY (task, path)
    )",
    // まだ使えないタスクの、残っていること（JSON）。使えるなら NULL
    "ALTER TABLE tasks ADD COLUMN plan TEXT",
    // スヌーズが終わる時刻（0 なら、決めていない）・未読・知らせない・状態・メモ・最後に動いた時刻。前からあるタスクは、今動いたことにする
    // （自動で片付けるまでの日数を、これから数える）
    "ALTER TABLE tasks ADD COLUMN snoozed INTEGER;
    ALTER TABLE tasks ADD COLUMN unread INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE tasks ADD COLUMN muted INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE tasks ADD COLUMN state TEXT NOT NULL DEFAULT '';
    ALTER TABLE tasks ADD COLUMN note TEXT NOT NULL DEFAULT '';
    ALTER TABLE tasks ADD COLUMN active INTEGER NOT NULL DEFAULT 0;
    UPDATE tasks SET active = unixepoch()",
    // 入れ子の親・CLI から足したか・名前を中の題に合わせるか。プロジェクトは、まとめて出すグループの名前
    "ALTER TABLE tasks ADD COLUMN parent INTEGER;
    ALTER TABLE tasks ADD COLUMN by_cli INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE tasks ADD COLUMN auto INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE projects ADD COLUMN grouped TEXT NOT NULL DEFAULT ''",
    // アプリの中のブラウザーで見たページと、サイトごとに覚えること。data は JSON
    "
    CREATE TABLE visits (url TEXT PRIMARY KEY, title TEXT NOT NULL, count INTEGER NOT NULL, last INTEGER NOT NULL);
    CREATE INDEX visits_last ON visits (last);
    CREATE TABLE sites (origin TEXT PRIMARY KEY, data TEXT NOT NULL);
",
    // 会話の添付の中身。画像は base64
    "
    CREATE TABLE chat_bodies (
        chat INTEGER NOT NULL REFERENCES chats(id) ON DELETE CASCADE,
        id INTEGER NOT NULL,
        mime TEXT NOT NULL,
        small TEXT NOT NULL,
        data TEXT NOT NULL,
        PRIMARY KEY (chat, id)
    );
",
    // 会話を戻したときに取っておいたやり取りの、まとまりの番号。見えているものは NULL
    "ALTER TABLE chat_items ADD COLUMN aside INTEGER",
    // サブエージェントの中のやり取りなら、そのサブエージェントの番号
    "ALTER TABLE chat_items ADD COLUMN within INTEGER",
];

/// 開いた DB。責務ごとの保存先（port）を、これ 1 つで実装する。写しは、同じ接続を使う。
#[derive(Clone)]
pub struct Database(Arc<Mutex<Connection>>);

fn failed(e: impl std::fmt::Display) -> StoreError {
    StoreError::Failed(e.to_string())
}

/// `path` は DB の場所。空きがほとんど無いと、SQLite は隣にファイルを作れず、壊れているときと同じエラーを返すので、書いてみて見分ける。
fn refused(e: rusqlite::Error, path: &Path) -> StoreError {
    let probe = path.with_extension("probe");
    let no_room = || {
        let tried = std::fs::write(&probe, [1; 64 * 1024]);
        let _ = std::fs::remove_file(&probe);
        tried.is_err_and(|e| e.kind() == std::io::ErrorKind::StorageFull)
    };
    match e.sqlite_error_code() {
        Some(ErrorCode::DiskFull) => StoreError::Full,
        Some(ErrorCode::CannotOpen | ErrorCode::SystemIoFailure) if no_room() => StoreError::Full,
        _ => failed(e),
    }
}

/// この DB を使う番を取る。`open` の前に取り、アプリが終わるまで持つ。ほかのアプリが持っていたら `InUse`。
/// 2 つで開くと、片方が知らないタスクを、作業ごと消せてしまう。DB を開けなくても手放さない（端末ホストの番も兼ねる）。
pub fn take_turn(path: &Path) -> Result<File, StoreError> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).map_err(failed)?;
    }
    let turn = File::create(path.with_extension("lock")).map_err(failed)?;
    turn.try_lock().map_err(|e| match e {
        TryLockError::WouldBlock => StoreError::InUse,
        TryLockError::Error(e) => failed(e),
    })?;
    Ok(turn)
}

impl Database {
    /// DB を開き、無ければ作る。
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        let mut connection = Connection::open(path).map_err(|e| refused(e, path))?;
        migrate(&mut connection, STEPS)?;
        Ok(Self(Arc::new(Mutex::new(connection))))
    }

    /// 版を確かめてから、1 つのトランザクションで読み書きする。開いた後に、新しい版のアプリが表を変えていることがある。
    fn run<T>(&self, act: impl FnOnce(&Transaction) -> rusqlite::Result<T>) -> Result<T, StoreError> {
        let mut connection = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let path = PathBuf::from(connection.path().unwrap_or_default());
        let refused = |e| refused(e, &path);
        let tx = connection.transaction_with_behavior(TransactionBehavior::Immediate).map_err(refused)?;
        if version(&tx)? != STEPS.len() {
            return Err(StoreError::Newer);
        }
        let result = act(&tx).map_err(refused)?;
        tx.commit().map_err(refused)?;
        Ok(result)
    }
}

/// 済んだ手順の数。
fn version(tx: &Transaction) -> Result<usize, StoreError> {
    tx.query_row("PRAGMA user_version", [], |r| r.get::<_, u32>(0)).map(|v| v as usize).map_err(failed)
}

fn migrate(connection: &mut Connection, steps: &[&str]) -> Result<(), StoreError> {
    // 手順の間は、外部キーを切る（最初から入っている）。表を作り直す手順の DROP TABLE で、その表を指す行（layouts）が
    // 連動して消えないように。トランザクションの中では切り替えられないので、外で切って、終わったら入れる。
    // 手順の中で行を消すときは、連動して消えないので、指す側も自分で消す
    let path = PathBuf::from(connection.path().unwrap_or_default());
    let refused = |e| refused(e, &path);
    connection.pragma_update(None, "foreign_keys", false).map_err(refused)?;
    // 版を読む前にロックを取る（同時に起動した 2 つのアプリが、同じ手順を 2 回当てないように）
    let tx = connection.transaction_with_behavior(TransactionBehavior::Immediate).map_err(refused)?;
    let left = steps.get(version(&tx)?..).ok_or(StoreError::Newer)?;
    for step in left {
        tx.execute_batch(step).map_err(refused)?;
    }
    // 要らないときは書かない。ディスクがいっぱいでも、開けるように
    if !left.is_empty() {
        tx.pragma_update(None, "user_version", steps.len() as u32).map_err(refused)?;
    }
    tx.commit().map_err(refused)?;
    connection.pragma_update(None, "foreign_keys", true).map_err(failed)
}

#[cfg(test)]
mod tests {
    use kernel::TaskId;
    use layout::{Layout, LayoutRepository};
    use task::{Board, Plan, Project, ProjectId, Task, TaskRepository};

    use super::*;

    /// 時刻は、試すたびに違う
    fn board(db: &Database) -> Result<Board, StoreError> {
        let mut board = TaskRepository::load(db)?;
        for task in &mut board.tasks {
            assert!(std::mem::take(&mut task.active) > 1_700_000_000, "動いた時刻が無い");
        }
        Ok(board)
    }

    #[test]
    fn a_layout_that_could_not_be_read_back_is_not_saved_and_a_full_disk_is_told_apart() {
        let folder = tempfile::tempdir().unwrap();
        let db = Database::open(&folder.path().join("state.db")).unwrap();
        let project = db.add_project("/w/web").unwrap();
        let task = db.add_task(project, "a", None).unwrap();
        let mut layout = Layout::default();
        layout.add("terminal");
        let mut saved = 0;
        while db.save(task, &layout).is_ok() {
            saved = layout.panes().len();
            assert!(saved < 200, "いつか断る");
            let last = layout.panes().iter().map(|pane| pane.id).max().unwrap();
            layout.split(last, layout::Side::Right, "terminal");
        }
        assert_eq!(LayoutRepository::load(&db, task).unwrap().unwrap().panes().len(), saved);
        db.0.lock().unwrap().pragma_update(None, "max_page_count", 1).unwrap();
        assert_eq!(db.add_task(project, &"a".repeat(100_000), None).err(), Some(StoreError::Full));
        assert!(LayoutRepository::load(&db, task).is_ok());
    }

    #[test]
    fn a_layout_is_kept_until_its_task_is_removed() {
        let folder = tempfile::tempdir().unwrap();
        let db = Database::open(&folder.path().join("state.db")).unwrap();
        let project = db.add_project("/w/web").unwrap();
        let [a, b] = ["a", "b"].map(|title| db.add_task(project, title, None).unwrap());
        assert_eq!(LayoutRepository::load(&db, a), Ok(None));
        let mut layout = Layout::default();
        for tabs in [1, 2] {
            layout.add("terminal");
            db.save(a, &layout).unwrap();
            assert_eq!(LayoutRepository::load(&db, a).unwrap().unwrap().panes().len(), tabs);
        }
        db.save(b, &layout).unwrap();
        db.remove_task(a).unwrap();
        assert_eq!(LayoutRepository::load(&db, a), Ok(None));
        // 消した後に届いた保存は、残さない
        db.save(a, &layout).unwrap();
        assert_eq!(LayoutRepository::load(&db, a), Ok(None));
        assert_eq!(LayoutRepository::load(&db, b), Ok(Some(layout)));
        db.remove_project(project).unwrap();
        assert_eq!(LayoutRepository::load(&db, TaskId(b.0)), Ok(None));
    }

    #[test]
    fn data_from_before_layouts_is_carried_over() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("state.db");
        let old = Connection::open(&path).unwrap();
        old.execute_batch(STEPS[0]).unwrap();
        old.execute_batch("INSERT INTO projects (path) VALUES ('/w/web'); PRAGMA user_version = 1;").unwrap();
        drop(old);
        assert_eq!(board(&Database::open(&path).unwrap()).unwrap().projects.len(), 1);
    }

    #[test]
    fn data_from_before_names_and_icons_is_carried_over_as_it_was() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("state.db");
        let mut old = Connection::open(&path).unwrap();
        let before = &STEPS[..6];
        migrate(&mut old, before).unwrap();
        let mut layout = Layout::default();
        layout.add("terminal");
        old.execute_batch(
            "INSERT INTO projects (path, position) VALUES ('/w/web', 1), ('/w/api', 0), ('/w/new', NULL);
            INSERT INTO tasks (project, title, opened, folder) VALUES (1, 'a', 0, NULL), (2, 'b', 1, '/w/api.worktrees/b');",
        )
        .unwrap();
        old.execute("INSERT INTO layouts VALUES (2, ?1)", [serde_json::to_string(&layout).unwrap()]).unwrap();
        let db = Database::open(&path).unwrap();
        let project = |id, path: &str| Project::new(ProjectId(id), path.into(), None, None);
        let task = |id, title: &str, folder: Option<&str>| {
            Task::new(TaskId(id), ProjectId(id), title.into(), folder.map(Into::into))
        };
        assert_eq!(
            board(&db).unwrap(),
            Board {
                projects: vec![project(2, "/w/api"), project(1, "/w/web"), project(3, "/w/new")],
                tasks: vec![task(1, "a", None), task(2, "b", Some("/w/api.worktrees/b"))],
                opened: Some(TaskId(2)),
            }
        );
        assert_eq!(LayoutRepository::load(&db, TaskId(2)), Ok(Some(layout)));
        assert_eq!(migrate(&mut old, before), Err(StoreError::Newer), "前の版のアプリには開かせない");
    }

    #[test]
    fn tasks_from_before_they_could_be_arranged_keep_their_order_and_stay_in_the_list() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("state.db");
        let mut old = Connection::open(&path).unwrap();
        migrate(&mut old, &STEPS[..7]).unwrap();
        old.execute_batch(
            "INSERT INTO projects (path) VALUES ('/w/web');
            INSERT INTO tasks (project, title, opened) VALUES (1, 'a', 0), (1, 'b', 1), (1, 'c', 0);",
        )
        .unwrap();
        drop(old);
        let db = Database::open(&path).unwrap();
        let task = |id, title: &str| Task::new(TaskId(id), ProjectId(1), title.into(), None);
        let Board { tasks, opened, .. } = board(&db).unwrap();
        assert_eq!((tasks, opened), (vec![task(1, "a"), task(2, "b"), task(3, "c")], Some(TaskId(2))));
        assert_eq!(db.load_view(), Ok(None));
    }

    #[test]
    fn how_tasks_are_arranged_is_kept_and_new_ones_come_last() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("state.db");
        let db = Database::open(&path).unwrap();
        let project = db.add_project("/w/web").unwrap();
        let [a, b, c] = ["a", "b", "c"].map(|title| db.add_task(project, title, None).unwrap());
        db.edit_tasks(&mut |all| {
            all.rotate_right(1);
            all[0].pinned = true;
            all[2].archived = Some(7);
            let (state, note) = ("todo".into(), "メモ".into());
            all[1] = Task { snoozed: Some(0), unread: true, muted: true, state, note, ..all[1].clone() };
        })
        .unwrap();
        let arranged = board(&db).unwrap().tasks[1].clone();
        assert!(arranged.snoozed == Some(0) && arranged.unread && arranged.muted && arranged.note == "メモ");
        db.open_task(b).unwrap();
        assert!(board(&db).unwrap().tasks[1].unread, "開いたのは、別のもの");
        db.open_task(a).unwrap();
        db.save_view("{}").unwrap();
        db.save_view("[1]").unwrap();
        let d = db.add_task(project, "d", None).unwrap();
        db.rename_task(b, "B").unwrap();
        drop(db);
        let db = Database::open(&path).unwrap();
        let tasks = board(&db).unwrap().tasks;
        assert_eq!(tasks[1], Task { unread: false, ..arranged });
        let shown: Vec<_> = tasks.iter().map(|t| (t.id, t.title.as_str(), t.pinned, t.archived)).collect();
        assert_eq!(
            shown,
            [(c, "c", true, None), (a, "a", false, None), (b, "B", false, Some(7)), (d, "d", false, None)]
        );
        assert_eq!(db.load_view(), Ok(Some("[1]".into())));
        // 変わらなければ、書かない
        let other = Connection::open(&path).unwrap();
        let version = || other.query_row("PRAGMA data_version", [], |r| r.get::<_, i64>(0)).unwrap();
        let before = version();
        db.edit_tasks(&mut |_| {}).unwrap();
        assert_eq!(version(), before);
    }

    #[test]
    fn opening_writes_nothing_when_there_is_nothing_to_change() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("state.db");
        Database::open(&path).unwrap();
        // 番号は、ほかの接続が書くと変わる
        let other = Connection::open(&path).unwrap();
        let version = || other.query_row("PRAGMA data_version", [], |r| r.get::<_, i64>(0)).unwrap();
        let before = version();
        let db = Database::open(&path).unwrap();
        assert_eq!(version(), before);
        db.add_project("/w/web").unwrap();
        assert_ne!(version(), before);
    }

    #[test]
    fn rebuilding_a_table_keeps_the_rows_that_point_to_it() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("state.db");
        let db = Database::open(&path).unwrap();
        let project = db.add_project("/w/web").unwrap();
        db.save(db.add_task(project, "a", None).unwrap(), &Layout::default()).unwrap();
        drop(db);
        // 列の制約は ALTER TABLE で変えられないので、変えるときは表を作り直す
        let rebuild = "
            CREATE TABLE new (id INTEGER PRIMARY KEY AUTOINCREMENT, project INTEGER NOT NULL REFERENCES projects(id), title TEXT NOT NULL);
            INSERT INTO new SELECT id, project, title FROM tasks;
            DROP TABLE tasks;
            ALTER TABLE new RENAME TO tasks;
        ";
        let mut connection = Connection::open(&path).unwrap();
        migrate(&mut connection, &[STEPS, &[rebuild][..]].concat()).unwrap();
        let layouts: i64 = connection.query_row("SELECT count(*) FROM layouts", [], |r| r.get(0)).unwrap();
        assert_eq!(layouts, 1);
    }

    #[test]
    fn layouts_from_before_groups_are_read_and_an_older_app_is_kept_out() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("state.db");
        let mut old = Connection::open(&path).unwrap();
        let before = &STEPS[..3];
        migrate(&mut old, before).unwrap();
        let tab = |id| format!(r#"{{"id":{id},"kind":"terminal","number":{id}}}"#);
        let pane = format!(r#"{{"pane":{{"id":9,"tabs":[{},{}],"active":2}}}}"#, tab(1), tab(2));
        let broken = r#"{"focused":null,"last":9}"#.to_owned();
        old.execute("INSERT INTO projects (path) VALUES ('/w/web')", []).unwrap();
        for (task, data) in [(1, format!(r#"{{"root":{pane},"focused":9,"last":9}}"#)), (2, broken.clone())] {
            old.execute("INSERT INTO tasks (id, project, title) VALUES (?1, 1, 'a')", [task]).unwrap();
            old.execute("INSERT INTO layouts VALUES (?1, ?2)", (task, data)).unwrap();
        }
        let db = Database::open(&path).unwrap();
        let layout = LayoutRepository::load(&db, TaskId(1)).unwrap().unwrap();
        assert_eq!(layout.panes().iter().map(|pane| pane.id).collect::<Vec<_>>(), [1, 2]);
        assert!(matches!(LayoutRepository::load(&db, TaskId(2)), Err(StoreError::Failed(_))));
        // 読めないものは、そのまま残る
        let kept: String = old.query_row("SELECT data FROM layouts WHERE task = 2", [], |r| r.get(0)).unwrap();
        assert_eq!(kept, broken);
        assert_eq!(migrate(&mut old, before), Err(StoreError::Newer));
    }

    #[test]
    fn what_was_added_is_there_after_reopening() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("state.db");
        let db = Database::open(&path).unwrap();
        assert_eq!(board(&db).unwrap(), Board::default());
        let web = db.add_project("/w/web").unwrap();
        let api = db.add_project("/w/api").unwrap();
        assert_eq!(db.rename_project(web, Some("サイト")), Ok(true));
        assert_eq!(db.set_project_icon(api, Some("/w/logo.png")), Ok(true));
        assert_eq!(db.add_project("/w/web").unwrap(), web);
        let with = [("model".into(), "a".into())].into();
        let launch = task::Launch { command: "x.start".into(), prompt: "直して\n\"急ぎ\"".into(), with };
        let place = task::Place::new("fix/a", "origin/dev");
        let plan = Plan { place, launch: Some(launch) };
        let task = db.add_task(api, "ログインを直す", Some(&plan)).unwrap();
        let folder = "/w/api.worktrees/a";
        let ready = db.add_task(api, "b", Some(&plan)).unwrap();
        assert_eq!(db.settle_task(ready, Some(folder), None), Ok(true));
        assert_eq!(db.settle_task(TaskId(99), Some(folder), None), Ok(false));
        // 後の版が書いた、読めないもの
        let odd = db.add_task(api, "c", Some(&plan)).unwrap();
        let edit = "UPDATE tasks SET plan = '{\"place\":{\"kind\":\"moon\"}}' WHERE id = ?1";
        db.0.lock().unwrap().execute(edit, [odd.0]).unwrap();
        drop(db);
        assert_eq!(
            board(&Database::open(&path).unwrap()).unwrap(),
            Board {
                projects: vec![
                    Project::new(web, "/w/web".into(), Some("サイト".into()), None),
                    Project::new(api, "/w/api".into(), None, Some("/w/logo.png".into())),
                ],
                tasks: vec![
                    Task { making: Some(plan.into()), ..Task::new(task, api, "ログインを直す".into(), None) },
                    Task::new(ready, api, "b".into(), Some(folder.into())),
                    Task { making: Some(tasks::unknown().into()), ..Task::new(odd, api, "c".into(), None) },
                ],
                opened: None,
            }
        );
    }

    #[test]
    fn what_was_under_a_removed_task_goes_up_one() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("state.db");
        let db = Database::open(&path).unwrap();
        let project = db.add_project("/w/web").unwrap();
        let [a, b, c] = ["a", "b", "c"].map(|title| db.add_task(project, title, None).unwrap());
        db.edit_tasks(&mut |all| {
            (all[1].parent, all[2].parent, all[2].by_cli, all[2].auto) = (Some(a), Some(b), true, true)
        })
        .unwrap();
        assert_eq!(db.group_project(project, "仕事"), Ok(true));
        assert_eq!(db.group_project(ProjectId(99), "x"), Ok(false));
        db.remove_task(b).unwrap();
        drop(db);
        let db = Database::open(&path).unwrap();
        let Board { projects, tasks, .. } = board(&db).unwrap();
        assert_eq!((tasks[1].id, tasks[1].parent, tasks[1].by_cli, tasks[1].auto), (c, Some(a), true, true));
        assert_eq!(projects[0].group, "仕事");
        db.remove_task(a).unwrap();
        assert_eq!(board(&db).unwrap().tasks[0].parent, None);
        // 別のプロジェクトに移すと、どの親子でもなくなる（親子は、いつも同じプロジェクトのもの）
        let [x, y] = ["x", "y"].map(|title| db.add_task(project, title, None).unwrap());
        db.edit_tasks(&mut |all| {
            all.iter_mut().find(|task| task.id == x).unwrap().parent = Some(c);
            all.iter_mut().find(|task| task.id == y).unwrap().parent = Some(x);
        })
        .unwrap();
        let other = db.add_project("/w/other").unwrap();
        assert_eq!(db.rehome_task(x, other), Ok(true));
        let moved = board(&db).unwrap().tasks.into_iter().filter(|task| [x, y].contains(&task.id));
        let moved: Vec<_> = moved.map(|task| (task.id, task.project, task.parent)).collect();
        assert_eq!(moved, [(x, other, None), (y, project, Some(c))]);
    }

    #[test]
    fn projects_keep_their_order_and_new_ones_come_last() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("state.db");
        let db = Database::open(&path).unwrap();
        let [a, b] = ["/a", "/b"].map(|path| db.add_project(path).unwrap());
        db.order_projects(&[b, a]).unwrap();
        let [c, d] = ["/c", "/d"].map(|path| db.add_project(path).unwrap());
        drop(db);
        let order: Vec<_> =
            board(&Database::open(&path).unwrap()).unwrap().projects.into_iter().map(|p| p.id).collect();
        assert_eq!(order, [b, a, c, d]);
    }

    #[test]
    fn renaming_and_removing_reach_only_what_was_named() {
        let folder = tempfile::tempdir().unwrap();
        let db = Database::open(&folder.path().join("state.db")).unwrap();
        let web = db.add_project("/w/web").unwrap();
        let api = db.add_project("/w/api").unwrap();
        let [a, b, c, d] =
            [(web, "a"), (web, "b"), (web, "c"), (api, "d")].map(|(p, t)| db.add_task(p, t, None).unwrap());
        assert_eq!(db.rename_task(d, "e"), Ok(true));
        db.remove_task(a).unwrap();
        assert_eq!(db.rename_task(a, "x"), Ok(false));
        for project in [web, api] {
            assert_eq!(db.rename_project(project, Some("x")), Ok(true));
            assert_eq!(db.set_project_icon(project, Some("/x.png")), Ok(true));
        }
        assert_eq!((db.rename_project(api, None), db.set_project_icon(api, None)), (Ok(true), Ok(true)));
        let kept = Project::new(web, "/w/web".into(), Some("x".into()), Some("/x.png".into()));
        assert_eq!(board(&db).unwrap().projects[0], kept);
        assert_eq!(db.remove_project(web), Ok(vec![b, c]));
        assert_eq!(db.remove_project(web), Ok(vec![]));
        assert_eq!((db.rename_project(web, None), db.set_project_icon(web, None)), (Ok(false), Ok(false)));
        assert_eq!(
            board(&db).unwrap(),
            Board {
                projects: vec![Project::new(api, "/w/api".into(), None, None)],
                tasks: vec![Task::new(d, api, "e".into(), None)],
                opened: None,
            }
        );
        // 消した番号は使い回さない
        assert_ne!(db.add_project("/w/web").unwrap(), web);
    }

    #[test]
    fn the_last_opened_task_is_remembered_until_it_is_removed() {
        let folder = tempfile::tempdir().unwrap();
        let db = Database::open(&folder.path().join("state.db")).unwrap();
        let project = db.add_project("/w/web").unwrap();
        let [a, b] = ["a", "b"].map(|title| db.add_task(project, title, None).unwrap());
        for task in [a, b, b] {
            db.open_task(task).unwrap();
            assert_eq!(board(&db).unwrap().opened, Some(task));
        }
        db.remove_task(b).unwrap();
        assert_eq!(board(&db).unwrap().opened, None);
    }

    #[test]
    fn only_one_app_uses_the_same_data_at_a_time() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("new/state.db");
        let first = take_turn(&path).unwrap();
        assert_eq!(take_turn(&path).err(), Some(StoreError::InUse));
        drop(first);
        assert!(take_turn(&path).is_ok());
    }

    #[test]
    fn a_database_from_a_newer_version_is_left_alone() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("state.db");
        Connection::open(&path).unwrap().pragma_update(None, "user_version", 99).unwrap();
        assert_eq!(Database::open(&path).err(), Some(StoreError::Newer));
        let version: i64 = Connection::open(&path).unwrap().query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(version, 99);
    }

    #[test]
    fn a_newer_app_changing_the_tables_later_stops_this_one() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("state.db");
        let db = Database::open(&path).unwrap();
        let web = db.add_project("/w/web").unwrap();
        Connection::open(&path).unwrap().pragma_update(None, "user_version", 99).unwrap();
        assert_eq!(board(&db), Err(StoreError::Newer));
        assert_eq!(db.add_task(web, "a", None), Err(StoreError::Newer));
    }
}
