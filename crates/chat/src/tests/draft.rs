//! 書きかけの指示と、添付。

use super::*;

fn body(data: &str) -> Body {
    Body { mime: "image/png".into(), data: data.into(), small: "s".into() }
}

fn image(name: &str, bytes: u64) -> Added {
    let kind = Attached::Image { width: 2, height: 1, bytes, path: None };
    Added { name: name.into(), kind, body: Some(body(name)) }
}

fn file(path: &str) -> Added {
    let kind = Attached::File { path: path.into(), folder: false };
    Added { name: path.rsplit('/').next().unwrap().into(), kind, body: None }
}

impl Table {
    /// 指示を受けられるまで進める。`images` は、画像を受け取れるか。
    fn ready_for(&self, images: bool) {
        self.start();
        let can = json!({ "promptCapabilities": { "image": images, "embeddedContext": true } });
        self.answer("initialize", json!({ "protocolVersion": 1, "agentCapabilities": can }));
        self.answer("session/new", json!({ "sessionId": "s1" }));
    }

    fn drafted(&self) -> (String, Vec<String>) {
        let Draft { text, attachments } = self.chats.find(self.chat).unwrap().notes.draft;
        (text, attachments.into_iter().map(|one| one.name).collect())
    }

    /// 届いたものを、貯めていく。
    fn watch(&self) -> Arc<Mutex<Vec<Value>>> {
        let seen = Arc::new(Mutex::new(vec![]));
        let log = seen.clone();
        let listener = move |change: &Change| lock(&log).push(serde_json::to_value(change).unwrap());
        self.chats.listen(self.chat, None, Box::new(listener)).unwrap();
        seen
    }
}

#[test]
fn a_draft_and_what_is_attached_to_it_are_there_after_a_restart() {
    let table = Table::new();
    let Table { chats, chat, .. } = &table;
    chats.keep_draft(*chat, "書きかけ").unwrap();
    chats.attach(*chat, vec![image("a.png", 3), file("/w/資料.pdf"), image("b.png", 3)]).unwrap();
    let ids: Vec<_> = table.view().attachments.iter().map(|one| one.id).collect();
    chats.detach(*chat, ids[0]).unwrap();
    assert_eq!((chats.body(*chat, ids[0]), chats.body(*chat, ids[2])), (Ok(None), Ok(Some(body("b.png")))));

    let table = table.reopened();
    assert_eq!(table.drafted(), ("書きかけ".into(), vec!["資料.pdf".into(), "b.png".into()]));
    let seen = table.watch();
    assert_eq!(lock(&seen)[0]["start"]["draft"], "書きかけ");
    assert_eq!(lock(&seen)[0]["start"]["view"]["attachments"][1]["name"], "b.png");
    // 外した番号を、使い回さない
    table.chats.attach(table.chat, vec![file("/w/c")]).unwrap();
    assert!(table.view().attachments[2].id > ids[2]);
}

#[test]
fn a_draft_is_sent_with_its_attachments_and_is_empty_afterwards() {
    let table = Table::new();
    let Table { chats, chat, .. } = &table;
    table.ready_for(true);
    chats.attach(*chat, vec![image("a.png", 3), file("/w/b.pdf")]).unwrap();
    chats.keep_draft(*chat, "見").unwrap();
    chats.send_draft(*chat, "見て", Way::Queue).unwrap();
    assert_eq!(table.drafted(), (String::new(), vec![]));
    let prompt = table.answer("session/prompt", json!({ "stopReason": "end_turn" }));
    let expected = json!([
        { "type": "text", "text": "見て" },
        { "type": "image", "mimeType": "image/png", "data": "a.png" },
        { "type": "resource_link", "name": "b.pdf", "uri": "file:///w/b.pdf" },
    ]);
    assert_eq!(prompt["prompt"], expected);
    let Some(Item::User { attachments, .. }) = table.items().into_iter().next() else { panic!() };
    assert_eq!(attachments.len(), 2);

    // 文が無くても、付けたものだけで送れる。何も無ければ、送れない
    assert_eq!(chats.send_draft(*chat, " ", Way::Queue), Err(ChatError::Blank));
    chats.attach(*chat, vec![image("only.png", 3)]).unwrap();
    chats.send_draft(*chat, "", Way::Queue).unwrap();
    assert_eq!(table.answer("session/prompt", json!({ "stopReason": "end_turn" }))["prompt"][0]["data"], "only.png");
}

