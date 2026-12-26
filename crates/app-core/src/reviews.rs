//! レビューの記録（メモ・確認した印・起点のブランチ・打ちかけのメッセージ）と、メモをエージェントに渡すところ。

use std::{
    collections::BTreeMap,
    time::{SystemTime, UNIX_EPOCH},
};

use changes::{Note, Point, Review, ReviewAct};
use kernel::{Arg, Message, TaskId};
use serde_json::json;

use crate::{
    Core,
    errors::{store_error, task_error},
    events::By,
    phrases,
};

/// 渡す文に写す、付けた行の数。残りは、エージェントがファイルで読める
const QUOTED: usize = 10;

/// メモを渡す相手。
pub enum Recipient<'a> {
    /// 動いているエージェントの、タブの名前
    Tab(&'a str),
    /// 新しいターミナルで始めるエージェントの、プラグイン
    New(&'a str),
}

/// 頼んだ所。画面なら、どちらも空。
#[derive(Clone, Copy)]
pub(crate) struct Caller<'a> {
    /// 中のターミナルから呼んだ CLI のいるタブ。あれば、始めたエージェントを前に出さない（利用者は、ほかの所を使っている）
    pub tab: Option<&'a str>,
    pub by: &'a By,
}

impl Core {
    pub fn review(&self, task: TaskId) -> Result<Review, Message> {
        self.tasks()?.folder(task).map_err(task_error)?;
        self.reviews()?.get(task).map_err(store_error)
    }

    /// 付けたメモの番号を返す（付けたときだけ）。
    pub fn change_review(&self, task: TaskId, act: ReviewAct) -> Result<Option<u32>, Message> {
        self.tasks()?.folder(task).map_err(task_error)?;
        // 直している間に、消されたかもしれない。書いたものが、黙って無くならないように断る
        if let ReviewAct::Edit { note, .. } = &act {
            self.known_note(task, *note)?;
        }
        self.reviews()?.change(task, |review| review.apply(act)).map_err(store_error)
    }

    pub(crate) fn known_note(&self, task: TaskId, note: u32) -> Result<(), Message> {
        let known = self.review(task)?.notes.iter().any(|one| one.id == note);
        known.then_some(()).ok_or_else(|| phrases::error_note_unknown(Arg::Number(note.into())))
    }

    /// メモの番号 → 今の行（両端を含む）。`from` と `to` は、比べている前と後。書き換えられて見つからないものは、入れない。
    /// 大きすぎて探せないファイルでは、付けたときの行のまま。
    pub fn note_places(&self, task: TaskId, from: &Point, to: &Point) -> Result<BTreeMap<u32, (u32, u32)>, Message> {
        let review = self.review(task)?;
        // メモが無ければ、git を動かさない
        if review.notes.is_empty() {
            return Ok(BTreeMap::new());
        }
        let repository = self.repository(task)?;
        Ok(review.note_places(|old, path| repository.text(if old { from } else { to }, path)))
    }

    /// メモを、まとめて渡す。`notes` が None なら、まだ渡していないものの全部。
    pub(crate) fn send_notes(
        &self,
        task: TaskId,
        to: Recipient,
        notes: Option<&[u32]>,
        caller: Caller,
    ) -> Result<(), Message> {
        let mut chosen = self.review(task)?.notes;
        chosen.retain(|note| notes.map_or(note.sent.is_none(), |ids| ids.contains(&note.id)));
        if chosen.is_empty() {
            return Err(phrases::error_note_none());
        }
        let text = self.told(task, &chosen);
        self.ask(task, to, &text, caller)?;
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
        let sent = |note: &Note| chosen.iter().any(|one| one.id == note.id && one.text == note.text);
        let mark = |review: &mut Review| {
            review.notes.iter_mut().filter(|note| sent(note)).for_each(|note| note.sent = Some(now));
        };
        self.reviews()?.change(task, mark).map_err(store_error)
    }

