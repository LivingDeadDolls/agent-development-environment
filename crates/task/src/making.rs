//! 新しいタスクを使えるようにするまで。worktree を作るのには時間がかかるので、先に一覧に足し、残りを裏で進める。

use std::{
    collections::BTreeMap,
    path::Path,
    sync::{
        Arc, Condvar, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
};

use kernel::{Message, TaskId};
use serde::{Deserialize, Serialize};

use crate::{Branch, Made, ProjectId, Rules, Task, TaskError, Tasks, WorktreeError};

/// 新しいタスクで作業する所。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum Place {
    /// プロジェクトのフォルダ
    #[default]
    Project,
    /// 新しいブランチの worktree
    New {
        /// 空なら、付ける
        #[serde(default)]
        branch: String,
        /// 起点にするブランチかコミット。空なら、origin の既定のブランチ
        #[serde(default)]
        base: String,
        /// 中にいくつものリポジトリがあるプロジェクトで、使うもの（プロジェクトからのパス）。空なら、全部
        #[serde(default)]
        only: Vec<String>,
    },
    /// 今あるブランチの worktree。リモートのもの（`origin/…`）なら、手元にも作る
    Existing {
        branch: String,
        #[serde(default)]
        only: Vec<String>,
    },
}

impl Place {
    pub fn new(branch: &str, base: &str) -> Self {
        Self::New { branch: branch.into(), base: base.into(), only: vec![] }
    }

    pub fn existing(branch: &str) -> Self {
        Self::Existing { branch: branch.into(), only: vec![] }
    }
}

/// 作業する所ができたら始めるもの。中身は、始める側だけが知っている。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Launch {
    pub command: String,
    /// 最初の指示。空なら、渡さない
    #[serde(default)]
    pub prompt: String,
    /// この 1 回だけ変える、始めるものの設定（項目 → 値）
    #[serde(default)]
    pub with: BTreeMap<String, String>,
}

/// タスクを使えるようにするまでに、残っていること。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Plan {
    pub place: Place,
    pub launch: Option<Launch>,
}

impl Plan {
    pub(crate) fn is_done(&self) -> bool {
        *self == Self::default()
    }

    /// 次にすることを、しないことにする。worktree なら、プロジェクトのフォルダで作業する。
    pub(crate) fn skip(self) -> Self {
        let launch = self.launch.filter(|_| self.place != Place::Project);
        Self { place: Place::Project, launch }
    }
}

/// 今していること。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Step {
    /// 起点のコミットを取りに行く
    Fetch,
    /// worktree を作る
    Create,
    /// 決めてあるものを始める
    Start,
}

/// まだ使えないタスクの様子。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Making {
    pub plan: Plan,
    /// 止まっていれば None
    pub step: Option<Step>,
    /// 止まった理由。途中でアプリを終えたのなら、無い
    pub error: Option<Message>,
}

impl From<Plan> for Making {
    fn from(plan: Plan) -> Self {
        Self { plan, step: None, error: None }
    }
}

/// 裏で進めているもの 1 つ。
struct Job {
    /// 止まっていれば None
    step: Option<Step>,
    error: Option<Message>,
    /// やめさせるときに立てる
    stop: Arc<AtomicBool>,
}

/// 裏で進めているもの。アプリを終えると忘れる（残っていることは、`Plan` として保存してある）。
#[derive(Default)]
pub(crate) struct Jobs {
    all: Mutex<BTreeMap<TaskId, Job>>,
    moved: Condvar,
}

impl Jobs {
    fn lock(&self) -> MutexGuard<'_, BTreeMap<TaskId, Job>> {
        self.all.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// もう動いていれば None。
    fn begin(&self, task: TaskId, step: Step) -> Option<Arc<AtomicBool>> {
        let mut all = self.lock();
        if all.get(&task).is_some_and(|job| job.step.is_some()) {
            return None;
        }
        let stop = Arc::<AtomicBool>::default();
        all.insert(task, Job { step: Some(step), error: None, stop: stop.clone() });
        Some(stop)
    }

