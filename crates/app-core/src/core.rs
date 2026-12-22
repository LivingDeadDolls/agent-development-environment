use std::path::{Path, PathBuf};

use adapter_project_image::FolderImages;
use adapter_pty::INHERITED;
use adapter_sqlite::SqliteTaskRepository;
use adapter_terminal_host::{Client, Launcher};
use kernel::{Message, TaskId};
use task::{Board, Project, ProjectId, Task, Tasks};
use terminal::{Listener, ListenerId, Size};

use crate::{
    TERMINAL_HOST,
    errors::{host_error, stop_error, store_error, task_error},
};

/// アプリにできることの全部。失敗は、人に見せる文にして返す。
pub struct Core {
    tasks: Tasks,
    pub(crate) terminals: Client,
}

impl Core {
    /// `data` は、アプリのデータを置くフォルダ。`program` は、このアプリの実行ファイル（端末ホストとしても動く）。
    pub fn open(data: &Path, program: PathBuf) -> Result<Self, Message> {
        let repository = SqliteTaskRepository::open(&data.join("state.db")).map_err(store_error)?;
        let launcher = Launcher { program, argument: TERMINAL_HOST, environment: INHERITED };
        Ok(Self {
            tasks: Tasks::new(Box::new(repository), Box::new(FolderImages)),
            terminals: Client::new(data.join("terminals"), launcher),
        })
    }

    pub fn board(&self) -> Result<Board, Message> {
        self.tasks.board().map_err(task_error)
    }

    pub fn add_project(&self, path: &str) -> Result<Project, Message> {
        self.tasks.add_project(path).map_err(task_error)
    }

    pub fn project_image(&self, project: ProjectId) -> Result<Option<String>, Message> {
        self.tasks.project_image(project).map_err(task_error)
    }

    pub fn add_task(&self, project: ProjectId, title: &str) -> Result<Task, Message> {
        self.tasks.add_task(project, title).map_err(task_error)
    }

    pub fn rename_task(&self, task: TaskId, title: &str) -> Result<String, Message> {
        self.tasks.rename_task(task, title).map_err(task_error)
    }

    pub fn remove_task(&self, task: TaskId) -> Result<(), Message> {
        self.tasks.remove_task(task).map(|events| self.route(events)).map_err(task_error)
    }

    pub fn remove_project(&self, project: ProjectId) -> Result<(), Message> {
        self.tasks.remove_project(project).map(|events| self.route(events)).map_err(task_error)
    }

    pub fn open_terminal(
        &self,
        task: TaskId,
        size: Size,
        restart: bool,
        listener: Listener,
    ) -> Result<ListenerId, Message> {
        self.terminals.open(task, self.tasks.folder(task), size, restart, listener).map_err(host_error)
    }

    pub fn detach_terminal(&self, listener: ListenerId, drawn: usize) {
        self.terminals.detach(listener, drawn);
    }

    pub fn detach_all_terminals(&self) {
        self.terminals.detach_all();
    }

    pub fn terminal_drawn(&self, listener: ListenerId, bytes: usize) {
        self.terminals.drawn(listener, bytes);
    }

    pub fn write_terminal(&self, task: TaskId, data: &[u8]) {
        self.terminals.write(task, data);
    }

    /// 動いているターミナルの数。
    pub fn running_terminals(&self) -> usize {
        self.terminals.running()
    }

    /// 全部のターミナルを、中の作業ごと止める。
    pub fn stop_terminals(&self) -> Result<(), Message> {
        self.terminals.stop().map_err(stop_error)
    }

    pub fn resize_terminal(&self, task: TaskId, size: Size) {
        self.terminals.resize(task, size);
    }
}
