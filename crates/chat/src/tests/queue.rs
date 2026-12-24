//! 待っている指示を、直す・並べ替える・取り消す・作業の途中で渡す。

use super::*;

impl Table {
    /// 作業の途中で、`waiting` が待っている会話。`steer` は、途中で渡せる相手か。
    fn working(steer: bool, waiting: &[&str]) -> Self {
        let table = Self::new();
        table.start();
        let hello = json!({ "protocolVersion": 1, "_meta": { "steering": { "supported": steer } } });
        table.answer("initialize", hello);
        table.answer("session/new", json!({ "sessionId": "s1" }));
        ["first"].iter().chain(waiting).for_each(|text| table.chats.send(table.chat, text).unwrap());
        table
    }

    fn queue(&self) -> Vec<(u64, String)> {
        self.view().queue.into_iter().map(|one| (one.id, one.text)).collect()
    }

    fn change(&self, change: QueueChange) -> Result<(), ChatError> {
        self.chats.change_queue(self.chat, change)
    }
}

fn texts(queue: &[(u64, String)]) -> Vec<&str> {
    queue.iter().map(|(_, text)| text.as_str()).collect()
}

#[test]
fn waiting_prompts_are_rewritten_moved_and_removed_before_they_are_sent() {
    let table = Table::working(false, &["a", "b", "c"]);
    let ids: Vec<_> = table.queue().iter().map(|(id, _)| *id).collect();
    let [a, b, c] = ids[..] else { panic!() };
    table.change(QueueChange::Move { id: c, place: 0 }).unwrap();
    table.change(QueueChange::Move { id: a, place: 9 }).unwrap();
    table.change(QueueChange::Rewrite { id: b, text: "B\n".into() }).unwrap();
    assert_eq!(texts(&table.queue()), ["c", "B", "a"]);
    assert_eq!(table.change(QueueChange::Rewrite { id: b, text: " ".into() }), Err(ChatError::Blank));
    table.change(QueueChange::Remove { id: a }).unwrap();
    assert_eq!(table.change(QueueChange::Remove { id: a }), Err(ChatError::NotWaiting));
    // 途中で渡せない相手には、渡さない
    assert!(!table.view().can.steer);
    assert_eq!(table.change(QueueChange::Deliver { id: b }), Err(ChatError::Unable));
    assert_eq!(table.chats.send_now(table.chat, "d"), Err(ChatError::Unable));
    table.answer("session/prompt", json!({ "stopReason": "end_turn" }));
    // 送ったものの番号は使い回さず、もう変えられない
    table.chats.send(table.chat, "d").unwrap();
    let queue = table.queue();
    assert_eq!(texts(&queue), ["B", "d"]);
    assert!(!ids.contains(&queue[1].0));
    assert_eq!(table.change(QueueChange::Rewrite { id: c, text: "x".into() }), Err(ChatError::NotWaiting));
    // 開き直しても、待たせたまま残る
    let table = table.reopened();
    assert_eq!(texts(&table.queue()), ["B", "d"]);
}

#[test]
fn a_prompt_being_rewritten_is_not_sent_under_the_hands_of_the_user() {
    let table = Table::working(false, &["a", "b"]);
    let (first, _) = table.queue()[0];
    let listener = table.chats.listen(table.chat, Box::new(|_| {})).unwrap();
    table.change(QueueChange::Hold { id: Some(first) }).unwrap();
    let done = || table.answer("session/prompt", json!({ "stopReason": "end_turn" }));
    done();
    // 直しているものを追い越して、次を送ることもしない
    assert_eq!((table.view().phase, table.queue().len()), (Phase::Ready, 2));
    table.change(QueueChange::Rewrite { id: first, text: "A".into() }).unwrap();
    // 直すのをやめたら、元のまま送る
    let (second, _) = table.queue()[0];
    table.change(QueueChange::Hold { id: Some(second) }).unwrap();
    assert_eq!(done()["prompt"][0]["text"], "A");
    assert_eq!(table.view().phase, Phase::Ready);
    table.change(QueueChange::Hold { id: None }).unwrap();
    assert_eq!((table.view().phase, table.queue().len()), (Phase::Working, 0));
    // 直している画面が、断りなく無くなったら、待たせ続けない
    table.chats.send(table.chat, "c").unwrap();
    let (third, _) = table.queue()[0];
    table.change(QueueChange::Hold { id: Some(third) }).unwrap();
    assert_eq!(done()["prompt"][0]["text"], "b");
    assert_eq!(table.view().phase, Phase::Ready);
    table.chats.leave(table.chat, listener);
    assert_eq!((table.view().phase, table.queue().len()), (Phase::Working, 0));
}