    fn step(&self, task: TaskId, step: Step) {
        self.lock().entry(task).and_modify(|job| job.step = Some(step));
        self.moved.notify_all();
    }

    /// 終わった。止まったのなら、その理由を残す。
    fn end(&self, task: TaskId, error: Option<Message>) {
        let mut all = self.lock();
        match all.get_mut(&task).filter(|_| error.is_some()) {
            Some(job) => (job.step, job.error) = (None, error),
            None => drop(all.remove(&task)),
        }
        self.moved.notify_all();
    }

    fn stop(&self, only: Option<TaskId>) {
        let mine = |task: &TaskId| only.is_none_or(|only| only == *task);
        let busy = |(task, job): (&TaskId, &Job)| mine(task) && matches!(job.step, Some(Step::Fetch | Step::Create));
        let mut all = self.lock();
        all.iter().filter(|(task, _)| mine(task)).for_each(|(_, job)| job.stop.store(true, Ordering::Relaxed));
        while all.iter().any(busy) {
            all = self.moved.wait(all).unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// 一覧に、今の様子を入れる。
    pub fn show(&self, tasks: &mut [Task]) {
        let all = self.lock();
        for task in tasks {
            if let (Some(making), Some(job)) = (&mut task.making, all.get(&task.id)) {
                (making.step, making.error) = (job.step, job.error.clone());
            }
        }
    }
}

/// 作った worktree のこと。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Finished {
    /// 最新のものを取れなかったので、前に取ったものから始まっている
    pub stale: bool,
    /// 写すと決めてあるのに、写せなかったものがある
    pub incomplete: bool,
}

/// タスク 1 つを、使えるようにする係。手放すと、終わったことになる。
pub struct Maker<'a> {
    tasks: &'a Tasks,
    task: Task,
    /// プロジェクトのフォルダ
    project: String,
    stop: Arc<AtomicBool>,
    /// 残っていること
    pub plan: Plan,
    /// 止まった理由。手放したときに、一覧に残る
    pub error: Option<Message>,
}

impl Drop for Maker<'_> {
    fn drop(&mut self) {
        self.tasks.jobs.end(self.task.id, self.error.take());
    }
}

impl Tasks {
    /// 残っていることを始める。無いか、もう動いていれば None。
    pub fn make(&self, task: TaskId) -> Result<Option<Maker<'_>>, TaskError> {
        let (task, project) = self.find(task)?;
        let Some(Making { plan, .. }) = task.making.clone() else { return Ok(None) };
        let step = if plan.place == Place::Project { Step::Start } else { Step::Fetch };
        let started = self.jobs.begin(task.id, step);
        Ok(started.map(|stop| Maker { tasks: self, task, project, stop, plan, error: None }))
    }

    /// 止まったタスクで、次にすることを飛ばす。
    pub fn skip(&self, task: TaskId) -> Result<(), TaskError> {
        let (Task { folder, making, .. }, _) = self.find(task)?;
        let Some(Making { plan, .. }) = making else { return Ok(()) };
        self.settle(task, folder.as_deref(), &plan.skip()).map(drop)
    }

    /// worktree を作っている途中なら、やめさせて、片付くまで待つ。`only` が無ければ、全部。
    pub fn stop_making(&self, only: Option<TaskId>) {
        self.jobs.stop(only);
    }

    /// 消したタスクの様子を忘れる。
    pub(crate) fn forget(&self, task: TaskId) {
        self.jobs.end(task, None);
    }

    /// 作業する所と、残っていることを覚える。もう無いタスクなら false。
    pub(crate) fn settle(&self, task: TaskId, folder: Option<&str>, plan: &Plan) -> Result<bool, TaskError> {
        Ok(self.repository.settle_task(task, folder, Some(plan).filter(|plan| !plan.is_done()))?)
    }
}