#[test]
fn a_draft_that_cannot_be_written_down_stays_in_the_input() {
    let table = Table::new();
    let Table { chats, chat, .. } = &table;
    chats.attach(*chat, vec![file("/w/a")]).unwrap();
    *lock(&table.memory.full) = true;
    assert_eq!(chats.send_draft(*chat, "x", Way::Queue), Err(ChatError::Store(StoreError::Full)));
    assert_eq!((table.drafted(), table.view().queue.len()), (("x".into(), vec!["a".into()]), 0));
}

#[test]
fn a_quoted_place_becomes_a_uri() {
    for (at, expected) in [
        ("src/a.rs:3-10", "file:///w/src/a.rs#L3-10"),
        ("src/a.rs:3", "file:///w/src/a.rs#L3"),
        ("資料 1#.md", "file:///w/資料 1%23.md"),
        ("/tmp/a:b", "file:///tmp/a:b"),
        ("a:", "file:///w/a:"),
        ("https://example.com/a:3", "https://example.com/a:3"),
        ("", ""),
    ] {
        assert_eq!(place("/w", at), expected, "{at}");
    }
}

#[test]
fn what_was_quoted_is_sent_with_its_comment_and_nothing_is_hidden_in_it() {
    let table = Table::new();
    let Table { chats, chat, .. } = &table;
    table.ready_for(false);
    let quoted = Added::excerpt(Source::Page, "例\n2", "https://example.com", "\n 見える\u{e0041}\n2 行目", "");
    chats.attach(*chat, vec![quoted]).unwrap();
    let Attachment { id, name, kind } = table.view().attachments.remove(0);
    let Attached::Excerpt { brief, lines, note, .. } = kind else { panic!() };
    assert_eq!((name.as_str(), brief.as_str(), lines, note.as_str()), ("例 2", "見える\n2 行目", 3, ""));
    chats.annotate(*chat, id, " 直して ").unwrap();
    chats.send_draft(*chat, "", Way::Queue).unwrap();
    let prompt = &table.answer("session/prompt", json!({ "stopReason": "end_turn" }))["prompt"];
    assert_eq!(
        (&prompt[0]["resource"]["text"], &prompt[1]["text"]),
        (&json!("\n 見える\n2 行目"), &json!("例 2: 直して"))
    );
    // 長すぎるもの
    let long = Added::excerpt(Source::Text, "a", "", &"a".repeat(LONG + 1), "");
    assert_eq!(chats.attach(*chat, vec![long]), Err(ChatError::TooLong));
}

#[test]
fn too_many_or_too_large_attachments_are_refused_and_nothing_is_lost() {
    let table = Table::new();
    let Table { chats, chat, .. } = &table;
    let files = |count| (0..count).map(|n| file(&format!("/w/{n}"))).collect::<Vec<_>>();
    chats.attach(*chat, files(MOST - 1)).unwrap();
    assert_eq!(chats.attach(*chat, files(2)), Err(ChatError::TooMany));
    assert_eq!(table.view().attachments.len(), MOST - 1);
    assert_eq!(chats.send_with(*chat, "x", files(MOST + 1), Way::Queue), Err(ChatError::TooMany));
    assert_eq!(chats.attach(*chat, vec![image("a.png", TOTAL + 1)]), Err(ChatError::TooLarge));

    // 止めて戻ってきたもので増えすぎたら、減らすまで送れない
    table.ready_for(true);
    chats.send(*chat, "1").unwrap();
    chats.send_with(*chat, "2", files(2), Way::Queue).unwrap();
    assert_eq!(chats.stop(*chat).unwrap(), ["2"]);
    assert_eq!(table.view().attachments.len(), MOST + 1);
    assert_eq!(chats.send_draft(*chat, "x", Way::Queue), Err(ChatError::TooMany));
    chats.detach(*chat, table.view().attachments[0].id).unwrap();
    chats.send_draft(*chat, "x", Way::Queue).unwrap();
    assert_eq!(table.drafted().1, Vec::<String>::new());
}

