//! 途中で相手を替える・別の会話に引き継ぐ。

use super::*;

impl Table {
    /// 起動して、`session` の会話を始める。
    fn opens(&self, session: &str) {
        self.start();
        let can = json!({ "sessionCapabilities": { "fork": {}, "resume": {} } });
        self.answer("initialize", json!({ "protocolVersion": 1, "agentCapabilities": can }));
        self.answer("session/new", json!({ "sessionId": session }));
    }

    /// 指示を 1 つ送って、終える。返すのは、渡した文（要点があれば、その後ろに指示）。
    fn asks(&self, text: &str, reply: &str) -> Vec<String> {
        self.chats.send(self.chat, text).unwrap();
        let params = self.heard().into_iter().rfind(|one| one["method"] == "session/prompt").unwrap();
        let session = &params["params"]["sessionId"];
        self.say(json!({ "method": "session/update", "params": { "sessionId": session, "update": message(reply) } }));
        self.say(json!({ "id": params["id"], "result": { "stopReason": "end_turn" } }));
        let blocks = params["params"]["prompt"].as_array().unwrap();
        blocks.iter().map(|block| block["text"].as_str().unwrap().to_owned()).collect()
    }

    fn switch(&self, agent: &str) {
        self.chats.switch(self.chat, agent, "説明".into()).unwrap();
    }

    fn agent(&self) -> String {
        self.chats.find(self.chat).unwrap().agent
    }
}

#[test]
fn a_new_agent_is_told_what_was_said_with_the_next_prompt() {
    let table = Table::new();
    table.opens("s1");
    table.asks("直して", "直しました");
    table.switch("other");
    let view = table.view();
    assert_eq!((view.agent.as_str(), view.phase, view.briefing), ("other", Phase::Idle, true));
    assert_eq!((table.chats.due(), table.chats.due()), (vec![(table.chat, Due::Start)], vec![]), "動かすのは 1 回だけ");
    let switched = Item::Note { note: Note::Switched, name: "other".into(), value: "x".into() };
    assert_eq!(table.items().last(), Some(&switched));
    // 開き直しても、新しい相手のまま、新しい会話として始まる
    let table = table.reopened();
    table.opens("s2");
    // コマンドには付けない
    assert_eq!(table.asks("/compact", "はい"), ["/compact"]);
    assert_eq!(table.asks("続けて", "はい"), ["説明\n\n> 直して\n\n直しました", "続けて"]);
    assert_eq!(table.asks("次", "はい"), ["次"], "1 回だけ渡す");
    assert!(!table.view().briefing);
    // 渡した指示の前まで戻すと、また渡す。相手を替える前まで戻すと、前の相手に戻る
    let number = |text: &str| {
        let all = table.chats.items(table.chat, None, u32::MAX, 100).unwrap();
        all.into_iter().find(|one| matches!(&one.item, Item::User { text: own, .. } if own == text)).unwrap().number
    };
    let back = |aim| table.chats.move_to(table.chat, "/w", aim, None);
    assert_eq!(back(Aim::Before(number("次"))), Err(ChatError::Unable), "位置を知らされていない");
    back(Aim::Before(number("/compact"))).unwrap();
    assert_eq!((table.agent().as_str(), table.view().briefing), ("other", true));
    back(Aim::Before(number("直して"))).unwrap();
    assert_eq!((table.agent().as_str(), table.view().briefing), ("x", false));
    back(Aim::Undo).unwrap();
    assert_eq!((table.agent().as_str(), table.view().briefing), ("other", true));
}

#[test]
fn an_agent_is_changed_after_the_work_and_what_waits_goes_to_the_new_one() {
    let table = Table::new();
    table.opens("s1");
    table.chats.send(table.chat, "a").unwrap();
    table.switch("other");
    assert_eq!((table.agent().as_str(), table.view().next.as_deref()), ("x", Some("other")));
    // やめるのは、今の相手を選び直すだけ
    table.switch("x");
    assert_eq!(table.view().next, None);
    table.switch("other");
    table.chats.send(table.chat, "b").unwrap();
    table.answer("session/prompt", json!({ "stopReason": "end_turn" }));
    assert_eq!((table.agent().as_str(), table.view().queue.len()), ("other", 1));
    assert!(table.heard().iter().all(|one| one["method"] != "session/prompt"), "前の相手には送らない");
    assert_eq!(table.chats.due(), [(table.chat, Due::Start)]);
    table.opens("s2");
    let prompt = table.heard().into_iter().rfind(|one| one["method"] == "session/prompt").unwrap();
    assert_eq!(prompt["params"]["prompt"][1]["text"], "b");
    // 替える前の所からの分岐は、前の相手と続ける
    table.say(json!({ "id": prompt["id"], "result": { "stopReason": "end_turn" } }));
    let [_, Item::End { .. }, Item::Note { .. }, ..] = &table.items()[..] else { panic!() };
    assert_eq!(table.chats.fork(table.chat, Some(1)), Err(ChatError::Unable), "位置を知らされていない");
    let fork = table.chats.fork(table.chat, None).unwrap();
    assert_eq!(table.chats.find(fork).unwrap().agent, "other");
}

