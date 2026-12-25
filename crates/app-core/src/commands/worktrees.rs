//! 今ある worktree。

use kernel::{Arg, Message};
use serde::Deserialize;
use serde_json::{Value, json};
use task::ProjectId;

use super::{Ask, Change, DONE};
use crate::{Core, Worktree, phrases};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct List {
    /// 無ければ、全部のプロジェクト
    project: Option<ProjectId>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Remove {
    folder: String,
    /// 無ければ、並んでいるものから探す
    project: Option<ProjectId>,
    /// 失うもの（コミットしていない変更など）を、後で取り出せる所に移してから消す
    #[serde(default)]
    stash: bool,
}

impl Core {
    pub(super) fn worktree_command(&self, action: &str, ask: Ask) -> Result<Value, Message> {
        match action {
            "list" => {
                let List { project } = ask.read()?;
                let one = |one: Worktree| {
                    let state = one.problem.as_ref().map_or(if one.merged { "merged" } else { "" }, |_| "kept");
                    let mut one = json!(one);
                    one["state"] = json!(state);
                    one
                };
                Ok(self.worktrees(project)?.into_iter().map(one).collect())
            }
            "remove" => {
                let Remove { folder, project, stash } = ask.read()?;
                let project = match project {
                    None => self.worktrees(None)?.into_iter().find(|one| one.folder == folder).map(|one| one.project),
                    project => project,
                };
                let project = project.ok_or_else(|| phrases::error_worktree_unknown(Arg::Text(folder.clone())))?;
                self.remove_worktree(project, &folder, stash)?;
                self.tell(Change::Board);
                DONE
            }
            _ => ask.unknown(),
        }
    }
}
