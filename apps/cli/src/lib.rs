//! ターミナルから、動いているアプリに頼む。

mod args;

use std::{
    io::{IsTerminal, Read, Write},
    path::{Path, PathBuf},
    time::Duration,
};

use app_core::{COMMANDS, QUOTE, ask_app, phrases, quoted};
use args::Here;
use kernel::{Arg, Message};
use message::Messages;
use serde_json::{Value, json};

const REFUSED: i32 = 1;
const MISUSED: i32 = 2;
const NOT_RUNNING: i32 = 3;

/// 終了コードを返す。
pub fn run(words: &[String]) -> i32 {
    if let [first, rest @ ..] = words
        && first == QUOTE
    {
        print(&rest.iter().map(|word| quoted(word)).collect::<Vec<_>>().join(" "));
        return 0;
    }
    let socket = std::env::var_os(app_core::SOCKET).unwrap_or_default();
    let socket = Path::new(&socket);
    // 言語を調べるのに 5 ms ほどかかるので、文を出すときだけ調べる
    let say = |message: Message| {
        // 設定ファイルは、アプリの受け口と同じフォルダにある。アプリが動いていなくても、設定した言語で答えられる
        let language = app_core::language(socket.parent().unwrap_or(Path::new("/")));
        Messages::new(&app_core::table(language)).format(&message)
    };
    let [tab, task] = [app_core::TAB, app_core::TASK].map(|name| std::env::var(name).ok());
    let folder = std::env::current_dir().unwrap_or_default();
    let here = Here { folder: &folder, tab: tab.as_deref(), task: task.as_deref() };
    let name = || Arg::Text(app_core::command_name());
    if words.first().is_none_or(|word| ["help", "--help", "-h"].contains(&word.as_str())) {
        let usage = say(phrases::cli_usage(name()));
        // 動いていなければ、プラグインのものは分からない
        let plugins = ask_app(socket, "command.list", Value::Null).and_then(Result::ok);
        let plugins = plugins.filter(|plugins| plugins != &Value::Array(vec![]));
        if words.iter().any(|word| word == "--json") {
            let more = plugins.iter().filter_map(Value::as_array).flatten().map(plugin_manual);
            print(&manual(&usage).into_iter().chain(more).collect::<Value>().to_string());
            return 0;
        }
        print(&usage);
        if let Some(plugins) = plugins {
            print(&format!("\n{}", say(phrases::cli_plugins())));
            show("command.list", &plugins, false);
        }
        return 0;
    }
    let Some(request) = args::parse(words, here) else {
        // 制御文字は、出した先のターミナルを動かしてしまう
        let words = words.join(" ").replace(char::is_control, " ");
        complain(&say(phrases::cli_misused(name(), Arg::Text(words))));
        return MISUSED;
    };
    let mut request = match request {
        Ok(request) => request,
        Err(e) => {
            complain(&say(e));
            return MISUSED;
        }
    };
    // 材料は長いので、標準入力で受け取る。手で打っているときは、待たない
    if request.id == "text.write" && !std::io::stdin().is_terminal() {
        let mut material = vec![];
        let _ = std::io::stdin().read_to_end(&mut material);
        request.args.insert("material".into(), String::from_utf8_lossy(&material).into());
    }
    // 出来事のスクリプトから呼ばれたら、そう伝える（したことで、同じプラグインをまた動かさないように）
    request.args.extend(std::env::var(app_core::BY).ok().map(|by| ("by".into(), by.into())));
    let ask = || ask_app(socket, &request.id, Value::Object(request.args.clone()));
    // アプリで開くものだけは、アプリを前に出す。動いていなければ、起動して、受け付け始めるのを待つ
    let app = bundle().filter(|_| request.id == "project.open");
    let answer = ask().or_else(|| {
        open(app.as_deref()?);
        (0..75).find_map(|_| {
            std::thread::sleep(Duration::from_millis(200));
            ask()
        })
    });
    if let (Some(Ok(_)), Some(app)) = (&answer, &app) {
        open(app);
    }
    match answer {
        Some(Ok(value)) => {
            show(&request.id, &value, request.json);
            0
        }
        Some(Err(e)) => {
            // 書かなかったので、今いるフォルダから探した。その書き方のことを言われても、分からない
            let guessed = e == phrases::error_select_none(Arg::Text(format!("path:{}", folder.display())));
            let typed = words.iter().any(|word| word.starts_with("path:"));
            complain(&say(if guessed && !typed { phrases::cli_no_task() } else { e }));
            REFUSED
        }
        None => {
            complain(&say(phrases::cli_not_running()));
            NOT_RUNNING
        }
    }
}

/// この CLI の入っている .app。開発用の起動では、入っていない。
fn bundle() -> Option<PathBuf> {
    let program = std::env::current_exe().ok()?;
    // X.app/Contents/MacOS/x
    program.ancestors().nth(3).filter(|app| app.extension().is_some_and(|e| e == "app")).map(Into::into)
}