/// worktree を作る相手と、作り方。
struct Site<'a> {
    task: &'a Task,
    /// プロジェクトのフォルダ
    project: &'a Path,
    rules: &'a Rules,
    stop: &'a AtomicBool,
}

impl Tasks {
    /// `place` の worktree を作り、タスクで作業する所にして、残っていることを `rest` にする。`next` は、起点が決まったときに呼ぶ。
    fn build(
        &self,
        Site { task, project, rules, stop }: &Site,
        place: &Place,
        rest: &Plan,
        suggest: impl FnOnce(&AtomicBool) -> Option<String>,
        next: impl FnOnce(),
    ) -> Result<Finished, TaskError> {
        let (from, named, only) = match place {
            Place::Project => return Ok(Finished::default()),
            Place::New { branch, base, only } => {
                (base.trim(), Some(branch.trim()).filter(|name| !name.is_empty()).map(Branch::Exact), only)
            }
            Place::Existing { branch, only } => (branch.trim(), Some(Branch::Existing(branch.trim())), only),
        };
        let base = self.worktrees.base(project, from, only, stop)?;
        let suggested = if named.is_none() { suggest(stop) } else { None };
        next();
        let branch = named.unwrap_or(Branch::Near(suggested.as_deref().unwrap_or(&task.title)));
        let Made { folder, incomplete } = self.worktrees.create(project, &base, branch, rules, stop)?;
        let kept = self.settle(task.id, Some(&folder), rest);
        if !matches!(kept, Ok(true)) {
            // 覚えられないか、その間にタスクが消された。今作ったものを残さない
            let _ = self.worktrees.remove(project, Path::new(&folder));
            return Err(kept.err().unwrap_or(WorktreeError::Stopped.into()));
        }
        Ok(Finished { stale: base.stale, incomplete })
    }

    /// プロジェクトのフォルダで作業しているタスクを、worktree に移す。できるまで戻らない（`stop_making` で、やめさせられる）。
    /// 中のものは、元のフォルダで動き続ける。
    pub fn move_out(
        &self,
        task: TaskId,
        place: &Place,
        rules: &Rules,
        suggest: impl FnOnce(&AtomicBool) -> Option<String>,
    ) -> Result<Finished, TaskError> {
        let (task, project) = self.find(task)?;
        if let Some(folder) = task.folder {
            return Err(TaskError::Housed(folder));
        }
        if task.making.is_some() {
            return Err(TaskError::Making);
        }
        let project = Path::new(&project);
        self.worktrees.check_place(project, place)?;
        let stop = self.jobs.begin(task.id, Step::Create).ok_or(TaskError::Making)?;
        let site = Site { task: &task, project, rules, stop: &stop };
        let done = self.build(&site, place, &Plan::default(), suggest, || {});
        self.jobs.end(task.id, None);
        done
    }
}

