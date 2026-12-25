//! 短い文（コミットメッセージなど）を、プラグインに書いてもらう。ここにあるのは、何を書いてほしいかだけで、誰がどう書くかは知らない。

use std::time::{Duration, Instant};

use crate::{
    Core,
    errors::{change_error, task_error},
    phrases,
};
use adapter_plugin_folder::{Stop, answer};
use changes::{Area, Scope, Wanted, material};
use config::MessageStyle;
use kernel::{Arg, Message, TaskId};
use plugin::Manifest;

/// 書き終わるのを待つ時間。
const PATIENCE: Duration = Duration::from_secs(120);
/// ブランチの名前を付けてもらうのを、待つ時間。
const NAMING: Duration = Duration::from_secs(30);
/// 短い文の口に、ブランチの名前を頼むときの書き方。
const NAME: &str = "Name a git branch for the commit whose subject is the material. Reply with one branch name only: \
    <type>/<2-4 english words in kebab-case>. The type is one of feat, fix, docs, refactor, chore. Lowercase ASCII, at most 40 characters.";
/// 書き方の見本にする、最近のコミットの数。
const SAMPLES: usize = 15;

impl Core {
    /// `how` の書き方で、`material` を材料にした文を書いてもらう。設定で選んだプラグインか、無ければ、先に有効にしたもの。
    /// `task` は、プロジェクトごとの設定を使うため。
    pub(crate) fn write(&self, task: Option<TaskId>, how: &str, text: &str, stop: &Stop) -> Result<String, Message> {
        let project = task.map(|task| self.tasks()?.project_folder(task).map_err(task_error)).transpose()?;
        let (script, folder, env) = self
            .writer(project.as_deref(), |manifest| manifest.text_run.as_ref())
            .ok_or_else(phrases::error_writer_none)?;
        let start = Instant::now();
        // 空の材料を断るものがある
        let text = if text.trim().is_empty() { "(none)" } else { text };
        let said = answer(PATIENCE, &script, &[how.into()], text, &folder, &env, stop);
        let name = || Arg::Text(folder.file_name().unwrap_or_default().to_string_lossy().into_owned());
        match said {
            _ if stop.stopped() => Err(phrases::error_change_stopped()),
            Ok(said) if !said.trim().is_empty() => Ok(said.trim().into()),
            Err(problem) if start.elapsed() < PATIENCE => Err(phrases::error_plugin_failed(name(), Arg::Text(problem))),
            _ => Err(phrases::error_writer_silent(name())),
        }
    }

    /// ステージした分（無ければ、コミットしていない変更の全部）のコミットメッセージを書いてもらう。`stop_change` で、途中でやめられる。
    pub fn write_message(&self, task: TaskId) -> Result<String, Message> {
        let stop = Stop::default();
        let stopping = stop.clone();
        self.acting.during(task, move || stopping.stop(), || self.message_of(task, &stop))
    }

    fn message_of(&self, task: TaskId, stop: &Stop) -> Result<String, Message> {
        let repository = self.repository(task)?;
        let staged = repository.files(&Scope::Staged).map_err(change_error)?;
        let listed =
            if staged.files.is_empty() { repository.files(&Scope::Uncommitted).map_err(change_error)? } else { staged };
        if listed.files.is_empty() {
            return Err(phrases::error_change_nothing());
        }
        let wanted: Vec<_> = listed
            .files
            .iter()
            .map(|file| Wanted { path: file.path.clone(), old: file.old.clone(), fresh: file.area == Area::Untracked })
            .collect();
        let patches = repository.patches((&listed.from, &listed.to), &wanted, true);
        // まだコミットが 1 つも無ければ、見本も無い
        let recent = repository.commits(None, "HEAD", SAMPLES).unwrap_or_default();
        let recent: Vec<_> = recent.into_iter().map(|commit| commit.subject).collect();
        let branch = repository.branch().ok();
        let text = material(&listed.files, &patches, branch.as_deref(), &recent);
        self.write(Some(task), &self.how(task)?, &text, stop)
    }

