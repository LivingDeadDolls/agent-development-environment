//! 前の指示まで戻す。会話もファイルも、元に戻せる。

use std::collections::BTreeSet;

use super::*;

type Tree = BTreeMap<String, String>;

/// 手元だけの作業フォルダ。記録の番号は、残した順。
#[derive(Default)]
struct Folder {
    files: Mutex<Tree>,
    trees: Mutex<Vec<Tree>>,
    /// 残せない・答えない
    broken: Mutex<bool>,
    gate: Mutex<()>,
}

impl Folder {
    fn write(&self, path: &str, text: &str) {
        lock(&self.files).insert(path.into(), text.into());
    }

    fn read(&self) -> Vec<(String, String)> {
        lock(&self.files).clone().into_iter().collect()
    }

    fn tree(&self, id: &str) -> Tree {
        lock(&self.trees)[id.parse::<usize>().unwrap()].clone()
    }
}

impl Checkpoints for Folder {
    fn take(&self, folder: &str, _: ChatId) -> Result<Option<Snapshot>, String> {
        drop(lock(&self.gate));
        if *lock(&self.broken) {
            return Err("broken".into());
        }
        if folder == "/plain" {
            return Ok(None);
        }
        let (now, mut trees) = (lock(&self.files).clone(), lock(&self.trees));
        let same = trees.iter().position(|tree| *tree == now);
        let id = same.unwrap_or_else(|| {
            trees.push(now);
            trees.len() - 1
        });
        Ok(Some(Snapshot { tree: id.to_string(), head: None, time: 0 }))
    }

    fn finish(&self, folder: &str, chat: ChatId, before: &Snapshot) -> Result<Work, String> {
        let to = self.take(folder, chat)?.unwrap();
        let files = self.compare(folder, &before.tree, &to.tree)?.len() as u32;
        Ok(Work { from: before.tree.clone(), to, files, added: 0, deleted: 0 })
    }

    fn compare(&self, _: &str, from: &str, to: &str) -> Result<Vec<Changed>, String> {
        let (from, to) = (self.tree(from), self.tree(to));
        let paths: BTreeSet<_> = from.keys().chain(to.keys()).cloned().collect();
        let how = |path: &String| match (from.get(path), to.get(path)) {
            (a, b) if a == b => None,
            (None, _) => Some(How::Added),
            (_, None) => Some(How::Deleted),
            _ => Some(How::Changed),
        };
        Ok(paths.into_iter().filter_map(|path| Some(Changed { how: how(&path)?, path })).collect())
    }

    fn restore(&self, _: &str, _: &str, to: &str, files: &[String]) -> Result<Vec<String>, String> {
        let to = self.tree(to);
        let mut now = lock(&self.files);
        for path in files {
            match to.get(path) {
                Some(text) => now.insert(path.clone(), text.clone()),
                None => now.remove(path),
            };
        }
        Ok(vec![])
    }

    fn forget(&self, _: &str, _: ChatId) {}

    fn sweep(&self, _: &str, _: &dyn Fn(ChatId) -> bool) {}
}

/// 記録を残す会話。
struct Desk {
    table: Table,
    folder: Arc<Folder>,
}

impl Desk {
    fn new() -> Self {
        let folder = Arc::new(Folder::default());
        let mut table = Table::new();
        table.chats = Self::chats(&table, &folder);
        Self { table, folder }
    }

    fn chats(Table { memory, fakes, .. }: &Table, folder: &Arc<Folder>) -> Chats {
        Chats::new(memory.clone(), Box::new(fakes.clone()), Some(folder.clone()), "app", "1")
    }

    /// 起動して、前の続きか、新しい会話を始める。`asked` は、エージェントに頼んだことと、その番号を返す。
    fn start(&self, session: &str) -> (String, Value) {
        self.table.start();
        let can = json!({ "sessionCapabilities": { "fork": {}, "resume": {} } });
        self.table.answer("initialize", json!({ "protocolVersion": 1, "agentCapabilities": can }));
        let asked = self.table.heard().pop().unwrap();
        self.table.say(json!({ "id": asked["id"], "result": { "sessionId": session } }));
        (asked["method"].as_str().unwrap().into(), asked["params"].clone())
    }

