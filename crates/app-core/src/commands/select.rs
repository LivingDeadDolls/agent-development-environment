//! 番号の代わりに、名前・ブランチ・フォルダで書かれた、タスクとプロジェクト。

use std::path::Path;

use kernel::{Arg, Message, TaskId};
use serde_json::{Value, json};
use task::Task;

use crate::{Core, phrases};

/// `folder`（絶対パス）の入っている所。入れ子なら、一番内側。同じ所のものが、いくつもあることがある。
/// 無いフォルダなら、どこにも入っていない（文字の並びだけで決めると、「今いる所/../消した所」が、今いる所の中になる）。
pub(super) fn nearest<T>(folder: &str, places: impl Iterator<Item = (T, String)>) -> Vec<T> {
    // リンクを通した別の書き方でも、同じ所と分かるように
    let real = |path: &str| Path::new(path).canonicalize().ok().filter(|_| Path::new(path).is_absolute());
    let Some(at) = real(folder) else { return vec![] };
    let depth = |(id, place): (T, String)| {
        let place = real(&place)?;
        at.starts_with(&place).then(|| (id, place.components().count()))
    };
    let around: Vec<_> = places.filter_map(depth).collect();
    let inner = around.iter().map(|(_, depth)| *depth).max();
    around.into_iter().filter(|(_, depth)| Some(*depth) == inner).map(|(id, _)| id).collect()
}

/// `folder` の作業ツリーで、今いるブランチ。タスクの数だけ見るので、git は呼ばずに、書いてあるものを読む。
fn branch_of(folder: &str) -> Option<String> {
    let top = Path::new(folder).ancestors().find(|above| above.join(".git").exists())?;
    // worktree では、本当の場所を書いたファイル（相対パスのこともある）
    let git = match std::fs::read_to_string(top.join(".git")) {
        Ok(text) => top.join(text.strip_prefix("gitdir: ")?.trim_end()),
        Err(_) => top.join(".git"),
    };
    let head = std::fs::read_to_string(git.join("HEAD")).ok()?;
    Some(head.strip_prefix("ref: refs/heads/")?.trim_end().into())
}

/// 同じ名前か。フォルダの名前は、濁点の分かれた形のことがある。
fn same(one: &str, other: &str) -> bool {
    adapter_macos::composed(one) == adapter_macos::composed(other)
}

impl Core {
    /// 引数の `task` と `project` が、番号でなく文字なら、それが指すものの番号にする。
    pub(super) fn select(&self, args: &mut Value) -> Result<(), Message> {
        for name in ["task", "project"] {
            let Some(Value::String(text)) = args.get(name) else { continue };
            let found = if name == "task" { self.tasks_at(text)? } else { self.projects_at(text)? };
            let id = match found[..] {
                [id] => id,
                [] => return Err(phrases::error_select_none(Arg::Text(text.clone()))),
                _ => {
                    let ids: Vec<_> = found.iter().map(i64::to_string).collect();
                    return Err(phrases::error_select_many(Arg::Text(ids.join(", ")), Arg::Text(text.clone())));
                }
            };
            args[name] = json!(id);
        }
        Ok(())
    }

    fn tasks_at(&self, text: &str) -> Result<Vec<i64>, Message> {
        let (tasks, all) = (self.board()?.tasks, self.tasks()?);
        // worktree を作っている途中のものは、まだどこでも作業していない
        let places = tasks.iter().filter_map(|task| Some((task, all.folder(task.id).ok()?)));
        let mut found: Vec<&Task> = match text.split_once(':') {
            Some(("path", at)) => nearest(at, places),
            Some(("branch", branch)) => {
                let on = |folder: &str| branch_of(folder).is_some_and(|on| same(&on, branch));
                places.filter(|(_, folder)| on(folder)).map(|(task, _)| task).collect()
            }
            _ => {
                let title = text.strip_prefix("name:").unwrap_or(text);
                tasks.iter().filter(|task| same(&task.title, title)).collect()
            }
        };
        // 片付けたものは、ほかに無いときだけ
        if found.iter().any(|task| task.archived.is_none()) {
            found.retain(|task| task.archived.is_none());
        }
        Ok(found.iter().map(|task| task.id.0).collect())
    }

