//! サブエージェント。同じ口から、別の番号の会話として届く。

use super::*;

impl Table {
    /// 作業の途中の会話。
    fn at_work() -> Self {
        let table = Self::new();
        table.ready(json!([]));
        table.chats.send(table.chat, "first").unwrap();
        table
    }

    /// `session` の会話に、しゃべらせる。
    fn hears(&self, session: &str, update: Value) {
        self.say(json!({ "method": "session/update", "params": { "sessionId": session, "update": update } }));
    }

    /// `parent` の会話で、`child` を動かす。
    fn runs(&self, parent: &str, child: &str) {
        let state = json!({ "state": "running" });
        let can = json!({ "cancel": {} });
        let update = json!({ "sessionUpdate": "subagent_update", "sessionId": child, "title": child, "description": "調べる", "capabilities": can, "state": state });
        self.hears(parent, update);
    }

    fn ends(&self, parent: &str, child: &str, reason: &str) {
        let state = json!({ "state": "idle", "stopReason": reason });
        self.hears(parent, json!({ "sessionUpdate": "subagent_update", "sessionId": child, "state": state }));
    }

    /// `within` 番のサブエージェントの中のやり取り。
    fn inside(&self, within: u32) -> Vec<Item> {
        self.chats.items(self.chat, Some(within), u32::MAX, 100).unwrap().into_iter().map(|one| one.item).collect()
    }

    /// 会話そのものに並んでいる、サブエージェントの番号・名前・様子。
    fn team(&self) -> Vec<(u32, String, Progress)> {
        let all = self.chats.items(self.chat, None, u32::MAX, 100).unwrap();
        let one = |one: Numbered| match one.item {
            Item::Subagent(own) => Some((one.number, own.title, own.progress)),
            _ => None,
        };
        all.into_iter().filter_map(one).collect()
    }

    /// `at_work` の往復を終える。3 番は、起動と、会話を始める頼みの次。
    fn done(&self) {
        self.say(json!({ "id": 3, "result": { "stopReason": "end_turn" } }));
    }

    fn cancelled(&self) -> Vec<Value> {
        let heard = self.heard().into_iter().filter(|one| one["method"] == "session/cancel");
        heard.map(|one| one["params"]["sessionId"].clone()).collect()
    }
}

fn permission(session: &str, id: u32) -> Value {
    let options = json!([{ "optionId": "y", "name": "Yes", "kind": "allow_once" }]);
    let ask = json!({ "sessionId": session, "toolCall": { "toolCallId": "t", "title": "rm x" }, "options": options });
    json!({ "id": id, "method": "session/request_permission", "params": ask })
}