    /// エージェントに指示を渡す。
    pub(crate) fn ask(&self, task: TaskId, to: Recipient, text: &str, caller: Caller) -> Result<(), Message> {
        match to {
            Recipient::Tab(tab) => self.prompt(tab, text),
            Recipient::New(plugin) => self.start_agent(plugin, task, text, caller),
        }
    }

    /// エージェントに渡す文。行は、今の場所で書く。
    fn told(&self, task: TaskId, notes: &[Note]) -> String {
        let repository = self.repository(task).ok();
        let one = |note: &Note| {
            let text = repository.as_ref().filter(|_| !note.old).and_then(|r| r.text(&Point::Work, &note.path).ok()?);
            let (from, to) = text.and_then(|text| note.place(&text)).unwrap_or((note.from, note.to));
            let place = format!("{}:{}", note.path, shown(from, to));
            let place = if note.old { self.text(&phrases::note_removed(Arg::Text(place))) } else { place };
            let lines: Vec<_> = note.quote.lines().collect();
            let quote: String = lines.iter().take(QUOTED).map(|line| format!("> {line}\n")).collect();
            let more = if lines.len() > QUOTED { "> …\n" } else { "" };
            format!("\n\n{place}\n{quote}{more}{}", note.text)
        };
        self.text(&phrases::note_request()) + &notes.iter().map(one).collect::<String>()
    }

    /// 初めの指示を付けて、エージェントを新しく始める。
    fn start_agent(&self, plugin: &str, task: TaskId, text: &str, caller: Caller) -> Result<(), Message> {
        let command = self.enabled(plugin).and_then(|(_, manifest)| manifest.commands.into_iter().find(|c| c.prompt));
        let command = command.ok_or_else(|| phrases::error_agent_unknown(Arg::Text(plugin.into())))?;
        let args = json!({ "args": [text], "task": task, "tab": caller.tab, "by": caller.by.text() });
        self.run(&format!("{plugin}.{}", command.id), args).map(drop)
    }
}

/// 行の範囲。
pub(crate) fn shown(from: u32, to: u32) -> String {
    if from == to { from.to_string() } else { format!("{from}-{to}") }
}

#[cfg(test)]
mod tests {
    use std::{fs, os::unix::fs::PermissionsExt, process::Command};

    use changes::NewNote;

    use super::*;

    /// 1 回コミットしたリポジトリで作業するタスクと、受け取った指示をファイルに残すエージェントのプラグイン。
    fn place() -> (tempfile::TempDir, Core, TaskId) {
        let data = tempfile::tempdir().unwrap();
        let root = data.path().canonicalize().unwrap();
        let web = root.join("web");
        fs::create_dir(&web).unwrap();
        fs::write(web.join("a.rs"), "one\ntwo\nthree\n").unwrap();
        for args in [
            &["init", "-q", "-b", "main"][..],
            &["add", "."],
            &[
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@example.com",
                "-c",
                "commit.gpgsign=false",
                "commit",
                "-qm",
                "1",
            ],
        ] {
            assert!(Command::new("git").arg("-C").arg(&web).args(args).status().unwrap().success());
        }
        let plugin = data.path().join("plugins/robot");
        fs::create_dir_all(&plugin).unwrap();
        let manifest = "id = 'robot'\n[[commands]]\nid = 'start'\ntitle = 'Robot'\nrun = 'start.sh'\nprompt = true\n";
        fs::write(plugin.join("plugin.toml"), manifest).unwrap();
        fs::write(plugin.join("start.sh"), "#!/bin/sh\nprintf %s \"$1\" > \"$PWD/told\"\n").unwrap();
        fs::set_permissions(plugin.join("start.sh"), PermissionsExt::from_mode(0o755)).unwrap();
        let core = Core::open(&root, "/no/such/program".into(), "".into());
        core.run("config.set", json!({ "key": "general.language", "value": "ja" })).unwrap();
        core.run("plugin.enable", json!({ "plugin": "robot" })).unwrap();
        let project = core.add_project(web.to_str().unwrap()).unwrap();
        let task = core.add_task(project.id, "a", None).unwrap().task.id;
        (data, core, task)
    }

