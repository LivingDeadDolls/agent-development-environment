//! 引数を、頼むことの名前と JSON の引数にする。

use std::path::Path;

use app_core::{COMMANDS, phrases};
use kernel::Message;
use serde_json::{Map, Value, json};

/// 番号で渡す引数。ほかは、数字だけでも文字のまま渡す（「123」と打ち込むときなど）。
const NUMBERS: &[&str] = &[
    "parent", "place", "lines", "percent", "turns", "seconds", "ask", "port", "pid", "at", "waiting", "note", "since",
    "quiet", "number", "subagent", "down", "count", "download",
];
/// 上のものと同じ名前でも、文字のまま渡すもの（場所と、コメント）。
const TEXTS: &[(&str, &str)] = &[("chat.attach", "at"), ("chat.attach", "note")];
/// 番号か、それを指す文字（名前、`branch:…`、`path:…`）で渡す引数。文字のものは、アプリが番号にする。
const NAMED: &[&str] = &["project", "task"];
/// JSON で渡す引数。
const JSON: &[&str] = &["data"];
/// 名前を付けて渡す引数。
const OPTIONS: &[&str] = &[
    "project", "task", "tab", "side", "lines", "folder", "branch", "parent", "for", "detail", "kind", "data", "agent",
    "text", "turns", "seconds", "ask", "at", "place", "to", "base", "checkout", "prompt", "name", "with", "only",
    "path", "commit", "note", "since", "quiet", "subagent", "in", "gone", "url", "file", "count", "beside", "profile",
    "download",
];
/// 今いるタブ・タスク・プロジェクトを指す語。
const CURRENT: &str = "current";
/// 値を取らない引数。
const FLAGS: &[&str] = &[
    "enter", "force", "worktree", "wait", "keep", "inside", "now", "plain", "stash", "scratch", "run", "staged",
    "chat", "fresh", "idle", "files", "later", "html", "double", "right", "add", "full", "mobile", "all",
];
/// 書かなければ、今いるタブになるもの。打ち込む先や閉じるものは、書き忘れると困るので入れない。
const THIS_TAB: &[&str] = &["tab.split", "tab.read", "chat.secret"];
/// 書かなければ、今いるフォルダになるもの。
const THIS_FOLDER: &[&str] = &["project.add", "project.open", "project.clone", "project.new", "project.find"];
/// 書かなければ、今いるタスクになるもの。
const THIS_TASK: &[&str] = &[
    "tab.open",
    "tab.equalize",
    "task.state",
    "task.note",
    "chat.open",
    "chat.attach",
    "file.open",
    "diff.open",
    "note.list",
    "note.add",
    "note.edit",
    "note.remove",
    "note.send",
    "quick.run",
    "browser.open",
    "browser.servers",
];

/// パスを、呼んだフォルダから見たものとして受け取るもの。
const IN_FOLDER: &[&str] = &["diff.open", "note.add"];

/// 呼んだ所。`tab` は今いるタブの名前（`<タスク>.<ペイン>`）、`task` は今いるタスクの番号。
#[derive(Clone, Copy)]
pub struct Here<'a> {
    pub folder: &'a Path,
    pub tab: Option<&'a str>,
    pub task: Option<&'a str>,
}

#[derive(Debug, PartialEq)]
pub struct Request {
    pub id: String,
    pub args: Map<String, Value>,
    /// 結果を JSON のまま出す
    pub json: bool,
}

