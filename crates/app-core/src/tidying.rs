//! 保存したファイルを、プロジェクトごとに決めた道具で整える。行を最後に変えたコミットも、ここで聞く。

use adapter_files::{SearchError, blame, formatter, tidy};
use files::{Blame, Document};
use kernel::{Arg, Message, TaskId};

use crate::{
    Core,
    errors::{file_error, task_error},
    phrases,
};

impl Core {
    /// `version` は、保存したときの版。整えたら、読み直したもの。その種類の道具を決めていないか、もう書き換えられていれば None。
    pub fn tidy_file(&self, task: TaskId, path: &str, version: &str) -> Result<Option<Document>, Message> {
        let project = self.tasks()?.project_folder(task).map_err(task_error)?;
        let Some(own) = self.load_config().config.projects.remove(&project) else { return Ok(None) };
        let command = formatter(&own.format, path).map_err(|e| match e {
            SearchError::Regex(detail) | SearchError::Glob(detail) => phrases::error_format_rule(Arg::Text(detail)),
        })?;
        let Some(command) = command else { return Ok(None) };
        let root = self.work_folder(task)?;
        let file = self.files.target(&root, path).map_err(file_error)?;
        let env = self.shell_environment(&root);
        if self.read_file(task, path)?.version != version {
            return Ok(None);
        }
        tidy(&command, &root, &file, &env).map_err(|detail| phrases::error_format_failed(Arg::Text(detail)))?;
        self.read_file(task, path).map(Some)
    }

    /// `line` 行目（1 から）を、最後に変えたコミット。git で管理していないか、まだコミットしていない行なら None。
    pub fn blame(&self, task: TaskId, path: &str, line: u32) -> Result<Option<Blame>, Message> {
        Ok(blame(&self.work_folder(task)?, path, line))
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use serde_json::json;

    use crate::views::tests::opened;

    #[test]
    fn a_saved_file_is_tidied_with_what_the_project_says() {
        let (_data, core, task, work) = opened();
        fs::write(work.join("a.txt"), "b\na\n").unwrap();
        let tidy = |path: &str| core.tidy_file(task, path, &core.read_file(task, path).unwrap().version);
        assert_eq!(tidy("a.txt"), Ok(None));
        let project = core.board().unwrap().projects[0].id;
        let set = |rules: &str| {
            core.run("config.set", json!({ "key": "editor.format", "value": rules, "project": project })).unwrap()
        };
        set("*.txt: sh -c 'sort -o \"$0\" \"$0\"'\n*.md: no-such-tool");
        // 保存した後に、エージェントが書き換えていたら、触らない
        let saved = core.read_file(task, "a.txt").unwrap().version;
        fs::write(work.join("a.txt"), "c\nb\n").unwrap();
        assert_eq!(core.tidy_file(task, "a.txt", &saved), Ok(None));
        assert_eq!(tidy("a.txt").unwrap().unwrap().text.as_deref(), Some("b\nc\n"));
        fs::write(work.join("a.md"), "").unwrap();
        assert_eq!(tidy("a.md").unwrap_err().key, "error-format-failed");
        set("*.txt");
        assert_eq!(tidy("a.txt").unwrap_err().key, "error-format-rule");
        assert_eq!(core.blame(task, "a.txt", 1), Ok(None));
    }
}