#[test]
fn a_subagent_talks_inside_the_chat_without_being_mixed_into_it() {
    let table = Table::at_work();
    let (own, theirs) = (Arc::new(Mutex::new(vec![])), Arc::new(Mutex::new(vec![])));
    let keep = |log: &Arc<Mutex<Vec<Value>>>| -> Listener {
        let log = log.clone();
        Box::new(move |change| lock(&log).push(serde_json::to_value(change).unwrap()))
    };
    table.chats.listen(table.chat, None, keep(&own)).unwrap();
    table.update(message("任せます"));
    // 動き出すまでは、並べない。先に聞いた名前は、覚えておく
    table.update(json!({ "sessionUpdate": "subagent_update", "sessionId": "c1", "title": "調査" }));
    assert_eq!(table.team(), []);
    let running = json!({ "state": "running" });
    table.update(json!({ "sessionUpdate": "subagent_update", "sessionId": "c1", "state": running }));
    let [(child, title, Progress::InProgress)] = &table.team()[..] else { panic!() };
    assert_eq!(title, "調査");
    table.chats.listen(table.chat, Some(*child), keep(&theirs)).unwrap();

    // 頼んだ文・返事・道具は、サブエージェントの中に入る。同じ番号の道具でも、親のものとは別
    let content = json!([{ "type": "text", "text": "読んで" }]);
    let told = |to: &str| json!({ "sessionUpdate": "session_message", "messageId": "m", "senderSessionId": "s1", "recipientSessionId": to, "content": content });
    table.hears("c1", told("c1"));
    table.hears("c1", told("s1"));
    let tool = |title: &str| json!({ "sessionUpdate": "tool_call", "toolCallId": "t", "title": title });
    table.update(tool("親"));
    table.hears("c1", tool("子"));
    table.hears("c1", json!({ "sessionUpdate": "tool_call_update", "toolCallId": "t", "status": "completed" }));
    table.hears("c1", message("分かり"));
    table.hears("c1", message("ました"));
    let name = json!({ "sessionUpdate": "session_info_update", "title": "子の名前" });
    table.hears("c1", name);
    let model = json!([{ "id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": "h", "options": [{ "value": "h", "name": "Haiku" }] }]);
    table.hears("c1", json!({ "sessionUpdate": "config_option_update", "configOptions": model }));
    table.update(message("続き"));

    let [_, _, Item::Subagent(one), Item::Tool(parent), last] = &table.items()[..] else { panic!() };
    assert_eq!((one.model.as_str(), parent.title.as_str(), last), ("Haiku", "親", &agent("続き")));
    assert_eq!((table.view().title.as_str(), table.view().options.len()), ("first", 0), "親の値は変わらない");
    let [told, Item::Tool(tool), said] = &table.inside(*child)[..] else { panic!() };
    assert_eq!((told, said, tool.progress), (&user("読んで"), &agent("分かりました"), Progress::Completed));
    // 画面には、見ているほうのものだけが届く
    let texts = |log: &Mutex<Vec<Value>>| lock(log).iter().filter(|one| one.get("text").is_some()).count();
    assert_eq!((texts(&own), texts(&theirs)), (0, 1));
    assert!(lock(&own).iter().all(|one| one["item"]["item"]["text"] != "分かり"));

    table.ends("s1", "c1", "end_turn");
    table.done();
    assert_eq!((table.team()[0].2, table.status(false).0), (Progress::Completed, Some(Status::Done)));
    // 開き直しても、分かれたまま。続きの知らせが届いても、二重に並べない
    let child = *child;
    let table = table.reopened();
    assert_eq!((table.items().len(), table.inside(child).len()), (6, 3));
    table.start();
    table.answer("initialize", json!({ "protocolVersion": 1, "agentCapabilities": { "loadSession": true } }));
    table.runs("s1", "c1");
    table.hears("c1", message("前の返事"));
    table.answer("session/load", json!({}));
    assert_eq!((table.items().len(), table.inside(child).len()), (6, 3), "前のやり取りは、もうある");
    table.runs("s1", "c1");
    table.hears("c1", message("もう 1 回"));
    assert_eq!((table.team().len(), table.inside(child).len()), (1, 4));
}

#[test]
fn what_a_subagent_asks_is_answered_from_the_chat() {
    let table = Table::at_work();
    table.runs("s1", "c1");
    // サブエージェントが作ったものは、その中に並ぶ
    table.runs("c1", "c2");
    let (child, ..) = table.team()[0].clone();
    let grandchild = table.view().subagents[1].clone();
    assert_eq!((grandchild.within, table.team().len()), (Some(child), 1));
    table.say(permission("c2", 1));
    table.say(permission("typo", 2));
    assert_eq!(table.heard().last().unwrap()["error"]["code"], -32601, "知らない会話のものには答えない");
    let view = table.view();
    let [ask, tool] = &view.asked[..] else { panic!() };
    assert_eq!(
        (view.asks.as_slice(), ask.number, ask.within),
        (&[ask.number][..], ask.number, Some(grandchild.number))
    );
    assert!(matches!(&tool.item, Item::Tool(tool) if tool.title == "rm x"));
    assert_eq!(table.status(false), (Some(Status::Blocked), Some("rm x".into())));
    // 親の往復が終わっても、答えを待っている
    table.done();
    assert_eq!((table.status(false).0, table.view().phase), (Some(Status::Blocked), Phase::Ready));
    table.chats.answer(table.chat, ask.number, &json!("y")).unwrap();
    assert_eq!(table.heard()[0]["result"]["outcome"]["optionId"], "y");
    // 裏で続いている間は、作業中。全部終わると、終わったことが分かる
    let changes = table.chats.front(table.chat, false).changes;
    assert_eq!((table.status(false).0, table.chats.is_busy(table.chat)), (Some(Status::Working), true));
    table.ends("c1", "c2", "end_turn");
    table.ends("s1", "c1", "error");
    assert_eq!((table.team()[0].2, table.status(false).0), (Progress::Failed, Some(Status::Done)));
    assert_eq!(table.chats.front(table.chat, false).changes, changes + 1);
}