    /// 残し終えるまで待ってから、エージェントに届いたもの。
    fn prompt(&self) -> Value {
        for _ in 0..2000 {
            let mut heard = self.table.heard();
            if let Some(at) = heard.iter().position(|one| one["method"] == "session/prompt") {
                return heard.swap_remove(at);
            }
            thread::sleep(Duration::from_millis(2));
        }
        panic!("指示が届かない");
    }

    /// 指示を 1 つ送り、`work` をさせて終わる。
    fn turn(&self, text: &str, session: &str, work: impl Fn(&Folder)) {
        self.table.chats.send(self.table.chat, text).unwrap();
        let prompt = self.prompt();
        assert_eq!(prompt["params"]["sessionId"], session);
        let update = |update: Value| {
            self.table.say(json!({ "method": "session/update", "params": { "sessionId": session, "update": update } }));
        };
        update(message(&format!("{text} の返事")));
        work(&self.folder);
        let at = json!({ "type": "agent_message", "messageId": "m", "position": "after" });
        let end = format!("{session}-{text}");
        update(
            json!({ "sessionUpdate": "cursor_update", "cursorId": end, "anchor": at, "capabilities": { "fork": {} } }),
        );
        self.table.say(json!({ "id": prompt["id"], "result": { "stopReason": "end_turn" } }));
    }

    fn texts(&self) -> Vec<String> {
        let text = |item| match item {
            Item::User { text, .. } => Some(text),
            Item::Rewound { turns } => Some(format!("戻した {turns}")),
            _ => None,
        };
        self.table.items().into_iter().filter_map(text).collect()
    }

    /// `text` の指示の番号。
    fn number(&self, text: &str) -> u32 {
        let all = self.table.chats.items(self.table.chat, None, u32::MAX, 100).unwrap();
        let found = all.into_iter().find(|one| matches!(&one.item, Item::User { text: own, .. } if own == text));
        found.unwrap().number
    }

    fn plan(&self, aim: Aim) -> Plan {
        self.table.chats.plan(self.table.chat, "/w", aim, &[]).unwrap().unwrap()
    }

    /// 変わるファイル。会話の外でも変わったものには * を付ける。
    fn planned(&self, aim: Aim) -> Vec<String> {
        let one = |one: Planned| format!("{}{}", if one.outside { "*" } else { "" }, one.path);
        self.plan(aim).files.into_iter().map(one).collect()
    }

    fn go(&self, aim: Aim, files: &[&str]) -> Result<Moved, ChatError> {
        let files: Vec<_> = files.iter().map(|path| (*path).to_owned()).collect();
        let seen = self.plan(aim).seen;
        self.table.chats.move_to(self.table.chat, "/w", aim, Some((&files, &seen)))
    }
}