#[test]
fn a_prompt_the_agent_cannot_take_is_not_sent_and_the_next_one_is() {
    let table = Table::new();
    let Table { chats, chat, .. } = &table;
    // 受け取れるかは、起動するまで分からない
    assert_eq!(table.view().takes, None);
    chats.send_with(*chat, "見て", vec![image("a.png", 3)], Way::Queue).unwrap();
    chats.send(*chat, "次").unwrap();
    table.ready_for(false);
    assert_eq!(table.view().takes, Some(Takes { images: false, texts: true }));
    let [Item::User { .. }, Item::Note { note, .. }, next] = &table.items()[..] else { panic!("{:?}", table.items()) };
    assert_eq!((note, next), (&Note::NoImages, &user("次")));
    let prompts = table.heard().into_iter().filter(|one| one["method"] == "session/prompt").count();
    assert_eq!((prompts, table.view().phase), (1, Phase::Working));

    // 中身を読めない
    let table = Table::new();
    table.ready_for(true);
    let broken = Added { body: None, ..image("a.png", 3) };
    table.chats.send_with(table.chat, "見て", vec![broken], Way::Queue).unwrap();
    let Some(Item::Note { note: Note::Lost, .. }) = table.items().pop() else { panic!() };
    assert_eq!(table.view().phase, Phase::Ready);
}

#[test]
fn words_from_outside_reach_the_draft_whether_or_not_it_is_on_screen() {
    let table = Table::new();
    let Table { chats, chat, .. } = &table;
    chats.insert(*chat, "1 行目").unwrap();
    chats.insert(*chat, "2 行目").unwrap();
    assert_eq!(table.drafted().0, "1 行目\n2 行目");
    let seen = table.watch();
    chats.insert(*chat, "3 行目").unwrap();
    assert_eq!(lock(&seen).last(), Some(&json!({ "insert": "3 行目" })));
    assert_eq!(table.drafted().0, "1 行目\n2 行目", "打っている途中の文は、画面だけが持っている");
}

#[test]
fn a_draft_moves_to_the_chat_that_takes_its_place() {
    let table = Table::new();
    let Table { chats, chat, .. } = &table;
    chats.keep_draft(*chat, "書きかけ").unwrap();
    chats.attach(*chat, vec![image("a.png", 3)]).unwrap();
    let new = chats.add(TaskId(1), "y").unwrap();
    chats.move_draft(*chat, new).unwrap();
    assert_eq!(table.drafted(), (String::new(), vec![]));
    let Draft { text, attachments } = chats.find(new).unwrap().notes.draft;
    assert_eq!((text.as_str(), chats.body(new, attachments[0].id)), ("書きかけ", Ok(Some(body("a.png")))));
    chats.attach(new, vec![image("b.png", 3)]).unwrap();
    assert_eq!(chats.body(new, attachments[0].id), Ok(Some(body("a.png"))), "上書きしない");
}

#[test]
fn commands_arrive_when_the_agent_tells_them() {
    let table = Table::new();
    table.ready_for(true);
    let seen = table.watch();
    let told = json!([{ "name": "review", "description": "Review", "input": { "hint": "branch" } }]);
    table.update(json!({ "sessionUpdate": "available_commands_update", "availableCommands": told }));
    let command = json!([{ "name": "review", "detail": "Review", "hint": "branch" }]);
    assert_eq!(lock(&seen).last(), Some(&json!({ "commands": command })));
    // 後から付いた画面にも届く
    assert_eq!(lock(&table.watch())[0]["start"]["commands"], command);
}

