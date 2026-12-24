//! プロジェクトとタスク。

use std::{
    path::{Path, PathBuf},
    sync::PoisonError,
};

use kernel::{Arg, Message, TaskId};
use serde::Deserialize;
use serde_json::{Value, json};
use task::{Board, Launch, Place, Plan, Project, ProjectId, Task, TaskChange};

use super::{Ask, Change, DONE, Nothing, OfTask, select::nearest};
use crate::{Core, errors::task_error, making::Asked, phrases, tidy::now};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Add {
    /// 絶対パス
    folder: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Clone {
    url: String,
    /// この中に置く。絶対パス
    folder: PathBuf,
    /// 空なら、リポジトリの名前
    #[serde(default)]
    name: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct New {
    name: String,
    /// この中に作る。絶対パス
    folder: PathBuf,
    /// git のリポジトリにしない
    #[serde(default)]
    plain: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Find {
    folder: PathBuf,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OfProject {
    project: ProjectId,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RenameProject {
    project: ProjectId,
    /// 空なら、フォルダの名前に戻す
    name: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Icon {
    project: ProjectId,
    /// 絶対パス。空なら、自動で探すものに戻す
    image: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Move {
    project: ProjectId,
    /// 上から何番目か（1 から）
    place: usize,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Remove {
    project: ProjectId,
    #[serde(default)]
    force: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MoveTask {
    task: TaskId,
    /// 画面で一緒に並んでいるものの中で、上から何番目か（1 から）
    place: usize,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AddTask {
    title: String,
    project: Option<ProjectId>,
    /// `project` の代わりに、プロジェクトの中のフォルダ
    #[serde(default)]
    folder: String,
    /// タスクだけの作業フォルダを作る。下の 3 つのどれかを書けば、これが無くても作る
    #[serde(default)]
    worktree: bool,
    /// 新しく作るブランチの名前
    branch: Option<String>,
    /// 起点にするブランチかコミット
    base: Option<String>,
    /// 今あるブランチで作る
    checkout: Option<String>,
    /// 一緒に始めるプラグイン
    agent: Option<String>,
    /// その最初の指示
    prompt: Option<String>,
    /// 呼んだタブ。始めるものに伝える
    tab: Option<String>,
    /// プラグインの準備（依存のインストールなど）が終わるまで待つ。`agent` は、その後に始める。
    /// 失敗したものがあれば、タスクは残して、失敗を返す
    #[serde(default)]
    wait: bool,
}

impl AddTask {
    /// 一緒には使えない書き方なら None。
    fn place(&self) -> Option<Place> {
        match self {
            Self { checkout: Some(branch), branch: None, base: None, .. } => {
                Some(Place::Existing { branch: branch.clone() })
            }
            Self { checkout: Some(_), .. } | Self { prompt: Some(_), agent: None, .. } => None,
            Self { worktree: false, branch: None, base: None, .. } => Some(Place::Project),
            Self { branch, base, .. } => {
                Some(Place::New { branch: branch.clone().unwrap_or_default(), base: base.clone().unwrap_or_default() })
            }
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rename {
    task: TaskId,
    title: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RemoveTask {
    task: TaskId,
    #[serde(default)]
    force: bool,
    /// worktree は残す
    #[serde(default)]
    keep: bool,
}

/// 本当にあるフォルダなら、そのパス。
fn existing(Add { folder }: Add) -> Result<String, Message> {
    let found = Path::new(&folder).is_absolute() && Path::new(&folder).is_dir();
    if found { Ok(folder) } else { Err(phrases::error_folder_missing(Arg::Text(folder))) }
}

impl Core {
    pub(super) fn project_command(&self, action: &str, ask: Ask) -> Result<Value, Message> {
        match action {
            "list" => {
                let Nothing {} = ask.read()?;
                let one = |p: Project| json!({ "id": p.id, "name": p.name, "path": p.path, "icon": p.icon });
                Ok(self.board()?.projects.into_iter().map(one).collect())
            }
            "add" => {
                let added = self.add_project(&existing(ask.read()?)?)?;
                self.tell(Change::Board);
                Ok(json!(added.id))
            }
            "open" => {
                let by = ask.by;
                let folder = existing(ask.read()?)?;
                let Board { tasks, opened, .. } = self.board()?;
                // worktree の中なら、そこで作業しているタスク
                let own = nearest(&folder, tasks.iter().filter_map(|t| Some((t.id, t.folder.clone()?))));
                let task = own.first().copied().map_or_else(
                    || {
                        // 登録したプロジェクトの中なら、それ。中にある別のリポジトリは、別のプロジェクト
                        let outer = self.project_at(&folder).ok().filter(|_| !Path::new(&folder).join(".git").exists());
                        let project = outer.map_or_else(|| self.add_project(&folder).map(|p| p.id), Ok)?;
                        self.tell(Change::Board);
                        // worktree を作っている途中のものは、ここでは作業しない
                        let works =
                            |t: &Task| t.folder.is_none() && self.tasks().is_ok_and(|all| all.folder(t.id).is_ok());
                        let here = |t: &&Task| t.project == project && t.archived.is_none() && works(t);
                        let last = tasks.iter().filter(here).find(|t| Some(t.id) == opened);
                        Ok(last.or_else(|| tasks.iter().find(here)).map(|t| t.id).ok_or(project))
                    },
                    |task| Ok(Ok(task)),
                )?;
                if !by.is_empty() {
                    return DONE;
                }
                match task {
                    Ok(task) => self.show_task(task),
                    Err(project) => {
                        *self.wanted.lock().unwrap_or_else(PoisonError::into_inner) = Some(project);
                        self.tell(Change::Project);
                        DONE
                    }
                }
            }
            "clone" => {
                let Clone { url, folder, name } = ask.read()?;
                let folder = self.clone_target(&url, &folder, &name)?;
                let added = self.clone_project(0, &url, &folder, |_| {})?;
                self.tell(Change::Board);
                Ok(json!(added.id))
            }
            "new" => {
                let New { name, folder, plain } = ask.read()?;
                let added = self.create_project(&folder, &name, !plain)?;
                self.tell(Change::Board);
                Ok(json!(added.id))
            }
            "find" => {
                let Find { folder } = ask.read()?;
                Ok(self.find_repositories(&folder).into_iter().map(|folder| json!({ "folder": folder })).collect())
            }
            "branches" => {
                let OfProject { project } = ask.read()?;
                Ok(self.project_branches(self.known(project)?)?.into_iter().map(|branch| json!(branch)).collect())
            }
            "rename" => {
                let RenameProject { project, name } = ask.read()?;
                self.rename_project(project, &name)?;
                self.tell(Change::Board);
                DONE
            }
            "icon" => {
                let Icon { project, image } = ask.read()?;
                self.set_project_icon(project, &image)?;
                self.tell(Change::Board);
                // 同じパスを選び直しても、中身は変わっていることがある
                self.tell(Change::Icon { project });
                DONE
            }
            "move" => {
                let Move { project, place } = ask.read()?;
                self.known(project)?;
                self.move_project(project, place.saturating_sub(1))?;
                self.tell(Change::Board);
                DONE
            }
            "remove" => {
                let by = ask.by;
                let Remove { project, force } = ask.read()?;
                self.known(project)?;
                let tasks: Vec<_> = self.board()?.tasks.into_iter().filter(|task| task.project == project).collect();
                // タスクが残っていれば断るので、動いているかは見なくてよい
                if !force && !tasks.is_empty() {
                    return Err(phrases::error_project_tasks(Arg::Number(tasks.len() as i64)));
                }
                self.remove_project_by(project, by)?;
                self.tell(Change::Board);
                DONE
            }
            _ => ask.unknown(),
        }
    }

    pub(super) fn task_command(&self, action: &str, ask: Ask) -> Result<Value, Message> {
        match action {
            "list" => {
                let Nothing {} = ask.read()?;
                // 片付けたものも出す。番号から引くスクリプトが、無いものと取り違えないように
                let one = |t: Task| {
                    let place = match t {
                        Task { archived: Some(_), .. } => "archived",
                        Task { pinned: true, .. } => "pinned",
                        _ => "",
                    };
                    // まだ使えないもの。止まっていれば stopped
                    let making = t.making.map(|making| making.step.map_or(json!("stopped"), |step| json!(step)));
                    json!({ "id": t.id, "project": t.project, "title": t.title, "folder": t.folder, "place": place, "making": making })
                };
                Ok(self.board()?.tasks.into_iter().map(one).collect())
            }
            "add" => {
                let (id, by) = (ask.id, ask.by);
                let new: AddTask = ask.read()?;
                let place = new.place().ok_or_else(|| phrases::error_command_arguments(Arg::Text(id.into())))?;
                let project = match new.project {
                    Some(project) => self.known(project)?,
                    None => self.project_at(&new.folder)?,
                };
                let start = |agent: String| {
                    Ok(Launch { command: self.starter(&agent)?, prompt: new.prompt.unwrap_or_default() })
                };
                let launch = new.agent.map(start).transpose()?;
                let (task, preparing) = self.new_task_by(project, &new.title, Plan { place, launch }, by)?;
                self.tell(Change::Board);
                // 終わると切れる。どのスクリプトにも、時間の上限がある
                let failed = new.wait && preparing.is_some_and(|preparing| preparing.iter().count() > 0);
                let asked = Asked { by: by.clone(), tab: new.tab, wait: new.wait };
                // 画面と違い、続きからやり直せないので、作りかけを残さない
                let unprepared = self.make_task_by(task.id, &asked).inspect_err(|_| {
                    let _ = self.remove_task_by(task.id, false, by);
                    self.tell(Change::Board);
                })?;
                if failed || unprepared {
                    return Err(phrases::error_task_unprepared(Arg::Text(task.id.0.to_string())));
                }
                Ok(json!(task.id))
            }
            "rename" => {
                let Rename { task, title } = ask.read()?;
                self.rename_task(task, &title)?;
                self.tell(Change::Board);
                DONE
            }
            "open" => {
                let by = ask.by;
                let OfTask { task } = ask.read()?;
                self.tasks()?.project_folder(task).map_err(task_error)?;
                if !by.is_empty() {
                    return DONE;
                }
                self.show_task(task)
            }
            "move" => {
                let MoveTask { task, place } = ask.read()?;
                self.tasks()?.place_task(task, place.saturating_sub(1)).map_err(task_error)?;
                self.tell(Change::Board);
                DONE
            }
            "pin" | "unpin" => {
                let change = TaskChange { pinned: Some(action == "pin"), ..TaskChange::default() };
                self.change_one(ask, &change)
            }
            "archive" => self.change_one(ask, &TaskChange { archived: Some(Some(now())), ..TaskChange::default() }),
            "restore" => self.change_one(ask, &TaskChange { archived: Some(None), ..TaskChange::default() }),
            "remove" => {
                let by = ask.by;
                let RemoveTask { task, force, keep } = ask.read()?;
                self.tasks()?.project_folder(task).map_err(task_error)?;
                // force なら、並びを読めないタスクも消せる
                if !force {
                    self.check_idle(task, &self.panes_of(task)?, force)?;
                    let chats = self.chats_of(task)?;
                    if chats > 0 {
                        return Err(phrases::error_task_chats(Arg::Number(chats as i64)));
                    }
                }
                self.remove_task_by(task, keep, by)?;
                self.tell(Change::Board);
                DONE
            }
            _ => ask.unknown(),
        }
    }

    fn show_task(&self, task: TaskId) -> Result<Value, Message> {
        // 前に頼まれたものより、こちらを出す
        self.take_wanted();
        // 画面がまだ読み込まれていなければ、これで開く
        self.open_task(task)?;
        self.tell(Change::Show { task });
        DONE
    }

    fn change_one(&self, ask: Ask, change: &TaskChange) -> Result<Value, Message> {
        let OfTask { task } = ask.read()?;
        self.tasks()?.folder(task).map_err(task_error)?;
        self.change_tasks(&[task], change)?;
        self.tell(Change::Board);
        DONE
    }

    /// 一覧にあれば、そのまま返す。
    fn known(&self, project: ProjectId) -> Result<ProjectId, Message> {
        self.project_path(project).map(|_| project)
    }

    pub(super) fn project_path(&self, project: ProjectId) -> Result<String, Message> {
        let found = self.board()?.projects.into_iter().find(|p| p.id == project);
        found.map(|p| p.path).ok_or_else(|| phrases::error_project_unknown(Arg::Number(project.0)))
    }

    /// `folder` の入っているプロジェクト。入れ子なら、一番内側。タスクの worktree の中からも分かる。
    pub(super) fn project_at(&self, folder: &str) -> Result<ProjectId, Message> {
        let Board { projects, tasks, .. } = self.board()?;
        let worktrees = tasks.into_iter().filter_map(|t| Some((t.project, t.folder?)));
        let found = nearest(folder, projects.into_iter().map(|p| (p.id, p.path)).chain(worktrees));
        found.first().copied().ok_or_else(|| phrases::error_project_outside(Arg::Text(folder.into())))
    }
}