#[test]
fn the_chat_goes_back_to_before_a_prompt_and_forth_again() {
    let desk = Desk::new();
    let chat = desk.table.chat;
    desk.start("s1");
    for text in ["a", "b", "c"] {
        desk.turn(text, "s1", |_| {});
    }
    // 記録は、往復が終わった後に付く
    desk.plan(Aim::Before(1));
    let before = desk.table.items();
    let changes = Arc::new(Mutex::new(vec![]));
    let log = changes.clone();
    let listener = move |change: &Change| lock(&log).push(serde_json::to_value(change).unwrap());
    desk.table.chats.listen(chat, None, Box::new(listener)).unwrap();

    let moved = desk.table.chats.move_to(chat, "/w", Aim::Before(desk.number("b")), None).unwrap();
    assert_eq!((moved.text.as_str(), desk.texts()), ("b", vec!["a".into(), "戻した 2".into()]));
    let view = desk.table.view();
    assert!(view.undo && view.phase == Phase::Idle && view.title == "a");
    let told = lock(&changes).iter().rev().find_map(|change| Some(change["start"]["items"].as_array()?.len()));
    assert_eq!(told, Some(4), "付いている画面にも、初めから伝え直す");
    let inserted = lock(&changes).iter().any(|change| change["insert"] == "b");
    assert!(inserted, "戻した指示を、直して送れる");
    // エージェントの側は、その指示の前までを写して始める。元の会話は残る
    let (method, params) = desk.start("s2");
    assert_eq!(
        (method.as_str(), &params["sessionId"], &params["cursorId"]),
        ("session/fork", &json!("s1"), &json!("s1-a"))
    );
    desk.turn("B", "s2", |_| {});
    assert_eq!(desk.texts(), ["a", "戻した 2", "B"]);

    // 話した後でも、元に戻せる。戻した後に話した分も、取っておく
    desk.table.chats.move_to(chat, "/w", Aim::Undo, None).unwrap();
    assert_eq!(desk.texts(), ["a", "b", "c", "戻した 1"]);
    assert_eq!(desk.table.items()[..before.len()], before);
    let (method, params) = desk.start("s1");
    assert_eq!((method.as_str(), &params["sessionId"]), ("session/resume", &json!("s1")));
    desk.table.chats.move_to(chat, "/w", Aim::Undo, None).unwrap();
    assert_eq!(desk.texts(), ["a", "戻した 2", "B", "戻した 2"]);
    // 開き直しても、見えるものは同じ。番号は使い回さない
    let last = desk.table.chats.find(chat).unwrap().last;
    let table = desk.table.reopened();
    assert_eq!(table.chats.find(chat).unwrap().last, last);
    assert_eq!(table.items().len(), 8);
}

#[test]
fn going_back_to_the_first_prompt_starts_a_new_session() {
    let desk = Desk::new();
    desk.start("s1");
    desk.turn("a", "s1", |_| {});
    let aim = Aim::Before(desk.number("a"));
    assert_eq!(desk.table.chats.move_to(desk.table.chat, "/w", aim, None).unwrap().text, "a");
    assert_eq!(desk.start("s2").0, "session/new");
    // 位置の分からない指示の前には、戻れない
    let table = Table::new();
    table.ready(json!([]));
    for text in ["a", "b"] {
        table.chats.send(table.chat, text).unwrap();
        table.answer("session/prompt", json!({ "stopReason": "end_turn" }));
    }
    let go = |number| table.chats.move_to(table.chat, "/w", Aim::Before(number), None).map(|moved| moved.text);
    assert_eq!((go(3), go(2), go(99)), (Err(ChatError::Unable), Err(ChatError::Unable), Err(ChatError::Unable)));
    table.chats.send(table.chat, "c").unwrap();
    assert_eq!(go(1), Err(ChatError::Busy));
    table.answer("session/prompt", json!({ "stopReason": "end_turn" }));
    assert_eq!(go(1), Ok("a".into()));
    assert_eq!(table.chats.move_to(table.chat, "/w", Aim::Undo, None).unwrap().text, "");
}

#[test]
fn files_go_back_without_touching_what_the_user_changed() {
    let desk = Desk::new();
    let chat = desk.table.chat;
    for path in ["agent", "both", "user"] {
        desk.folder.write(path, "1");
    }
    desk.start("s1");
    desk.turn("a", "s1", |_| {});
    desk.turn("b", "s1", |folder| {
        folder.write("agent", "2");
        folder.write("both", "2");
    });
    desk.table.chats.plan(chat, "/w", Aim::Before(1), &[]).unwrap();
    // 往復の間と、最後の往復の後に、利用者が変えた
    desk.folder.write("both", "利用者");
    desk.turn("c", "s1", |folder| folder.write("new", "3"));
    desk.table.chats.plan(chat, "/w", Aim::Before(1), &[]).unwrap();
    desk.folder.write("user", "利用者");
    let work = |item: &Item| if let Item::End { work, .. } = item { work.as_ref().map(|one| one.files) } else { None };
    let counts: Vec<_> = desk.table.items().iter().filter_map(work).collect();
    assert_eq!(counts, [0, 2, 1], "1 往復ごとに、変わったものだけ");

    let aim = Aim::Before(desk.number("b"));
    assert_eq!(desk.planned(aim), ["agent", "*both", "new", "*user"]);
    let lost = desk.table.chats.move_to(chat, "/w", aim, Some((&["agent".into()], "見たときと違う")));
    assert_eq!(lost, Err(ChatError::Stale));
    assert_eq!(desk.texts().len(), 3, "断ったら、会話も戻さない");
    desk.go(aim, &["agent", "new"]).unwrap();
    let own = |path: &str, text: &str| (path.to_owned(), text.to_owned());
    assert_eq!(desk.folder.read(), [own("agent", "1"), own("both", "利用者"), own("user", "利用者")]);
    assert_eq!(desk.texts(), ["a", "戻した 2"]);

    // 元に戻す前に、利用者が変えたものは、こちらが戻したものと見分ける
    desk.folder.write("agent", "利用者 2");
    assert_eq!(desk.planned(Aim::Undo), ["*agent", "new"]);
    desk.go(Aim::Undo, &["new"]).unwrap();
    assert_eq!(desk.folder.read()[0], own("agent", "利用者 2"));
    assert_eq!(desk.folder.read()[2], own("new", "3"));
    assert_eq!(desk.texts(), ["a", "b", "c", "戻した 0"]);
    // ファイルを戻したなら、それも、もう一度戻せる
    assert_eq!(desk.planned(Aim::Undo), ["new"]);
}

