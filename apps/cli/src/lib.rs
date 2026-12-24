//! ターミナルから、動いているアプリに頼む。

mod args;

use std::{
    io::{IsTerminal, Read, Write},
    path::Path,
};

use app_core::{COMMANDS, QUOTE, ask_app, phrases};
use args::Here;
use kernel::{Arg, Message};
use message::Messages;
use serde_json::Value;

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
    let Some(request) = args::parse(words, here) else {
        let name = Arg::Text(app_core::command_name());
        if words.first().is_none_or(|word| ["help", "--help", "-h"].contains(&word.as_str())) {
            print(&say(phrases::cli_usage(name)));
            // 動いていなければ、プラグインのものは分からない
            let plugins = ask_app(socket, "command.list", Value::Null).and_then(Result::ok);
            if let Some(plugins) = plugins.filter(|plugins| plugins != &Value::Array(vec![])) {
                print(&format!("\n{}", say(phrases::cli_plugins())));
                show("command.list", &plugins, false);
            }
            return 0;
        }
        // 制御文字は、出した先のターミナルを動かしてしまう
        let words = words.join(" ").replace(char::is_control, " ");
        complain(&say(phrases::cli_misused(name, Arg::Text(words))));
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
    match ask_app(socket, &request.id, Value::Object(request.args)) {
        Some(Ok(value)) => {
            show(&request.id, &value, request.json);
            0
        }
        Some(Err(e)) => {
            complain(&say(e));
            REFUSED
        }
        None => {
            complain(&say(phrases::cli_not_running()));
            NOT_RUNNING
        }
    }
}

/// ターミナルに打ち込む文字にする。シェル（zsh・bash・fish）に、特別な意味で読まれないように囲む。要らないときは囲まない。
/// 改行のほかの制御文字は除く（Ctrl-C は、囲んでいても行を打ち切り、続きがコマンドとして実行される。タブは補完になる）。
fn quoted(word: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "_./:@+-".contains(c);
    if !word.is_empty() && word.chars().all(plain) {
        return word.into();
    }
    let text = word.replace('\t', " ").replace(|c: char| c.is_control() && c != '\n', "");
    // fish は、囲みの中でも \' と \\ を特別に読むので、\ も囲みの外に出す
    let escaped: String = text.trim_end_matches('\n').chars().fold(String::new(), |all, c| match c {
        '\'' | '\\' => all + "'\\" + c.encode_utf8(&mut [0; 4]) + "'",
        _ => all + c.encode_utf8(&mut [0; 4]),
    });
    format!("'{escaped}'")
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
    use serde_json::json;

    use super::*;

    /// 表の語と列は、文字で書いてあるだけ。引数と結果の名前や、数で渡すもの（args.rs の NUMBERS）と食い違うと、CLI からだけ動かない。
    #[test]
    fn the_table_matches_what_each_command_takes_and_returns() {
        let usage =
            |language| Messages::new(&app_core::table(language)).format(&phrases::cli_usage(Arg::Text("x".into())));
        let usages = ["ja", "en"].map(usage);
        let web = tempfile::tempdir().unwrap();
        let who = ["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false"];
        for args in [&["init", "-q"][..], &["commit", "-q", "--allow-empty", "-m", "first"]] {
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
            // サイドバーに行を出し、文も書くもの
            let rows = data.path().join("plugins/rows");
            std::fs::create_dir_all(&rows).unwrap();
            let manifest = "id = 'rows'\ntext_run = 'r.sh'\nsidebar = { run = 'r.sh', every = 60 }";
            std::fs::write(rows.join("plugin.toml"), manifest).unwrap();
            std::fs::write(rows.join("r.sh"), "#!/bin/sh\necho a").unwrap();
            std::fs::set_permissions(rows.join("r.sh"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
            core.run("plugin.enable", json!({ "plugin": "rows" })).unwrap();
            core.run("config.set", json!({ "key": "changes.writer", "value": "rows" })).unwrap();
            // 差分に付けたメモ
            std::fs::write(web.path().join("1"), "1").unwrap();
            core.run("note.add", json!({ "task": 1, "path": "1", "range": "1", "text": "x" })).unwrap();
            core.run("chat.open", json!({ "task": 1 })).unwrap();
            let sample = |name: &&str| match *name {
                "tab" | "to" => "1.1",
                "side" => "left",
                "folder" => "/",
                "plugin" if command.id == "plugin.rows" => "rows",
                "plugin" => "claude",
                "key" => "permission_mode",
                "percent" => "50",
                "answer" if command.id == "browser.answer" => "yes",
                _ => "1",
            };
            let words = command.id.split('.').chain(command.words.iter().map(sample)).map(str::to_owned);
            let here = Here { folder: data.path(), tab: Some("1.1"), task: Some("1") };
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
            // chat.options は、エージェントが動いていないと空。列は app-core の試験（commands/chats.rs）が見る
            for column in command.columns.iter().filter(|_| command.id != "chat.options") {
                assert!(done.as_ref().unwrap()[0].get(column).is_some(), "{}: {column}", command.id);
            }
        }
    }

    #[test]
    fn quoted_words_reach_the_shell_as_they_are() {
        for word in ["it's", "\\", "a\\'; echo X; #", "$(id) `id` $HOME !! *", "1 行目\n2 行目", "", "--opt=x"] {
            let script = format!("printf %s {}", quoted(word));
            for shell in ["/bin/sh", "/bin/zsh", "/bin/bash"] {
                let output = std::process::Command::new(shell).args(["-c", &script]).output().unwrap();
                assert_eq!(String::from_utf8(output.stdout).unwrap(), word, "{shell} {script}");
            }
        }
        assert_eq!([quoted("a/b.c-1"), quoted("a\u{3}\tb\n")], ["a/b.c-1", "'a b'"]);
        // fish では、\ が囲みの中にあると、続きの ' で囲みが終わらない
        assert_eq!(quoted("\\'"), r"''\\''\'''");
    }

    #[test]
    fn one_item_is_one_line_whatever_its_name_is() {
        let row = json!({ "title": "a\tb\nc\u{1b}", "id": 1, "folder": null });
        assert_eq!(line(&row, &["id", "title", "folder"]), "1\ta b c \t");
    }
}
