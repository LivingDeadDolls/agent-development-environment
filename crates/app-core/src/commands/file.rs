//! 作業フォルダのファイルを、画面に出す。中身の読み書きは、外のものは自分でできるので、ここには置かない。

use kernel::{Message, TaskId};
use serde::Deserialize;
use serde_json::Value;
use terminal::TerminalId;

use super::{Ask, Change, name};
use crate::{Core, documents::Place};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Open {
    task: TaskId,
    /// 絶対パスか、作業フォルダから見たパス。`a.rs:12:3` のように、行と桁を付けてもよい
    path: String,
}

impl Core {
    pub(super) fn file_command(&self, action: &str, ask: Ask) -> Result<Value, Message> {
        match action {
            "open" => {
                let Open { task, path } = ask.read()?;
                let show = |path: &str, place| self.show_file(task, path, place, false, false);
                // 名前に「:」の入ったファイルもあるので、まず、そのままで探す
                let shown = show(&path, Place::default()).or_else(|e| {
                    let (path, place) = placed(&path);
                    if place == Place::default() { Err(e) } else { show(path, place) }
                });
                let (pane, _) = shown?;
                self.tell(Change::Layout { task });
                Ok(name(TerminalId { task, number: pane }).into())
            }
            _ => ask.unknown(),
        }
    }
}

/// `a.rs:12:3` を、パスと、行・桁に分ける。
fn placed(text: &str) -> (&str, Place) {
    let number = |text: &str| text.rsplit_once(':').and_then(|(rest, n)| Some((rest.len(), n.parse().ok()?)));
    let Some((end, last)) = number(text) else { return (text, Place::default()) };
    match number(&text[..end]) {
        Some((end, line)) => (&text[..end], Place { line, column: last }),
        None => (&text[..end], Place { line: last, column: 0 }),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_line_can_be_written_after_the_name() {
        let place = |line, column| Place { line, column };
        assert_eq!(placed("a.rs:12"), ("a.rs", place(12, 0)));
        assert_eq!(placed("/w/a.rs:12:3"), ("/w/a.rs", place(12, 3)));
        assert_eq!(placed("a:b"), ("a:b", place(0, 0)));
        assert_eq!(placed("a:b:4"), ("a:b", place(4, 0)));
    }

    #[test]
    fn a_file_is_opened_behind_the_tab_in_use() {
        let data = tempfile::tempdir().unwrap();
        let work = data.path().join("work");
        std::fs::create_dir(&work).unwrap();
        std::fs::write(work.join("a:1"), "").unwrap();
        std::fs::write(work.join("b"), "").unwrap();
        let core = Core::open(data.path(), "/no/such/program".into(), "".into());
        let project = core.add_project(work.to_str().unwrap()).unwrap();
        let task = core.add_task(project.id, "a", None).unwrap().task.id;
        for path in ["a:1", "b:7:2"] {
            core.run("file.open", json!({ "task": task, "path": path })).unwrap();
        }
        let tabs = core.run("tab.list", json!({ "task": task })).unwrap();
        let shown: Vec<_> = tabs.as_array().unwrap().iter().map(|t| (&t["data"]["path"], &t["data"]["line"])).collect();
        assert_eq!(shown[1..], [(&json!("b"), &json!(7)), (&json!("a:1"), &json!(0))]);
        assert_eq!(tabs[0]["front"], true);
        let missing = core.run("file.open", json!({ "task": task, "path": "none:3" })).unwrap_err();
        assert_eq!(missing.key, "error-file-missing");
    }
}