    #[test]
    fn moving_many_notes_on_the_same_file_keeps_their_individual_context() {
        let (data, core, task) = place();
        fs::write(data.path().join("web/a.rs"), "x\r\nd\r\nx\r\na\r\nx \r\nb\r\n\t\r\n").unwrap();
        let cases = [
            ("a\nx\nb", 2, 2, Some((5, 5))),
            ("p\nx\nq", 2, 2, Some((3, 3))),
            ("x\nb\n\n", 1, 3, Some((5, 7))),
            ("x\ny", 1, 2, None),
        ];
        let mut expected = BTreeMap::new();
        for count in [1, 20, 100] {
            core.reviews()
                .unwrap()
                .change(task, |review| {
                    while review.notes.len() < count {
                        let (was, from, to, now) = cases[review.notes.len() % cases.len()];
                        let note = NewNote::on(was, "a.rs".into(), from, to, "x".into()).unwrap();
                        let id = review.apply(ReviewAct::Note(note)).unwrap();
                        if let Some(range) = now {
                            expected.insert(id, range);
                        }
                    }
                })
                .unwrap();
            assert_eq!(core.note_places(task, &Point::Index, &Point::Work).unwrap(), expected);
        }
    }

    #[test]
    fn notes_are_told_with_their_lines_now_and_marked_when_they_were_given() {
        let (data, core, task) = place();
        let add = |old, line: u32, quote: &str, text: &str| {
            let (path, quote, text) = ("a.rs".into(), quote.into(), text.into());
            let note = NewNote { path, old, from: line, to: line, quote, before: vec![], after: vec![], text };
            core.change_review(task, ReviewAct::Note(note)).unwrap().unwrap()
        };
        let [first, second, gone] =
            [add(false, 2, "two", "2 にして"), add(true, 3, "three", "戻して"), add(false, 1, "x", "?")];
        core.change_review(task, ReviewAct::Remove { notes: Some(vec![gone]) }).unwrap();
        // 付けた後に、上に行が足された
        fs::write(data.path().join("web/a.rs"), "zero\none\ntwo\n").unwrap();
        let listed = core.changed_files(task, &changes::Scope::Uncommitted).unwrap();
        let places = core.note_places(task, &listed.from, &listed.to).unwrap();
        assert_eq!(places, BTreeMap::from([(first, (3, 3)), (second, (3, 3))]));

        let caller = Caller { tab: None, by: &By::default() };
        let send = |to, notes: Option<&[u32]>| core.send_notes(task, to, notes, caller).map_err(|e| e.key);
        let edit = |note| core.change_review(task, ReviewAct::Edit { note, text: "x".into() }).map_err(|e| e.key);
        assert_eq!(edit(gone), Err("error-note-unknown".into()));
        assert_eq!(send(Recipient::New("typo"), None), Err("error-agent-unknown".into()));
        assert_eq!(send(Recipient::Tab("1.1"), None), Err("error-tab-agent".into()), "シェルには、貼らない");
        assert!(core.review(task).unwrap().notes.iter().all(|note| note.sent.is_none()));
        send(Recipient::New("robot"), None).unwrap();
        let told = fs::read_to_string(data.path().join("web/told")).unwrap();
        let (_, listed) = told.split_once("\n\n").unwrap();
        assert_eq!(listed, "a.rs:3\n> two\n2 にして\n\na.rs:3（削除した行）\n> three\n戻して");
        assert!(core.review(task).unwrap().notes.iter().all(|note| note.sent.is_some()));
        assert_eq!(send(Recipient::New("robot"), None), Err("error-note-none".into()));
        assert_eq!(send(Recipient::New("robot"), Some(&[first])), Ok(()));
    }
}