/// アプリを起動するか、前に出す。
fn open(app: &Path) {
    // 環境変数は、アプリに渡る。今いるターミナルのもの（仮想環境など）が、中のシェルに入らないように、空にする
    let _ = std::process::Command::new("/usr/bin/open").env_clear().arg(app).status();
}

/// 使い方の文を、書き方ごとに分ける。文のほうに足せば、ここにも出る。
fn manual(usage: &str) -> Vec<Value> {
    let lines: Vec<_> = usage.lines().collect();
    let all = |command: &app_core::Command| {
        let name = command.id.replace('.', " ");
        let own = |line: &str| line.strip_prefix(&name).is_some_and(|rest| rest.starts_with(' '));
        let mut found: Vec<_> = (0..lines.len()).filter(|&at| own(lines[at])).collect();
        // 対になるもの（task unpin など）は、相手の説明の中に書いてある
        if found.is_empty() {
            found.extend(lines.iter().position(|line| line.contains(&name)));
        }
        let one = |at: usize| {
            // 書き方と説明は、2 つ以上の空白で分かれている。長いものは、説明が次の行から始まる
            let (form, first) = lines[at].split_once("  ").unwrap_or((lines[at], ""));
            let words = || command.words.iter().fold(name.clone(), |all, word| format!("{all} <{word}>"));
            let form = if own(lines[at]) { form.into() } else { words() };
            let more = lines[at + 1..].iter().take_while(|line| line.starts_with("        "));
            let detail =
                std::iter::once(&first).chain(more).map(|line| line.trim()).fold(String::new(), |all, line| {
                    let gap = if all.ends_with(|c: char| c.is_ascii()) { " " } else { "" };
                    all + gap + line
                });
            json!({ "command": name, "usage": form, "detail": detail })
        };
        found.into_iter().map(one).collect::<Vec<_>>()
    };
    COMMANDS.iter().flat_map(all).collect()
}

fn plugin_manual(command: &Value) -> Value {
    json!({ "command": command["command"], "usage": command["command"], "detail": command["title"] })
}

fn show(id: &str, value: &Value, json: bool) {
    let columns = COMMANDS.iter().find(|c| c.id == id).map_or(&[][..], |c| c.columns);
    match value {
        _ if json => print(&value.to_string()),
        Value::Null => {}
        Value::Array(rows) => rows.iter().for_each(|row| match row {
            Value::String(text) => print(text),
            row => print(&line(row, columns)),
        }),
        Value::String(text) => print(text),
        // 続きの出力。次の位置は、--json のときだけ
        Value::Object(read) if let Some(Value::String(text)) = read.get("text") => print(text),
        other => print(&other.to_string()),
    }
}

/// 1 件を 1 行に、項目をタブで区切って出す。
fn line(row: &Value, columns: &[&str]) -> String {
    let text = |name: &&str| match &row[*name] {
        Value::Null => String::new(),
        // 行と列がずれないように。制御文字は、出した先のターミナルを動かしてしまう
        Value::String(s) => s.replace(char::is_control, " "),
        other => other.to_string(),
    };
    columns.iter().map(text).collect::<Vec<_>>().join("\t")
}

/// 読む側が先に閉じても（head など）、落ちないように。
fn print(text: &str) {
    let _ = writeln!(std::io::stdout(), "{text}");
}

