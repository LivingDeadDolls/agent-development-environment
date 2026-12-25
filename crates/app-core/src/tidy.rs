//! タスクの整理（ピン留め・片付け・スヌーズ・状態・メモなど）と、決まりに沿って自動で行うこと。

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Mutex, MutexGuard, PoisonError},
    time::SystemTime,
};

use kernel::{Arg, Message, TaskId};
use serde_json::Value;
use task::{Board, Shelf, Task, TaskChange};
use terminal::{Front, Status, TerminalId};

use crate::{
    Change, Core,
    errors::{host_error, store_error, task_error},
    phrases,
};

/// 動いた時刻を書き直す間隔（秒）。1 秒ごとに書かないため
const TOUCH: i64 = 60;
const DAY: i64 = 24 * 60 * 60;
/// 標準の状態の名前。画面での呼び方は、文言の表にある（ui/src/app/state-label.ts）
pub const STATES: [&str; 4] = ["todo", "in-progress", "in-review", "done"];

/// 送るキーに、Enter が入っているか。キーを全部、番号で送るように頼むプログラムには、`ESC [ 13 u` で届く（ui/src/domain/kitty-keys.ts）。
pub(crate) fn enters(data: &[u8]) -> bool {
    data.contains(&b'\r') || data.windows(5).any(|part| part == b"\x1b[13u")
}

/// 前に見たときから、変わったことを知るためのもの。
#[derive(Default)]
pub(crate) struct Watched(Mutex<Seen>);

#[derive(Default)]
struct Seen {
    /// 前に見たときから、中のターミナルに Enter が送られた（続きを頼まれた）タスク
    typed: BTreeSet<TaskId>,
    /// 前に見たときから、利用者が一覧に戻したタスク
    returned: BTreeSet<TaskId>,
    /// 前に見たときの、状態の変わった回数
    changes: BTreeMap<TerminalId, u32>,
    /// 今の状態になった時刻（UNIX 秒）。アプリを開く前からのものは無い
    since: BTreeMap<TerminalId, i64>,
    /// 全部を、一度は見た。その後に初めて見るものは、アプリを開いてから始まったもの
    whole: bool,
}

impl Watched {
    fn lock(&self) -> MutexGuard<'_, Seen> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn typed(&self, task: TaskId) {
        self.lock().typed.insert(task);
    }

    pub fn since(&self) -> BTreeMap<TerminalId, i64> {
        self.lock().since.clone()
    }

    /// 前に見たときから、続きを頼まれたタスクと、動いたタスク（状態が変わったものと、一覧に戻したもの）。`known` は、`fronts` が全部か。
    /// そうでなければ、無いものは、前に見たまま覚えておく。
    fn step(&self, fronts: &[(TerminalId, Front)], known: bool, now: i64) -> (BTreeSet<TaskId>, BTreeSet<TaskId>) {
        let mut seen = self.lock();
        let mut changes = if known { BTreeMap::new() } else { seen.changes.clone() };
        changes.extend(fronts.iter().map(|(id, front)| (*id, front.changes)));
        // アプリを開いたときに、もう動いていたものは、いつ変わったか分からない
        let moved = |(id, now): (&TerminalId, &u32)| {
            let before = seen.changes.get(id).or(seen.whole.then_some(&0));
            before.is_some_and(|before| before != now).then_some(*id)
        };
        let moved: Vec<_> = changes.iter().filter_map(moved).collect();
        seen.since.retain(|id, _| changes.contains_key(id));
        seen.since.extend(moved.iter().map(|id| (*id, now)));
        seen.changes = changes;
        seen.whole |= known;
        let returned = std::mem::take(&mut seen.returned);
        (std::mem::take(&mut seen.typed), moved.into_iter().map(|id| id.task).chain(returned).collect())
    }
}

/// 今の時刻（UNIX 秒）。
pub(crate) fn now() -> i64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |since| since.as_secs() as i64)
}

