//! 契約の枠を使い切ったとき。

use super::*;

impl Table {
    /// 指示を断られるまで進める。
    fn runs_out(&self, resets: Option<&str>) {
        let asked = self.heard().into_iter().rfind(|one| one["method"] == "session/prompt").unwrap();
        let data = json!({ "poolId": "plan", "resetsAt": resets });
        self.say(json!({ "id": asked["id"], "error": { "code": -32003, "message": "limit", "data": data } }));
    }

    fn quota(&self) -> Quota {
        self.view().quota.unwrap()
    }
}

#[test]
fn work_goes_on_after_the_limit_resets_if_asked_to() {
    let table = Table::new();
    table.ready(json!([]));
    ["a", "b"].iter().for_each(|text| table.chats.send(table.chat, text).unwrap());
    table.runs_out(Some("2100-01-02T03:04:05.678+09:00"));
    let resets = Some(4_102_509_845);
    assert_eq!(table.quota(), Quota { resets, ..Quota::default() });
    let Some(Item::End { result: End::Quota, .. }) = table.items().pop() else { panic!() };
    // 自動で続けるかは、つなぐ側が、設定で決める
    assert_eq!((table.chats.due(), table.chats.due()), (vec![(table.chat, Due::RanOut)], vec![]));
    table.chats.wait_for_quota(table.chat, true).unwrap();
    assert_eq!(table.quota().retry, Some(4_102_509_845 + 20));
    // 開き直しても、覚えている。やめることもできる
    let table = table.reopened();
    assert_eq!((table.quota().retry.is_some(), table.chats.due()), (true, vec![]));
    table.chats.wait_for_quota(table.chat, false).unwrap();
    assert_eq!((table.quota().auto, table.quota().retry), (false, None));

    // 戻る時刻が分からなければ、少しずつ間を空けて試し、だめなら諦める
    table.start();
    table.answer("initialize", json!({ "protocolVersion": 1, "agentCapabilities": { "loadSession": true } }));
    table.answer("session/load", json!({}));
    table.chats.resume(table.chat, "").unwrap();
    table.runs_out(None);
    table.chats.wait_for_quota(table.chat, true).unwrap();
    for tries in 2..=4 {
        let waits = [0, 5, 15, 15, 15][tries - 1] * 60;
        let left = table.quota().retry.unwrap() - crate::session::now();
        assert!((waits - 2..=waits).contains(&left), "{tries}: {left}");
        table.chats.go_on(table.chat, "続けて").unwrap();
        assert_eq!(table.items().last(), Some(&user("続けて")));
        table.runs_out(None);
    }
    assert_eq!((table.quota().auto, table.quota().retry), (false, None));
    // 利用者が送って、進めば、消える
    table.chats.send(table.chat, "c").unwrap();
    table.answer("session/prompt", json!({ "stopReason": "end_turn" }));
    assert_eq!(table.view().quota, None);
    assert_eq!(table.chats.wait_for_quota(table.chat, true), Err(ChatError::Unable));
}

#[test]
fn a_chat_cut_off_by_quitting_can_go_on_by_itself() {
    let table = Table::new();
    table.ready(json!([]));
    ["a", "b"].iter().for_each(|text| table.chats.send(table.chat, text).unwrap());
    let table = table.reopened();
    assert_eq!(table.chats.due(), [(table.chat, Due::Interrupted)]);
    table.chats.go_on(table.chat, "続けて").unwrap();
    table.start();
    table.answer("initialize", json!({ "protocolVersion": 1, "agentCapabilities": { "loadSession": true } }));
    table.answer("session/load", json!({}));
    assert_eq!(
        (table.items().last(), table.view().queue.len()),
        (Some(&user("続けて")), 1),
        "待っていたものは、その後"
    );
}

#[test]
fn going_on_by_itself_is_called_off_when_the_chat_takes_another_way() {
    type Turn = fn(&Chats, ChatId) -> Result<(), ChatError>;
    let ways: [Turn; 3] = [
        |chats, chat| chats.move_to(chat, "/w", Aim::Before(1), None).map(drop),
        |chats, chat| chats.clear(chat),
        |chats, chat| chats.switch(chat, "other", String::new()),
    ];
    for way in ways {
        let table = Table::new();
        table.ready(json!([]));
        table.chats.send(table.chat, "a").unwrap();
        table.runs_out(None);
        table.chats.wait_for_quota(table.chat, true).unwrap();
        assert!(table.quota().retry.is_some());
        way(&table.chats, table.chat).unwrap();
        assert_eq!(table.view().quota, None);
    }
}