#[test]
fn a_long_chat_is_handed_over_from_its_newest_end() {
    let table = Table::new();
    table.opens("s1");
    table.asks("初めの頼み", "はい");
    for n in 0..20 {
        table.asks(&format!("{n} 番"), &"長い返事。".repeat(300));
    }
    let new = table.chats.hand(table.chat, "other", "説明".into()).unwrap();
    let view = table.chats.view(new).unwrap();
    assert_eq!((view.origin, view.born, view.briefing), (Some(table.chat), Born::Handed, true));
    assert_eq!(view.title, "");
    let table = Table { chat: new, ..table };
    table.opens("s2");
    let told = table.asks("続けて", "はい");
    let brief = &told[0];
    assert!(brief.starts_with("説明\n\n> 初めの頼み\n\n…\n\n") && brief.contains("> 19 番"), "{brief:.200}");
    assert!(!brief.contains("> 1 番\n") && brief.len() < 60_000);
    // 要約してあれば、その前は渡さない
    let table = Table::new();
    table.opens("s1");
    table.asks("前", "はい");
    let summary = json!([{ "type": "text", "text": "まとめ" }]);
    table.chats.send(table.chat, "後").unwrap();
    let compaction =
        json!({ "sessionUpdate": "compaction_update", "compactionId": "c", "status": "completed", "summary": summary });
    table.update(compaction);
    table.answer("session/prompt", json!({ "stopReason": "end_turn" }));
    table.switch("other");
    table.opens("s2");
    assert_eq!(table.asks("続けて", "はい")[0], "説明\n\nまとめ");
}

#[test]
fn a_question_on_the_side_starts_from_what_was_said_without_stopping_the_work() {
    let table = Table::new();
    table.opens("s1");
    let at = |id: &str| json!({ "sessionUpdate": "cursor_update", "cursorId": id, "anchor": { "position": "after" }, "capabilities": { "fork": {} } });
    table.chats.send(table.chat, "a").unwrap();
    table.update(message("はい"));
    table.update(at("after a"));
    table.answer("session/prompt", json!({ "stopReason": "end_turn" }));
    table.chats.send(table.chat, "b").unwrap();
    let side = table.chats.aside(table.chat, "説明".into()).unwrap();
    let view = table.chats.view(side).unwrap();
    assert_eq!((view.origin, view.born, view.briefing), (Some(table.chat), Born::Side, false));
    assert_eq!((table.view().phase, table.chats.items(side, None, u32::MAX, 9).unwrap()), (Phase::Working, vec![]));
    // 終わった所までを写して始める。写せない相手なら、要点を渡す
    let table = Table { chat: side, ..table };
    for fork in [true, false] {
        table.chats.close(side).unwrap();
        table.start();
        let can = if fork { json!({ "fork": {} }) } else { json!({}) };
        table
            .answer("initialize", json!({ "protocolVersion": 1, "agentCapabilities": { "sessionCapabilities": can } }));
        if fork {
            let asked = table.heard().into_iter().next().unwrap();
            assert_eq!(
                (&asked["params"]["sessionId"], &asked["params"]["cursorId"]),
                (&json!("s1"), &json!("after a"))
            );
        }
    }
    table.answer("session/new", json!({ "sessionId": "s2" }));
    assert_eq!(table.asks("何?", "はい")[0], "説明\n\n> a\n\nはい");
}

#[test]
fn an_agent_changed_while_it_starts_does_not_leave_the_prompt_behind() {
    let table = Table::new();
    table.start();
    table.chats.send(table.chat, "a").unwrap();
    table.switch("other");
    assert_eq!((table.agent().as_str(), table.view().next.as_deref()), ("x", Some("other")));
    let first = lock(&table.fakes.0)[0].heard.clone();
    table.answer("initialize", json!({ "protocolVersion": 1, "agentCapabilities": {} }));
    table.answer("session/new", json!({ "sessionId": "s1" }));
    assert_eq!((table.agent().as_str(), table.view().next, table.view().queue.len()), ("other", None, 1));
    assert!(lock(&first).iter().all(|one| one["method"] != "session/prompt"), "前の相手には送らない");
    // タブの印は、動かした後でも替える
    table.start();
    assert_eq!(table.chats.due(), [(table.chat, Due::Start)]);
    table.answer("initialize", json!({ "protocolVersion": 1, "agentCapabilities": {} }));
    table.answer("session/new", json!({ "sessionId": "s2" }));
    assert_eq!(table.answer("session/prompt", json!({ "stopReason": "end_turn" }))["prompt"][0]["text"], "a");
}

#[test]
fn what_was_chosen_for_an_agent_is_used_again_when_it_comes_back() {
    let table = Table::new();
    let mode = |value: &str| json!([select("mode", value, &["ask", "plan"])]);
    table.ready(mode("ask"));
    table.chats.choose(table.chat, "mode", json!("plan")).unwrap();
    table.answer("session/set_config_option", json!({ "configOptions": mode("plan") }));
    table.asks("a", "はい");
    table.switch("other");
    assert_eq!(table.view().options, []);
    // 引き継いだ会話も、替える前まで戻した会話も、絞った権限のまま
    let new = table.chats.hand(table.chat, "x", String::new()).unwrap();
    assert_eq!(table.chats.view(new).unwrap().options[0].value, "plan");
    table.chats.move_to(table.chat, "/w", Aim::Before(1), None).unwrap();
    assert_eq!((table.agent().as_str(), &table.view().options[0].value), ("x", &json!("plan")));
}
