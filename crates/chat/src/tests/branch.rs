//! 会話の途中からの分岐と、会話の要約。

use super::*;

fn spot(cursor: Option<&str>) -> Option<Spot> {
    Some(Spot { session: "s1".into(), cursor: cursor.map(str::to_owned) })
}

impl Table {
    /// 写せる相手と話し始める。
    fn forkable(&self, session: &str) {
        self.start();
        let can = json!({ "sessionCapabilities": { "fork": {}, "resume": {} } });
        self.answer("initialize", json!({ "protocolVersion": 1, "agentCapabilities": can }));
        self.answer("session/new", json!({ "sessionId": session }));
    }

    fn cursor(&self, id: &str, position: &str) {
        let anchor = json!({ "type": "agent_message", "messageId": "m", "position": position });
        let can = json!({ "fork": {} });
        self.update(json!({ "sessionUpdate": "cursor_update", "cursorId": id, "anchor": anchor, "capabilities": can }));
    }

    /// 指示を 1 つ送り、返事をもらって終わる。`before` と `after` は、知らされる位置。
    fn turn(&self, text: &str, before: Option<&str>, after: Option<&str>) {
        self.chats.send(self.chat, text).unwrap();
        before.into_iter().for_each(|id| self.cursor(id, "after"));
        self.update(message(&format!("{text} の返事")));
        after.into_iter().for_each(|id| self.cursor(id, "after"));
        self.answer("session/prompt", json!({ "stopReason": "end_turn" }));
    }

    fn spots(&self) -> Vec<Option<Spot>> {
        let spot = |item| match item {
            Item::User { spot, .. } | Item::End { spot, .. } => Some(spot),
            _ => None,
        };
        self.items().into_iter().filter_map(spot).collect()
    }

    /// ほかの会話を相手にする。
    fn with(self, chat: ChatId) -> Self {
        Self { chat, ..self }
    }
}

#[test]
fn where_a_turn_starts_and_ends_is_remembered() {
    let table = Table::new();
    table.forkable("s1");
    assert!(table.view().can.fork);
    table.turn("a", None, Some("end1"));
    // 前の指示のすぐ前を指すものと、写せないものは使わない
    table.cursor("other", "before");
    table.update(json!({ "sessionUpdate": "cursor_update", "cursorId": "x", "anchor": { "position": "after" } }));
    table.turn("b", Some("before2"), Some("end2"));
    // 位置を知らされなかった往復
    table.turn("c", None, None);
    table.turn("d", None, None);
    let expected = [None, Some("end1"), Some("before2"), Some("end2"), Some("end2"), None, None, None];
    assert_eq!(table.spots(), expected.map(|cursor| cursor.and_then(|cursor| spot(Some(cursor)))));
}

#[test]
fn a_chat_is_forked_after_a_turn_and_the_original_stays() {
    let table = Table::new();
    table.forkable("s1");
    assert_eq!(table.chats.fork(table.chat, None), Err(ChatError::Unable), "まだ何も話していない");
    table.turn("a", None, Some("end1"));
    table.turn("b", Some("before2"), Some("end2"));
    let before = table.items();
    // 1 つ目の往復の中の、どの番号でも、その往復の終わりまで
    let fork = table.chats.fork(table.chat, Some(1)).unwrap();
    assert_eq!(table.items(), before);
    let source = table.chat;
    let table = table.with(fork);
    assert_eq!(table.items(), before[..3]);
    let found = table.chats.find(fork).unwrap();
    assert_eq!((found.last, found.notes.title.as_str(), found.notes.origin), (3, "a", Some(source)));
    assert_eq!((table.view().origin, table.view().can.fork), (Some(source), true));

    // エージェントの側は、始めるときに写す。開き直しても忘れない
    let table = table.reopened();
    table.start();
    let hello =
        json!({ "protocolVersion": 1, "agentCapabilities": { "sessionCapabilities": { "fork": {}, "resume": {} } } });
    table.chats.send(fork, "c").unwrap();
    table.answer("initialize", hello.clone());
    let asked = table.answer("session/fork", json!({ "sessionId": "s2" }));
    assert_eq!(asked, json!({ "cwd": "/w", "mcpServers": [], "sessionId": "s1", "cursorId": "end1" }));
    let prompt = table.answer("session/prompt", json!({ "stopReason": "end_turn" }));
    assert_eq!((&prompt["sessionId"], &prompt["prompt"][0]["text"]), (&json!("s2"), &json!("c")));
    // 写すのは 1 回だけ。次からは、自分の続き
    let table = table.reopened();
    table.start();
    table.answer("initialize", hello);
    assert_eq!(table.answer("session/resume", json!({}))["sessionId"], "s2");
}

#[test]
fn the_end_can_be_forked_even_if_the_agent_does_not_say_where_it_is() {
    let table = Table::new();
    table.forkable("s1");
    table.turn("a", None, None);
    table.turn("b", None, None);
    assert_eq!(table.chats.fork(table.chat, Some(1)), Err(ChatError::Unable), "途中の位置は分からない");
    let fork = table.chats.fork(table.chat, None).unwrap();
    assert_eq!(table.chats.find(fork).unwrap().notes.from, spot(None));
    // 作業の途中なら、終わった所まで。位置が分からなければ断る
    table.chats.send(table.chat, "c").unwrap();
    assert_eq!(table.chats.fork(table.chat, None), Err(ChatError::Unable));
    // 写せない相手
    let table = Table::new();
    table.ready(json!([]));
    table.turn("a", None, None);
    assert!(!table.view().can.fork);
    assert_eq!(table.chats.fork(table.chat, None), Err(ChatError::Unable));
}