#[test]
fn what_was_asked_before_is_found_without_the_rest() {
    let table = Table::new();
    table.ready_for(true);
    for text in ["1", "2", "3"] {
        table.chats.send(table.chat, text).unwrap();
        table.update(message("はい"));
        table.answer("session/prompt", json!({ "stopReason": "end_turn" }));
    }
    let sent = |before, count| -> Vec<_> { table.chats.sent(table.chat, before, count).unwrap() };
    let [second, third] = &sent(u32::MAX, 2)[..] else { panic!() };
    assert_eq!((&second.item, &third.item), (&user("2"), &user("3")));
    assert_eq!(sent(second.number, 9).into_iter().map(|one| one.item).collect::<Vec<_>>(), [user("1")]);
}

#[test]
fn what_is_attached_goes_along_with_every_way_of_sending() {
    let table = Table::new();
    let Table { chats, chat, .. } = &table;
    table.start();
    let can = json!({ "promptCapabilities": { "image": true }, "sessionCapabilities": { "fork": {} } });
    let hello =
        json!({ "protocolVersion": 1, "agentCapabilities": can, "_meta": { "steering": { "supported": true } } });
    table.answer("initialize", hello);
    table.answer("session/new", json!({ "sessionId": "s1" }));
    chats.attach(*chat, vec![image("a.png", 3)]).unwrap();
    chats.send_draft(*chat, "見て", Way::Queue).unwrap();
    // 作業の途中で渡す
    chats.attach(*chat, vec![file("/w/b.pdf")]).unwrap();
    chats.send_draft(*chat, "これも", Way::Now).unwrap();
    let steer = table.heard().into_iter().rfind(|one| one["method"] == "_session/steering").unwrap();
    assert_eq!(steer["params"]["prompt"][1]["name"], "b.pdf");
    table.say(json!({ "id": steer["id"], "result": { "outcome": "injected" } }));
    let Some(Item::User { attachments, steered: true, .. }) = table.items().pop() else { panic!() };
    assert_eq!(attachments[0].name, "b.pdf");
    // 1 つにまとめる
    chats.send_with(*chat, "1", vec![file("/w/c")], Way::Queue).unwrap();
    chats.send_with(*chat, "", vec![file("/w/d")], Way::Queue).unwrap();
    chats.change_queue(*chat, QueueChange::Merge).unwrap();
    let [Waiting { text, attachments, .. }] = &table.view().queue[..] else { panic!() };
    assert_eq!((text.as_str(), attachments.len()), ("1", 2));
    chats.stop(*chat).unwrap();
    table.say(json!({ "id": 3, "result": { "stopReason": "cancelled" } }));
    assert_eq!(table.drafted(), (String::new(), vec!["c".into(), "d".into()]));

    // 前の指示まで戻すと、文も、付けたものも、書きかけに戻る。写した会話でも、画像を開ける
    let fork = chats.fork(*chat, None).unwrap();
    assert_eq!(chats.body(fork, 1), Ok(Some(body("a.png"))));
    chats.move_to(*chat, "/w", Aim::Before(1), None).unwrap();
    assert_eq!(table.drafted(), ("見て".into(), vec!["c".into(), "d".into(), "a.png".into()]));
}

