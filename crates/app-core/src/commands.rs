//! アプリの外（CLI・プラグイン）から頼めることの表。名前と引数だけを決め、することは `Core` に任せる。
//! プラグインのコマンドも、同じ口から呼ぶ（`<プラグイン>.<コマンド>`）。画面のメニューも、ここを通る。
//! 画面でできることのうち、データと並びを変えるものは、ここからもできるようにする。

mod board;
mod browser;
mod config;
mod downloads;
mod file;
mod look;
mod notes;
mod notices;
mod page;
mod page_notes;
mod panel;
mod plugins;
mod profiles;
mod skills;
mod tabs;

use kernel::{Arg, Message, TaskId};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use task::ProjectId;

use crate::{Core, events::By, phrases};
pub(crate) use tabs::{focused, name};

/// 外から頼めること 1 つ。
pub struct Command {
    pub id: &'static str,
    /// CLI で、名前を書かずに並べられる引数
    pub words: &'static [&'static str],
    /// 一覧を返すものの、CLI で出す列
    pub columns: &'static [&'static str],
}

const fn list(id: &'static str, columns: &'static [&'static str]) -> Command {
    Command { id, words: &[], columns }
}

const fn act(id: &'static str, words: &'static [&'static str]) -> Command {
    Command { id, words, columns: &[] }
}

/// 頼めることの全部。足すときは、ここと、対象ごとのファイル（すること）と、`cli-usage`（説明）に足す。
pub const COMMANDS: &[Command] = &[
    list("project.list", &["id", "name", "path", "icon"]),
    act("project.add", &["folder"]),
    act("project.clone", &["url"]),
    act("project.new", &["name"]),
    list("project.find", &["folder"]),
    act("project.rename", &["project", "name"]),
    act("project.icon", &["project", "image"]),
    act("project.move", &["project", "place"]),
    act("project.remove", &["project"]),
    Command { id: "project.branches", words: &["project"], columns: &["name", "folder"] },
    list("task.list", &["id", "project", "title", "folder", "place", "making"]),
    act("task.add", &["title"]),
    act("task.rename", &["task", "title"]),
    act("task.open", &["task"]),
    act("task.move", &["task", "place"]),
    act("task.label", &["task", "text"]),
    act("task.pin", &["task"]),
    act("task.unpin", &["task"]),
    act("task.archive", &["task"]),
    act("task.restore", &["task"]),
    act("task.remove", &["task"]),
    list("tab.list", &["tab", "front", "command", "status"]),
    act("tab.open", &[]),
    act("tab.split", &["tab"]),
    act("tab.focus", &["tab"]),
    act("tab.send", &["tab", "text"]),
    act("tab.prompt", &["tab", "text"]),
    act("tab.read", &["tab"]),
    act("tab.label", &["tab", "text"]),
    act("tab.info", &["tab", "info"]),
    act("tab.name", &["tab", "text"]),
    act("tab.clear", &["tab"]),
    act("tab.reset", &["tab"]),
    act("tab.move", &["tab", "place"]),
    act("tab.place", &["tab", "side"]),
    act("tab.join", &["tab", "to"]),
    act("tab.detach", &["tab"]),
    act("tab.resize", &["tab", "percent"]),
    act("tab.equalize", &[]),
    act("tab.close", &["tab"]),
    act("file.open", &["path"]),
    list("browser.list", &["tab", "url", "title", "loading"]),
    act("browser.open", &["url"]),
    act("browser.go", &["tab", "url"]),
    act("browser.back", &["tab"]),
    act("browser.forward", &["tab"]),
    act("browser.reload", &["tab"]),
    act("browser.stop", &["tab"]),
    act("browser.answer", &["tab", "answer"]),
    act("browser.size", &["tab", "size"]),
    act("browser.zoom", &["tab", "percent"]),
    act("browser.fit", &["tab"]),
    act("browser.scheme", &["tab", "scheme"]),
    act("browser.mute", &["tab"]),
    act("browser.unmute", &["tab"]),
    act("browser.devtools", &["tab"]),
    act("browser.print", &["tab"]),
    act("browser.apart", &["tab"]),
    act("browser.together", &["tab"]),
    act("browser.trust", &["tab"]),
    list("browser.downloads", &["id", "file", "percent", "now"]),
    act("browser.download-stop", &["download"]),
    act("browser.download-open", &["download"]),
    act("browser.download-reveal", &["download"]),
    act("browser.download-forget", &[]),
    list("browser.servers", &["port", "command"]),
    act("browser.outside", &["tab"]),
    Command { id: "browser.history", words: &[], columns: &["url", "title", "count", "last"] },
    act("browser.forget", &[]),
    list("browser.profiles", &["profile", "name"]),
    act("browser.profile-add", &["name"]),
    act("browser.profile-rename", &["profile", "name"]),
    act("browser.profile-remove", &["profile"]),
    act("browser.clear", &["profile"]),
    list("browser.sites", &["site", "allows"]),
    act("browser.site-forget", &["site"]),
    act("browser.read", &["tab"]),
    act("browser.wait", &["tab"]),
    act("browser.click", &["tab", "target"]),
    act("browser.type", &["tab", "target", "text"]),
    act("browser.press", &["tab", "key"]),
    act("browser.choose", &["tab", "target", "value"]),
    act("browser.hover", &["tab", "target"]),
    act("browser.scroll", &["tab", "down"]),
    act("browser.drag", &["tab", "target", "to"]),
    act("browser.upload", &["tab", "target", "file"]),
    act("browser.shot", &["tab"]),
    act("browser.pdf", &["tab"]),
    act("browser.eval", &["tab", "script"]),
    act("browser.log", &["tab"]),
    act("browser.requests", &["tab"]),
    act("browser.inspect", &["tab", "target"]),
    act("browser.note", &["tab", "target", "text"]),
    act("browser.notes", &["tab"]),
    act("browser.unnote", &["tab", "note"]),
    act("browser.give", &["tab"]),
    act("diff.open", &[]),
    list("note.list", &["note", "path", "range", "sent", "text"]),
    act("note.add", &["path", "range", "text"]),
    act("note.edit", &["note", "text"]),
    act("note.remove", &["note"]),
    act("note.send", &[]),
    act("panel.open", &["view"]),
    act("panel.close", &[]),
    act("notice.show", &["title"]),
    list("config.list", &["key", "value"]),
    act("config.set", &["key", "value"]),
    act("config.reset", &["key"]),
    list("plugin.list", &["id", "enabled", "version", "name", "problem"]),
    Command { id: "plugin.choices", words: &["plugin", "key"], columns: &["value", "title", "label"] },
    Command {
        id: "plugin.page",
        words: &["plugin", "page"],
        columns: &["value", "title", "label", "detail", "current", "actions", "meters"],
    },
    act("plugin.enable", &["plugin"]),
    act("plugin.disable", &["plugin"]),
    list("command.list", &["command", "title"]),
    act("skills.install", &[]),
    act("skills.update", &[]),
    list("skills.installed", &["name", "state", "path"]),
    act("skills.get", &["name"]),
];

/// 外からの頼みで変わったもの。画面が読み直す。
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Change {
    /// プロジェクトとタスクの一覧
    Board,
    /// 一覧に出す、プロジェクトの画像
    Icon {
        project: ProjectId,
    },
    Config,
    /// タスクの、タブと分割の並び
    Layout {
        task: TaskId,
    },
    /// 表示していないタスクでも、閉じたペインの状態は残さない
    Closed {
        task: TaskId,
        pane: u32,
    },
    /// このタスクを画面に出す
    Show {
        task: TaskId,
    },
    /// worktree ができたが、起点が最新でないか、写せなかったものがある
    Made {
        stale: bool,
        incomplete: bool,
    },
    /// 右のサイドパネル
    Panel,
    /// 行に付けたメモ
    Review {
        task: TaskId,
    },
}

/// 頼まれたこと 1 つ。
struct Ask<'a> {
    id: &'a str,
    args: Value,
    /// 頼んだのが出来事のスクリプトなら、そこまでに動いたもの
    by: &'a By,
}

impl Ask<'_> {
    fn read<T: DeserializeOwned>(self) -> Result<T, Message> {
        let args = if self.args.is_null() { json!({}) } else { self.args };
        serde_json::from_value(args).map_err(|_| {
            // 理由には、渡された値が入る
            log::error!("bad arguments for {}", self.id);
            phrases::error_command_arguments(Arg::Text(self.id.into()))
        })
    }

    fn unknown(self) -> Result<Value, Message> {
        Err(phrases::error_command_unknown(Arg::Text(self.id.into())))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Nothing {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OfTask {
    task: TaskId,
}

/// ページを開く・移るだけで、中を読まないもの。
const PLAIN: &[&str] = &["list", "open", "go", "back", "forward", "reload", "stop"];

const DONE: Result<Value, Message> = Ok(Value::Null);

impl Core {
    /// 名前で頼まれたことをする。返す形は外との約束なので、内の型をそのまま出さない。
    pub fn run(&self, id: &str, mut args: Value) -> Result<Value, Message> {
        let by = &By::take(&mut args);
        let ask = Ask { id, args, by };
        match id.split_once('.') {
            Some(("project", action)) => self.project_command(action, ask),
            Some(("task", action)) => self.task_command(action, ask),
            Some(("tab", action)) => self.tab_command(action, ask),
            Some(("file", action)) => self.file_command(action, ask),
            Some(("browser", action)) => self.browser_command(action, ask),
            Some(("diff", action)) => self.diff_command(action, ask),
            Some(("note", action)) => self.note_command(action, ask),
            Some(("panel", action)) => self.panel_command(action, ask),
            Some(("notice", action)) => self.notice_command(action, ask),
            Some(("config", action)) => self.config_command(action, ask),
            Some(("plugin", action)) => self.plugin_command(action, ask),
            Some(("command", action)) => self.command_list(action, ask),
            Some(("skills", action)) => self.skills_command(action, ask),
            Some((plugin, action)) => self.call_plugin(plugin, action, ask, false),
            _ => ask.unknown(),
        }
    }

    /// CLI から頼まれたことをする。ブラウザーのページを読む・操作するものは、設定で断れる。
    pub fn run_outside(&self, id: &str, args: Value) -> Result<Value, Message> {
        let page = id.strip_prefix("browser.").is_some_and(|action| !PLAIN.contains(&action));
        if page && !self.may_automate(&args) {
            return Err(phrases::error_page_automation());
        }
        if id == "browser.answer" && self.grants(&args) {
            return Err(phrases::error_page_permission());
        }
        self.run(id, args).map_err(page::told_outside)
    }

    /// 変わったことを、画面に知らせる。
    pub(crate) fn tell(&self, change: Change) {
        if let Some(changed) = self.changed.get() {
            changed(change);
        }
    }

    /// 閉じてよいか。コマンドが動いているか、保存していない直しがあれば断る（画面では、利用者に確かめる）。`force` なら、確かめない。
    fn check_idle(&self, task: TaskId, panes: &[u32], force: bool) -> Result<(), Message> {
        if force {
            return Ok(());
        }
        match self.unsaved(task, panes, vec![])? {
            files if files.is_empty() => {}
            files => return Err(phrases::error_unsaved(Arg::Text(files.join(", ")))),
        }
        if self.panes_busy(task, panes)? { Err(phrases::error_busy()) } else { Ok(()) }
    }

    fn panes_of(&self, task: TaskId) -> Result<Vec<u32>, Message> {
        Ok(self.layout(task)?.panes().iter().map(|pane| pane.id).collect())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    const LOGO: &str = "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 9 9'><rect width='9' height='9'/></svg>";

    /// 端末ホストを起動できないアプリと、画面に知らせたことの記録。
    fn core(data: &tempfile::TempDir) -> (Core, Arc<Mutex<Vec<Change>>>) {
        let core = Core::open(data.path(), "/no/such/program".into(), data.path().join("bundled"));
        let told = Arc::new(Mutex::new(vec![]));
        let log = told.clone();
        let _ = core.changed.set(Box::new(move |change| log.lock().unwrap().push(change)));
        (core, told)
    }

    #[test]
    fn unknown_commands_and_invalid_argument_types_are_refused() {
        let data = tempfile::tempdir().unwrap();
        let (core, told) = core(&data);
        for command in COMMANDS {
            let key = core.run(command.id, json!(false)).unwrap_err().key;
            assert_eq!(key, "error-command-arguments", "{}: することを足す", command.id);
        }
        for id in ["tab.fly", "x.list", "x"] {
            assert_eq!(core.run(id, Value::Null).unwrap_err().key, "error-command-unknown");
        }
        assert_eq!(*told.lock().unwrap(), []);
    }

    #[test]
    fn projects_and_tasks_are_managed_like_on_the_screen() {
        let data = tempfile::tempdir().unwrap();
        let (core, told) = core(&data);
        let run = |id: &str, args: Value| core.run(id, args);
        let key = |id: &str, args: Value| core.run(id, args).unwrap_err().key;
        let [web, api] = ["web", "api"].map(|name| data.path().join(name));
        std::fs::create_dir_all(web.join("src")).unwrap();
        std::fs::create_dir_all(&api).unwrap();
        let a = run("project.add", json!({ "folder": web })).unwrap();
        let b = run("project.add", json!({ "folder": api })).unwrap();
        assert_eq!(key("project.add", json!({ "folder": data.path().join("typo") })), "error-folder-missing");
        assert_eq!(
            key("project.add", json!({ "folder": "." })),
            "error-folder-missing",
            "アプリの作業フォルダではない"
        );
        run("project.move", json!({ "project": b, "place": 1 })).unwrap();
        let names = run("project.list", Value::Null).unwrap();
        assert_eq!([&names[0]["name"], &names[1]["name"]], ["api", "web"]);
        // プロジェクトは、中のフォルダからも分かる
        let task = run("task.add", json!({ "title": "x", "folder": web.join("src") })).unwrap();
        run("task.add", json!({ "title": "y", "project": b })).unwrap();
        assert_eq!(key("task.add", json!({ "title": "x", "folder": data.path() })), "error-project-outside");
        assert_eq!(key("task.add", json!({ "title": "x", "project": 99 })), "error-project-unknown");
        assert_eq!(key("task.add", json!({ "title": " ", "project": a })), "error-task-title-blank");
        run("task.rename", json!({ "task": task, "title": "z" })).unwrap();
        run("task.label", json!({ "task": task, "text": "#7\u{202e}" })).unwrap();
        assert!(core.board().unwrap().tasks.iter().any(|one| one.label == "#7"));
        assert_eq!(
            run("task.list", Value::Null).unwrap()[0],
            json!({ "id": task, "project": a, "title": "z", "folder": null, "place": "", "making": null })
        );
        told.lock().unwrap().clear();
        run("task.open", json!({ "task": task })).unwrap();
        run("task.remove", json!({ "task": task })).unwrap();
        assert_eq!(key("project.remove", json!({ "project": b })), "error-project-tasks");
        run("project.remove", json!({ "project": b, "force": true })).unwrap();
        let task = TaskId(task.as_i64().unwrap());
        assert_eq!(*told.lock().unwrap(), [Change::Show { task }, Change::Board, Change::Board]);
        assert_eq!(run("task.list", Value::Null).unwrap(), json!([]));
        assert_eq!(key("task.remove", json!({ "task": task })), "error-task-unknown");
        assert_eq!(key("project.remove", json!({ "project": b })), "error-project-unknown");
        // 開いただけの、元のフォルダは数えない
        let home = core.home_task(ProjectId(a.as_i64().unwrap())).unwrap();
        assert_eq!(run("task.list", Value::Null).unwrap()[0]["place"], "home");
        run("project.remove", json!({ "project": a })).unwrap();
        assert_eq!(key("task.open", json!({ "task": home.id })), "error-task-unknown");
        // コマンドが対象を確かめた直後に、ほかの接続から消された場合
        let stale = ProjectId(a.as_i64().unwrap());
        assert_eq!(core.add_task(stale, "x", None).unwrap_err().key, "error-project-unknown");
        assert_eq!(run("project.list", Value::Null).unwrap(), json!([]));
    }

    #[test]
    fn tasks_are_arranged_and_put_away_by_name() {
        let data = tempfile::tempdir().unwrap();
        let (core, told) = core(&data);
        let run = |id: &str, args: Value| core.run(id, args);
        let project = run("project.add", json!({ "folder": data.path() })).unwrap();
        let [a, b, c] = ["a", "b", "c"]
            .map(|title| run("task.add", json!({ "title": title, "project": project })).unwrap().as_i64().unwrap());
        let shown = || {
            let one = |t: &Value| (t["id"].as_i64().unwrap(), t["place"].as_str().unwrap().to_owned());
            run("task.list", Value::Null).unwrap().as_array().unwrap().iter().map(one).collect::<Vec<_>>()
        };
        let usual = |id| (id, String::new());
        told.lock().unwrap().clear();
        run("task.move", json!({ "task": c, "place": 1 })).unwrap();
        assert_eq!(shown(), [usual(c), usual(a), usual(b)]);
        run("task.pin", json!({ "task": b })).unwrap();
        run("task.archive", json!({ "task": a })).unwrap();
        assert_eq!(*told.lock().unwrap(), [Change::Board; 3]);
        assert_eq!(shown(), [usual(c), (a, "archived".into()), (b, "pinned".into())]);
        run("task.unpin", json!({ "task": b })).unwrap();
        run("task.restore", json!({ "task": a })).unwrap();
        assert_eq!(shown(), [usual(c), usual(a), usual(b)]);
        for id in ["task.move", "task.pin", "task.unpin", "task.archive", "task.restore"] {
            let args = if id == "task.move" { json!({ "task": 99, "place": 1 }) } else { json!({ "task": 99 }) };
            assert_eq!(run(id, args).unwrap_err().key, "error-task-unknown", "{id}");
        }
    }

    #[test]
    fn project_list_only_needs_readable_projects() {
        let data = tempfile::tempdir().unwrap();
        let (core, _) = core(&data);
        let project = core.add_project("/w/web").unwrap();
        core.add_task(project.id, "a", None).unwrap();
        let list = || core.run("project.list", Value::Null);
        let corrupt = |sql: &str| {
            let db = data.path().join("state.db");
            assert!(std::process::Command::new("/usr/bin/sqlite3").arg(db).arg(sql).status().unwrap().success());
        };

        corrupt("UPDATE tasks SET title = x'ff'");
        assert_eq!(core.board().unwrap_err().key, "error-store-failed");
        assert_eq!(list().unwrap(), json!([{ "id": project.id, "name": "web", "path": "/w/web", "icon": null }]));

        corrupt("UPDATE projects SET name = x'ff'");
        assert_eq!(list().unwrap_err().key, "error-store-failed");
    }

    #[test]
    fn a_project_is_shown_by_the_name_and_the_image_given_to_it() {
        let data = tempfile::tempdir().unwrap();
        let (core, told) = core(&data);
        let run = |id: &str, args: Value| core.run(id, args);
        // フォルダの名前は同じ
        let [a, b] = ["a/web", "b/web"].map(|name| {
            let folder = data.path().join(name);
            std::fs::create_dir_all(&folder).unwrap();
            run("project.add", json!({ "folder": folder })).unwrap()
        });
        let shown = || {
            let all = run("project.list", Value::Null).unwrap();
            let one = |project: &Value| (project["id"].clone(), project["name"].clone(), project["icon"].clone());
            all.as_array().unwrap().iter().map(one).collect::<Vec<_>>()
        };
        let usual = [(a.clone(), json!("web"), Value::Null), (b.clone(), json!("web"), Value::Null)];
        assert_eq!(shown(), usual);
        told.lock().unwrap().clear();
        run("project.rename", json!({ "project": b, "name": " サイト " })).unwrap();
        let logo = data.path().join("logo.svg");
        std::fs::write(&logo, LOGO).unwrap();
        run("project.icon", json!({ "project": b, "image": logo })).unwrap();
        let project = ProjectId(b.as_i64().unwrap());
        assert_eq!(*told.lock().unwrap(), [Change::Board, Change::Board, Change::Icon { project }]);
        let changed = [usual[0].clone(), (b.clone(), json!("サイト"), json!(logo))];
        assert_eq!(shown(), changed);
        assert!(core.project_image(project).unwrap().is_some());

        let refused = run("project.icon", json!({ "project": b, "image": data.path().join("none.png") })).unwrap_err();
        assert_eq!(refused.key, "error-project-icon");
        std::fs::remove_file(&logo).unwrap();
        assert_eq!((core.project_image(project), shown()), (Ok(None), changed.into()), "後から消えた画像");
        run("project.rename", json!({ "project": b, "name": "" })).unwrap();
        run("project.icon", json!({ "project": b, "image": "" })).unwrap();
        assert_eq!(shown(), usual);
        for (id, arg) in [("project.rename", "name"), ("project.icon", "image")] {
            assert_eq!(run(id, json!({ "project": 99, arg: "" })).unwrap_err().key, "error-project-unknown");
        }
    }

    #[test]
    fn a_task_with_a_worktree_works_there_with_the_settings_of_its_project() {
        let data = tempfile::tempdir().unwrap();
        let (core, told) = core(&data);
        let run = |id: &str, args: Value| core.run(id, args);
        let web = data.path().canonicalize().unwrap().join("web");
        std::fs::create_dir(&web).unwrap();
        let project = run("project.add", json!({ "folder": web })).unwrap();
        // 表示名は、worktree の場所にも、設定の引き方にも関係しない
        run("project.rename", json!({ "project": project, "name": "サイト" })).unwrap();
        let refused = run("task.add", json!({ "title": "a", "project": project, "worktree": true }));
        assert_eq!(refused.unwrap_err().key, "error-worktree-unavailable");
        let git = |args: &[&str]| {
            let who = ["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false"];
            let ended = std::process::Command::new("git").arg("-C").arg(&web).args(who).args(args).status();
            assert!(ended.unwrap().success());
        };
        git(&["init", "-q"]);
        git(&["commit", "-q", "--allow-empty", "-m", "first"]);
        let task = run("task.add", json!({ "title": "a", "project": project, "branch": "fix/a" })).unwrap();
        let folder = web.with_file_name("web.worktrees").join("fix-a");
        assert_eq!(run("task.list", Value::Null).unwrap()[0]["folder"], json!(folder));
        // 中で足したタスクは、同じプロジェクトに入る
        let inside = run("task.add", json!({ "title": "b", "folder": folder })).unwrap();
        assert_eq!(run("task.list", Value::Null).unwrap()[1]["project"], project);
        // プラグインは worktree で動き、設定は元のプロジェクトのもの
        let plugin = data.path().join("plugins/x");
        std::fs::create_dir_all(&plugin).unwrap();
        let manifest = "id = 'x'\n[[commands]]\nid = 'go'\ntitle = 'Go'\nrun = 'go.sh'\n[[settings]]\nkey = 'word'\ntitle = 'W'\ndefault = ''\nproject = true\n";
        std::fs::write(plugin.join("plugin.toml"), manifest).unwrap();
        std::fs::write(plugin.join("go.sh"), "#!/bin/sh\necho \"$PLUGIN_WORD $(pwd -P)\"").unwrap();
        std::fs::set_permissions(plugin.join("go.sh"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        run("plugin.enable", json!({ "plugin": "x" })).unwrap();
        run("config.set", json!({ "key": "plugins.x.word", "value": "own", "project": project })).unwrap();
        let went = |word: &str| json!(format!("{word} {}", folder.display()));
        assert_eq!(run("x.go", json!({ "task": task })).unwrap(), went("own"));
        // 1 回だけの設定は、保存した値の代わりに渡り、後には残らない
        assert_eq!(run("x.go", json!({ "task": task, "settings": { "word": "once" } })).unwrap(), went("once"));
        assert_eq!(run("x.go", json!({ "task": task })).unwrap(), went("own"));
        let refused = run("x.go", json!({ "task": task, "settings": { "typo": "a" } }));
        assert_eq!(refused.unwrap_err().key, "error-config-unknown");
        // 名前を付けるプラグインは、設定がオンの間だけ使える。使えない文字は直し、もうある名前には番号を付ける
        let of = serde_json::from_value(project.clone()).unwrap();
        assert_eq!(core.namers(of).unwrap(), Vec::<String>::new());
        let names = "[names]\nrun = 'go.sh'\nsetting = 'ai'\n[[settings]]\nkey = 'ai'\ntitle = 'A'\ndefault = true\nproject = true\n";
        std::fs::write(plugin.join("plugin.toml"), format!("{manifest}{names}")).unwrap();
        let namer = |body: &str| {
            std::fs::write(plugin.join("go.sh"), format!("#!/bin/sh\n{body}")).unwrap();
            let named = core.generate_names(of, "x", " n ");
            named.map(|names| [names.worktree, names.branch])
        };
        assert_eq!(core.namers(of).unwrap(), ["x"]);
        assert_eq!(namer("echo \"Fix/A\"; echo \"$PLUGIN_WORD/$1 x\""), Some(["fix-a-2".into(), "own/n-x".into()]));
        assert_eq!(namer("echo a; echo fix/a"), Some(["a".into(), "fix/a-2".into()]));
        assert_eq!([namer("echo no >&2; exit 1"), namer("echo a")], [None, None]);
        assert_eq!(namer("sleep 60"), None, "待ちきれない");
        // 命名規則は、プロジェクトのもの、無ければ全体のものを渡す
        run("config.set", json!({ "key": "worktree.naming", "value": "R1" })).unwrap();
        run("config.set", json!({ "key": "worktree.branch_naming", "value": "R_2", "project": project })).unwrap();
        assert_eq!(namer("echo \"$2\"; echo \"$3\""), Some(["R1".into(), "R_2".into()]), "使える名前なら、変えない");
        run("config.set", json!({ "key": "plugins.x.ai", "value": "false", "project": project })).unwrap();
        assert_eq!((core.namers(of).unwrap().len(), namer("echo a; echo b")), (0, None));
        // 取り込む口は、プロジェクトのフォルダで探し、できたタスクの番号を付けて紐付ける。オフのプラグインは動かさない
        let import = "[import]\ntitle = 'I'\nrun = 'go.sh'\n";
        std::fs::write(plugin.join("plugin.toml"), format!("{manifest}{import}")).unwrap();
        std::fs::write(plugin.join("go.sh"), "#!/bin/sh\n[ $1 = list ] || { echo \"$TASK_ID $*\" > linked; exit; }\n[ \"$2\" != no ] || { echo why >&2; exit 1; }\nprintf 'u\\t %s \\t#7\\n\\tx\\nv\\n' \"$PLUGIN_WORD$2 $(basename \"$PWD\")\"\n").unwrap();
        let listed = core.importables(of, "x", " a ").unwrap();
        assert_eq!(json!(listed), json!([{ "value": "u", "title": "owna web", "label": "#7" }]));
        assert_eq!(core.importables(of, "x", "no").unwrap_err().key, "error-import-failed");
        let id = TaskId(task.as_i64().unwrap());
        core.link_import(id, "x", "u", "a b").unwrap();
        assert_eq!(std::fs::read_to_string(plugin.join("linked")).unwrap(), format!("{} link u a b\n", id.0));
        std::fs::write(plugin.join("go.sh"), "#!/bin/sh\nsleep 10 & printf 'u\\tpartial\\n'\n").unwrap();
        assert_eq!(core.importables(of, "x", "").unwrap_err().key, "error-import-late");
        run("plugin.disable", json!({ "plugin": "x" })).unwrap();
        assert_eq!(core.importables(of, "x", "").unwrap_err().key, "error-plugin-off");
        assert_eq!(core.link_import(id, "x", "u", "a").unwrap_err().key, "error-plugin-off");
        // 失うものがあれば、タスクも残る
        std::fs::write(folder.join("new"), "").unwrap();
        let refused = run("task.remove", json!({ "task": task, "force": true }));
        assert_eq!(refused.unwrap_err().key, "error-worktree-changed");
        assert_eq!(run("task.list", Value::Null).unwrap().as_array().unwrap().len(), 2);
        told.lock().unwrap().clear();
        run("task.remove", json!({ "task": task, "keep": true })).unwrap();
        assert_eq!(*told.lock().unwrap(), [Change::Board]);
        assert!(folder.join("new").exists());
        std::fs::write(web.join("logo.svg"), LOGO).unwrap();
        git(&["add", "logo.svg"]);
        git(&["commit", "-q", "-m", "logo"]);
        let other = run("task.add", json!({ "title": "c", "project": project, "worktree": true })).unwrap();
        // 中の画像をアイコンに選んでいても、worktree と一緒には無くならない
        let logo = folder.with_file_name("c").join("logo.svg");
        run("project.icon", json!({ "project": project, "image": logo })).unwrap();
        let id = ProjectId(project.as_i64().unwrap());
        let before = core.project_image(id).unwrap().unwrap();
        std::fs::write(web.join("logo.svg"), LOGO.replace("width='9'", "width='3'")).unwrap();
        told.lock().unwrap().clear();
        run("task.remove", json!({ "task": other })).unwrap();
        assert_eq!(*told.lock().unwrap(), [Change::Board, Change::Icon { project: id }]);
        assert_ne!(core.project_image(id).unwrap().unwrap(), before);
        assert!(!folder.with_file_name("c").exists());
        assert_eq!(run("project.list", Value::Null).unwrap()[0]["icon"], json!(web.join("logo.svg")));
        assert_eq!(run("task.list", Value::Null).unwrap()[0]["id"], inside);
    }

    #[test]
    fn what_cannot_be_started_leaves_nothing_behind_and_the_tab_in_use_stays_in_front() {
        let data = tempfile::tempdir().unwrap();
        let (core, told) = core(&data);
        let project = core.add_project(data.path().to_str().unwrap()).unwrap();
        let task = core.add_task(project.id, "a", None).unwrap().task.id;
        let key = |id: &str, args: Value| core.run(id, args).unwrap_err().key;
        let tab = |number: u32| format!("{}.{number}", task.0);
        let first = json!([{ "tab": tab(1), "front": true, "command": null, "label": null, "title": null, "name": null, "status": null, "message": null, "result": null, "kind": "terminal", "data": null }]);
        assert_eq!(core.run("tab.list", Value::Null).unwrap(), first);
        assert_eq!(key("tab.open", json!({ "task": task })), "error-terminal-lost");
        assert_eq!(key("tab.split", json!({ "tab": tab(1), "side": "down" })), "error-terminal-lost");
        assert_eq!(core.run("tab.list", json!({ "task": task })).unwrap(), first);
        let changes = told.lock().unwrap().clone();
        assert_eq!(changes.len(), 4);
        for pair in changes.chunks(2) {
            assert!(matches!(pair[0], Change::Closed { task: owner, pane } if owner == task && pane != 1));
            assert_eq!(pair[1], Change::Layout { task });
        }
        assert_eq!(key("tab.open", json!({ "task": 99 })), "error-task-unknown");
        assert_eq!(key("tab.label", json!({ "tab": tab(1), "text": "a" })), "error-tab-label", "何も動いていない");
        assert_eq!(core.run("tab.label", json!({ "tab": tab(1), "text": "" })), Ok(Value::Null));
        assert_eq!(key("tab.info", json!({ "tab": tab(1), "info": "{}" })), "error-tab-label", "何も動いていない");
        assert_eq!(key("tab.info", json!({ "tab": tab(1), "info": "x" })), "error-tab-info");
        assert_eq!(core.run("tab.info", json!({ "tab": tab(1), "info": "" })), Ok(Value::Null));
        assert_eq!(key("tab.name", json!({ "tab": tab(1), "text": "a" })), "error-tab-label");
        for (tab, expected) in
            [("99.1", "error-task-unknown"), ("1.99", "error-tab-unknown"), ("x", "error-tab-unknown")]
        {
            assert_eq!(key("tab.read", json!({ "tab": tab })), expected, "{tab}");
        }
    }

    #[test]
    fn tabs_are_rearranged_without_taking_the_front() {
        let data = tempfile::tempdir().unwrap();
        let (core, told) = core(&data);
        let project = core.add_project(data.path().to_str().unwrap()).unwrap();
        let task = core.add_task(project.id, "a", None).unwrap().task.id;
        let ids = |core: &Core| core.panes_of(task).unwrap();
        core.arrange(task, |l| l.add(crate::panes::TERMINAL)).unwrap();
        let [a, b] = ids(&core)[..] else { panic!() };
        core.arrange(task, |l| l.focus(a)).unwrap();
        let tab = |number: u32| format!("{}.{number}", task.0);
        let run = |id: &str, args: Value| core.run(id, args).unwrap();
        let groups = || core.layout(task).unwrap().groups.len();
        run("tab.join", json!({ "tab": tab(b), "to": tab(a), "side": "left" }));
        assert_eq!((groups(), ids(&core)), (1, vec![b, a]));
        run("tab.join", json!({ "tab": tab(b), "to": tab(a) }));
        assert_eq!(ids(&core), [a, b], "同じグループの中");
        run("tab.place", json!({ "tab": tab(b), "side": "up" }));
        assert_eq!(ids(&core), [b, a]);
        run("tab.move", json!({ "tab": tab(b), "place": 2, "inside": true }));
        assert_eq!((groups(), ids(&core)), (1, vec![a, b]), "分割したまま、中の順だけが変わる");
        let ratio = || match &core.layout(task).unwrap().groups[0].root {
            layout::Node::Split(split) => split.ratio,
            layout::Node::Pane(_) => panic!(),
        };
        run("tab.resize", json!({ "tab": tab(b), "percent": 75 }));
        assert_eq!(ratio(), 0.25, "2 つ目の側が 75%");
        run("tab.resize", json!({ "tab": tab(a), "percent": 60, "side": "down" }));
        assert_eq!(ratio(), 0.6);
        let refused = |args: Value| core.run("tab.resize", args).unwrap_err().key;
        assert_eq!(refused(json!({ "tab": tab(a), "percent": 60, "side": "left" })), "error-tab-border");
        for percent in [0, 9, 91, 300, -1] {
            assert_eq!(refused(json!({ "tab": tab(a), "percent": percent })), "error-command-arguments", "{percent}");
        }
        run("tab.equalize", json!({ "task": task }));
        assert_eq!(ratio(), 0.5);
        run("tab.detach", json!({ "tab": tab(b) }));
        run("tab.move", json!({ "tab": tab(b), "place": 1 }));
        assert_eq!((groups(), ids(&core)), (2, vec![b, a]));
        assert_eq!(
            run("tab.list", Value::Null)[1],
            json!({ "tab": tab(a), "front": true, "command": null, "label": null, "title": null, "name": null, "status": null, "message": null, "result": null, "kind": "terminal", "data": null })
        );
        told.lock().unwrap().clear();
        run("tab.close", json!({ "tab": tab(b) }));
        assert_eq!(ids(&core), [a]);
        assert_eq!(*told.lock().unwrap(), [Change::Closed { task, pane: b }, Change::Layout { task }]);
    }

    /// 読むごとに外から設定が変わる。書き込みは、実際の設定ファイルに残す。
    struct Edits {
        reads: Mutex<std::vec::IntoIter<&'static str>>,
        file: adapter_config_fs::TomlFile,
    }

    impl ::config::ConfigFile for Edits {
        fn read(&self) -> Result<String, kernel::StoreError> {
            Ok(self.reads.lock().unwrap().next().expect("unexpected read").into())
        }

        fn write(&self, text: &str) -> Result<(), kernel::StoreError> {
            self.file.write(text)
        }
    }

    fn edits(data: &tempfile::TempDir, texts: Vec<&'static str>) -> ::config::Settings {
        ::config::Settings::new(Box::new(Edits {
            reads: Mutex::new(texts.into_iter()),
            file: adapter_config_fs::TomlFile(data.path().join("config.toml")),
        }))
    }

    #[test]
    fn reset_reads_the_settings_once_then_checks_the_file_again_before_writing() {
        let data = tempfile::tempdir().unwrap();
        let (mut core, told) = core(&data);
        let path = data.path().join("config.toml");
        for (key, before) in [
            ("terminal.font", "[terminal]\nfont = 'abc'"),
            ("themes.night", "[themes.night]\ntitle = 'Night'\nbase = 'dark'\ncolors = {}"),
            ("shortcuts.find", "[shortcuts]\nfind = ''"),
        ] {
            let args = json!({ "key": key });
            std::fs::write(&path, before).unwrap();
            core.settings = edits(&data, vec![before, "[broken"]);
            assert_eq!(core.run("config.reset", args.clone()).unwrap_err().key, "error-settings");
            assert!(told.lock().unwrap().is_empty());
            assert_eq!(std::fs::read_to_string(&path).unwrap(), before);
            core.settings = edits(&data, vec![before, before]);
            assert_eq!(core.run("config.reset", args), Ok(Value::Null));
            assert_eq!(*told.lock().unwrap(), [Change::Config]);
            told.lock().unwrap().clear();
            let saved = std::fs::read_to_string(&path).unwrap();
            assert!(!saved.contains('='), "{saved}");
        }
    }

    #[test]
    fn settings_are_changed_by_name_and_kept_in_range() {
        let data = tempfile::tempdir().unwrap();
        let (core, told) = core(&data);
        let set = |key: &str, value: Value| core.run("config.set", json!({ "key": key, "value": value }));
        assert_eq!(set("terminal.font_size", json!("900")), Ok(json!(32)));
        assert_eq!(set("terminal.line_height", json!("1")), Ok(json!(1.0)));
        assert_eq!(set("appearance.theme", json!("dark")), Ok(json!("dark")));
        assert_eq!(set("terminal.font", json!("12")), Ok(json!("12")), "文字の項目には、数字も文字のまま");
        assert_eq!(set("general.confirm_close", json!(false)), Ok(json!(false)));
        assert_eq!(*told.lock().unwrap(), [Change::Config; 5]);
        for (key, value, choices) in [
            ("terminal.font_size", "big", None),
            ("appearance.theme", "pink", Some("system, light, dark")),
            ("appearance.status_marks", "expected `x`", Some("dot, symbol")),
            ("general.confirm_close", "1", Some("true, false")),
            ("general.confirm_close", "on", Some("true, false")),
        ] {
            let e = set(key, json!(value)).unwrap_err();
            assert_eq!(e.args.get("choices"), choices.map(|c| Arg::Text(c.into())).as_ref(), "{key}: {}", e.key);
        }
        for key in ["terminal", "terminal.typo", "typo.font"] {
            assert_eq!(set(key, json!("x")).unwrap_err().key, "error-config-unknown", "{key}");
        }
        let all = core.run("config.list", Value::Null).unwrap();
        assert!(all.as_array().unwrap().contains(&json!({ "key": "terminal.font_size", "value": 32 })));
        std::fs::write(data.path().join("config.toml"), "[terminal").unwrap();
        let Message { key, args } = set("terminal.font_size", json!(12)).unwrap_err();
        assert_eq!(key, "error-settings");
        // どちらも文字なので、取り違えてもコンパイルは通る
        let shown = |name: &str| if let Arg::Text(text) = &args[name] { text.clone() } else { String::new() };
        assert!(shown("path").ends_with("config.toml") && shown("detail").contains("line 1"), "{args:?}");
        for id in ["config.set", "config.reset"] {
            let mut args = json!({ "key": "themes.night.title" });
            if id == "config.set" {
                args["value"] = json!("test");
            }
            assert_eq!(core.run(id, args).unwrap_err().key, "error-settings");
        }
        let shared = json!({ "key": "terminal.font", "project": 1 });
        assert_eq!(core.run("config.reset", shared).unwrap_err().key, "error-settings");
        assert_eq!(std::fs::read_to_string(data.path().join("config.toml")).unwrap(), "[terminal");
    }

    #[test]
    fn a_theme_is_made_changed_and_removed_by_name() {
        let data = tempfile::tempdir().unwrap();
        let (core, told) = core(&data);
        let set = |key: &str, value: Value| core.run("config.set", json!({ "key": key, "value": value }));
        let key = |key: &str, value: Value| set(key, value).unwrap_err().key;
        let night = json!({ "title": "夜", "base": "dark", "colors": { "panel": "#101010" } });
        assert_eq!(key("appearance.dark_theme", json!("night")), "error-config-value");
        // CLI からは、文字で届く
        assert_eq!(set("themes.night", json!(night.to_string())), Ok(night.clone()));
        assert_eq!(set("appearance.dark_theme", json!("night")), Ok(json!("night")));
        assert_eq!(key("appearance.light_theme", json!("night")), "error-config-value");
        let all = core.run("config.list", Value::Null).unwrap();
        assert!(all.as_array().unwrap().contains(&json!({ "key": "themes.night", "value": night })));
        for (name, value, expected) in [
            ("themes.night.title", json!("x"), "error-config-unknown"),
            ("themes.", night.clone(), "error-config-unknown"),
            ("themes.x", json!("{"), "error-config-value"),
            ("themes.x", json!({ "title": "x", "colors": {} }), "error-config-value"),
        ] {
            assert_eq!(key(name, value), expected, "{name}");
        }
        let wrong = json!({ "title": "x", "base": "dark", "colors": { "panel": "red; }" } });
        let Arg::Text(reason) = &set("themes.x", wrong.clone()).unwrap_err().args["value"] else { panic!() };
        assert!(reason.contains("panel") && reason.contains("#rrggbb"), "{reason}");

        // 画面からの変え方
        assert!(core.change_config(json!({ "themes": { "x": wrong } })).is_err());
        let config = core.change_config(json!({ "themes": { "custom-1": night, "night": null } })).unwrap();
        assert_eq!(config.themes.keys().collect::<Vec<_>>(), ["custom-1"]);
        assert_eq!(set("terminal.font", json!("x")), Ok(json!("x")), "選んでいた配色が無くなっても、ほかは変えられる");
        told.lock().unwrap().clear();
        assert_eq!(core.run("config.reset", json!({ "key": "themes.custom-1" })), Ok(Value::Null));
        assert_eq!(*told.lock().unwrap(), [Change::Config]);
        assert_eq!(
            core.run("config.reset", json!({ "key": "themes.custom-1" })).unwrap_err().key,
            "error-config-unknown"
        );
    }

    #[test]
    fn shortcuts_are_changed_by_name_and_never_taken_from_another() {
        let data = tempfile::tempdir().unwrap();
        let (core, told) = core(&data);
        let folder = data.path().join("plugins/x");
        std::fs::create_dir_all(&folder).unwrap();
        let manifest = "
            id = 'x'
            commands = [
                { id = 'go', title = 'Go', run = 'a', menu = 'tab-new' },
                { id = 'hook', title = 'Hook', run = 'a' },
                { id = 'pick', title = 'Pick', run = 'a', menu = 'tab-new', choices = 'word' },
            ]
            settings = [{ key = 'word', title = 'Word', default = 'a', choices = ['a', 'b'] }]
        ";
        std::fs::write(folder.join("plugin.toml"), manifest).unwrap();
        let set = |id: &str, keys: Value| {
            core.run("config.set", json!({ "key": format!("shortcuts.{id}"), "value": keys })).map_err(|e| e.key)
        };
        let reset = |id: &str| core.run("config.reset", json!({ "key": format!("shortcuts.{id}") })).map_err(|e| e.key);
        let now = |id: &str| {
            let all = core.run("config.list", Value::Null).unwrap();
            let found = all.as_array().unwrap().iter().find(|one| one["key"] == format!("shortcuts.{id}"));
            found.map(|one| one["value"].as_str().unwrap().to_owned())
        };
        let written = || std::fs::read_to_string(data.path().join("config.toml")).unwrap_or_default();
        let key = |key: &str| Err(key.to_owned());

        assert_eq!(now("tab-new").as_deref(), Some("cmd+t"));
        assert_eq!(set("tab-new", json!("Shift+Cmd+T")), Ok(json!("cmd+shift+t")));
        assert_eq!(now("tab-new").as_deref(), Some("cmd+shift+t"));
        assert_eq!(*told.lock().unwrap(), [Change::Config]);
        // 有効にしたプラグインの、画面のメニューから、そのまま動かせるコマンドだけ
        assert_eq!((set("x.go", json!("cmd+t")), now("x.go")), (key("error-config-unknown"), None));
        core.run("plugin.enable", json!({ "plugin": "x" })).unwrap();
        for id in ["x.hook", "x.pick"] {
            assert_eq!(set(id, json!("cmd+t")), key("error-config-unknown"), "{id}");
        }
        assert_eq!(set("x.go", json!("cmd+t")), Ok(json!("cmd+t")));
        // ほかの操作のキーは、標準に戻すときも奪わない
        assert_eq!(set("find", json!("cmd+t")), key("error-shortcut-taken"));
        assert_eq!(reset("tab-new"), key("error-shortcut-taken"));
        assert_eq!((now("find").as_deref(), now("x.go").as_deref()), (Some("cmd+f"), Some("cmd+t")));
        let taken = core.run("config.set", json!({ "key": "shortcuts.find", "value": "cmd+t" })).unwrap_err();
        assert_eq!(
            [&taken.args["by"], &taken.args["keys"]],
            ["x.go", "⌘T"].map(|text| Arg::Text(text.into())).each_ref()
        );
        assert_eq!(set("x.go", json!("")), Ok(json!("")));
        assert_eq!((reset("tab-new"), now("tab-new").as_deref()), (Ok(Value::Null), Some("cmd+t")));
        assert_eq!(set("find", json!("")), Ok(json!("")));
        assert_eq!(now("find").as_deref(), Some(""));
        assert!(written().contains("[shortcuts]\nfind = \"\"\n") && !written().contains("tab-new"), "{}", written());
        for (keys, expected) in [
            (json!("a"), "error-shortcut-input"),
            (json!("cmd+c"), "error-shortcut-system"),
            (json!("cmd-t"), "error-shortcut-unreadable"),
            (json!(1), "error-config-value"),
        ] {
            assert_eq!(set("find", keys), key(expected));
        }
        assert_eq!(set("typo", json!("cmd+k")), key("error-config-unknown"));

        // 手で書いた間違い。ほかのキーと設定は、そのまま使える
        let text = "[terminal]\nfont_size = 15\n[shortcuts]\nfind = 3\nsettings = \"cmd+w\"\nterminals = \"cmd+k\"\n";
        std::fs::write(data.path().join("config.toml"), text).unwrap();
        let loaded = core.load_config();
        assert_eq!((loaded.error, loaded.config.terminal.font_size), (None, 15));
        let all = core.shortcuts(&loaded.config);
        let one = |id: &str| {
            let one = all.iter().find(|one| one.id == id).unwrap();
            (one.keys.as_ref().map(ToString::to_string), one.problem.as_ref().map(|problem| problem.key.as_str()))
        };
        assert_eq!(one("find"), (Some("cmd+f".into()), Some("error-shortcut-input")));
        assert_eq!(one("settings"), (Some("cmd+w".into()), None));
        assert_eq!(one("pane-close"), (None, Some("error-shortcut-taken")));
        assert_eq!(one("terminals"), (Some("cmd+k".into()), None));
        assert_eq!(set("terminals", json!("cmd+j")), Ok(json!("cmd+j")));
        assert!(written().contains("find = 3\n"), "直していないものは、書いてあるまま");
    }

    #[test]
    fn only_an_image_can_be_the_background() {
        let data = tempfile::tempdir().unwrap();
        let (core, told) = core(&data);
        let set = |value: &str| core.run("config.set", json!({ "key": "appearance.background_image", "value": value }));
        let at = |name: &str| data.path().join(name).to_str().unwrap().to_owned();
        std::fs::write(at("text.png"), "not an image").unwrap();
        std::fs::write(at("cut.gif"), b"GIF89a\0\0").unwrap();
        let dot = b"GIF89a\x01\0\x01\0\x80\0\0\xff\0\0\0\0\0,\0\0\0\0\x01\0\x01\0\0\x02\x02D\x01\0;";
        std::fs::write(at("moving.gif"), dot).unwrap();
        assert_eq!(set(&at("text.png")).unwrap_err().key, "error-background");
        assert_eq!(set(&at("cut.gif")).unwrap_err().key, "error-background");
        assert_eq!(core.set_background(&at("none.png")).unwrap_err().key, "error-background");
        assert_eq!(core.background(), Ok(None));
        assert!(told.lock().unwrap().is_empty());

        assert_eq!(set(&at("moving.gif")), Ok(json!(at("moving.gif"))));
        let (config, url) = core.set_background(&at("moving.gif")).unwrap();
        assert_eq!(config.appearance.background_image, at("moving.gif"));
        assert_eq!(core.background(), Ok(Some(url)));
        // 後から消したファイル。設定は残り、ほかの項目は変えられる
        std::fs::remove_file(at("moving.gif")).unwrap();
        assert_eq!(core.background().unwrap_err().key, "error-background");
        assert!(core.run("config.set", json!({ "key": "appearance.zoom", "value": 110 })).is_ok());
        assert_eq!(set(""), Ok(json!("")));
        assert_eq!(core.background(), Ok(None));
    }

    #[test]
    fn a_file_in_the_output_goes_to_the_plugins_in_order_until_one_opens_it() {
        let data = tempfile::tempdir().unwrap();
        let (core, _) = core(&data);
        let run = |id: &str, args: Value| core.run(id, args).unwrap();
        let project = run("project.add", json!({ "folder": data.path() }));
        let task = run("task.add", json!({ "title": "a", "project": project }));
        let file = data.path().join("日本語 フォルダ/it's $(id).rs");
        let opened = |at: &[u32]| core.open_with_plugin(TaskId(task.as_i64().unwrap()), &file, at);
        assert!(!opened(&[12]), "開くプラグインが無い");
        for (id, body) in [
            ("refuses", "echo refused >> \"$TASK_PLUGIN_DATA/../said\"; exit 1"),
            (
                "opens",
                "printf '%s|' \"$PLUGIN_APP\" \"$TASK_ID\" \"${TASK_TAB-}\" \"$@\" >> \"$TASK_PLUGIN_DATA/../said\"",
            ),
            ("never", "echo never >> \"$TASK_PLUGIN_DATA/../said\""),
        ] {
            let folder = data.path().join("plugins").join(id);
            std::fs::create_dir_all(&folder).unwrap();
            let setting = "[[settings]]\nkey = 'app'\ntitle = 'App'\ndefault = ''\nproject = true\n";
            std::fs::write(folder.join("plugin.toml"), format!("id = '{id}'\nopen_run = './open.sh'\n{setting}"))
                .unwrap();
            std::fs::write(folder.join("open.sh"), format!("#!/bin/sh\n{body}\n")).unwrap();
            let executable = std::os::unix::fs::PermissionsExt::from_mode(0o755);
            std::fs::set_permissions(folder.join("open.sh"), executable).unwrap();
            run("plugin.enable", json!({ "plugin": id }));
        }
        run("config.set", json!({ "key": "plugins.opens.app", "value": "own", "project": project }));
        assert!(opened(&[12, 5]) && opened(&[]));
        let said = std::fs::read_to_string(data.path().join("plugin-data/said")).unwrap();
        let file = file.display();
        assert_eq!(said, format!("refused\nown|{task}||{file}|12|5|refused\nown|{task}||{file}|"));
        for id in ["opens", "never"] {
            run("plugin.disable", json!({ "plugin": id }));
        }
        assert!(!opened(&[]), "どれも開けない");
    }

    #[test]
    fn the_texts_of_a_plugin_follow_the_language() {
        let data = tempfile::tempdir().unwrap();
        let (core, _) = core(&data);
        let run = |id: &str, args: Value| core.run(id, args).unwrap();
        let folder = data.path().join("plugins/hi");
        std::fs::create_dir_all(&folder).unwrap();
        let manifest = r##"
            id = "hi"
            name = { ja = "やあ", en = "Hi" }
            detail = "same"
            commands = [{ id = "say", title = { ja = "言う", en = "Say" }, run = "say.sh" }]
            settings = [{ key = "word", title = { ja = "言葉", en = "Word" }, detail = { ja = "説明", en = "Detail" }, default = "" }]
            themes = [{ id = "night", title = { ja = "夜", en = "Night" }, base = "dark", colors = {} }]
        "##;
        std::fs::write(folder.join("plugin.toml"), manifest).unwrap();
        std::fs::write(folder.join("say.sh"), "#!/bin/sh\necho \"$TASK_LANGUAGE\"\n").unwrap();
        std::fs::set_permissions(folder.join("say.sh"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        run("plugin.enable", json!({ "plugin": "hi" }));
        for (language, texts) in [
            ("ja", ["やあ", "same", "言う", "言葉", "説明", "夜"]),
            ("en", ["Hi", "same", "Say", "Word", "Detail", "Night"]),
        ] {
            run("config.set", json!({ "key": "general.language", "value": language }));
            let all = &run("plugin.list", Value::Null)[0];
            let (setting, theme) = (&all["settings"][0], &all["themes"][0]);
            let shown =
                [&all["name"], &all["detail"], &all["commands"][0]["title"], &setting["title"], &setting["detail"]];
            assert_eq!([shown.as_slice(), &[&theme["title"]]].concat(), texts);
            assert_eq!(run("command.list", Value::Null)[0]["title"], texts[2]);
            assert_eq!(run("hi.say", Value::Null), language, "スクリプトにも渡る");
        }
    }

    fn grouped_settings(data: &tempfile::TempDir) {
        let folder = data.path().join("plugins/hi");
        std::fs::create_dir_all(&folder).unwrap();
        let manifest = r#"
            id = "hi"
            settings = [
                { key = "word", title = "Word", default = "", project = true },
                { key = "loud", title = "Loud", default = false, project = true },
            ]
            [[setting_groups]]
            id = "both"
            title = "Both"
            keys = ["word", "loud"]
            sets = [
                { title = "Quiet", values = { word = "", loud = false } },
                { title = "Loud", values = { word = "hey", loud = true } },
            ]
        "#;
        std::fs::write(folder.join("plugin.toml"), manifest).unwrap();
    }

    #[test]
    fn a_setting_group_changes_only_the_chosen_project_and_notifies_once() {
        let data = tempfile::tempdir().unwrap();
        grouped_settings(&data);
        let (core, told) = core(&data);
        let a = core.add_project(data.path().to_str().unwrap()).unwrap();
        let b = core.add_project(data.path().join("plugins").to_str().unwrap()).unwrap();
        let set = |values, project| core.set_plugin_group("hi", "both", values, project);
        let loud = json!({ "word": "hey", "loud": true });
        let quiet = json!({ "word": "", "loud": false });
        set(loud.clone(), None).unwrap();
        set(quiet.clone(), Some(a.id)).unwrap();
        let saved = core.config_now().unwrap();
        assert_eq!(json!(saved.plugins.settings["hi"]), loud);
        assert_eq!(json!(saved.projects[&a.path].plugins["hi"]), quiet, "既定の値もプロジェクトには書く");
        assert!(!saved.projects.contains_key(&b.path));
        assert_eq!(*told.lock().unwrap(), [Change::Config; 2]);

        // 項目や値が宣言と違うときは、途中の組み合わせを保存しない
        for stale in
            [json!({ "word": "hey", "loud": false }), json!({ "word": null }), json!({ "word": "hey", "loud": null })]
        {
            assert!(set(stale, Some(a.id)).is_err());
        }
        assert_eq!(core.config_now().unwrap(), saved);
        assert_eq!(*told.lock().unwrap(), [Change::Config; 2]);

        set(json!({ "word": null, "loud": null }), Some(a.id)).unwrap();
        assert!(core.config_now().unwrap().projects.is_empty());
        set(quiet, None).unwrap();
        assert!(core.config_now().unwrap().plugins.settings.is_empty(), "全体の設定では、既定の値を書かない");
        assert_eq!(*told.lock().unwrap(), [Change::Config; 4]);
    }

    #[test]
    fn a_setting_group_is_written_in_one_go_and_a_failed_save_leaves_every_value_alone() {
        use kernel::StoreError;

        // 2 度目からは書き込めない。項目ごとに書くと 1 度目のセットで失敗する
        struct Once(Mutex<String>);
        impl ::config::ConfigFile for Once {
            fn read(&self) -> Result<String, StoreError> {
                Ok(self.0.lock().unwrap().clone())
            }

            fn write(&self, text: &str) -> Result<(), StoreError> {
                let mut saved = self.0.lock().unwrap();
                if !saved.is_empty() {
                    return Err(StoreError::Failed("full".into()));
                }
                *saved = text.into();
                Ok(())
            }
        }

        let data = tempfile::tempdir().unwrap();
        grouped_settings(&data);
        let (mut core, told) = core(&data);
        core.settings = ::config::Settings::new(Box::new(Once(Mutex::default())));
        let set = |values| core.set_plugin_group("hi", "both", values, None);
        let loud = json!({ "word": "hey", "loud": true });
        set(loud.clone()).unwrap();
        assert_eq!(set(json!({ "word": "", "loud": false })).unwrap_err().key, "error-settings");
        assert_eq!(json!(core.config_now().unwrap().plugins.settings["hi"]), loud);
        assert_eq!(*told.lock().unwrap(), [Change::Config]);
    }

    #[test]
    fn a_setting_page_lists_rows_and_does_only_what_it_declares() {
        let data = tempfile::tempdir().unwrap();
        let (core, _) = core(&data);
        let folder = data.path().join("plugins/hi");
        std::fs::create_dir_all(&folder).unwrap();
        let manifest = r#"
            id = "hi"
            [[setting_pages]]
            id = "people"
            title = "People"
            run = "people.sh"
            actions = [{ id = "use", title = "Use", place = "row" }]
        "#;
        std::fs::write(folder.join("plugin.toml"), manifest).unwrap();
        let script = "#!/bin/sh\n[ \"${1-}\" != use ] || [ -n \"$2\" ] || { echo who >&2; exit 1; }\n[ $# = 0 ] || { printf '%s|' \"$@\" > \"$TASK_PLUGIN_DATA/asked\"; exit; }\nprintf 'a\\tAnn\\t\\t\\tcurrent\\tuse\\n'\n";
        std::fs::write(folder.join("people.sh"), script).unwrap();
        std::fs::set_permissions(folder.join("people.sh"), std::os::unix::fs::PermissionsExt::from_mode(0o755))
            .unwrap();
        let page = |more: Value| {
            let mut args = json!({ "plugin": "hi", "page": "people" });
            args.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            core.run("plugin.page", args)
        };
        let key = |more: Value| page(more).unwrap_err().key;
        assert_eq!(key(json!({})), "error-plugin-off");
        core.run("plugin.enable", json!({ "plugin": "hi" })).unwrap();
        let ann = json!({ "value": "a", "title": "Ann", "label": "", "detail": "", "current": true, "actions": ["use"], "meters": [] });
        assert_eq!(page(json!({})), Ok(json!([ann])));
        let asked = || std::fs::read_to_string(data.path().join("plugin-data/hi/asked")).unwrap();
        assert_eq!(page(json!({ "action": "use", "row": "a b" })), Ok(Value::Null));
        assert_eq!(asked(), "use|a b||");
        assert_eq!(page(json!({ "action": "cancel" })), Ok(Value::Null));
        assert_eq!(asked(), "cancel|||");
        assert_eq!(key(json!({ "action": "fly" })), "error-command-arguments");
        assert_eq!(key(json!({ "page": "x" })), "error-command-arguments");
        assert_eq!(page(json!({ "action": "use" })).unwrap_err().args["detail"], Arg::Text("who".into()));
    }

    #[test]
    fn only_plugins_that_supply_nothing_but_themes_need_no_switch() {
        let data = tempfile::tempdir().unwrap();
        let (core, _) = core(&data);
        let folder = data.path().join("plugins/x");
        std::fs::create_dir_all(&folder).unwrap();
        let theme = "themes = [{ id = 'night', title = 'Night', base = 'dark', colors = {} }]";
        let listed = |extra: &str| {
            std::fs::write(folder.join("plugin.toml"), format!("id = 'x'\n{extra}")).unwrap();
            let list = core.run("plugin.list", Value::Null).unwrap();
            assert_eq!(list[0]["problem"], Value::Null);
            list[0]["themes_only"].as_bool().unwrap()
        };
        assert!(!listed(""));
        assert!(listed(theme));
        for feature in [
            "env = { X = 'yes' }",
            "skill_folder = '~/.x/skills'",
            "names = { run = 'names.sh', setting = 'x' }\nsettings = [{ key = 'x', title = 'X', default = true }]",
            "import = { title = 'I', run = 'import.sh' }",
            "open_run = 'open.sh'",
            "setting_pages = [{ id = 'p', title = 'P', run = 'list.sh' }]",
        ] {
            assert!(!listed(&format!("{theme}\n{feature}")), "{feature}");
        }
    }

    #[test]
    fn a_plugin_uses_the_same_settings_for_permission_values_and_language() {
        let data = tempfile::tempdir().unwrap();
        let (mut core, _) = core(&data);
        let folder = data.path().join("plugins/hi");
        std::fs::create_dir_all(&folder).unwrap();
        let manifest = "
            id = 'hi'
            commands = [{ id = 'say', title = 'Say', run = 'say.sh' }]
            settings = [{ key = 'mode', title = 'Mode', default = 'all', choices = ['all', 'read'] }]
        ";
        std::fs::write(folder.join("plugin.toml"), manifest).unwrap();
        let script = folder.join("say.sh");
        std::fs::write(&script, "#!/bin/sh\necho \"$PLUGIN_MODE $TASK_LANGUAGE\"\n").unwrap();
        std::fs::set_permissions(script, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        core.settings = edits(
            &data,
            vec![
                "general.language = 'en'\nplugins.enabled = ['hi']\nplugins.hi.mode = 'read'",
                "plugins.enabled = ['hi']\nplugins.hi.mode = 'typo'",
                "plugins.enabled = []",
                "[broken",
            ],
        );
        let run = || core.run("hi.say", Value::Null).map_err(|error| error.key);
        assert_eq!(run(), Ok(json!("read en")));
        for why in ["error-config-choice", "error-plugin-off", "error-settings"] {
            assert_eq!(run(), Err(why.into()));
        }
    }

    #[test]
    fn what_only_a_page_may_run_is_refused_from_everywhere_else() {
        let data = tempfile::tempdir().unwrap();
        let (core, _) = core(&data);
        let run = |id: &str, args: Value| core.run(id, args);
        let folder = data.path().join("plugins/hi");
        std::fs::create_dir_all(&folder).unwrap();
        let manifest = r##"
            id = "hi"
            commands = [
                { id = "send", title = "Send", run = "send.sh", page_only = true },
                { id = "say", title = "Say", run = "send.sh" },
            ]
            pages = [{ id = "main", title = "Main", file = "a.html" }]
        "##;
        std::fs::write(folder.join("plugin.toml"), manifest).unwrap();
        std::fs::write(folder.join("send.sh"), "#!/bin/sh\necho \"$TASK_ID $*\"\n").unwrap();
        std::fs::set_permissions(folder.join("send.sh"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        let project = run("project.add", json!({ "folder": data.path() })).unwrap();
        let task = TaskId(run("task.add", json!({ "title": "a", "project": project })).unwrap().as_i64().unwrap());
        let page = |command: &str| core.run_from_page("hi", command, task, vec!["a b".into(), "c".into()]);
        assert_eq!(page("send").unwrap_err().key, "error-plugin-off");
        run("plugin.enable", json!({ "plugin": "hi" })).unwrap();
        assert_eq!([page("send"), page("say")], [(); 2].map(|()| Ok(json!(format!("{} a b c", task.0)))));
        for args in [json!({ "args": ["a"] }), json!({ "page": true }), Value::Null] {
            assert_eq!(run("hi.send", args).unwrap_err().key, "error-command-page-only");
        }
        assert_eq!(run("command.list", Value::Null), Ok(json!([{ "command": "hi say", "title": "Say" }])));
        for command in ["fly", "../tab.list", "tab.list", ""] {
            assert_eq!(page(command).unwrap_err().key, "error-command-unknown", "{command}");
        }
    }

    #[test]
    fn a_plugin_is_called_like_a_standard_command_once_it_is_enabled() {
        let data = tempfile::tempdir().unwrap();
        let (core, told) = core(&data);
        let run = |id: &str, args: Value| core.run(id, args);
        let key = |id: &str, args: Value| core.run(id, args).unwrap_err().key;
        let folder = data.path().join("plugins/hi");
        std::fs::create_dir_all(&folder).unwrap();
        let manifest = r##"
            id = "hi"
            version = "1.2"
            author = "example"
            commands = [{ id = "say", title = "Say", run = "say.sh", menu = "tab-new" }]
            env = { HI = "yes", HI_FOLDER = "./more" }
            [[settings]]
            key = "word"
            title = "Word"
            default = "hello"
            project = true
            [[settings]]
            key = "loud"
            title = "Loud"
            default = false
            [[settings]]
            key = "tone"
            title = "Tone"
            default = ""
            choices = ["", "low"]
            choices_run = "tones.sh"
            [[themes]]
            id = "night"
            title = "Night"
            base = "dark"
            colors = { panel = "#000000" }
        "##;
        std::fs::write(folder.join("plugin.toml"), manifest).unwrap();
        let script = "#!/bin/sh\n[ $# = 0 ] && { echo why >&2; exit 1; }\necho \"$PLUGIN_WORD $1 $PLUGIN_LOUD ${TASK_ID-} ${TASK_TAB-}${TASK_BESIDE-}\"\n";
        std::fs::write(folder.join("say.sh"), script).unwrap();
        std::fs::set_permissions(folder.join("say.sh"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        let say = |more: Value| {
            let mut args = json!({ "args": ["you"] });
            args.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            core.run("hi.say", args)
        };
        assert_eq!(say(json!({})).unwrap_err().key, "error-plugin-off");
        assert_eq!(run("command.list", Value::Null), Ok(json!([])));
        let env = || core.plugin_env(&core.load_config().config);
        assert_eq!(env(), [].into());
        let switch = |id| {
            told.lock().unwrap().clear();
            run(id, json!({ "plugin": "hi" })).unwrap();
            assert_eq!(*told.lock().unwrap(), [Change::Config]);
        };
        switch("plugin.enable");
        let more = folder.join("more").display().to_string();
        assert_eq!(env(), [("HI".into(), "yes".into()), ("HI_FOLDER".into(), more)].into());
        assert_eq!(run("command.list", Value::Null), Ok(json!([{ "command": "hi say", "title": "Say" }])));
        assert_eq!(say(json!({})), Ok(json!("hello you false")));
        assert_eq!(say(json!({ "beside": "1.2 down" })), Ok(json!("hello you false  1.2 down")));
        assert_eq!(say(json!({ "task": 99, "folder": data.path() })).unwrap_err().key, "error-task-unknown");
        assert_eq!(key("hi.fly", Value::Null), "error-command-unknown");
        let failed = run("hi.say", Value::Null).unwrap_err();
        assert_eq!((failed.key.as_str(), &failed.args["detail"]), ("error-plugin-failed", &Arg::Text("why".into())));

        // 設定。プロジェクトだけの値が、全体の値より先
        let project = run("project.add", json!({ "folder": data.path() })).unwrap();
        let task = run("task.add", json!({ "title": "a", "project": project })).unwrap();
        let word = |value: &str| json!({ "key": "plugins.hi.word", "value": value });
        assert_eq!(run("config.set", word("hey")), Ok(json!("hey")));
        run("config.set", json!({ "key": "plugins.hi.word", "value": "yo", "project": project })).unwrap();
        run("config.set", json!({ "key": "plugins.hi.loud", "value": "true" })).unwrap();
        assert_eq!(say(json!({})), Ok(json!("hey you true")));
        assert_eq!(say(json!({ "task": task })), Ok(format!("yo you true {task}").into()));
        assert_eq!(say(json!({ "tab": format!("{task}.1") })), Ok(format!("yo you true {task} {task}.1").into()));
        let listed = run("plugin.list", json!({ "project": project })).unwrap();
        let [builtin, version, author] = ["builtin", "version", "author"].map(|key| &listed[0][key]);
        assert_eq!((builtin, version, author), (&json!(false), &json!("1.2"), &json!("example")));
        assert_eq!([&listed[0]["settings"][0]["value"], &listed[0]["settings"][0]["own"]], ["hey", "yo"]);
        // ブラウザーのものは web.rs で試す
        let listed = run("config.list", json!({ "project": project })).unwrap();
        assert_eq!(listed.as_array().unwrap().last(), Some(&json!({ "key": "plugins.hi.word", "value": "yo" })));
        // 起点のブランチは、プロジェクトのもの、無ければ全体のもの
        let base = || {
            let all = run("config.list", json!({ "project": project })).unwrap();
            all.as_array().unwrap().iter().find(|one| one["key"] == "changes.base").unwrap()["value"].clone()
        };
        assert_eq!(base(), json!(""));
        run("config.set", json!({ "key": "changes.base", "value": "develop", "project": project })).unwrap();
        assert_eq!(base(), json!("develop"));
        run("config.reset", json!({ "key": "changes.base", "project": project })).unwrap();
        assert_eq!(base(), json!(""));
        run("config.set", json!({ "key": "changes.base", "value": " all " })).unwrap();
        assert_eq!(base(), json!("all"));
        run("config.reset", json!({ "key": "changes.base" })).unwrap();
        assert_eq!(base(), json!(""));
        run("config.reset", json!({ "key": "plugins.hi.word", "project": project })).unwrap();
        run("config.reset", json!({ "key": "plugins.hi.word" })).unwrap();
        assert_eq!(say(json!({ "task": task })), Ok(format!("hello you true {task}").into()));
        assert_eq!(
            key("config.set", json!({ "key": "plugins.hi.loud", "value": "true", "project": project })),
            "error-config-shared"
        );
        assert_eq!(key("config.set", json!({ "key": "plugins.hi.loud", "value": "loud" })), "error-config-choice");
        assert_eq!(key("config.set", json!({ "key": "plugins.hi.typo", "value": "x" })), "error-config-unknown");
        assert_eq!(key("config.set", json!({ "key": "plugins.enabled", "value": "[]" })), "error-config-unknown");

        // 選択肢は、スクリプトに聞く。聞けなければ、宣言に書いてあるもの
        let tones = || run("plugin.choices", json!({ "plugin": "hi", "key": "tone" }));
        let [unset, low] = ["", "low"]
            .map(|v| json!({ "value": v, "title": v, "label": null, "meter": null, "selected": v.is_empty() }));
        assert_eq!(tones(), Ok(json!([unset, low])));
        let script =
            "#!/bin/sh\nprintf '%s\\tHigh %s\\nmid\\n' \"$1\" \"$PLUGIN_LOUD\" | tee \"$TASK_PLUGIN_DATA/last\"\n";
        std::fs::write(folder.join("tones.sh"), script).unwrap();
        std::fs::set_permissions(folder.join("tones.sh"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        let [tone, mid] = [("tone", "High true"), ("mid", "mid")]
            .map(|(v, t)| json!({ "value": v, "title": t, "label": null, "meter": null, "selected": false }));
        assert_eq!(tones(), Ok(json!([unset, tone, mid])));
        assert!(data.path().join("plugin-data/hi/last").exists());
        assert_eq!(run("config.set", json!({ "key": "plugins.hi.tone", "value": "mid" })), Ok(json!("mid")));
        let selected = |choices: Value| choices.as_array().unwrap().iter().position(|c| c["selected"] == true);
        assert_eq!(selected(tones().unwrap()), Some(2), "今の値に、印が付く");
        run("config.reset", json!({ "key": "plugins.hi.tone" })).unwrap();
        switch("plugin.disable");
        assert_eq!(tones(), Ok(json!([unset, low])), "有効にしていないものは、動かさない");
        switch("plugin.enable");
        assert_eq!(key("plugin.choices", json!({ "plugin": "hi", "key": "x" })), "error-config-unknown");
        std::fs::write(folder.join("tones.sh"), "#!/bin/sh\nprintf '\\tUsual\\tme\\t7d=85=85%%=warning\\nmid\\n'\n")
            .unwrap();
        let usual = json!({ "value": "", "title": "Usual", "label": "me", "meter": { "title": "7d", "ratio": 85.0, "text": "85%", "tone": "warning" }, "selected": true });
        assert_eq!(tones().unwrap()[0], usual, "指定なしにも、名前を付けられる");
        assert_eq!(tones().unwrap().as_array().unwrap().len(), 2);

        // 手で書いた設定が間違っていたら、既定の値で動かさない
        let config = data.path().join("config.toml");
        let right = std::fs::read_to_string(&config).unwrap();
        std::fs::write(&config, format!("{right}\n[projects.\"/other\".plugins.hi]\nword = 1\n")).unwrap();
        assert!(say(json!({})).is_ok(), "ほかのプロジェクトの間違いは、関係ない");
        let path = data.path().to_str().unwrap();
        std::fs::write(&config, format!("{right}\n[projects.{path:?}.plugins.hi]\nword = 1\n")).unwrap();
        let wrong = say(json!({ "task": task })).unwrap_err();
        assert_eq!(wrong.args["key"], Arg::Text(format!("projects.{path:?}.plugins.hi.word")));
        std::fs::write(&config, right.replace("loud = true", "loud = \"yes\"")).unwrap();
        let wrong = say(json!({})).unwrap_err();
        assert_eq!(
            (wrong.key.as_str(), &wrong.args["key"]),
            ("error-config-choice", &Arg::Text("plugins.hi.loud".into()))
        );
        // 読めないだけなのに、無効になったと答えると、開いているページが消える
        std::fs::write(&config, "[").unwrap();
        assert_eq!(key("plugin.list", Value::Null), "error-settings");
        std::fs::write(&config, right).unwrap();

        // 呼んだタブより、渡されたタスク
        let other = run("task.add", json!({ "title": "b", "project": project })).unwrap();
        let said = say(json!({ "tab": format!("{task}.1"), "task": other }));
        assert_eq!(said, Ok(format!("hello you true {other} {task}.1").into()));

        // 配色は、有効にしなくても選べる。無いものと、逆の明るさのものは断る
        switch("plugin.disable");
        let theme = |key: &str, value: &str| run("config.set", json!({ "key": key, "value": value }));
        assert_eq!(theme("appearance.dark_theme", "hi.night"), Ok(json!("hi.night")));
        assert_eq!(theme("appearance.light_theme", "hi.night").unwrap_err().key, "error-config-value");
        assert_eq!(theme("appearance.dark_theme", "hi.typo").unwrap_err().key, "error-config-value");
        let listed = run("plugin.list", Value::Null).unwrap();
        let night = json!([{ "id": "night", "title": "Night", "base": "dark", "colors": { "panel": "#000000" } }]);
        assert_eq!(listed[0]["themes"], night);
        switch("plugin.enable");

        // 設定で選んだシェルも渡る
        run("config.set", json!({ "key": "terminal.shell", "value": "/bin/sh" })).unwrap();
        std::fs::write(folder.join("say.sh"), "#!/bin/sh\necho \"$SHELL\"\n").unwrap();
        assert_eq!(say(json!({})), Ok(json!("/bin/sh")));

        // 書き間違えたら、理由が分かり、動かない
        std::fs::write(folder.join("plugin.toml"), "id = \"other\"").unwrap();
        assert_eq!(key("config.set", json!({ "key": "plugins.hi.word", "value": "x" })), "error-plugin-broken");
        let broken = say(json!({})).unwrap_err();
        assert_eq!((broken.key.as_str(), &broken.args["plugin"]), ("error-plugin-broken", &Arg::Text("hi".into())));
        assert_eq!(key("plugin.enable", json!({ "plugin": "hi" })), "error-plugin-broken");
        assert!(run("plugin.list", Value::Null).unwrap()[0]["problem"].as_str().unwrap().contains("folder"));
        switch("plugin.disable");
        assert_eq!(run("plugin.list", Value::Null).unwrap()[0]["enabled"], false);
        assert_eq!(theme("terminal.font", "x"), Ok(json!("x")), "配色が無くなっても、ほかの設定は変えられる");
        assert_eq!(theme("appearance.dark_theme", ""), Ok(json!("")));
        assert_eq!(key("plugin.enable", json!({ "plugin": "typo" })), "error-plugin-unknown");
    }
}