#[test]
fn a_fork_that_the_agent_cannot_make_is_started_over_and_said_so() {
    let fresh = Item::Note { note: Note::Fresh, name: String::new(), value: String::new() };
    for (forks, code) in [(true, -32002), (true, -32602), (false, 0)] {
        let table = Table::new();
        table.forkable("s1");
        table.turn("a", None, Some("end1"));
        let fork = table.chats.fork(table.chat, None).unwrap();
        let table = table.with(fork);
        table.start();
        let can = if forks { json!({ "fork": {} }) } else { json!({}) };
        table
            .answer("initialize", json!({ "protocolVersion": 1, "agentCapabilities": { "sessionCapabilities": can } }));
        if forks {
            table.refuse("session/fork", code);
        }
        table.answer("session/new", json!({ "sessionId": "s3" }));
        assert_eq!((table.items().last(), table.view().phase), (Some(&fresh), Phase::Ready));
    }
    // ほかの失敗なら、写すのをやめずに、もう一度試せる
    let table = Table::new();
    table.forkable("s1");
    table.turn("a", None, Some("end1"));
    let fork = table.chats.fork(table.chat, None).unwrap();
    let table = table.with(fork);
    table.start();
    let can = json!({ "sessionCapabilities": { "fork": {} } });
    table.answer("initialize", json!({ "protocolVersion": 1, "agentCapabilities": can }));
    table.refuse("session/fork", -32603);
    assert_eq!(table.view().problem.unwrap().kind, ProblemKind::Failed);
    assert_eq!(table.chats.find(fork).unwrap().notes.from, spot(Some("end1")));
}

#[test]
fn the_agent_forgets_but_the_chat_does_not() {
    let table = Table::new();
    table.forkable("s1");
    table.turn("a", None, Some("end1"));
    table.chats.send(table.chat, "b").unwrap();
    assert_eq!(table.chats.clear(table.chat), Err(ChatError::Busy));
    table.answer("session/prompt", json!({ "stopReason": "end_turn" }));
    let before = table.items();
    table.chats.clear(table.chat).unwrap();
    let cleared = Item::Note { note: Note::Cleared, name: String::new(), value: String::new() };
    assert_eq!(table.items(), [before, vec![cleared]].concat());
    assert_eq!(table.view().phase, Phase::Idle);
    table.forkable("s2");
    table.turn("c", None, None);
    // 新しい会話の側に、前の位置は無い
    assert_eq!(table.spots().into_iter().rev().take(2).collect::<Vec<_>>(), [None, None]);
}

#[test]
fn a_compaction_is_shown_with_how_much_shorter_the_chat_became() {
    let table = Table::new();
    table.ready(json!([]));
    assert_eq!(table.chats.compact(table.chat), Err(ChatError::Unable));
    let commands = json!([{ "name": "review" }, { "name": "compact", "description": "" }]);
    table.update(json!({ "sessionUpdate": "available_commands_update", "availableCommands": commands }));
    assert!(table.view().can.compact);
    let used = |used: u64| table.update(json!({ "sessionUpdate": "usage_update", "used": used, "size": 200_000 }));
    used(120_000);
    table.chats.compact(table.chat).unwrap();
    let step = |more: Value| {
        let mut update = json!({ "sessionUpdate": "compaction_update", "compactionId": "c1" });
        update.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        table.update(update);
    };
    step(json!({ "status": "in_progress" }));
    let chunk = json!({ "type": "text", "text": "要約" });
    table.update(json!({ "sessionUpdate": "compaction_summary_chunk", "compactionId": "c1", "content": chunk }));
    used(130_000);
    step(json!({ "status": "completed", "summary": [{ "type": "text", "text": "まとめ" }] }));
    used(20_000);
    used(25_000);
    let shown = |progress, summary: &str, error: &str, after| {
        let (summary, error) = (summary.into(), error.into());
        Item::Compaction(Compaction { progress, summary, error, before: Some(120_000), after })
    };
    assert_eq!(table.items(), [user("/compact"), shown(Progress::Completed, "まとめ", "", Some(20_000))]);
    table.answer("session/prompt", json!({ "stopReason": "end_turn" }));

    // 失敗と、途中で止めたもの
    let table = Table::new();
    table.ready(json!([]));
    table.chats.send(table.chat, "/compact").unwrap();
    let update = |id: &str, more: Value| {
        let mut update = json!({ "sessionUpdate": "compaction_update", "compactionId": id });
        update.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        table.update(update);
    };
    update("c1", json!({ "status": "failed", "error": "短すぎます" }));
    update("c2", json!({ "status": "in_progress" }));
    table.chats.close(table.chat).unwrap();
    let blank = Compaction {
        progress: Progress::Failed,
        summary: String::new(),
        error: "短すぎます".into(),
        before: None,
        after: None,
    };
    let stopped = Compaction { progress: Progress::Cancelled, error: String::new(), ..blank.clone() };
    assert_eq!(table.items()[1..3], [Item::Compaction(blank), Item::Compaction(stopped)]);
}
