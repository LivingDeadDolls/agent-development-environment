//! よく使うコマンド（`crates/config/src/quick.rs`）の一覧と登録と、実行。

use std::{path::Path, sync::PoisonError};

use config::{Allowed, Config, Offered, Place, Project, QUICK_FILE, Quick, Quicks};
use kernel::{Arg, Message, TaskId};
use plugin::Manifest;
use serde::Deserialize;
use serde_json::{Value, json};
use task::ProjectId;
use terminal::{TerminalId, quoted};

use super::{Ask, Change, DONE, focused, name as tab_name};
use crate::{Core, errors::task_error, events::By, panes::TERMINAL, phrases};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct List {
    /// 無ければ、全体のものだけ
    task: Option<TaskId>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Run {
    name: String,
    task: TaskId,
    /// 開いたタブを、前に出す
    #[serde(default)]
    front: bool,
    /// 呼んだタブ。エージェントを始めるプラグインが、使っているタブを替えず、同じアカウントで始めるのに使う
    tab: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Set {
    name: String,
    run: String,
    #[serde(default)]
    to: String,
    /// 無ければ、全体のもの
    project: Option<ProjectId>,
    /// 名前を変えるときの、前の名前
    was: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Remove {
    name: String,
    project: Option<ProjectId>,
}

impl Core {
    pub(super) fn quick_command(&self, action: &str, ask: Ask) -> Result<Value, Message> {
        match action {
            "list" => {
                let List { task } = ask.read()?;
                let (all, problem) = self.quicks(task)?;
                let row = |Offered { name, quick: Quick { run, to }, place, allowed }, problem: Option<Message>| json!({ "name": name, "place": place, "run": run, "to": to, "allowed": allowed, "problem": problem });
                // ファイルを読めなくても、登録したものは使える。読めないことも、1 つの行にして見せる
                let (name, place, quick) = (QUICK_FILE.into(), Place::Repository, Quick::default());
                let file = Offered { name, quick, place, allowed: false };
                let unread = problem.map(|problem| row(file, Some(problem)));
                Ok(all.into_iter().map(|one| row(one, None)).chain(unread).collect())
            }
            "run" => {
                let by = ask.by;
                let Run { name, task, front, tab } = ask.read()?;
                let Offered { quick, allowed, .. } = self.quick(task, &name)?;
                if !allowed {
                    return Err(phrases::error_quick_unseen(Arg::Text(name)));
                }
                self.start_quick(task, &quick, front, tab, by)
            }
            "set" => {
                let Set { name, run, to, project, was } = ask.read()?;
                let name = name.trim();
                if name.is_empty() || run.trim().is_empty() {
                    return Err(phrases::error_quick_blank());
                }
                let mut choices = self.prompts();
                choices.insert(0, Quick::INSERT.into());
                if !to.is_empty() && !choices.contains(&to) {
                    let [choices, key, to] = [choices.join(", "), "to".into(), to].map(Arg::Text);
                    return Err(phrases::error_config_choice(choices, key, to));
                }
                let folder = project.map(|project| self.project_path(project)).transpose()?;
                self.change_quicks(|config| {
                    config.set_quick(folder, was.as_deref(), name, Quick { run, to });
                    Ok(())
                })
            }
            "remove" => {
                let Remove { name, project } = ask.read()?;
                let folder = project.map(|project| self.project_path(project)).transpose()?;
                let missing = || phrases::error_quick_unknown(Arg::Text(name.clone()));
                self.change_quicks(|config| config.remove_quick(folder, &name).then_some(()).ok_or_else(missing))
            }
            _ => ask.unknown(),
        }
    }

    /// リポジトリに書いてあるものを、動かしてよいとする。`quick` は、見せた中身。見せた後で書き換わっていたら断る。
    /// 画面が、利用者に見せてから呼ぶ。エージェントやスクリプトが代わりに許さないように、`run`（CLI の口）には置かない。
    pub fn allow_quick(&self, task: TaskId, name: &str, quick: Quick) -> Result<(), Message> {
        if self.quick(task, name)?.quick != quick {
            return Err(phrases::error_quick_changed(Arg::Text(name.into())));
        }
        let folder = self.tasks()?.project_folder(task).map_err(task_error)?;
        self.change_quicks(|config| {
            config.allow_quick(folder, Allowed { name: name.into(), quick });
            Ok(())
        })?;
        Ok(())
    }

    /// タスクで使えるものの全部と、リポジトリのファイルを読めなければ、その理由。
    fn quicks(&self, task: Option<TaskId>) -> Result<(Vec<Offered>, Option<Message>), Message> {
        let config = self.config_now()?;
        let Some(task) = task else { return Ok((config.quicks(None, &Quicks::new()), None)) };
        let project = self.tasks()?.project_folder(task).map_err(task_error)?;
        // worktree で作業していれば、そこのもの
        let folder = self.tasks()?.folder(task).map_err(task_error)?;
        let (shared, problem) = match read(Path::new(&folder)) {
            Ok(shared) => (shared, None),
            Err(problem) => (Quicks::new(), Some(problem)),
        };
        Ok((config.quicks(Some(&project), &shared), problem))
    }

    fn quick(&self, task: TaskId, name: &str) -> Result<Offered, Message> {
        let (all, problem) = self.quicks(Some(task))?;
        let missing = || phrases::error_quick_unknown(Arg::Text(name.into()));
        // 無いのは、ファイルを読めないせいかもしれない
        all.into_iter().find(|one| one.name == name).ok_or_else(|| problem.unwrap_or_else(missing))
    }

    /// 指示を渡せる、プラグインのコマンドの全部。
    fn prompts(&self) -> Vec<String> {
        let all = self.installed().into_iter().filter_map(|plugin| plugin.manifest.ok());
        let taking = all.flat_map(|Manifest { id, commands, .. }| {
            commands.into_iter().filter(|command| command.prompt).map(move |command| format!("{id}.{}", command.id))
        });
        taking.collect()
    }

    /// 動かす。新しいタブを開いたら、その名前を返す。`by` は、頼んだのが出来事のスクリプトなら、そこまでに動いたもの。
    fn start_quick(
        &self,
        task: TaskId,
        quick: &Quick,
        front: bool,
        from: Option<String>,
        by: &By,
    ) -> Result<Value, Message> {
        let Quick { run, to } = quick;
        if let Some((plugin, action)) = to.split_once('.') {
            // 「-」で始まる指示は、スクリプトが、オプションとして読む
            let run = if run.starts_with('-') { format!(" {run}") } else { run.clone() };
            let ask = Ask { id: to, args: json!({ "task": task, "tab": from, "args": [run] }), by };
            // リポジトリに書いてあるもので、指示を受け取らないコマンドまで動かさない
            return if self.prompts().contains(to) {
                self.call_plugin(plugin, action, ask, false)
            } else {
                ask.unknown()
            };
        }
        let insert = to == Quick::INSERT;
        let text = quick.typed(quoted);
        let ask = |action, args| self.tab_command(action, Ask { id: "quick.run", args, by });
        let layout = self.layout(task)?;
        let used = focused(&layout).filter(|_| insert);
        // 使っているタブがターミナルでなければ、新しいタブに入れる
        if let Some(pane) = layout.panes().iter().find(|pane| Some(pane.id) == used && pane.kind == TERMINAL) {
            return ask("send", json!({ "tab": tab_name(TerminalId { task, number: pane.id }), "text": text }));
        }
        let tab = ask("open", json!({ "task": task }))?;
        // 打ち込む前に前に出す。シェルの起動を待つ間に、ほかのタスクへ移った利用者を引き戻さない
        if front {
            ask("focus", json!({ "tab": tab }))?;
        }
        ask("send", json!({ "tab": tab, "text": text, "enter": !insert }))?;
        Ok(tab)
    }

    /// 変えて保存する。
    fn change_quicks(&self, act: impl FnOnce(&mut Config) -> Result<(), Message>) -> Result<Value, Message> {
        let _turn = self.changing.lock().unwrap_or_else(PoisonError::into_inner);
        let mut config = self.config_now()?;
        act(&mut config)?;
        config.projects.retain(|_, project| *project != Project::default());
        self.save_config(config)?;
        self.tell(Change::Config);
        DONE
    }
}

/// リポジトリに書いてあるもの。ファイルが無ければ空。
fn read(folder: &Path) -> Result<Quicks, Message> {
    let failed = |detail: String| {
        let path = folder.join(QUICK_FILE).display().to_string();
        phrases::error_quick_file(Arg::Text(detail.trim_end().into()), Arg::Text(path))
    };
    let text = adapter_config_fs::read_quicks(folder).map_err(failed)?;
    config::parse_quicks(&text).map_err(failed)
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::{PermissionsExt, symlink};

    use super::*;

    /// 2 つのコマンド（say は指示を受け取る）を持つプラグイン。1 つ目の引数と、動いたフォルダの名前を返す。
    const PLUGIN: &str = "id = 'hi'
[[commands]]
id = 'say'
title = 'Say'
run = 'say.sh'
prompt = true
[[commands]]
id = 'other'
title = 'Other'
run = 'say.sh'
";

    #[test]
    fn what_a_repository_offers_runs_only_after_it_was_seen_as_it_is_now() {
        let data = tempfile::tempdir().unwrap();
        let core = Core::open(data.path(), "/no/such/program".into(), "".into());
        let run = |id: &str, args: Value| core.run(id, args).map_err(|e| e.key);
        let failed = |key: &str| Err(key.to_owned());
        let [web, plugin] = ["web", "plugins/hi"].map(|name| data.path().join(name));
        std::fs::create_dir_all(&web).unwrap();
        std::fs::create_dir_all(&plugin).unwrap();
        std::fs::write(plugin.join("plugin.toml"), PLUGIN).unwrap();
        std::fs::write(plugin.join("say.sh"), "#!/bin/sh\necho \"$1, ${PWD##*/}\"\n").unwrap();
        std::fs::set_permissions(plugin.join("say.sh"), PermissionsExt::from_mode(0o755)).unwrap();
        run("plugin.enable", json!({ "plugin": "hi" })).unwrap();
        let project = run("project.add", json!({ "folder": web })).unwrap();
        let task = run("task.add", json!({ "title": "a", "project": project })).unwrap();
        let names = |args: Value| {
            let all = run("quick.list", args).unwrap();
            let one = |one: &Value| (one["name"].as_str().unwrap().to_owned(), one["allowed"] == true);
            all.as_array().unwrap().iter().map(one).collect::<Vec<_>>()
        };
        let named = |all: &[(&str, bool)]| all.iter().map(|(name, on)| (name.to_string(), *on)).collect::<Vec<_>>();
        let start = |name: &str| run("quick.run", json!({ "task": task, "name": name }));
        let allow = |name: &str, text: &str, to: &str| {
            let quick = Quick { run: text.into(), to: to.into() };
            core.allow_quick(TaskId(task.as_i64().unwrap()), name, quick).map(|()| Value::Null).map_err(|e| e.key)
        };
        let file = web.join(QUICK_FILE);
        let shared = |text: &str| std::fs::write(&file, text).unwrap();

        run("quick.set", json!({ "name": " mine ", "run": "one", "to": "hi.say" })).unwrap();
        assert_eq!(names(json!({})), named(&[("mine", true)]));
        let greet = "[greet]\nrun = '-hello'\nto = 'hi.say'\n[other]\nrun = 'x'\nto = 'hi.other'\n";
        shared(greet);
        assert_eq!(names(json!({ "task": task })), named(&[("mine", true), ("greet", false), ("other", false)]));
        assert_eq!(start("mine"), Ok(json!("one, web")));
        assert_eq!(start("greet"), failed("error-quick-unseen"));
        let by_itself = json!({ "task": task, "name": "greet", "run": "-hello", "to": "hi.say" });
        assert_eq!(run("quick.allow", by_itself), failed("error-command-unknown"), "許せるのは、画面だけ");
        // 見せた中身と違う
        assert_eq!(allow("greet", "hello", "hi.say"), failed("error-quick-changed"));
        assert_eq!(allow("greet", "-hello", ""), failed("error-quick-changed"));
        allow("greet", "-hello", "hi.say").unwrap();
        assert_eq!(start("greet"), Ok(json!(" -hello, web")));
        allow("other", "x", "hi.other").unwrap();
        assert_eq!(start("other"), failed("error-command-unknown"), "指示を受け取らないコマンド");
        shared(&greet.replace("-hello", "bye"));
        assert_eq!(start("greet"), failed("error-quick-unseen"));

        // 読めなくても、登録したものは使える。終わりの無いものを、読み続けない
        shared("[greet");
        assert_eq!(names(json!({ "task": task })), named(&[("mine", true), (QUICK_FILE, false)]));
        assert_eq!(start("greet"), failed("error-quick-file"));
        std::fs::remove_file(&file).unwrap();
        symlink("/dev/zero", &file).unwrap();
        assert_eq!(start("greet"), failed("error-quick-file"));
        assert!(start("mine").is_ok());

        for (set, key) in [
            (json!({ "name": "x", "run": " " }), "error-quick-blank"),
            (json!({ "name": "x", "run": "a", "to": "hi.other" }), "error-config-choice"),
            (json!({ "name": "x", "run": "a", "to": "typo" }), "error-config-choice"),
        ] {
            assert_eq!(run("quick.set", set), failed(key));
        }
        // キーを付けられる
        run("config.set", json!({ "key": "shortcuts.quick.mine", "value": "cmd+j" })).unwrap();
        run("quick.set", json!({ "name": "plain", "run": "ls", "was": "mine" })).unwrap();
        assert_eq!(run("quick.remove", json!({ "name": "mine" })), failed("error-quick-unknown"));
        let shortcuts = core.shortcuts(&core.config_now().unwrap());
        assert_eq!(shortcuts.last().map(|one| (one.id.as_str(), one.keys.is_some())), Some(("quick.plain", true)));
        // ターミナルを開けなければ、タブも残さない
        assert_eq!(start("plain"), failed("error-terminal-lost"));
        assert_eq!(run("tab.list", json!({ "task": task })).unwrap().as_array().unwrap().len(), 1);
    }
}