fn complain(text: &str) {
    let _ = writeln!(std::io::stderr(), "{text}");
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 表の語と列は、文字で書いてあるだけ。引数と結果の名前や、数で渡すもの（args.rs の NUMBERS）と食い違うと、CLI からだけ動かない。
    #[test]
    fn the_table_matches_what_each_command_takes_and_returns() {
        let usage =
            |language| Messages::new(&app_core::table(language)).format(&phrases::cli_usage(Arg::Text("x".into())));
        let usages = ["ja", "en"].map(usage);
        // 機械が読むほうにも、全部がある
        for usage in &usages {
            let manual = manual(usage);
            let named = |name: &str| manual.iter().find(|one| one["command"] == name).expect(name).clone();
            COMMANDS.iter().filter(|c| c.id != "command.list").for_each(|c| drop(named(&c.id.replace('.', " "))));
            let how = "cli-usage の書き方と説明の間は、空白を 2 つ以上空ける（長ければ、説明を次の行に置く）";
            manual.iter().for_each(|one| assert!(one["detail"].as_str().unwrap().len() > 5, "{how}: {one}"));
            assert!(named("task add")["usage"].as_str().unwrap().ends_with(']'), "説明が次の行から始まるもの");
            assert!(named("tab send")["usage"].as_str().unwrap().ends_with("[--enter]"));
        }
        let web = tempfile::tempdir().unwrap();
        let who = ["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false"];
        // worktree.list に出るものも作っておく
        let tree = &["worktree", "add", "-q", "--detach", "tree"][..];
        for args in [&["init", "-q"][..], &["commit", "-q", "--allow-empty", "-m", "first"], tree] {
            let git = std::process::Command::new("git").arg("-C").arg(web.path()).args(who).args(args).status();
            assert!(git.unwrap().success());
        }
        for command in COMMANDS {
            let data = tempfile::tempdir().unwrap();
            let bundled = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins");
            let core = app_core::Core::open(data.path(), "/no/such/program".into(), bundled);
            core.run("project.add", json!({ "folder": web.path() })).unwrap();
            // project.find で見つかるもの
            std::fs::create_dir_all(data.path().join("a/.git")).unwrap();
            core.run("task.add", json!({ "title": "a", "project": 1 })).unwrap();
            core.run("tab.open", json!({ "task": 1, "kind": "browser" })).unwrap();
            core.run("plugin.enable", json!({ "plugin": "claude" })).unwrap();
            // 本物を起動しない（送信と課金が起きる）
            core.run("config.set", json!({ "key": "plugins.claude.command", "value": "/usr/bin/false" })).unwrap();
            // サイドバーに行とカードの札を出し、文も書き、探すもの
            let rows = data.path().join("plugins/rows");
            std::fs::create_dir_all(&rows).unwrap();
            let run = "{ run = 'r.sh', every = 60 }";
            let manifest =
                format!("id = 'rows'\nsearch_run = 'r.sh'\ntext_run = 'r.sh'\nsidebar = {run}\ncards = {run}");
            std::fs::write(rows.join("plugin.toml"), manifest).unwrap();
            std::fs::write(rows.join("r.sh"), "#!/bin/sh\nprintf '1\\ta\\tc\\n'").unwrap();
            std::fs::set_permissions(rows.join("r.sh"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
            core.run("plugin.enable", json!({ "plugin": "rows" })).unwrap();
            core.run("config.set", json!({ "key": "changes.writer", "value": "rows" })).unwrap();
            // 差分に付けたメモ
            std::fs::write(web.path().join("1"), "1").unwrap();
            core.run("note.add", json!({ "task": 1, "path": "1", "range": "1", "text": "x" })).unwrap();
            core.run("chat.open", json!({ "task": 1 })).unwrap();
            core.run("env.set", json!({ "project": 1, "name": "A", "value": "1" })).unwrap();
            core.run("quick.set", json!({ "name": "1", "run": "1" })).unwrap();
            let sample = |name: &&str| match *name {
                "tab" | "to" => "1.1",
                "side" => "left",
                "folder" => "/",
                "plugin" if ["plugin.rows", "plugin.cards", "plugin.search"].contains(&command.id) => "rows",
                "plugin" => "claude",
                "key" => "permission_mode",
                "percent" => "50",
                "answer" if command.id == "browser.answer" => "yes",
                "size" => "390x844",
                "scheme" => "dark",
                _ => "1",
            };
            // 変えるものを 1 つは渡さないと、断るもの
            let more = (command.id == "chat.requeue").then_some("--now");
            let words = command.id.split('.').chain(command.words.iter().map(sample)).chain(more).map(str::to_owned);
            let folder = if command.id.starts_with("env.") { web.path() } else { data.path() };
            let here = Here { folder, tab: Some("1.1"), task: Some("1") };
            let request = args::parse(&words.collect::<Vec<_>>(), here).expect(command.id).unwrap();
            let done = core.run(&request.id, Value::Object(request.args));
            let refused = done.as_ref().err().map(|e| e.key.as_str());
            assert_ne!(
                refused,
                Some("error-command-arguments"),
                "{}: 数で渡す引数は args.rs の NUMBERS に足す",
                command.id
            );
            let written = |usage: &String| usage.contains(&command.id.replace('.', " "));
            assert!(
                usages.iter().all(written) || command.id == "command.list",
                "{}: messages/ の ja.ftl と en.ftl の cli-usage に足す",
                command.id
            );
            // 話していない会話や、動いていないページでは、空か、断られる（列は app-core の試験（commands/chats.rs、web.rs）が見る）。
            // ポートと、ほかのターミナルの設定は、この Mac に無いと空
            let empty = [
                "chat.options",
                "chat.queue",
                "chat.turns",
                "config.importable",
                "port.list",
                "browser.history",
                "browser.profiles",
                "browser.sites",
                "browser.downloads",
                "browser.servers",
                "chat.changes",
                "chat.subagents",
            ];
            for column in command.columns.iter().filter(|_| !empty.contains(&command.id)) {
                assert!(done.as_ref().unwrap()[0].get(column).is_some(), "{}: {column}", command.id);
            }
        }
    }

    #[test]
    fn one_item_is_one_line_whatever_its_name_is() {
        let row = json!({ "title": "a\tb\nc\u{1b}", "id": 1, "folder": null });
        assert_eq!(line(&row, &["id", "title", "folder"]), "1\ta b c \t");
    }
}