#[test]
fn subagents_are_stopped_one_by_one_or_with_the_chat() {
    let table = Table::at_work();
    ["c1", "c2"].iter().for_each(|child| table.runs("s1", child));
    let [(first, ..), (second, ..)] = &table.team()[..] else { panic!() };
    table.say(permission("c1", 1));
    table.heard();
    table.chats.stop_subagent(table.chat, *first).unwrap();
    let heard = table.heard();
    assert_eq!(heard[0]["result"]["outcome"]["outcome"], "cancelled");
    assert_eq!((heard[1]["method"].as_str(), &heard[1]["params"]["sessionId"]), (Some("session/cancel"), &json!("c1")));
    table.ends("s1", "c1", "cancelled");
    assert_eq!(table.chats.stop_subagent(table.chat, *first), Err(ChatError::Unable));
    assert_eq!((table.view().phase, table.view().subagents[0].number), (Phase::Working, *second));
    // 止められると名乗っていないものは、止めない
    table.update(json!({ "sessionUpdate": "subagent_update", "sessionId": "c2", "capabilities": null }));
    assert_eq!(table.chats.stop_subagent(table.chat, *second), Err(ChatError::Unable));
    // 全部を止めると、動いているものも止まる
    table.chats.stop(table.chat).unwrap();
    assert_eq!((table.cancelled(), table.team()[1].2), (vec![json!("c2"), json!("s1")], Progress::Cancelled));
}

#[test]
fn what_runs_behind_a_finished_turn_ends_with_the_app_and_holds_up_nothing() {
    let behind = || {
        let table = Table::at_work();
        table.runs("s1", "c1");
        table.update(
            json!({ "sessionUpdate": "tool_call", "toolCallId": "t", "title": "npm run dev", "status": "in_progress" }),
        );
        table.hears("c1", message("調べて"));
        table.done();
        // 往復が終わっても、書いている途中の発言は続く
        table.hears("c1", message("います"));
        assert_eq!(table.inside(table.team()[0].0), [agent("調べています")]);
        table.chats.switch(table.chat, "other", String::new()).unwrap();
        assert_eq!((table.view().agent.as_str(), table.view().next.as_deref()), ("x", Some("other")));
        table
    };
    let tools = |table: &Table| {
        let tool = |item| if let Item::Tool(tool) = item { Some(tool.progress) } else { None };
        table.items().into_iter().filter_map(tool).collect::<Vec<_>>()
    };
    // 止めると、待っていた切り替えが進む
    let table = behind();
    assert_eq!(tools(&table), [Progress::InProgress]);
    table.chats.stop(table.chat).unwrap();
    assert_eq!((table.view().agent.as_str(), table.view().next), ("other", None));
    // アプリを終えても同じ。開き直したときには、もう止まっている
    let table = behind().reopened();
    assert_eq!((table.view().agent.as_str(), table.view().next), ("other", None));
    assert_eq!((table.team()[0].2, tools(&table)), (Progress::Cancelled, vec![Progress::Cancelled]));
    assert_eq!(table.chats.due(), [], "開いただけでは、動かさない");
}