#[test]
fn what_is_sent_while_the_files_go_back_is_not_put_away_with_them() {
    let desk = Desk::new();
    let (chats, chat) = (&desk.table.chats, desk.table.chat);
    desk.start("s1");
    desk.turn("a", "s1", |folder| folder.write("x", "1"));
    let seen = desk.plan(Aim::Before(1)).seen;
    let gate = lock(&desk.folder.gate);
    thread::scope(|scope| {
        let moving = scope.spawn(|| chats.move_to(chat, "/w", Aim::Before(1), Some((&["x".into()], &seen))));
        while !chats.is_busy(chat) {
            thread::sleep(Duration::from_millis(1));
        }
        chats.send(chat, "b").unwrap();
        drop(gate);
        moving.join().unwrap().unwrap();
    });
    assert_eq!((desk.texts(), desk.folder.read()), (vec!["戻した 1".into()], vec![]));
    let draft = || chats.find(chat).unwrap().notes.draft.text;
    assert_eq!((desk.table.view().queue, draft().as_str()), (vec![], "a\n\nb"));

    // 失敗して残った指示も、戻した指示と一緒に入力欄に戻る。残しておくと、直して送ったものより先に届く
    desk.start("s2");
    ["c", "d"].iter().for_each(|text| chats.send(chat, text).unwrap());
    let asked = desk.prompt();
    desk.table.say(json!({ "id": asked["id"], "error": { "code": -32603, "message": "no" } }));
    assert_eq!(desk.table.view().queue.len(), 1);
    chats.keep_draft(chat, "").unwrap();
    let moved = chats.move_to(chat, "/w", Aim::Before(desk.number("c")), None).unwrap();
    assert_eq!((moved.text.as_str(), draft().as_str(), desk.table.view().queue), ("c", "c\n\nd", vec![]));
}

#[test]
fn what_was_attached_survives_going_back_and_forth() {
    let desk = Desk::new();
    let (chats, chat) = (&desk.table.chats, desk.table.chat);
    desk.start("s1");
    let kind = Attached::File { path: "/w/a".into(), folder: false };
    let body = Body { mime: "image/png".into(), data: "d".into(), small: "s".into() };
    let file = Added { name: "a".into(), kind, body: Some(body) };
    chats.send_with(chat, "a", vec![file], Way::Queue).unwrap();
    let asked = desk.prompt();
    desk.table.say(json!({ "id": asked["id"], "result": { "stopReason": "end_turn" } }));
    let attached = || desk.table.view().attachments.iter().map(|one| one.id).collect::<Vec<_>>();
    for _ in 0..2 {
        chats.move_to(chat, "/w", Aim::Before(1), None).unwrap();
        assert_eq!(attached(), [1], "同じものを、2 つ付けない");
        chats.move_to(chat, "/w", Aim::Undo, None).unwrap();
    }
    chats.detach(chat, 1).unwrap();
    assert!(attached().is_empty());
    assert!(chats.body(chat, 1).unwrap().is_some(), "やり取りの中の指示に、まだ付いている");
}