impl Maker<'_> {
    /// 名前を付けて作るブランチがあれば、そのプロジェクトとタスクの名前。
    pub fn unnamed(&self) -> Option<(ProjectId, &str)> {
        let blank = matches!(&self.plan.place, Place::New { branch, .. } if branch.trim().is_empty());
        blank.then_some((self.task.project, &self.task.title))
    }

    /// worktree を作り、作業する所を決める。`suggest` は、ブランチの名前の案を返すもので、時間のかかる準備が済んでから呼ぶ
    /// （案が無ければ、タスクの名前から付ける）。`tell` は、次に進んだときに呼ぶ。
    pub fn make_worktree(
        &mut self,
        rules: &Rules,
        suggest: impl FnOnce(&AtomicBool) -> Option<String>,
        tell: impl Fn(),
    ) -> Result<Finished, TaskError> {
        let next = || {
            self.tasks.jobs.step(self.task.id, Step::Create);
            tell();
        };
        let rest = Plan { place: Place::Project, launch: self.plan.launch.clone() };
        let site = Site { task: &self.task, project: Path::new(&self.project), rules, stop: &self.stop };
        let finished = self.tasks.build(&site, &self.plan.place, &rest, suggest, next)?;
        self.plan = rest;
        Ok(finished)
    }

    /// 作業する所ができたので、決めてあるものを始める。
    pub fn start(&self) {
        self.tasks.jobs.step(self.task.id, Step::Start);
    }

    /// 全部済んだ。
    pub fn finish(&mut self) -> Result<(), TaskError> {
        let (Task { folder, .. }, _) = self.tasks.find(self.task.id)?;
        self.plan = Plan::default();
        self.tasks.settle(self.task.id, folder.as_deref(), &self.plan).map(drop)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use kernel::StoreError;

    use super::*;
    use crate::tests::{Shelf, tasks_on};

    fn plan(branch: &str, base: &str, start: bool) -> Plan {
        let launch = Launch { command: "x.start".into(), prompt: "\n  go now \nplease".into(), ..Launch::default() };
        Plan { place: Place::new(branch, base), launch: start.then_some(launch) }
    }

    fn shown(t: &Tasks, task: TaskId) -> Task {
        t.board().unwrap().tasks.into_iter().find(|t| t.id == task).unwrap()
    }

    fn step(t: &Tasks, task: TaskId) -> Option<Step> {
        shown(t, task).making.unwrap().step
    }

    #[test]
    fn a_task_is_listed_at_once_and_can_be_used_when_everything_is_done() {
        let t = tasks_on(&Shelf::default());
        let web = t.add_project("/w/web").unwrap().id;
        let task = t.add_task(web, "a", plan("", "", true)).unwrap();
        assert_eq!(shown(&t, task.id), task);
        assert_eq!(t.folder(task.id), Err(TaskError::Making));
        let mut maker = t.make(task.id).unwrap().unwrap();
        assert!(t.make(task.id).unwrap().is_none(), "もう動いている");
        assert_eq!(step(&t, task.id), Some(Step::Fetch));
        let told = Cell::new(None);
        let finished =
            maker.make_worktree(&Rules::default(), |_| Some("fix/a".into()), || told.set(step(&t, task.id))).unwrap();
        assert_eq!((told.get(), finished), (Some(Step::Create), Finished { stale: true, incomplete: true }));
        // 始めるものは、もうここで動く
        assert_eq!(t.folder(task.id).unwrap(), r#"/w/web Near("fix/a")"#);
        maker.start();
        assert_eq!(step(&t, task.id), Some(Step::Start));
        maker.finish().unwrap();
        drop(maker);
        assert_eq!(shown(&t, task.id).making, None);
        assert_eq!(t.folder(task.id).unwrap(), r#"/w/web Near("fix/a")"#);
        assert!(t.make(task.id).unwrap().is_none(), "残っていることが無い");
    }

    #[test]
    fn the_place_to_start_from_and_a_branch_that_exists_are_handed_over() {
        let t = tasks_on(&Shelf::default());
        let web = t.add_project("/w/web").unwrap().id;
        let existing = Plan { place: Place::existing(" main "), launch: None };
        for (plan, folder, stale) in [
            (plan("x", " dev ", false), r#"/w/web Exact("x")dev"#, false),
            (existing, r#"/w/web Existing("main")main"#, false),
            (plan("", "", false), r#"/w/web Near("a")"#, true),
        ] {
            let task = t.add_task(web, "a", plan).unwrap().id;
            let finished = t.make(task).unwrap().unwrap().make_worktree(&Rules::default(), |_| None, || {}).unwrap();
            assert_eq!((t.folder(task).unwrap().as_str(), finished.stale), (folder, stale));
        }
        // すぐに分かる間違いは、足す前に断る
        let count = t.board().unwrap().tasks.len();
        let taken = WorktreeError::BranchTaken("taken".into());
        assert_eq!(t.add_task(web, "a", plan("taken", "", false)), Err(taken.into()));
        assert_eq!(t.board().unwrap().tasks.len(), count);
    }

    #[test]
    fn what_stopped_tells_why_and_goes_on_from_there_or_without_it() {
        let t = tasks_on(&Shelf::default());
        let web = t.add_project("/w/web").unwrap().id;
        let task = t.add_task(web, "", plan("", "gone", true)).unwrap();
        assert_eq!(task.title, "go now", "名前が無ければ、指示の 1 行目");
        let mut maker = t.make(task.id).unwrap().unwrap();
        assert_eq!(
            maker.make_worktree(&Rules::default(), |_| None, || {}),
            Err(WorktreeError::UnknownBase("gone".into()).into())
        );
        let why = Message { key: "why".into(), args: BTreeMap::new() };
        maker.error = Some(why.clone());
        drop(maker);
        let Making { step: now, error, plan } = shown(&t, task.id).making.unwrap();
        assert_eq!((now, error), (None, Some(why)));
        assert_eq!(plan, self::plan("", "gone", true), "やり直せるように、残っていることは、そのまま");
        assert!(t.make(task.id).unwrap().is_some(), "もう一度");
        t.skip(task.id).unwrap();
        assert_eq!(t.folder(task.id).unwrap(), "/w/web");
        assert!(shown(&t, task.id).making.is_some(), "始めるものは、まだ残っている");
        t.skip(task.id).unwrap();
        assert_eq!(shown(&t, task.id).making, None);
    }

    #[test]
    fn moving_into_a_worktree_can_be_stopped_and_tried_again() {
        let shelf = Shelf::default();
        let t = tasks_on(&shelf);
        let web = t.add_project("/w/web").unwrap().id;
        let task = t.add_task(web, "a", Plan::default()).unwrap().id;
        let go = |branch: &str| t.move_out(task, &Place::new(branch, ""), &Rules::default(), |_| None);
        std::thread::scope(|scope| {
            let moving = scope.spawn(|| go("slow"));
            while t.jobs.lock().is_empty() {
                std::thread::yield_now();
            }
            assert_eq!(go("x"), Err(TaskError::Making), "もう移している");
            t.stop_making(Some(task));
            assert_eq!(moving.join().unwrap(), Err(WorktreeError::Stopped.into()));
        });
        assert_eq!((shown(&t, task).folder, shelf.0.lock().unwrap().len()), (None, 0));
        go("x").unwrap();
        assert_eq!(t.folder(task).unwrap(), r#"/w/web Exact("x")"#);
    }

    #[test]
    fn a_task_that_goes_away_while_it_is_being_made_leaves_nothing() {
        let shelf = Shelf::default();
        let t = tasks_on(&shelf);
        let web = t.add_project("/w/web").unwrap().id;
        let add = |title: &str, branch: &str| t.add_task(web, title, plan(branch, "", false)).unwrap().id;
        let slow = add("a", "slow");
        std::thread::scope(|scope| {
            let making =
                scope.spawn(|| t.make(slow).unwrap().unwrap().make_worktree(&Rules::default(), |_| None, || {}));
            while step(&t, slow) != Some(Step::Create) {
                std::thread::yield_now();
            }
            t.stop_making(Some(slow));
            assert_eq!(making.join().unwrap(), Err(WorktreeError::Stopped.into()));
        });
        assert_eq!(step(&t, slow), None);
        // やめさせる前に、出来上がったもの
        let gone = add("b", "");
        let mut maker = t.make(gone).unwrap().unwrap();
        t.remove_task(gone).unwrap();
        assert_eq!(maker.make_worktree(&Rules::default(), |_| None, || {}), Err(WorktreeError::Stopped.into()));
        let full = add("full", "");
        let made = t.make(full).unwrap().unwrap().make_worktree(&Rules::default(), |_| None, || {});
        assert_eq!(made, Err(StoreError::Full.into()), "場所を覚えられない");
        assert!(shelf.0.lock().unwrap().is_empty());
    }
}
