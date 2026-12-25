//! 今ある worktree を並べ、いらないものを片付ける。タスクのものは、タスクと一緒に消す（`remove_task`）。

use std::path::{Path, PathBuf};

use kernel::{Arg, Message, TaskId};
use serde::Serialize;
use task::{Listed, ProjectId, Task, TaskError};

use crate::{Change, Core, errors::task_error, phrases, tidy::now};

/// 今ある worktree 1 つ。
#[derive(Debug, Serialize)]
pub struct Worktree {
    pub project: ProjectId,
    pub folder: String,
    pub branch: Option<String>,
    /// ここで作業しているタスク
    pub task: Option<TaskId>,
    /// このアプリが作ったもの
    pub made: bool,
    /// 変更が、取り込み先に入っている
    pub merged: bool,
    /// 最後にコミットかブランチの切り替えをした時刻（1970 年からの秒）
    pub used: u64,
    /// 中で、コマンドか会話が動いている
    pub busy: bool,
    /// 消すと失うものがあれば、その理由
    pub problem: Option<Message>,
    /// 失うものを、後で取り出せる所に移せば、消せる
    pub saveable: bool,
    /// 設定で決めた日数がたてば、自動で消す。このアプリが作り、取り込み済みで、変更が無い、片付けたタスクのもの。
    /// タスクと一緒に消えてしまうもの（メモ、`holds_nothing`）があれば除く
    pub idle: bool,
}

/// リンクを通した別の書き方でも、同じ所と分かるように。
fn real(path: &str) -> PathBuf {
    Path::new(path).canonicalize().unwrap_or_else(|_| path.into())
}

impl Core {
    /// プロジェクトのフォルダが、この中にある worktree か。そこで作業しているタスクは、自分のフォルダを持たない。
    fn holds_project(&self, folder: &Path) -> Result<bool, Message> {
        Ok(self.board()?.projects.iter().any(|project| real(&project.path).starts_with(folder)))
    }

    /// `project` が無ければ、全部のプロジェクトのもの。1 つごとに git に聞くので、時間がかかることがある。
    pub fn worktrees(&self, project: Option<ProjectId>) -> Result<Vec<Worktree>, Message> {
        let board = self.board()?;
        let tasks: Vec<_> = board.tasks.iter().filter_map(|t| Some((t.id, real(t.folder.as_deref()?)))).collect();
        let away = |task: TaskId| {
            // メモと、後で見るための印も、タスクと一緒に消える
            let plain = |one: &Task| one.archived.is_some() && one.note.is_empty() && !one.unread;
            board.tasks.iter().any(|one| one.id == task && plain(one)) && self.holds_nothing(task)
        };
        let mut all: Vec<Worktree> = vec![];
        for id in board.projects.iter().map(|one| one.id).filter(|id| project.is_none_or(|only| only == *id)) {
            // 1 つのプロジェクトを読めなくても、ほかのものは見せる
            let found = match self.tasks()?.worktrees(id) {
                Err(e) if project.is_none() => {
                    log::warn!("could not list the worktrees of a project: {e:?}");
                    continue;
                }
                found => found.map_err(task_error)?,
            };
            for Listed { folder, branch, made, merged, used, problem, saveable } in found {
                // 同じリポジトリの中の、別のフォルダも、プロジェクトにしていることがある
                if all.iter().any(|one| one.folder == folder) {
                    continue;
                }
                let at = real(&folder);
                if self.holds_project(&at)? {
                    continue;
                }
                let task = tasks.iter().find(|(_, folder)| folder.starts_with(&at)).map(|(task, _)| *task);
                let busy = task.is_some_and(|task| self.is_busy(task));
                all.push(Worktree {
                    project: board.tasks.iter().find(|one| Some(one.id) == task).map_or(id, |one| one.project),
                    idle: made && merged && problem.is_none() && !busy && task.is_some_and(away),
                    busy,
                    saveable,
                    problem: problem.map(|problem| task_error(TaskError::Worktree(problem))),
                    folder,
                    branch,
                    task,
                    made,
                    merged,
                    used,
                });
            }
        }
        Ok(all)
    }

    /// 自動で消すもの（`Worktree::idle`）のうち、プロジェクトの設定で決めた日数使っていないもの。
    fn idle_worktrees(&self) -> Result<Vec<Worktree>, Message> {
        let config = self.config_now()?;
        let projects = self.board()?.projects;
        let days = |project: ProjectId| {
            let path = projects.iter().find(|one| one.id == project).map(|one| one.path.as_str());
            path.map_or(0, |path| config.worktree_in(path).tidy_days)
        };
        if projects.iter().all(|project| days(project.id) <= 0) {
            return Ok(vec![]);
        }
        let mut all = self.worktrees(None)?;
        all.retain(|one| {
            let (days, unused) = (days(one.project), now().saturating_sub(one.used as i64));
            one.idle && days > 0 && unused >= days * 24 * 60 * 60
        });
        Ok(all)
    }