#[test]
fn a_draft_set_aside_comes_back_with_what_is_attached_and_changes_places_with_the_one_being_written() {
    let table = Table::new();
    let Table { chats, chat, .. } = &table;
    chats.attach(*chat, vec![image("a.png", 3)]).unwrap();
    chats.shelve(*chat, "長い相談").unwrap();
    assert_eq!((table.drafted(), chats.shelve(*chat, " ")), ((String::new(), vec![]), Err(ChatError::Blank)));
    chats.attach(*chat, vec![file("/w/b.pdf")]).unwrap();
    chats.shelve(*chat, "").unwrap();
    chats.keep_draft(*chat, "今の").unwrap();

    let table = table.reopened();
    let Table { chats, chat, .. } = &table;
    assert_eq!(table.view().shelf, ["長い相談", "b.pdf"]);
    assert_eq!(chats.unshelve(*chat, 0, "今の質問").as_deref(), Ok("長い相談"));
    assert_eq!(
        (table.drafted().1, table.view().shelf),
        (vec!["a.png".to_owned()], vec!["b.pdf".into(), "今の質問".into()])
    );
    assert_eq!(chats.body(*chat, 1), Ok(Some(body("a.png"))));
    assert_eq!(chats.unshelve(*chat, 2, ""), Err(ChatError::NotShelved));
    // 空にしてから戻すと、増えない
    chats.detach(*chat, 1).unwrap();
    chats.unshelve(*chat, 1, "").unwrap();
    assert_eq!((table.drafted().0.as_str(), table.view().shelf), ("今の質問", vec!["b.pdf".into()]));

    // 書けなければ、どちらも元のまま
    *lock(&table.memory.full) = true;
    let full = ChatError::Store(StoreError::Full);
    assert_eq!((chats.unshelve(*chat, 0, "今の質問"), chats.shelve(*chat, "今の質問")), (Err(full.clone()), Err(full)));
    assert_eq!((table.drafted().0.as_str(), table.view().shelf), ("今の質問", vec!["b.pdf".into()]));
    *lock(&table.memory.full) = false;
    // 相手を替えて別の会話になるときも、中身ごと付いていく
    chats.keep_draft(*chat, "").unwrap();
    chats.attach(*chat, vec![image("c.png", 3)]).unwrap();
    chats.shelve(*chat, "").unwrap();
    let to = chats.add(TaskId(1), "y").unwrap();
    chats.move_draft(*chat, to).unwrap();
    let Notes { shelf, .. } = chats.find(to).unwrap().notes;
    assert_eq!(shelf.iter().map(Draft::title).collect::<Vec<_>>(), ["b.pdf", "c.png"]);
    assert_eq!(chats.body(to, shelf[1].attachments[0].id), Ok(Some(body("c.png"))));
    assert_eq!(table.view().shelf, Vec::<String>::new());
}

#[test]
fn the_next_prompt_is_suggested_only_if_asked_for_and_until_something_is_sent() {
    let table = Table::new();
    table.start();
    let hello = table.answer("initialize", json!({ "protocolVersion": 1, "agentCapabilities": {} }));
    let asked = |hello: &Value| hello["clientCapabilities"]["session"]["promptSuggestions"].is_object();
    assert!(!asked(&hello));
    table.chats.close(table.chat).unwrap();
    let start = Start { folder: "/w".into(), suggests: true, ..Start::default() };
    table.chats.start(table.chat, start).unwrap();
    assert!(asked(&table.answer("initialize", json!({ "protocolVersion": 1, "agentCapabilities": {} }))));
    table.answer("session/new", json!({ "sessionId": "s1" }));
    let suggest =
        |all: Value| table.update(json!({ "sessionUpdate": "prompt_suggestions_update", "suggestions": all }));
    let words = |text: &str| json!({ "prompt": [{ "type": "text", "text": text }] });
    let picture = json!({ "prompt": [{ "type": "image", "mimeType": "image/png", "data": "" }] });
    suggest(json!([picture, words(" "), words(" 試験も\u{202e}足して\n"), words("2")]));
    assert_eq!(table.view().suggestion, "試験も足して");
    table.chats.send(table.chat, "ほかのこと").unwrap();
    assert_eq!(table.view().suggestion, "");
    suggest(json!([words("a")]));
    suggest(json!([]));
    assert_eq!(table.view().suggestion, "");
}

#[test]
fn a_chat_like_another_starts_with_the_same_choices_but_nothing_said() {
    let table = Table::new();
    let Table { chats, chat, .. } = &table;
    table.ready(json!([select("model", "a", &["a", "b"])]));
    chats.choose(*chat, "model", "b".into()).unwrap();
    table.answer("session/set_config_option", json!({ "configOptions": [select("model", "b", &["a", "b"])] }));
    chats.send(*chat, "直して").unwrap();
    let like = |agent: &str| chats.find(chats.add_like(*chat, TaskId(2), agent).unwrap()).unwrap();
    let Chat { task, notes, last, .. } = like("x");
    assert_eq!((task, notes.title.as_str(), last), (TaskId(2), "", 0));
    assert_eq!(notes.options[0].value, "b");
    // 選べるものは、相手ごとに違う
    assert_eq!(like("y").notes, Notes::default());
}
