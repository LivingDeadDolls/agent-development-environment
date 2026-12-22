use std::path::Path;

use adapter_project_image::FolderImages;
use adapter_pty::LoginShell;
use adapter_sqlite::SqliteTaskRepository;
use kernel::{Message, TaskId};
use task::{Board, Project, ProjectId, Task, Tasks};
use terminal::{Listener, ListenerId, OpenError, Size, Terminals};

use crate::errors::{pty_error, store_error, task_error};

/// アプリにできることの全部。失敗は、人に見せる文にして返す。
pub struct Core {
    tasks: Tasks,
    pub(crate) terminals: Terminals,
}

impl Core {
    /// `data` は、アプリのデータを置くフォルダ。
    pub fn open(data: &Path) -> Result<Self, Message> {
        let repository = SqliteTaskRepository::open(&data.join("state.db")).map_err(store_error)?;
        Ok(Self {
            tasks: Tasks::new(Box::new(repository), Box::new(FolderImages)),
            terminals: Terminals::new(Box::new(LoginShell)),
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
        self.terminals.open(task, || self.tasks.folder(task), size, restart, listener).map_err(|e| match e {
            OpenError::Folder(e) => task_error(e),
            OpenError::Pty(e) => pty_error(e),
        })
    }

    pub fn detach_terminal(&self, task: TaskId, listener: ListenerId, drawn: usize) {
        self.terminals.detach(task, listener, drawn);
    }

    pub fn detach_all_terminals(&self) {
        self.terminals.detach_all();
    }

    pub fn terminal_drawn(&self, task: TaskId, listener: ListenerId, bytes: usize) {
        self.terminals.drawn(task, listener, bytes);
    }

    pub fn write_terminal(&self, task: TaskId, data: &[u8]) {
        self.terminals.write(task, data);
    }

    pub fn resize_terminal(&self, task: TaskId, size: Size) {
        self.terminals.resize(task, size);
    }
}