impl Core {
    /// ピン留めなどを変え、変えた後の一覧を返す。もう無いタスクは飛ばす。
    pub fn change_tasks(&self, tasks: &[TaskId], change: &TaskChange) -> Result<Board, Message> {
        {
            let mut seen = self.watched.lock();
            // 片付ける前に頼んだことで、すぐに戻らないように
            seen.typed.retain(|task| !tasks.contains(task));
            if change.archived == Some(None) || change.snoozed == Some(None) {
                // 今動いたことにする（長く動いていなくても、すぐにまた片付けないように）。頼まれたこと（typed）とは分ける:
                // 片方だけを戻す変更（スヌーズ中に片付けたものを、元に戻すなど）で、もう片方まで消さない
                seen.returned.extend(tasks);
            }
        }
        if change.unread == Some(false) {
            // 作業の結果の印も、見たことにする
            for &task in tasks {
                let panes = self.panes_of(task).unwrap_or_default();
                self.pane_fronts(task, &panes, &panes);
            }
        }
        self.tasks()?.change_tasks(tasks, change).map_err(task_error)
    }

    /// 並んでいる順のまま、`before` の前（無ければ、最後）に動かし、変えた後の一覧を返す。
    pub fn move_tasks(&self, tasks: &[TaskId], before: Option<TaskId>) -> Result<Board, Message> {
        self.tasks()?.move_tasks(tasks, before).map_err(task_error)
    }

    /// 中のターミナルと会話の相手を、全部止める。タブは残り、開くと新しいシェルで始まる（会話は続きから）。
    /// 画面に出しているものは、先に外しておく。
    pub fn stop_tasks(&self, tasks: &[TaskId]) -> Result<(), Message> {
        // データの番を取れていなければ、ほかのアプリのシェルなので、止めない
        self.tasks()?;
        self.terminals.ready().map_err(host_error)?;
        self.terminals.stop_tasks(tasks);
        let chats = self.chats()?;
        tasks.iter().try_for_each(|&task| chats.close_task(task)).map_err(store_error)
    }

    /// 名前を決めていないタスクの、中の会話の題が付くまでの名前。
    pub(crate) fn untitled(&self) -> String {
        self.text(&phrases::task_untitled())
    }

    /// 名前を、中のプログラムが付けた題に合わせる（次に `tidy` を呼んだとき）。
    pub(crate) fn name_by_itself(&self, task: TaskId) -> Result<(), Message> {
        let tasks = self.tasks()?;
        tasks.project_folder(task).map_err(task_error)?;
        tasks.tidy(|one| one.auto |= one.id == task).map_err(task_error)
    }

    /// CLI から足したものとして覚え、親の下に入れる。
    pub(crate) fn mark_as_cli(&self, task: TaskId, parent: Option<TaskId>) -> Result<(), Message> {
        let mark = |one: &mut Task| {
            if one.id == task {
                (one.by_cli, one.parent) = (true, parent);
            }
        };
        self.tasks()?.tidy(mark).map_err(task_error)
    }

    /// 選べる状態の名前。
    pub(crate) fn states(&self) -> Vec<String> {
        let own = self.load_config().config.tasks.states;
        if own.is_empty() { STATES.map(Into::into).into() } else { own }
    }

    /// 空なら、状態を外す。
    pub(crate) fn state(&self, name: &str) -> Result<String, Message> {
        let states = self.states();
        if name.is_empty() || states.iter().any(|state| state == name) {
            Ok(name.into())
        } else {
            Err(phrases::error_task_state(Arg::Text(states.join(", ")), Arg::Text(name.into())))
        }
    }

    /// 一覧の見せ方。形は画面が決める。まだ覚えていないか、読めなければ null。
    pub fn view(&self) -> Result<Value, Message> {
        let view = self.tasks()?.view().map_err(task_error)?;
        Ok(view.and_then(|view| serde_json::from_str(&view).ok()).unwrap_or_default())
    }

    pub fn save_view(&self, view: &Value) -> Result<(), Message> {
        self.tasks()?.save_view(&view.to_string()).map_err(task_error)
    }

