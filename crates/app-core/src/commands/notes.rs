//! 差分のタブと、行に付けたメモ。

use std::path::Path;

use changes::{NewNote, Note, Point, ReviewAct, Scope, quoted};
use kernel::{Arg, Message, TaskId};
use serde::Deserialize;
use serde_json::{Value, json};
use terminal::TerminalId;

use super::{Ask, Change, DONE, OfTask, name};
use crate::{
    Core,
    errors::change_error,
    phrases,
    reviews::{Recipient, shown},
};

/// 何も選ばなければ、コミットしていない変更。
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Open {
    task: TaskId,
    /// 見せるファイル。`folder` から見たパスか、絶対パス
    path: Option<String>,
    /// 無ければ、リポジトリの一番上
    folder: Option<String>,
    #[serde(default)]
    staged: bool,
    /// このブランチと分かれてからの全部。空なら、起点のブランチ
    branch: Option<String>,
    commit: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Add {
    task: TaskId,
    /// `Open` と同じ
    path: String,
    folder: Option<String>,
    /// 今のファイルの行。「5」か「5-7」
    range: String,
    text: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Edit {
    task: TaskId,
    note: u32,
    text: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OfNote {
    task: TaskId,
    note: u32,
}

/// `tab` か `agent` のどちらか。
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Send {
    task: TaskId,
    /// 動いているエージェントのタブ
    tab: Option<String>,
    /// 新しく始めるエージェントの、プラグイン
    agent: Option<String>,
    /// ターミナルではなく、会話で始める
    #[serde(default)]
    chat: bool,
    /// 無ければ、まだ渡していないものの全部
    note: Option<u32>,
}

impl Core {
    pub(super) fn diff_command(&self, action: &str, ask: Ask) -> Result<Value, Message> {
        if action != "open" {
            return ask.unknown();
        }
        let id = ask.id;
        let Open { task, path, folder, staged, branch, commit } = ask.read()?;
        let scope = match (staged, branch, commit) {
            (false, None, None) => Scope::Uncommitted,
            (true, None, None) => Scope::Staged,
            (false, Some(base), None) => Scope::Branch { base: Some(base).filter(|base| !base.is_empty()) },
            // HEAD などの、指すものが変わる名前は、今のコミットにする
            (false, None, Some(commit)) => {
                Scope::Commit { id: self.repository(task)?.commit(&commit).map_err(change_error)? }
            }
            _ => return Err(phrases::error_command_arguments(Arg::Text(id.into()))),
        };
        let path = path.map(|path| self.inner_path(task, folder.as_deref(), &path)).transpose()?;
        let number = self.show_changes(task, scope, path.as_deref(), false)?;
        Ok(name(TerminalId { task, number }).into())
    }

    pub(super) fn note_command(&self, action: &str, ask: Ask) -> Result<Value, Message> {
        match action {
            "list" => {
                let OfTask { task } = ask.read()?;
                let places = self.note_places(task, &Point::Index, &Point::Work)?;
                let one = |note: Note| {
                    let (from, to) = places.get(&note.id).copied().unwrap_or((note.from, note.to));
                    json!({ "note": note.id, "path": note.path, "range": shown(from, to), "old": note.old, "sent": note.sent.is_some(), "text": note.text, "quote": note.quote })
                };
                Ok(self.review(task)?.notes.into_iter().map(one).collect())
            }
            "add" => {
                let id = ask.id;
                let Add { task, path, folder, range, text } = ask.read()?;
                let (from, to) = range.split_once('-').unwrap_or((&range, &range));
                let lines = from.parse().ok().zip(to.parse().ok());
                let (from, to) = lines.ok_or_else(|| phrases::error_command_arguments(Arg::Text(id.into())))?;
                let path = self.inner_path(task, folder.as_deref(), &path)?;
                let whole = self.change_text(task, &Point::Work, &path)?.unwrap_or_default();
                let missing = || phrases::error_note_line(Arg::Text(path.clone()), Arg::Text(range.clone()));
                let quote = quoted(&whole, from, to).ok_or_else(missing)?;
                let note = NewNote { path, old: false, from, to, quote, text };
                self.review_changed(task, ReviewAct::Note(note)).map(|note| json!(note))
            }
            "edit" => {
                let Edit { task, note, text } = ask.read()?;
                self.known_note(task, note)?;
                self.review_changed(task, ReviewAct::Edit { note, text }).and(DONE)
            }
            "remove" => {
                let OfNote { task, note } = ask.read()?;
                self.known_note(task, note)?;
                self.review_changed(task, ReviewAct::Remove { notes: Some(vec![note]) }).and(DONE)
            }
            "send" => {
                let Send { task, tab, agent, chat, note } = ask.read()?;
                let to = match (&tab, &agent) {
                    (Some(tab), None) if !chat => Recipient::Tab(tab),
                    (None, Some(agent)) if chat => Recipient::Chat(agent),
                    (None, Some(agent)) => Recipient::New(agent),
                    _ => return Err(phrases::error_note_recipient()),
                };
                if let Some(note) = note {
                    self.known_note(task, note)?;
                }
                self.send_notes(task, to, note.as_ref().map(std::slice::from_ref))?;
                self.tell(Change::Review { task });
                DONE
            }
            _ => ask.unknown(),
        }
    }

    fn review_changed(&self, task: TaskId, act: ReviewAct) -> Result<Option<u32>, Message> {
        let done = self.change_review(task, act)?;
        self.tell(Change::Review { task });
        Ok(done)
    }

    fn known_note(&self, task: TaskId, note: u32) -> Result<(), Message> {
        let known = self.review(task)?.notes.iter().any(|one| one.id == note);
        known.then_some(()).ok_or_else(|| phrases::error_note_unknown(Arg::Number(note.into())))
    }

    /// リポジトリの一番上から見たパス。
    fn inner_path(&self, task: TaskId, folder: Option<&str>, path: &str) -> Result<String, Message> {
        let inner = self.repository(task)?.inner(folder.map(Path::new), path);
        inner.ok_or_else(|| phrases::error_change_outside(Arg::Text(path.into())))
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, process::Command};

    use super::*;

    #[test]
    fn a_note_is_put_on_a_line_and_the_difference_is_opened_behind() {
        let data = tempfile::tempdir().unwrap();
        let web = data.path().canonicalize().unwrap().join("web");
        fs::create_dir_all(web.join("src")).unwrap();
        let core = Core::open(data.path(), "/no/such/program".into(), "".into());
        let project = core.add_project(web.to_str().unwrap()).unwrap();
        let task = core.add_task(project.id, "a", None).unwrap().task.id;
        let run = |id: &str, mut args: Value| {
            args["task"] = json!(task);
            core.run(id, args).map_err(|e| e.key)
        };
        let opened = run("diff.open", json!({})).unwrap();
        assert_eq!(run("tab.list", json!({})).unwrap()[1]["tab"], opened, "git で管理していなくても、開ける");
        let git = |args: &[&str]| {
            let who = ["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false"];
            assert!(Command::new("git").arg("-C").arg(&web).args(who).args(args).status().unwrap().success());
        };
        git(&["init", "-q", "-b", "main"]);
        git(&["commit", "-q", "--allow-empty", "-m", "first"]);
        fs::write(web.join("src/a.rs"), "one\ntwo\n").unwrap();
        let inside = web.join("src");
        let add = |path: &str, range: &str| {
            run("note.add", json!({ "folder": inside, "path": path, "range": range, "text": "x" }))
        };
        assert_eq!([add("a.rs", "2"), add("../src/a.rs", "1-2")], [Ok(json!(1)), Ok(json!(2))]);
        assert_eq!(add("a.rs", "3"), Err("error-note-line".into()));
        assert_eq!(add("a.rs", "x"), Err("error-command-arguments".into()));
        assert_eq!(add("../../b", "1"), Err("error-change-outside".into()));
        run("note.edit", json!({ "note": 1, "text": "y" })).unwrap();
        run("note.remove", json!({ "note": 2 })).unwrap();
        assert_eq!(run("note.remove", json!({ "note": 2 })), Err("error-note-unknown".into()));
        fs::write(web.join("src/a.rs"), "zero\none\ntwo\n").unwrap();
        let one = json!({ "note": 1, "path": "src/a.rs", "range": "3", "old": false, "sent": false, "text": "y", "quote": "two" });
        assert_eq!(run("note.list", json!({})), Ok(json!([one])), "行に付いていく");
        assert_eq!(run("note.send", json!({})), Err("error-note-recipient".into()));

        let shown = |args: Value| {
            let opened = run("diff.open", args).unwrap();
            let tabs = run("tab.list", json!({})).unwrap();
            let tab = tabs.as_array().unwrap().iter().find(|tab| tab["tab"] == opened).unwrap();
            (tab["front"].clone(), tab["data"]["scope"].clone(), tab["data"]["path"].clone())
        };
        let own = shown(json!({ "folder": inside, "path": "a.rs" }));
        assert_eq!(own, (json!(false), json!({ "kind": "uncommitted" }), json!("src/a.rs")));
        let id = shown(json!({ "commit": "HEAD" })).1["id"].clone();
        assert_eq!(id.as_str().unwrap().len(), 40, "名前ではなく、今指しているコミット");
        assert_eq!(run("diff.open", json!({ "commit": "none" })), Err("error-change-unknown".into()));
        assert_eq!(
            run("diff.open", json!({ "commit": "HEAD", "staged": true })),
            Err("error-command-arguments".into())
        );
    }
}
