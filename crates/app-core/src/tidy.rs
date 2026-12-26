//! タスクの整理（ピン留め・片付けなど）と、一覧に自動で戻すこと。

use std::{
    collections::BTreeSet,
    sync::{Mutex, PoisonError},
    time::SystemTime,
};

use kernel::{Message, TaskId};
use serde_json::Value;
use task::{Board, TaskChange};
use terminal::{Front, Status, TerminalId};

use crate::{Change, Core, errors::task_error};

/// 前に見たときから、中のターミナルに Enter が送られた（続きを頼まれた）タスク。
#[derive(Default)]
pub(crate) struct Typed(Mutex<BTreeSet<TaskId>>);

impl Typed {
    pub fn add(&self, task: TaskId) {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).insert(task);
    }

    fn forget(&self, tasks: &[TaskId]) {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).retain(|task| !tasks.contains(task));
    }

    fn take(&self) -> BTreeSet<TaskId> {
        std::mem::take(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// 今の時刻（UNIX 秒）。
pub(crate) fn now() -> i64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |since| since.as_secs() as i64)
}

impl Core {
    /// ピン留めなどを変え、変えた後の一覧を返す。もう無いタスクは飛ばす。
    pub fn change_tasks(&self, tasks: &[TaskId], change: &TaskChange) -> Result<Board, Message> {
        // 片付ける前に打ったもので、すぐに戻らないように
        self.typed.forget(tasks);
        self.tasks()?.change_tasks(tasks, change).map_err(task_error)
    }

    /// 並んでいる順のまま、`before` の前（無ければ、最後）に動かし、変えた後の一覧を返す。
    pub fn move_tasks(&self, tasks: &[TaskId], before: Option<TaskId>) -> Result<Board, Message> {
        self.tasks()?.move_tasks(tasks, before).map_err(task_error)
    }

    /// 一覧の見せ方。形は画面が決める。まだ覚えていないか、読めなければ null。
    pub fn view(&self) -> Result<Value, Message> {
        let view = self.tasks()?.view().map_err(task_error)?;
        Ok(view.and_then(|view| serde_json::from_str(&view).ok()).unwrap_or_default())
    }

    pub fn save_view(&self, view: &Value) -> Result<(), Message> {
        self.tasks()?.save_view(&view.to_string()).map_err(task_error)
    }

    /// 片付けたもののうち、続きを頼まれたものと、中のプログラムが新しく利用者の答えを待ったもの（`new` にある）を、一覧に戻す。
    /// 1 秒ごとに呼ぶ。
    pub(crate) fn bring_back(&self, fronts: &[(TerminalId, Front)], new: &[TerminalId]) -> Result<(), Message> {
        let mut called = self.typed.take();
        let waiting = |(id, front): &&(TerminalId, Front)| front.status == Some(Status::Blocked) && new.contains(id);
        called.extend(fronts.iter().filter(waiting).map(|(id, _)| id.task));
        if called.is_empty() {
            return Ok(());
        }
        let away = |task: &task::Task| task.archived.is_some() && called.contains(&task.id);
        let tasks: Vec<_> = self.board()?.tasks.iter().filter(|task| away(task)).map(|task| task.id).collect();
        if !tasks.is_empty() {
            self.change_tasks(&tasks, &TaskChange { archived: Some(None), ..TaskChange::default() })?;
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

    #[test]
    fn what_was_put_away_comes_back_when_it_is_used_or_asks_for_the_user() {
        let data = tempfile::tempdir().unwrap();
        let core = Core::open(data.path(), "/no/such/program".into(), "".into());
        let told = Arc::new(Mutex::new(vec![]));
        let log = told.clone();
        let _ = core.changed.set(Box::new(move |change| log.lock().unwrap().push(change)));
        let project = core.add_project(data.path().to_str().unwrap()).unwrap().id;
        let [a, b, c] = ["a", "b", "c"].map(|title| core.add_task(project, title, None).unwrap().task.id);
        let away = || {
            let tasks = core.board().unwrap().tasks;
            tasks.into_iter().filter(|task| task.archived.is_some()).map(|task| task.id).collect::<Vec<_>>()
        };
        let put_away = TaskChange { archived: Some(Some(now())), ..TaskChange::default() };
        // 打ったすぐ後に片付けても、戻らない
        core.typed.add(a);
        core.change_tasks(&[a, b, c], &put_away).unwrap();
        let id = |task| TerminalId { task, number: 1 };
        let front = |task, status| (id(task), Front { status: Some(status), ..Front::default() });
        let fronts = [front(a, Status::Blocked), front(b, Status::Done), front(c, Status::Blocked)];
        core.bring_back(&fronts, &[]).unwrap();
        core.bring_back(&fronts, &[id(b)]).unwrap();
        assert_eq!((away(), told.lock().unwrap().len()), (vec![a, b, c], 0), "前からの確認待ちと、完了では戻らない");
        core.bring_back(&fronts, &[id(c)]).unwrap();
        assert_eq!((away(), told.lock().unwrap().clone()), (vec![a, b], vec![Change::Board]));
        core.typed.add(b);
        core.bring_back(&[], &[]).unwrap();
        assert_eq!(away(), [a]);
        core.typed.add(b);
        core.bring_back(&[], &[]).unwrap();
        assert_eq!(told.lock().unwrap().len(), 2, "もう一覧にあるものでは、何も起きない");
    }

    #[test]
    fn the_view_is_kept_as_the_screen_wrote_it() {
        let data = tempfile::tempdir().unwrap();
        let core = Core::open(data.path(), "/no/such/program".into(), "".into());
        assert_eq!(core.view(), Ok(Value::Null));
        core.save_view(&json!({ "width": 300 })).unwrap();
        assert_eq!(core.view(), Ok(json!({ "width": 300 })));
    }
}