    /// `title` から付けたブランチの名前。メッセージを書くプラグインだけに頼み、ほかには `title` を渡さない。付けられなければ None。
    pub(crate) fn name_from(&self, task: TaskId, title: &str, stop: &Stop) -> Option<String> {
        let project = self.tasks().ok()?.project_folder(task).ok()?;
        let writer = self.writer(Some(&project), |manifest| manifest.text_run.as_ref()).map(|(_, folder, _)| folder);
        let own = |manifest: &Manifest| {
            let folder = writer.as_ref().and_then(|folder| folder.file_name());
            folder.is_none_or(|folder| folder == manifest.id.as_str())
        };
        // 名前の口があれば、そちら
        let namer = self.writer(Some(&project), |manifest| manifest.branch_run.as_ref().filter(|_| own(manifest)));
        let named = match namer {
            Some((script, folder, env)) => answer(NAMING, &script, &[title.into()], "", &folder, &env, stop),
            None => {
                let (script, folder, env) = self.writer(Some(&project), |manifest| manifest.text_run.as_ref())?;
                answer(NAMING, &script, &[NAME.into()], title, &folder, &env, stop)
            }
        };
        let named = named.inspect_err(|e| log::warn!("could not name a branch: {e}")).ok()?;
        // 名前ではないもの（断りの文など）は使わない
        let plain = |c: char| c.is_ascii_alphanumeric() || "/-_.".contains(c);
        Some(named.trim().to_owned()).filter(|name| !name.is_empty() && name.len() <= 60 && name.chars().all(plain))
    }

    /// コミットメッセージの書き方。設定と、利用者の指示を入れる。
    fn how(&self, task: TaskId) -> Result<String, Message> {
        let config = self.load_config().config;
        let project = self.tasks()?.project_folder(task).map_err(task_error)?;
        let own = config.projects.get(&project).map(|own| own.message_note.trim()).filter(|note| !note.is_empty());
        let note = own.unwrap_or(config.changes.message_note.trim());
        let style = match config.changes.message_style {
            MessageStyle::Recent => "Match the tone and the format of <recent>, the subjects of the latest commits.",
            MessageStyle::Conventional => "Use Conventional Commits: \"type(scope): subject\".",
            MessageStyle::Plain => "Write one short sentence, with no prefix and no body.",
        };
        let note = if note.is_empty() { String::new() } else { format!("- The person who asked adds: {note}\n") };
        let language = self.language();
        Ok(format!(
            "Write one git commit message for the change in <diff> and <files>.\n\
             - Say what the change does and why it matters, not which files were touched.\n\
             - {style}\n\
             - Write in the language of <recent>. If there is no <recent>, write in the language `{language}`.\n\
             {note}\
             Reply with the message only: a subject of at most 72 characters and, only when the subject is not enough, \
             a blank line and a short body. No code fences, no quotes, no other words."
        ))
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, os::unix::fs::PermissionsExt, process::Command, thread};

    use serde_json::json;

    use super::*;

    /// 1 回コミットしたリポジトリで作業するタスクと、頼まれた文を書くプラグイン 2 つ（後のものは、名前だけを書く）。
    fn place() -> (tempfile::TempDir, Core, TaskId) {
        let data = tempfile::tempdir().unwrap();
        let root = data.path().canonicalize().unwrap();
        let web = root.join("web");
        fs::create_dir(&web).unwrap();
        fs::write(web.join("a"), "1\n").unwrap();
        for args in [
            &["init", "-q", "-b", "main"][..],
            &["config", "user.name", "t"],
            &["config", "user.email", "t@example.com"],
            &["config", "commit.gpgsign", "false"],
            &["add", "."],
            &["commit", "-qm", "はじめ"],
        ] {
            assert!(Command::new("git").arg("-C").arg(&web).args(args).status().unwrap().success());
        }
        let core = Core::open(&root, "/no/such/program".into(), "".into());
        for (id, body) in [
            ("pen", "printf '%s\\n' \"$1\" > \"$HOME/how\"\ncat > \"$HOME/material\"\n. \"$HOME/body\""),
            ("ink", "echo ink"),
        ] {
            let plugin = root.join("plugins").join(id);
            fs::create_dir_all(&plugin).unwrap();
            fs::write(plugin.join("plugin.toml"), format!("id = '{id}'\ntext_run = 'text.sh'\n")).unwrap();
            let body = body.replace("$HOME", root.to_str().unwrap());
            fs::write(plugin.join("text.sh"), format!("#!/bin/sh\n{body}\n")).unwrap();
            fs::set_permissions(plugin.join("text.sh"), PermissionsExt::from_mode(0o755)).unwrap();
        }
        fs::write(root.join("body"), "echo; echo 直す; echo").unwrap();
        let project = core.add_project(web.to_str().unwrap()).unwrap();
        let task = core.add_task(project.id, "a", None).unwrap().task.id;
        (data, core, task)
    }

    fn set(core: &Core, key: &str, value: &str, project: Option<i64>) {
        core.run("config.set", json!({ "key": key, "value": value, "project": project })).unwrap();
    }