    /// `folder` で作業しているタスクが 1 つだけなら、それ。片付けたものは数えない。
    pub(super) fn only_task_in(&self, folder: &str) -> Option<TaskId> {
        let found = self.tasks_at(&format!("path:{folder}")).ok()?;
        let [task] = found[..] else { return None };
        self.board().ok()?.tasks.iter().any(|t| t.id.0 == task && t.archived.is_none()).then_some(TaskId(task))
    }

    fn projects_at(&self, text: &str) -> Result<Vec<i64>, Message> {
        if let Some(at) = text.strip_prefix("path:") {
            return self.project_at(at).map(|project| vec![project.0]);
        }
        let name = text.strip_prefix("name:").unwrap_or(text);
        Ok(self
            .board()?
            .projects
            .iter()
            .filter(|project| same(&project.name, name))
            .map(|project| project.id.0)
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tasks_and_projects_are_found_by_name_branch_and_folder() {
        let data = tempfile::tempdir().unwrap();
        let core = Core::open(data.path(), "/no/such/program".into(), "".into());
        let [web, api] = ["web", "api"].map(|name| data.path().join(name));
        std::fs::create_dir_all(web.join("src")).unwrap();
        std::fs::create_dir_all(&api).unwrap();
        let git = std::process::Command::new("git").args(["init", "-q", "-b", "fix/1"]).arg(&web).status().unwrap();
        assert!(git.success());
        for folder in [&web, &api] {
            core.run("project.add", json!({ "folder": folder })).unwrap();
        }
        for (title, project) in [("fix: a", "web"), ("same", "api"), ("same", &format!("path:{}", api.display()))] {
            core.run("task.add", json!({ "title": title, "project": project })).unwrap();
        }
        let at = |text: &str| {
            let mut args = json!({ "task": text });
            core.select(&mut args).map(|()| args["task"].as_i64().unwrap())
        };
        let inside = format!("path:{}", web.join("src").display());
        for text in ["fix: a", "name:fix: a", "branch:fix/1", &inside] {
            assert_eq!(at(text), Ok(1), "{text}");
        }
        // 無いフォルダと相対パスは、今いる所の中に見える書き方でも、当てはまらない
        let gone = [format!("path:{}/~/old", web.display()), format!("path:{}/../old", web.display())];
        for text in ["fix", "branch:main", "path:/", "", "path:web", &gone[0], &gone[1]] {
            assert_eq!(at(text), Err(phrases::error_select_none(Arg::Text(text.into()))));
        }
        core.run("task.add", json!({ "title": "fix: a", "project": "web" })).unwrap();
        core.run("task.archive", json!({ "task": 4 })).unwrap();
        assert_eq!((at("fix: a"), at(&inside)), (Ok(1), Ok(1)), "片付けたものは、数えない");
        let mut args = json!({ "project": gone[1] });
        assert_eq!(core.select(&mut args).unwrap_err().key, "error-project-outside");
        let many = phrases::error_select_many(Arg::Text("2, 3".into()), Arg::Text("same".into()));
        assert_eq!(at("same"), Err(many));
        core.run("project.rename", json!({ "project": 2, "name": "フ\u{3099}ログ" })).unwrap();
        let mut args = json!({ "project": "ブログ" });
        core.select(&mut args).unwrap();
        assert_eq!(args["project"], 2);
        core.run("project.rename", json!({ "project": 2, "name": "" })).unwrap();
        // 番号は、そのまま
        let mut args = json!({ "task": 9, "project": "api" });
        core.select(&mut args).unwrap();
        assert_eq!(args, json!({ "task": 9, "project": 2 }));
    }
}