#[test]
fn what_another_chat_changed_meanwhile_is_not_the_work_of_this_one() {
    let desk = Desk::new();
    let own = desk.table.chat;
    desk.start("s1");
    desk.table.chats.send(own, "a").unwrap();
    let asked = desk.prompt();
    // 作業の途中で、同じフォルダのほかの会話が、1 往復を終える
    let other = desk.table.chats.add(TaskId(1), "x").unwrap();
    let Desk { table, folder } = desk;
    let desk = Desk { table: Table { chat: other, ..table }, folder };
    desk.start("s2");
    desk.turn("b", "s2", |folder| folder.write("theirs", "1"));
    // 向こうの記録を残し終えてから書く
    desk.table.chats.wait(other, Duration::from_secs(10)).unwrap();
    desk.folder.write("mine", "1");
    desk.table.say_to(0, json!({ "id": asked["id"], "result": { "stopReason": "end_turn" } }));
    let plan = |beside: &[ChatId]| {
        let plan = desk.table.chats.plan(own, "/w", Aim::Before(1), beside).unwrap().unwrap();
        plan.files.into_iter().map(|one| (one.path, one.outside)).collect::<Vec<_>>()
    };
    assert_eq!(plan(&[other]), [("mine".to_owned(), false), ("theirs".to_owned(), true)]);
}

#[test]
fn a_folder_that_cannot_be_recorded_does_not_hold_up_the_work() {
    let desk = Desk::new();
    let chat = desk.table.chat;
    *lock(&desk.folder.broken) = true;
    desk.start("s1");
    desk.turn("a", "s1", |_| {});
    assert_eq!(desk.table.chats.plan(chat, "/w", Aim::Before(1), &[]), Ok(None));
    *lock(&desk.folder.broken) = false;
    // 残している間に止めたら、渡さない
    let gate = lock(&desk.folder.gate);
    desk.table.chats.send(chat, "b").unwrap();
    assert_eq!(desk.table.view().phase, Phase::Working);
    // 送らなかったことにして、入力欄に戻す。やり取りに残すと、相手が読んだように見える
    assert_eq!(desk.table.chats.stop(chat).unwrap(), ["b"]);
    assert_eq!((desk.table.view().phase, desk.texts()), (Phase::Ready, vec!["a".into()]));
    drop(gate);
    desk.table.chats.plan(chat, "/w", Aim::Before(1), &[]).unwrap();
    assert!(desk.table.heard().iter().all(|one| one["method"] != "session/prompt"));
    desk.turn("c", "s1", |_| {});
    assert_eq!(desk.texts(), ["a", "c"]);
    // 初めの指示なら、名前も付かない
    let desk = Desk::new();
    desk.start("s1");
    let gate = lock(&desk.folder.gate);
    desk.table.chats.send(desk.table.chat, "a").unwrap();
    assert_eq!(desk.table.view().title, "a");
    desk.table.chats.stop(desk.table.chat).unwrap();
    drop(gate);
    assert_eq!((desk.table.view().title.as_str(), desk.table.items()), ("", vec![]));
}

#[test]
fn waiting_for_the_end_takes_the_record_of_the_folder_too() {
    let desk = Desk::new();
    let (chats, chat) = (&desk.table.chats, desk.table.chat);
    desk.start("s1");
    chats.send(chat, "a").unwrap();
    let asked = desk.prompt();
    let gate = lock(&desk.folder.gate);
    desk.table.say(json!({ "id": asked["id"], "result": { "stopReason": "end_turn" } }));
    let wait = |millis| chats.wait(chat, Duration::from_millis(millis)).unwrap();
    assert_eq!((desk.table.view().phase, wait(5)), (Phase::Ready, Some(Status::Working)));
    drop(gate);
    assert_eq!(wait(10_000), Some(Status::Done));
    // 待った後で触ったものは、エージェントのものではない
    desk.folder.write("mine", "1");
    assert_eq!(desk.planned(Aim::Before(1)), ["*mine"]);
}