    /// 自動で消すものを消す。設定でオンにしてあるプロジェクトのものだけ。何を消したかは、記録に残す。
    pub fn tidy_worktrees(&self) {
        let idle = match self.idle_worktrees() {
            Ok(idle) => idle,
            Err(e) => return log::warn!("could not look for idle worktrees: {}", e.key),
        };
        for Worktree { folder, branch, task, .. } in idle {
            let Some(task) = task else { continue };
            let name = branch.unwrap_or(folder);
            match self.remove_task(task, false) {
                Ok(()) => log::info!("removed a merged worktree that was not used: {name}"),
                Err(e) => log::warn!("could not remove an idle worktree ({name}): {}", e.key),
            }
            self.tell(Change::Board);
        }
    }

    /// タスクと一緒に消えてしまうもの（会話、保存していないファイルの直し、送っていない差分のメモ）が無い。
    fn holds_nothing(&self, task: TaskId) -> bool {
        self.chats_of(task).is_ok_and(|chats| chats == 0)
            && self.draft_paths(task).is_ok_and(|paths| paths.is_empty())
            && self.review(task).is_ok_and(|review| review.notes.iter().all(|note| note.sent.is_some()))
    }

    fn is_busy(&self, task: TaskId) -> bool {
        let panes: Vec<_> = self.layout(task).unwrap_or_default().panes().iter().map(|pane| pane.id).collect();
        self.panes_busy(task, &panes).unwrap_or(true)
    }

    /// タスクの worktree は、このアプリが作ったものか。worktree が無ければ None。
    pub fn made_worktree(&self, task: TaskId) -> Result<Option<bool>, Message> {
        self.tasks()?.made_worktree(task).map_err(task_error)
    }

    /// どのタスクのものでもない worktree を消す。`save` なら、失うものを、後で取り出せる所に移してから消す。
    pub fn remove_worktree(&self, project: ProjectId, folder: &str, save: bool) -> Result<(), Message> {
        let at = real(folder);
        let using = |folder: Option<String>| folder.is_some_and(|folder| real(&folder).starts_with(&at));
        if let Some(task) = self.board()?.tasks.into_iter().find(|task| using(task.folder.clone())) {
            return Err(phrases::error_worktree_task(Arg::Text(folder.into()), Arg::Number(task.id.0)));
        }
        // 中のフォルダを渡されると、それを含む worktree が丸ごと消える
        if self.holds_project(&at)? || !self.tasks()?.is_worktree(project, folder).map_err(task_error)? {
            return Err(phrases::error_worktree_unknown(Arg::Text(folder.into())));
        }
        self.tasks()?.discard_worktree(project, folder, save).map_err(task_error)
    }

    /// `branch` のいる worktree で、どのタスクも使っていないもの。プロジェクトのフォルダになっているものは除く。
    pub(crate) fn vacant(&self, project: ProjectId, branch: &str) -> Result<Option<String>, Message> {
        let found = self.project_branches(project)?.into_iter().find(|one| !one.remote && one.name == branch.trim());
        let folder = found.filter(|one| one.task.is_none()).and_then(|one| one.folder);
        let Some(folder) = folder else { return Ok(None) };
        Ok((!self.holds_project(&real(&folder))?).then_some(folder))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};
    use task::{Place, Plan};

    use crate::making::tests::Room;

    #[test]
    fn a_worktree_made_elsewhere_can_be_worked_in_and_is_left_when_the_task_goes() {
        let room = Room::new();
        let elsewhere = room.web().with_file_name("elsewhere");
        room.git(&["worktree", "add", "-q", elsewhere.to_str().unwrap(), "dev"]);
        let listed = |of: &str| {
            let all = room.core.run("worktree.list", json!({ "project": room.project })).unwrap();
            all.as_array().unwrap().iter().map(|one| one[of].clone()).collect::<Vec<_>>()
        };
        assert_eq!(
            [listed("branch"), listed("made"), listed("task")],
            [vec![json!("dev")], vec![json!(false)], vec![Value::Null]]
        );
        let task = room.add(json!({ "title": "a", "checkout": "dev" })).unwrap();
        assert_eq!(listed("task"), std::slice::from_ref(&task));
        assert_eq!(room.core.board().unwrap().tasks[0].folder.as_deref(), elsewhere.to_str());
        let remove = json!({ "folder": elsewhere, "project": room.project });
        let used = room.core.run("worktree.remove", remove.clone()).unwrap_err().key;
        assert_eq!(used, "error-worktree-task");
        room.core.run("task.remove", json!({ "task": task })).unwrap();
        assert!(elsewhere.exists(), "ほかの道具で作ったものは、頼まれなければ消さない");
        // 変更があれば断り、頼まれれば、残してから消す
        std::fs::write(elsewhere.join("new"), "1").unwrap();
        assert_eq!(room.core.run("worktree.remove", remove.clone()).unwrap_err().key, "error-worktree-changed");
        let mut save = remove;
        save["stash"] = json!(true);
        room.core.run("worktree.remove", save).unwrap();
        assert_eq!((listed("branch"), room.ask(&["stash", "list"]).lines().count()), (vec![], 1));
        assert_eq!(room.ask(&["branch", "--list", "dev"]).trim(), "dev", "初めからあったブランチは残る");
    }