    /// 1 秒ごとに呼ぶ。`known` は、`fronts` が全部か（端末ホストの答えが無い間は、会話の分だけ）。`new` は、新しく利用者に知らせること。
    /// - 片付けたか、スヌーズしたタスクを、続きを頼まれたか、中のプログラムが利用者を呼んだら、一覧に戻す
    /// - スヌーズの時刻が来たら、未読にして戻す
    /// - 動いた時刻を覚え、設定した日数だけ動きの無いものを片付ける
    /// - 名前を決めていないタスクの名前を、中の会話の題に合わせる
    pub(crate) fn tidy(
        &self,
        fronts: &[(TerminalId, Front)],
        known: bool,
        new: &[TerminalId],
        now: i64,
    ) -> Result<(), Message> {
        let (typed, mut moved) = self.watched.step(fronts, known, now);
        moved.extend(&typed);
        let calls = |(id, front): &&(TerminalId, Front)| {
            new.contains(id) && matches!(front.status, Some(Status::Blocked | Status::Error))
        };
        let mut called = typed;
        called.extend(fronts.iter().filter(calls).map(|(id, _)| id.task));
        // 完了とエラーは、見ると消えるので、残っていれば、まだ見ていない
        let using = |(_, front): &&(TerminalId, Front)| front.status.is_some();
        let using: BTreeSet<_> = fronts.iter().filter(using).map(|(id, _)| id.task).collect();

        let board = self.board()?;
        // 設定を読めない間と、動いているものが分からない間は、片付けない
        let days = self.settings.get().ok().filter(|_| known).map_or(0, |config| config.tasks.archive_after);
        // 状態を知らせるプログラム（エージェント）の題だけ。エディタなどの題は、開いたファイルの名前
        let titled = |task: TaskId| {
            fronts.iter().filter(|(id, front)| id.task == task && front.changes > 0).find_map(|(_, f)| f.title.clone())
        };
        let tidied = |task: &Task| {
            let mut task = task.clone();
            if let Some(title) = task.auto.then(|| titled(task.id)).flatten() {
                task.title = title;
            }
            if moved.contains(&task.id) && now - task.active >= TOUCH {
                task.active = now;
            }
            if called.contains(&task.id) {
                (task.archived, task.snoozed) = (None, None);
            }
            if task.snoozed.is_some_and(|until| until != 0 && until <= now) {
                (task.snoozed, task.unread) = (None, true);
                // 戻したばかりのものを、すぐに片付けない
                task.active = now;
            }
            let quiet = days > 0 && now - task.active >= days * DAY && !using.contains(&task.id);
            if quiet && !task.unread && task.shelf() == Shelf::Listed && board.opened != Some(task.id) {
                task.archived = Some(now);
            }
            task
        };
        if board.tasks.iter().any(|task| tidied(task) != *task) {
            self.tasks()?.tidy(|task| *task = tidied(task)).map_err(task_error)?;
            self.tell(Change::Board);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use serde_json::json;

    use super::*;

    const NOW: i64 = 1_800_000_000;

    struct Scene {
        core: Core,
        told: Arc<Mutex<Vec<Change>>>,
        tasks: [TaskId; 3],
        _data: tempfile::TempDir,
    }

    fn scene() -> Scene {
        let data = tempfile::tempdir().unwrap();
        let core = Core::open(data.path(), "/no/such/program".into(), "".into());
        let told = Arc::new(Mutex::new(vec![]));
        let log = told.clone();
        let _ = core.changed.set(Box::new(move |change| log.lock().unwrap().push(change)));
        let project = core.add_project(data.path().to_str().unwrap()).unwrap().id;
        let tasks = ["a", "b", "c"].map(|title| core.add_task(project, title, None).unwrap().task.id);
        // 今を、決まった時刻にする
        core.tasks().unwrap().tidy(|task| task.active = NOW).unwrap();
        Scene { core, told, tasks, _data: data }
    }

    impl Scene {
        fn places(&self) -> Vec<Shelf> {
            self.core.board().unwrap().tasks.iter().map(Task::shelf).collect()
        }
        fn told(&self) -> usize {
            self.told.lock().unwrap().len()
        }
    }

    impl Core {
        /// 端末ホストの答えがあるときの `tidy`
        fn look(&self, fronts: &[(TerminalId, Front)], new: &[TerminalId], now: i64) {
            self.tidy(fronts, true, new, now).unwrap();
        }
    }

    const fn id(task: TaskId) -> TerminalId {
        TerminalId { task, number: 1 }
    }
    fn front(task: TaskId, status: Status, changes: u32) -> (TerminalId, Front) {
        (id(task), Front { status: Some(status), changes, ..Front::default() })
    }

    #[test]
    fn what_was_put_away_comes_back_when_it_is_used_or_calls_the_user() {
        use Shelf::{Archived, Listed, Snoozed};
        let s = scene();
        let (core, [a, b, c]) = (&s.core, s.tasks);
        // 頼んだすぐ後に片付けても、戻らない
        core.watched.typed(a);
        core.change_tasks(&[a, b], &TaskChange { archived: Some(Some(NOW)), ..TaskChange::default() }).unwrap();
        core.change_tasks(&[c], &TaskChange { snoozed: Some(Some(0)), ..TaskChange::default() }).unwrap();
        let fronts = [front(a, Status::Blocked, 1), front(b, Status::Done, 1), front(c, Status::Error, 1)];
        core.look(&fronts, &[], NOW);
        core.look(&fronts, &[id(b)], NOW);
        assert_eq!(
            (s.places(), s.told()),
            (vec![Archived, Archived, Snoozed], 0),
            "前からの確認待ちと、完了では戻らない"
        );
        core.look(&fronts, &[id(a), id(c)], NOW);
        assert_eq!((s.places(), s.told()), (vec![Listed, Archived, Listed], 1));
        assert_eq!(core.watched.since(), [].into(), "開く前からの状態は、いつからか分からない");
        core.look(&[front(a, Status::Working, 2)], &[], NOW + 5);
        assert_eq!(core.watched.since(), [(id(a), NOW + 5)].into());
        let late = TerminalId { task: a, number: 2 };
        core.look(&[front(a, Status::Working, 2), (late, front(a, Status::Working, 1).1)], &[], NOW + 6);
        assert_eq!(core.watched.since(), [(id(a), NOW + 5), (late, NOW + 6)].into(), "後から始まったものは、分かる");
        core.watched.typed(b);
        core.look(&[], &[], NOW);
        assert_eq!((s.places(), s.told()), (vec![Listed; 3], 2));
        core.watched.typed(b);
        core.look(&[], &[], NOW);
        assert_eq!(s.told(), 2, "もう一覧にあるものでは、何も起きない");
        // 改行を足すだけの ⇧Enter と、矢印のキーは、続きを頼むキーではない
        let keys: [&[u8]; 6] = [b"\r", b"ls\r", b"\x1b[13u", b"\x1b[13;2u", b"\x1b[A", b"a"];
        assert_eq!(keys.map(enters), [true, true, true, false, false, false]);
    }

    #[test]
    fn taking_back_what_was_put_back_is_not_taken_for_using_it() {
        use Shelf::{Archived, Listed, Snoozed};
        let s = scene();
        let (core, [a, b, c]) = (&s.core, s.tasks);
        let change = |task, change| drop(core.change_tasks(&[task], &change).unwrap());
        let usual = TaskChange::default;
        change(a, TaskChange { archived: Some(Some(NOW)), ..usual() });
        change(b, TaskChange { snoozed: Some(Some(NOW + 99)), ..usual() });
        change(c, TaskChange { snoozed: Some(Some(NOW + 99)), ..usual() });
        // 一覧に戻し、元に戻す（画面は、前の値への変更を、もう一度頼む）
        for (task, (archived, snoozed)) in [(a, (Some(NOW), None)), (b, (None, Some(NOW + 99)))] {
            change(task, TaskChange { archived: Some(None), snoozed: Some(None), ..usual() });
            change(task, TaskChange { archived: Some(archived), snoozed: Some(snoozed), ..usual() });
        }
        // スヌーズ中に片付け、元に戻す
        change(c, TaskChange { archived: Some(Some(NOW)), ..usual() });
        change(c, TaskChange { archived: Some(None), ..usual() });
        core.look(&[], &[], NOW + TOUCH);
        assert_eq!(s.places(), [Archived, Snoozed, Snoozed]);
        core.watched.typed(c);
        core.look(&[], &[], NOW + TOUCH);
        assert_eq!(s.places(), [Archived, Snoozed, Listed], "続きを頼むと、戻る");
    }

    #[test]
    fn a_task_without_a_name_follows_the_title_of_the_talk_until_it_is_named() {
        let s = scene();
        let (core, [a, b, _]) = (&s.core, s.tasks);
        let project = core.board().unwrap().projects[0].id;
        let new = core.add_task(project, " ", None).unwrap().task;
        assert_eq!((new.title.as_str(), new.auto), (core.untitled().as_str(), true));
        let titled =
            |task, title: &str, changes| (id(task), Front { title: Some(title.into()), changes, ..Front::default() });
        let title = |task| core.board().unwrap().tasks.into_iter().find(|t| t.id == task).unwrap().title;
        let fronts = |text: &str| [titled(a, "x", 1), titled(b, "vim", 0), titled(new.id, text, 1)];
        core.look(&fronts("fix login"), &[], NOW);
        assert_eq!([title(a), title(new.id)], ["a", "fix login"]);
        core.rename_task(new.id, "mine").unwrap();
        core.rename_task(b, "").unwrap();
        core.look(&fronts("other"), &[], NOW);
        assert_eq!([title(b), title(new.id)], ["b", "mine"], "エディタの題には、合わせない");
        core.rename_task(new.id, " ").unwrap();
        core.look(&fronts("other"), &[], NOW);
        assert_eq!(title(new.id), "other");
    }

    #[test]
    fn a_snoozed_task_comes_back_unread_when_its_time_comes() {
        let s = scene();
        let (core, [a, ..]) = (&s.core, s.tasks);
        core.change_tasks(&[a], &TaskChange { snoozed: Some(Some(NOW + 10)), ..TaskChange::default() }).unwrap();
        core.look(&[], &[], NOW + 9);
        assert_eq!(s.places()[0], Shelf::Snoozed);
        core.look(&[], &[], NOW + 10);
        let back = &core.board().unwrap().tasks[0];
        assert_eq!((back.shelf(), back.unread, back.active), (Shelf::Listed, true, NOW + 10));
    }

    #[test]
    fn quiet_tasks_are_put_away_only_when_asked_and_never_while_in_use() {
        let s = scene();
        let (core, [a, b, c]) = (&s.core, s.tasks);
        let later = NOW + 7 * DAY;
        // 開いたときから、b は作業中で、a には、まだ見ていない結果がある
        let fronts = [front(b, Status::Working, 1), front(a, Status::Done, 1)];
        core.look(&fronts, &[], later);
        assert_eq!(s.places(), [Shelf::Listed; 3], "初めは、自動で片付けない");
        core.change_config(json!({ "tasks": { "archive_after": 7 } })).unwrap();
        core.open_task(c).unwrap();
        core.look(&fronts, &[], later - 1);
        core.tidy(&[], false, &[], later).unwrap();
        assert_eq!(s.places(), [Shelf::Listed; 3], "日数が足りない間と、動いているものが分からない間は、片付けない");
        core.look(&fronts, &[], later);
        assert_eq!(s.places(), [Shelf::Listed; 3], "まだ見ていない結果があるものも残す");
        core.look(&[front(b, Status::Working, 1)], &[], later);
        assert_eq!(s.places(), [Shelf::Archived, Shelf::Listed, Shelf::Listed], "作業中と、開いているものは残す");
        // 戻したら、また日数を数え直す
        core.change_tasks(&[a], &TaskChange { archived: Some(None), ..TaskChange::default() }).unwrap();
        core.look(&[front(b, Status::Done, 2)], &[], later);
        let active: Vec<_> = core.board().unwrap().tasks.iter().map(|task| task.active).collect();
        assert_eq!((s.places(), active), (vec![Shelf::Listed; 3], vec![later, later, NOW]));
        // 動いた時刻は、1 分に 1 回だけ書く
        let told = s.told();
        core.watched.typed(a);
        core.look(&[], &[], later + TOUCH - 1);
        assert_eq!(s.told(), told);
    }

    #[test]
    fn the_view_is_kept_as_the_screen_wrote_it() {
        let s = scene();
        assert_eq!(s.core.view(), Ok(Value::Null));
        s.core.save_view(&json!({ "width": 300 })).unwrap();
        assert_eq!(s.core.view(), Ok(json!({ "width": 300 })));
    }
}
