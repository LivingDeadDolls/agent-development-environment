//! 引数を、頼むことの名前と JSON の引数にする。

use app_core::COMMANDS;
use serde_json::{Map, Value, json};

/// 番号で渡す引数。ほかは、数字だけでも文字のまま渡す（「123」と打ち込むときなど）。
const NUMBERS: &[&str] = &["task", "lines"];
/// 値を取らない引数。
const FLAGS: &[&str] = &["enter"];
/// 書かなければ、今いるタブになるもの。打ち込む先と前に出すものは、書き忘れると困るので入れない。
const HERE: &[&str] = &["tab.split", "tab.read"];

#[derive(Debug, PartialEq)]
pub struct Request {
    pub id: String,
    pub args: Map<String, Value>,
    /// 結果を JSON のまま出す
    pub json: bool,
}

/// `tab` は、今いるタブの名前（`<タスク>.<ペイン>`）。書き方が違えば None。
pub fn parse(words: &[String], tab: Option<&str>) -> Option<Request> {
    let [first, second, rest @ ..] = words else { return None };
    if first == "run" {
        let args = match rest {
            [] => Map::new(),
            [args] => serde_json::from_str(args).ok()?,
            _ => return None,
        };
        return Some(Request { id: second.clone(), args, json: true });
    }
    let id = format!("{first}.{second}");
    let words = COMMANDS.iter().find(|c| c.id == id)?.words;
    let (mut args, mut json) = (Map::new(), false);
    let (mut names, mut rest) = (words.iter(), rest.iter());
    while let Some(word) = rest.next() {
        let (name, text) = match word.strip_prefix("--") {
            Some("json") => {
                json = true;
                continue;
            }
            Some(flag) if FLAGS.contains(&flag) => {
                args.insert(flag.into(), true.into());
                continue;
            }
            // -- の次は、「-」で始まっても、名前の無い引数
            Some("") => (*names.next()?, rest.next()?),
            Some(name) => (name, rest.next()?),
            None => (*names.next()?, word),
        };
        let value = if NUMBERS.contains(&name) { json!(text.parse::<i64>().ok()?) } else { json!(text) };
        args.insert(name.into(), value);
    }
    if HERE.contains(&id.as_str()) && !args.contains_key("tab") {
        args.insert("tab".into(), json!(tab?));
    }
    if id == "tab.open" && !args.contains_key("task") {
        args.insert("task".into(), json!(tab?.split_once('.')?.0.parse::<i64>().ok()?));
    }
    words.iter().all(|name| args.contains_key(*name)).then_some(Request { id, args, json })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(line: &str) -> Option<(String, Value)> {
        let words: Vec<_> = line.split(' ').map(|w| w.replace('_', " ")).collect();
        super::parse(&words, Some("3.7")).map(|r| (r.id, Value::Object(r.args)))
    }

    #[test]
    fn words_become_a_request_and_its_arguments() {
        let ok = |line: &str, id: &str, args: Value| assert_eq!(parse(line), Some((id.into(), args)), "{line}");
        ok("task list", "task.list", json!({}));
        ok("tab open", "tab.open", json!({ "task": 3 }));
        ok("tab open --task 4", "tab.open", json!({ "task": 4 }));
        ok("tab split --side down", "tab.split", json!({ "tab": "3.7", "side": "down" }));
        ok("tab read 3.8 --lines 50", "tab.read", json!({ "tab": "3.8", "lines": 50 }));
        ok("tab send 3.8 npm_test --enter", "tab.send", json!({ "tab": "3.8", "text": "npm test", "enter": true }));
        ok("tab send 3.8 -- --enter", "tab.send", json!({ "tab": "3.8", "text": "--enter" }));
        ok("tab send 3.8 12", "tab.send", json!({ "tab": "3.8", "text": "12" }));
        ok("run a.b {\"x\":1}", "a.b", json!({ "x": 1 }));
        for wrong in ["tab", "tab fly", "tab send 3.8", "tab focus", "tab read 1 2", "tab read --lines x", "run a.b no"]
        {
            assert_eq!(parse(wrong), None, "{wrong}");
        }
        assert_eq!(super::parse(&["tab".into(), "read".into()], None), None, "アプリの外のターミナル");
    }
}