#[test]
fn a_prompt_is_handed_over_in_the_middle_of_the_work() {
    let table = Table::working(true, &["a", "b"]);
    assert!(table.view().can.steer);
    table.update(message("途中"));
    table.heard();
    let (_, b) = (table.queue()[0].0, table.queue()[1].0);
    table.change(QueueChange::Deliver { id: b }).unwrap();
    // 返事が来るまでは、二重に送らないように、変えさせない
    assert_eq!(table.change(QueueChange::Remove { id: b }), Err(ChatError::NotWaiting));
    let steer = table.answer("_session/steering", json!({ "outcome": "injected" }));
    assert_eq!((&steer["sessionId"], &steer["prompt"][0]["text"]), (&json!("s1"), &json!("b")));
    table.update(message("続き"));
    let steered = Item::User { text: "b".into(), spot: None, steered: true, files: None };
    assert_eq!(table.items(), [user("first"), agent("途中"), steered.clone(), agent("続き")]);
    assert_eq!(texts(&table.queue()), ["a"]);
    // 送ると同時に渡す
    table.chats.send_now(table.chat, "c").unwrap();
    table.answer("_session/steering", json!({ "outcome": "injected" }));
    assert_eq!((table.items().len(), texts(&table.queue())), (5, vec!["a"]));
    // 受け取れなければ、順番に戻る
    table.chats.send_now(table.chat, "d").unwrap();
    table.refuse("_session/steering", -32602);
    assert_eq!(texts(&table.queue()), ["a", "d"]);
}

#[test]
fn a_prompt_handed_over_just_as_the_work_ends_is_sent_next_and_only_once() {
    let table = Table::working(true, &["a"]);
    let prompt = table.heard().into_iter().rfind(|one| one["method"] == "session/prompt").unwrap();
    table.chats.send_now(table.chat, "now").unwrap();
    table.say(json!({ "id": prompt["id"], "result": { "stopReason": "end_turn" } }));
    assert_eq!((table.view().phase, table.queue().len()), (Phase::Ready, 2), "返事を待つ間に、追い越さない");
    table.answer("_session/steering", json!({ "outcome": "promptRequired", "reason": "noRunningTurn" }));
    assert_eq!(texts(&table.queue()), ["a"]);
    let sent = table.answer("session/prompt", json!({ "stopReason": "end_turn" }));
    assert_eq!(sent["prompt"][0]["text"], "now");
    // 渡している間に止めたものは、入力欄に戻す。後から受け取ったと言われても、並べない
    let table = Table::working(true, &[]);
    table.chats.send_now(table.chat, "x").unwrap();
    let asked = table.heard().into_iter().rfind(|one| one["method"] == "_session/steering").unwrap();
    assert_eq!(table.chats.stop(table.chat).unwrap(), ["x"]);
    table.say(json!({ "id": asked["id"], "result": { "outcome": "injected" } }));
    assert_eq!(table.items(), [user("first")]);
}

#[test]
fn saying_something_instead_refuses_what_was_asked() {
    for steer in [true, false] {
        let table = Table::working(steer, &["a"]);
        table.heard();
        let options = json!([
            { "optionId": "y", "name": "Yes", "kind": "allow_once" },
            { "optionId": "never", "name": "Never", "kind": "reject_always" },
            { "optionId": "n", "name": "No", "kind": "reject_once" },
        ]);
        let call = json!({ "toolCallId": "t", "title": "rm x" });
        let ask = json!({ "sessionId": "s1", "toolCall": call, "options": options });
        table.say(json!({ "id": 1, "method": "session/request_permission", "params": ask }));
        let [asked] = table.view().asks[..] else { panic!() };
        assert_eq!(table.chats.send_instead(table.chat, asked, " "), Err(ChatError::Blank));
        table.chats.send_instead(table.chat, asked, "mv にして").unwrap();
        let heard = table.heard();
        assert_eq!(heard[0]["result"]["outcome"]["optionId"], "n", "この 1 回だけを断る");
        assert_eq!(table.chats.send_instead(table.chat, asked, "x"), Err(ChatError::NotAsking));
        if steer {
            assert_eq!(heard[1]["params"]["prompt"][0]["text"], "mv にして");
        } else {
            assert_eq!(texts(&table.queue()), ["mv にして", "a"], "次に届く");
        }
    }
}
