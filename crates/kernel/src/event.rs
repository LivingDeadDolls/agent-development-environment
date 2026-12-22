use crate::TaskId;

/// 済んだ出来事。起きた責務の crate が返し、app-core の routes.rs が、受け手に配る。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    TaskRemoved(TaskId),
}