    #[test]
    fn a_message_is_written_by_the_chosen_plugin_in_the_chosen_way() {
        let (data, core, task) = place();
        let write = || core.write_message(task).map_err(|e| e.key);
        assert_eq!(write(), Err("error-change-nothing".into()));
        fs::write(data.path().join("web/a"), "2\n").unwrap();
        fs::write(data.path().join("web/b"), "new\n").unwrap();
        assert_eq!(write(), Err("error-writer-none".into()));
        for plugin in ["pen", "ink"] {
            core.run("plugin.enable", json!({ "plugin": plugin })).unwrap();
        }
        assert_eq!(write().as_deref(), Ok("直す"));
        let read = |name: &str| fs::read_to_string(data.path().join(name)).unwrap();
        let all = read("material");
        assert!(
            all.contains("<branch>\nmain\n</branch>\n<recent>\nはじめ\n</recent>") && all.contains("-1\n+2"),
            "{all}"
        );
        assert!(all.contains("added b (+1 -0)") && all.contains("+new"), "{all}");
        assert!(read("how").contains("Match the tone"));

        // ステージした分があれば、そこだけ
        assert!(
            Command::new("git").arg("-C").arg(data.path().join("web")).args(["add", "b"]).status().unwrap().success()
        );
        set(&core, "changes.message_style", "conventional", None);
        set(&core, "changes.message_note", "短く", None);
        write().unwrap();
        assert!(!read("material").contains("+2") && read("material").contains("+new"));
        assert!(read("how").contains("Conventional Commits") && read("how").contains("adds: 短く\n"));
        set(&core, "changes.message_note", "英語で", Some(1));
        write().unwrap();
        assert!(read("how").contains("adds: 英語で\n") && !read("how").contains("短く"));

        set(&core, "changes.writer", "ink", None);
        assert_eq!(write().as_deref(), Ok("ink"));
        core.run("plugin.disable", json!({ "plugin": "ink" })).unwrap();
        assert_eq!(write().as_deref(), Ok("直す"), "選んだものが無効なら、ほかのもの");
        fs::write(data.path().join("body"), "echo no >&2; exit 1").unwrap();
        assert_eq!(write(), Err("error-plugin-failed".into()));
        fs::write(data.path().join("body"), "").unwrap();
        assert_eq!(write(), Err("error-writer-silent".into()));
    }

    #[test]
    fn writing_can_be_stopped() {
        let (data, core, task) = place();
        fs::write(data.path().join("web/a"), "2\n").unwrap();
        core.run("plugin.enable", json!({ "plugin": "pen" })).unwrap();
        let started = data.path().join("started");
        fs::write(data.path().join("body"), format!("touch '{}'; sleep 60", started.display())).unwrap();
        thread::scope(|scope| {
            let done = scope.spawn(|| core.write_message(task));
            while !started.exists() {
                assert!(!done.is_finished());
                thread::sleep(Duration::from_millis(20));
            }
            core.stop_change(task);
            assert_eq!(done.join().unwrap().unwrap_err().key, "error-change-stopped");
        });
        // ブランチの名前を付けてもらっている間も
        fs::remove_file(&started).unwrap();
        thread::scope(|scope| {
            let done = scope.spawn(|| core.free_branch(task, "直す"));
            while !started.exists() {
                assert!(!done.is_finished());
                thread::sleep(Duration::from_millis(20));
            }
            core.stop_change(task);
            assert_eq!(done.join().unwrap().unwrap_err().key, "error-change-stopped");
        });
    }

    #[test]
    fn a_branch_is_named_only_by_the_one_that_writes() {
        let (data, core, task) = place();
        for plugin in ["ink", "pen"] {
            core.run("plugin.enable", json!({ "plugin": plugin })).unwrap();
        }
        // 後のものにだけ、名前の口がある
        let namer = data.path().join("plugins/pen");
        fs::write(namer.join("plugin.toml"), "id = 'pen'\ntext_run = 'text.sh'\nbranch_run = 'branch.sh'\n").unwrap();
        fs::write(namer.join("branch.sh"), "#!/bin/sh\necho feat/pen\n").unwrap();
        fs::set_permissions(namer.join("branch.sh"), PermissionsExt::from_mode(0o755)).unwrap();
        let name = |title: &str| core.free_branch(task, title).unwrap();
        assert_eq!(name("Fix the login"), "ink", "書くもの（先に有効にしたもの）の、短い文の口");
        set(&core, "changes.writer", "pen", None);
        assert_eq!(name("Fix the login"), "feat/pen");
        fs::write(namer.join("branch.sh"), "#!/bin/sh\necho I cannot do that.\n").unwrap();
        assert_eq!(name("Fix the login"), "fix-the-login", "名前ではない返事は使わない");
    }
}