    #[test]
    fn a_worktree_that_was_there_stays_when_nothing_could_be_started_in_it() {
        let room = Room::new();
        let kept = room.web().with_file_name("kept");
        room.git(&["worktree", "add", "-q", kept.to_str().unwrap(), "dev"]);
        room.script("exit 1");
        let failed = room.add(json!({ "title": "a", "checkout": "dev", "agent": "x" }));
        assert_eq!(failed, Err("error-plugin-failed".into()));
        assert!(kept.exists() && room.core.board().unwrap().tasks.is_empty());
    }

    #[test]
    fn a_worktree_that_is_a_project_too_is_never_offered() {
        let room = Room::new();
        let release = room.web().with_file_name("release");
        room.git(&["worktree", "add", "-q", release.to_str().unwrap(), "dev"]);
        room.core.run("project.add", json!({ "folder": release })).unwrap();
        assert_eq!(room.core.run("worktree.list", json!({})), Ok(json!([])));
        let remove = |folder: &std::path::Path| {
            let args = json!({ "folder": folder, "project": room.project });
            room.core.run("worktree.remove", args).map_err(|e| e.key)
        };
        assert_eq!(remove(&release), Err("error-worktree-unknown".into()));
        let used = room.add(json!({ "title": "a", "checkout": "dev" }));
        assert_eq!(used, Err("error-worktree-branch-in-use".into()), "引き取らない");
        // 中のフォルダを渡しても、丸ごと消さない
        room.add(json!({ "title": "b", "worktree": true })).unwrap();
        let inner = room.web().with_file_name("web.worktrees").join("b/inner");
        std::fs::create_dir(&inner).unwrap();
        assert_eq!(remove(&inner), Err("error-worktree-unknown".into()));
        assert!(release.exists() && inner.exists());
    }

    #[test]
    fn only_what_is_merged_unused_and_put_away_is_removed_by_itself() {
        let room = Room::new();
        let add = |title: &str| room.add(json!({ "title": title, "worktree": true })).unwrap();
        let [away, _, kept, noted] = ["away", "used", "kept", "noted"].map(add);
        let folder = |task: &Value| room.task(kernel::TaskId(task.as_i64().unwrap())).folder.unwrap();
        // 変更のあるもの
        std::fs::write(std::path::Path::new(&folder(&kept)).join("new"), "1").unwrap();
        room.core.run("task.note", json!({ "task": noted, "text": "1" })).unwrap();
        for task in [&away, &kept, &noted] {
            room.core.run("task.archive", json!({ "task": task })).unwrap();
        }
        // 40 日前から使っていないことにする
        for name in ["away", "used", "kept", "noted"] {
            let log = room.web().join(".git/worktrees").join(name).join("logs/HEAD");
            let then = std::time::SystemTime::now() - std::time::Duration::from_secs(40 * 24 * 60 * 60);
            std::fs::File::options().append(true).open(log).unwrap().set_modified(then).unwrap();
        }
        let left = || room.core.board().unwrap().tasks.into_iter().map(|task| task.title).collect::<Vec<_>>();
        room.core.tidy_worktrees();
        assert_eq!(left().len(), 4, "初めは、消さない");
        let set = |days: i64| {
            room.core.run("config.set", json!({ "key": "worktree.tidy_days", "value": days, "project": room.project }))
        };
        set(60).unwrap();
        room.core.tidy_worktrees();
        assert_eq!(left().len(), 4, "まだ 60 日たっていない");
        set(30).unwrap();
        room.core.tidy_worktrees();
        let mut left = left();
        left.sort();
        assert_eq!(left, ["kept", "noted", "used"], "片付けていないものと、変更かメモのあるものは残る");
    }

    #[test]
    fn a_task_with_changes_goes_only_after_they_are_put_aside() {
        let room = Room::new();
        let place = Place::new("x", "");
        let task = room.core.new_task(room.project, "a", Plan { place, launch: None }).unwrap().id;
        room.core.make_task(task).unwrap();
        let folder = room.task(task).folder.unwrap();
        std::fs::write(std::path::Path::new(&folder).join("new"), "1").unwrap();
        let listed = room.core.worktrees(None).unwrap();
        assert_eq!((listed.len(), listed[0].merged, listed[0].saveable, listed[0].task), (1, true, true, Some(task)));
        let refused = room.core.run("task.remove", json!({ "task": task })).unwrap_err().key;
        assert_eq!(refused, "error-worktree-changed");
        room.core.run("task.remove", json!({ "task": task, "stash": true })).unwrap();
        assert_eq!((room.core.board().unwrap().tasks.len(), room.ask(&["stash", "list"]).lines().count()), (0, 1));
        assert!(room.core.worktrees(None).unwrap().is_empty());
    }
}
