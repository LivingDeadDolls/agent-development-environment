//! ターミナルから、動いているアプリに頼む。

mod args;

use std::{io::Write, path::Path};

use app_core::{COMMANDS, ask_app, phrases};
use kernel::{Arg, Message};
use message::Messages;
use serde_json::Value;

const REFUSED: i32 = 1;
const MISUSED: i32 = 2;
const NOT_RUNNING: i32 = 3;

/// 終了コードを返す。
pub fn run(words: &[String]) -> i32 {
    let messages = Messages::new(&app_core::message_layers());
    let say = |message: Message| messages.format(&message);
    let tab = std::env::var(app_core::TAB).ok();
    let here = std::env::current_dir().unwrap_or_default();
    let Some(request) = args::parse(words, &here, tab.as_deref()) else {
        let usage = say(phrases::cli_usage(Arg::Text(app_core::command_name())));
        if words.first().is_none_or(|word| ["help", "--help", "-h"].contains(&word.as_str())) {
            print(&usage);
            return 0;
        }
        eprintln!("{usage}");
        return MISUSED;
    };
    let socket = std::env::var_os(app_core::SOCKET).unwrap_or_default();
    match ask_app(Path::new(&socket), &request.id, Value::Object(request.args)) {
        Some(Ok(value)) => {
            show(&request.id, &value, request.json);
            0
        }
        Some(Err(e)) => {
            eprintln!("{}", say(e));
            REFUSED
        }
        None => {
            eprintln!("{}", say(phrases::cli_not_running()));
            NOT_RUNNING
        }
    }
}

fn show(id: &str, value: &Value, json: bool) {
    let columns = COMMANDS.iter().find(|c| c.id == id).map_or(&[][..], |c| c.columns);
    match value {
        _ if json => print(&value.to_string()),
        Value::Null => {}
        Value::Array(rows) => rows.iter().for_each(|row| print(&line(row, columns))),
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

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn one_item_is_one_line_whatever_its_name_is() {
        let row = json!({ "title": "a\tb\nc\u{1b}", "id": 1, "folder": null });
        assert_eq!(line(&row, &["id", "title", "folder"]), "1\ta b c \t");
    }
}
