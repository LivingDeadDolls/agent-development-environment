use serde::{Deserialize, Serialize};

/// タスクの番号。消しても、ほかのタスクに使い回さない（番号に結び付いた記録を引き継がないように）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct TaskId(pub i64);