/// 書き方が違えば None。今いる所が分からなければ、その理由。
pub fn parse(words: &[String], here: Here) -> Option<Result<Request, Message>> {
    let Here { folder: here, tab, task } = here;
    let task = task.and_then(|task| task.parse::<i64>().ok());
    // アプリの外のターミナルなら、今いるフォルダで作業しているもの
    let around = || json!(format!("path:{}", here.display()));
    let this_task = || task.map_or_else(around, |task| json!(task));
    let [first, second, rest @ ..] = words else { return None };
    if first == "run" {
        let args = match rest {
            [] => Map::new(),
            [args] => serde_json::from_str(args).ok()?,
            _ => return None,
        };
        return Some(Ok(Request { id: second.clone(), args, json: true }));
    }
    let id = format!("{first}.{second}");
    if !COMMANDS.iter().any(|c| c.id.split('.').next() == Some(first)) {
        // プラグインのコマンド。引数は、そのままスクリプトに渡る
        let mut args = Map::from_iter([("args".into(), json!(rest)), ("folder".into(), json!(here))]);
        args.extend(tab.map(|tab| ("tab".into(), json!(tab))));
        args.extend(task.map(|task| ("task".into(), json!(task))));
        return Some(Ok(Request { id, args, json: false }));
    }
    let words = COMMANDS.iter().find(|c| c.id == id)?.words;
    let (mut args, mut json) = (Map::new(), false);
    let mut files = vec![];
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
            // 会話に添えるものは、いくつでも書ける
            Some("file") if first == "chat" => {
                let file = here.join(rest.next()?);
                files.push(json!(file.canonicalize().unwrap_or(file)));
                continue;
            }
            // -- の次は、「-」で始まっても、名前の無い引数
            Some("") => (*names.next()?, rest.next()?),
            Some(name) if OPTIONS.contains(&name) || words.contains(&name) => (name, rest.next()?),
            Some(_) => return None,
            None => (*names.next()?, word),
        };
        // いくつでも
        if name == "only" {
            args.entry(name).or_insert_with(|| json!([])).as_array_mut()?.push(json!(text));
            continue;
        }
        // 「項目=値」を、いくつでも
        if name == "with" {
            let (key, value) = text.split_once('=')?;
            args.entry(name).or_insert_with(|| json!({}))[key] = json!(value);
            continue;
        }
        let value = match name {
            _ if TEXTS.contains(&(&id, name)) => json!(text),
            "tab" | "to" if text == CURRENT => match tab {
                Some(tab) => json!(tab),
                None => return Some(Err(phrases::cli_no_tab())),
            },
            "task" if text == CURRENT => this_task(),
            "project" if text == CURRENT => around(),
            _ if NAMED.contains(&name) => match (text.parse::<i64>(), text.strip_prefix("path:")) {
                (Ok(number), _) => json!(number),
                // アプリの作業フォルダは違うので、こちらで絶対パスにする
                (_, Some(folder)) => {
                    // 語の途中の ~ は、シェルが開かない
                    let home = folder.strip_prefix("~/").and_then(|rest| Some(std::env::home_dir()?.join(rest)));
                    json!(format!("path:{}", home.unwrap_or_else(|| here.join(folder)).display()))
                }
                _ => json!(text),
            },
            _ if NUMBERS.contains(&name) => json!(text.parse::<i64>().ok()?),
            _ if JSON.contains(&name) => serde_json::from_str(text).ok()?,
            _ => json!(text),
        };
        args.insert(name.into(), value);
    }
    if !files.is_empty() {
        args.insert("files".into(), files.into());
    }
    let folder = args.get("folder").and_then(Value::as_str).map(|folder| here.join(folder));
    let of_project = id == "task.add" || first == "env";
    if folder.is_some()
        || THIS_FOLDER.contains(&id.as_str())
        || (of_project && !args.contains_key("project"))
        || IN_FOLDER.contains(&id.as_str())
    {
        // アプリの作業フォルダは違うので、こちらで絶対パスにする
        let folder = folder.unwrap_or_else(|| here.into());
        args.insert("folder".into(), json!(folder.canonicalize().unwrap_or(folder)));
    }
    if id == "task.add" {
        // 中のターミナルから足したものは、そのタスクの下に入る
        args.extend(task.map(|task| ("from".into(), json!(task))));
    }
    // 行番号が付いていることがあるので、リンクはたどらない
    for name in ["file", "path"] {
        if let Some(path) = args.get(name).and_then(Value::as_str).map(|path| here.join(path)) {
            args.insert(name.into(), json!(path));
        }
    }
    // 空は、元に戻す指定
    if let Some(image) = args.get("image").and_then(Value::as_str).filter(|image| !image.is_empty()) {
        let image = here.join(image);
        args.insert("image".into(), json!(image.canonicalize().unwrap_or(image)));
    }
    // 相手の会話を決めてあれば、今いるタブもタスクも要らない
    if THIS_TAB.contains(&id.as_str()) && !args.contains_key("tab") && !args.contains_key("to") {
        let Some(tab) = tab else { return Some(Err(phrases::cli_no_tab())) };
        args.insert("tab".into(), json!(tab));
    }
    if THIS_TASK.contains(&id.as_str()) && !args.contains_key("task") && !args.contains_key("to") {
        args.insert("task".into(), this_task());
    }
    // 始めたエージェントを前に出すかを、呼んだ所で決める
    if ["note.send", "browser.give"].contains(&id.as_str()) {
        args.extend(tab.map(|tab| ("from".into(), json!(tab))));
    }
    // エージェントへの指示は、呼んだ所の続きとして始まる（プラグインのコマンドを、直に呼んだときと同じ）
    if id == "quick.run" && !args.contains_key("tab") {
        args.extend(tab.map(|tab| ("tab".into(), json!(tab))));
    }
    // タスクの中でなければ、全体のものだけの一覧
    if id == "quick.list" && !args.contains_key("task") {
        args.extend(task.map(|task| ("task".into(), json!(task))));
    }
    if !words.iter().all(|name| args.contains_key(*name)) {
        return None;
    }
    // 一緒に始めるものが、呼んだ所に合わせられるように（使うアカウントなど）
    if id == "task.add" && args.contains_key("agent") && !args.contains_key("tab") {
        args.extend(tab.map(|tab| ("tab".into(), json!(tab))));
    }
    // 押したときに移る所を書かなければ、今いるタブ。もう閉じていたときのために、タスクも渡す
    if id == "notice.show" && !args.contains_key("tab") && !args.contains_key("task") {
        if tab.is_none() && task.is_none() {
            return Some(Err(phrases::cli_no_task()));
        }
        args.extend(tab.map(|tab| ("tab".into(), json!(tab))));
        args.extend(task.map(|task| ("task".into(), json!(task))));
    }
    Some(Ok(Request { id, args, json }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(line: &str) -> Option<(String, Value)> {
        let words: Vec<_> = line.split(' ').map(|w| w.replace('_', " ")).collect();
        super::parse(&words, Here { folder: Path::new("/w/web"), tab: Some("3.7"), task: Some("3") })
            .and_then(Result::ok)
            .map(|r| (r.id, Value::Object(r.args)))
    }

    #[test]
    fn words_become_a_request_and_its_arguments() {
        let ok = |line: &str, id: &str, args: Value| assert_eq!(parse(line), Some((id.into(), args)), "{line}");
        ok("task list", "task.list", json!({}));
        ok("project add", "project.add", json!({ "folder": "/w/web" }));
        ok("project add ../api", "project.add", json!({ "folder": "/w/web/../api" }));
        ok("project open", "project.open", json!({ "folder": "/w/web" }));
        ok("project rename 2 12", "project.rename", json!({ "project": 2, "name": "12" }));
        ok("project icon 2 a/logo.png", "project.icon", json!({ "project": 2, "image": "/w/web/a/logo.png" }));
        ok("project icon 2 /logo.png", "project.icon", json!({ "project": 2, "image": "/logo.png" }));
        ok("project icon 2 ", "project.icon", json!({ "project": 2, "image": "" }));
        ok("task add fix_login", "task.add", json!({ "title": "fix login", "folder": "/w/web", "from": 3 }));
        ok("task add 123 --project 2", "task.add", json!({ "title": "123", "project": 2, "from": 3 }));
        let elsewhere = json!({ "title": "a", "folder": "/w/web/../api", "parent": 0, "from": 3 });
        ok("task add a --folder ../api --parent 0", "task.add", elsewhere);
        ok("task move 5 2", "task.move", json!({ "task": 5, "place": 2 }));
        ok("task snooze 5 --for 2h", "task.snooze", json!({ "task": 5, "for": "2h" }));
        ok("task state in-review", "task.state", json!({ "task": 3, "state": "in-review" }));
        ok("task note now_testing --task 4", "task.note", json!({ "task": 4, "text": "now testing" }));
        ok("task remove 5 --force", "task.remove", json!({ "task": 5, "force": true }));
        ok("task remove 5 --keep", "task.remove", json!({ "task": 5, "keep": true }));
        let named = json!({ "title": "a", "project": 2, "worktree": true, "branch": "fix/12", "from": 3 });
        ok("task add a --project 2 --worktree --branch fix/12", "task.add", named);
        let mut given = json!({
            "title": "", "project": 2, "base": "origin/dev", "agent": "x", "prompt": "go now", "tab": "3.7", "from": 3,
        });
        ok("task add  --project 2 --base origin/dev --agent x --prompt go_now", "task.add", given.clone());
        given["tab"] = json!("4.1");
        ok("task add  --project 2 --base origin/dev --agent x --prompt go_now --tab 4.1", "task.add", given);
        ok(
            "task add a --checkout dev --project 2",
            "task.add",
            json!({ "title": "a", "project": 2, "checkout": "dev", "from": 3 }),
        );
        let with = json!({ "title": "a", "project": 2, "agent": "x", "with": { "model": "big one", "args": "--a=b" }, "tab": "3.7", "from": 3 });
        ok("task add a --project 2 --agent x --with model=big_one --with args=--a=b", "task.add", with);
        let two = json!({ "title": "a", "project": 2, "worktree": true, "only": ["api", "web"], "from": 3 });
        ok("task add a --project 2 --worktree --only api --only web", "task.add", two);
        ok("env set A b_c --run", "env.set", json!({ "name": "A", "value": "b c", "run": true, "folder": "/w/web" }));
        ok("env import .env --project 2", "env.import", json!({ "file": "/w/web/.env", "project": 2 }));
        ok("task worktree 5 --base dev", "task.worktree", json!({ "task": 5, "base": "dev" }));
        ok("project branches 2", "project.branches", json!({ "project": 2 }));
        let cloned = json!({ "url": "git@x.y:a/b", "folder": "/w/web/..", "name": "c" });
        ok("project clone git@x.y:a/b --folder .. --name c", "project.clone", cloned);
        let made = json!({ "name": "new one", "folder": "/w/web", "plain": true });
        ok("project new new_one --plain", "project.new", made);
        ok("project find", "project.find", json!({ "folder": "/w/web" }));
        let named =
            json!({ "title": "a", "project": 2, "worktree": true, "branch": "fix/12", "wait": true, "from": 3 });
        ok("task add a --project 2 --worktree --branch fix/12 --wait", "task.add", named);
        ok("tab move 3.7 1", "tab.move", json!({ "tab": "3.7", "place": 1 }));
        let files = json!({ "chat": "2", "text": "見て", "files": ["/w/web/a.png", "/b c"] });
        ok("chat send 2 見て --file a.png --file /b_c", "chat.send", files);
        ok("browser shot 3.7 --file a.png", "browser.shot", json!({ "tab": "3.7", "file": "/w/web/a.png" }));
        let attached = json!({ "task": 3, "text": "x", "at": "a.rs:3", "note": "4" });
        ok("chat attach x --at a.rs:3 --note 4", "chat.attach", attached);
        ok("chat attach x --to 12", "chat.attach", json!({ "text": "x", "to": "12" }));
        ok("chat secret KEY", "chat.secret", json!({ "name": "KEY", "tab": "3.7" }));
        ok("chat secret KEY --to 12", "chat.secret", json!({ "name": "KEY", "to": "12" }));
        ok("chat fork 12 --at 3", "chat.fork", json!({ "chat": "12", "at": 3 }));
        ok("tab move 3.7 1 --inside", "tab.move", json!({ "tab": "3.7", "place": 1, "inside": true }));
        let resized = json!({ "tab": "3.7", "percent": 60, "side": "left" });
        ok("tab resize 3.7 60 --side left", "tab.resize", resized);
        ok("config set terminal.padding 14", "config.set", json!({ "key": "terminal.padding", "value": "14" }));
        ok("tab open", "tab.open", json!({ "task": 3 }));
        ok("tab open --task 4", "tab.open", json!({ "task": 4 }));
        ok("tab split --side down", "tab.split", json!({ "tab": "3.7", "side": "down" }));
        let page = json!({ "task": 3, "kind": "x.main", "data": { "a": 1 } });
        ok("tab open --kind x.main --data {\"a\":1}", "tab.open", page);
        ok("file open src/a.rs:12", "file.open", json!({ "task": 3, "path": "/w/web/src/a.rs:12" }));
        ok("tab read 3.8 --lines 50", "tab.read", json!({ "tab": "3.8", "lines": 50 }));
        ok("tab read current --since 9", "tab.read", json!({ "tab": "3.7", "since": 9 }));
        let wait = json!({ "tab": "3.8", "text": "ready in", "since": 9, "quiet": 3, "seconds": 60 });
        ok("tab wait 3.8 --text ready_in --since 9 --quiet 3 --seconds 60", "tab.wait", wait);
        // 番号のほかの指し方
        ok("task open fix_login", "task.open", json!({ "task": "fix login" }));
        ok("task open branch:fix/12", "task.open", json!({ "task": "branch:fix/12" }));
        ok("task rename current 12", "task.rename", json!({ "task": 3, "title": "12" }));
        ok("tab open --task path:../api", "tab.open", json!({ "task": "path:/w/web/../api" }));
        let home = format!("path:{}/api", std::env::home_dir().unwrap().display());
        ok("tab open --task path:~/api", "tab.open", json!({ "task": home }));
        ok("project rename current a", "project.rename", json!({ "project": "path:/w/web", "name": "a" }));
        ok("config list --project api", "config.list", json!({ "project": "api" }));
        ok("tab send 3.8 npm_test --enter", "tab.send", json!({ "tab": "3.8", "text": "npm test", "enter": true }));
        ok("tab send 3.8 -- --enter", "tab.send", json!({ "tab": "3.8", "text": "--enter" }));
        ok("tab send 3.8 12", "tab.send", json!({ "tab": "3.8", "text": "12" }));
        ok("chat open --agent x --text a_b", "chat.open", json!({ "task": 3, "agent": "x", "text": "a b" }));
        ok("chat send 12 3", "chat.send", json!({ "chat": "12", "text": "3" }));
        ok("chat wait 3.7 --seconds 5", "chat.wait", json!({ "chat": "3.7", "seconds": 5 }));
        let quick = json!({ "name": "a b", "run": "npm test", "to": "insert", "project": 2 });
        ok("quick set a_b npm_test --to insert --project 2", "quick.set", quick);
        ok("quick set a -- -x", "quick.set", json!({ "name": "a", "run": "-x" }));
        ok("quick run a_b", "quick.run", json!({ "name": "a b", "task": 3, "tab": "3.7" }));
        ok("quick list", "quick.list", json!({ "task": 3 }));
        ok("note send --agent x", "note.send", json!({ "task": 3, "agent": "x", "from": "3.7" }));
        ok("notice show a_b", "notice.show", json!({ "title": "a b", "tab": "3.7", "task": 3 }));
        ok("notice show a --detail b --task 4", "notice.show", json!({ "title": "a", "detail": "b", "task": 4 }));
        ok("notice show a --tab 4.1", "notice.show", json!({ "title": "a", "tab": "4.1" }));
        let called = json!({ "args": ["--json", "a b"], "folder": "/w/web", "tab": "3.7", "task": 3 });
        ok("claude start --json a_b", "claude.start", called);
        ok("config reset terminal.font --project 2", "config.reset", json!({ "key": "terminal.font", "project": 2 }));
        ok(
            "browser type 3.8 e3 a_b --enter",
            "browser.type",
            json!({ "tab": "3.8", "target": "e3", "text": "a b", "enter": true }),
        );
        ok("browser scroll 3.8 -300", "browser.scroll", json!({ "tab": "3.8", "down": -300 }));
        ok("browser wait 3.8 --in #a --seconds 5", "browser.wait", json!({ "tab": "3.8", "in": "#a", "seconds": 5 }));
        ok(
            "browser upload 3.8 #a a.csv",
            "browser.upload",
            json!({ "tab": "3.8", "target": "#a", "file": "/w/web/a.csv" }),
        );
        ok("run a.b {\"x\":1}", "a.b", json!({ "x": 1 }));
        for wrong in [
            "task add",
            "tab close",
            "config set x",
            "tab read 3.8 --line 5",
            "tab",
            "tab fly",
            "tab send 3.8",
            "tab focus",
            "tab read 1 2",
            "tab read --lines x",
            "notice show",
            "tab open --kind x.main --data {",
            "task add a --agent x --with model",
            "run a.b no",
        ] {
            assert_eq!(parse(wrong), None, "{wrong}");
        }
        let outside = Here { folder: Path::new("/w"), tab: None, task: None };
        // アプリの外のターミナルでは、足りないものを知らせる
        assert_eq!(super::parse(&["tab".into(), "read".into()], outside), Some(Err(phrases::cli_no_tab())));
        assert_eq!(
            super::parse(&["tab", "read", CURRENT].map(str::to_owned), outside),
            Some(Err(phrases::cli_no_tab()))
        );
        // タスクは、今いるフォルダから分かることがある
        let opened = super::parse(&["tab".into(), "open".into()], outside).unwrap().unwrap();
        assert_eq!(Value::Object(opened.args), json!({ "task": "path:/w" }));
        let quicks = super::parse(&["quick".into(), "list".into()], outside).unwrap().unwrap();
        assert_eq!(quicks.args.len(), 0, "どこからでも、全体のものは見られる");
        let notice = ["notice", "show", "a"].map(str::to_owned);
        assert_eq!(super::parse(&notice, outside), Some(Err(phrases::cli_no_task())));
        let in_task = super::parse(&notice, Here { task: Some("3"), ..outside }).unwrap().unwrap();
        assert_eq!(Value::Object(in_task.args), json!({ "title": "a", "task": 3 }), "タスクの出来事のスクリプト");
        let plugin = super::parse(&["x".into(), "go".into()], outside).unwrap().unwrap();
        assert_eq!(Value::Object(plugin.args), json!({ "args": [], "folder": "/w" }));
    }
}
