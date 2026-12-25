//! 会話に残さない値。

use super::*;

const VALUE: &str = "sk-0123456789abcdef";

#[test]
fn a_hidden_value_is_not_kept_even_if_it_arrives_in_pieces() {
    let table = Table::new();
    table.ready(json!([]));
    table.chats.hide(&[VALUE.into()]);
    table.chats.send(table.chat, "使って").unwrap();
    table.update(message(&format!("鍵は {VALUE} で、")));
    table.update(message(&VALUE[..8]));
    table.update(message(&VALUE[8..]));
    table.update(message("。"));
    let call = |more: Value| {
        let mut update = json!({ "sessionUpdate": "tool_call_update", "toolCallId": "t" });
        update.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        table.update(update);
    };
    call(json!({ "sessionUpdate": "tool_call", "title": format!("echo {VALUE}"), "rawInput": { "command": VALUE } }));
    for piece in [&VALUE[..8], &VALUE[8..]] {
        call(json!({ "_meta": { "terminal_output_delta": { "data": piece } } }));
    }
    table.chats.save().unwrap();
    let [_, said, Item::Tool(tool)] = &table.items()[..] else { panic!("{:?}", table.items()) };
    assert_eq!(*said, agent("鍵は •••••• で、••••••。"));
    assert_eq!(tool.title, "echo ••••••");
    let detail = table.chats.detail(table.chat, 3).unwrap().unwrap();
    assert_eq!((detail.log.as_str(), &detail.input), ("••••••", &json!({ "command": "••••••" })));
    let kept = format!("{:?}", lock(&table.memory.items));
    assert!(!kept.contains(VALUE) && !kept.contains(&VALUE[8..]), "{kept}");
    // 終わり際の説明にも
    table.end(Exit { code: Some(1), said: format!("bad key {VALUE}") });
    let Some(Item::End { detail, .. }) = table.items().pop() else { panic!() };
    assert_eq!(detail, "bad key ••••••");
}

#[test]
fn asking_for_a_secret_ends_when_the_agent_stops() {
    let table = Table::new();
    table.ready(json!([]));
    thread::scope(|scope| {
        let asked = scope.spawn(|| table.chats.ask_secret(table.chat, "KEY", "", Duration::from_secs(60)));
        while table.view().secrets.is_empty() {
            thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(table.status(false), (Some(Status::Blocked), Some("KEY".into())));
        table.chats.close(table.chat).unwrap();
        assert_eq!(asked.join().unwrap(), Ok(None));
    });
    assert!(table.view().secrets.is_empty());
}

#[test]
fn a_value_cut_off_halfway_is_not_kept_either() {
    let table = Table::new();
    table.ready(json!([]));
    table.chats.hide(&[VALUE.into()]);
    table.chats.send(table.chat, "使って").unwrap();
    let half = &VALUE[..12];
    let call = json!({ "sessionUpdate": "tool_call", "toolCallId": "t", "title": "cat", "_meta": { "terminal_output_delta": { "data": format!("PW={half}") } } });
    table.update(call);
    table.update(message("鍵は "));
    table.update(message(half));
    let compaction = |more: Value| {
        let mut update = json!({ "sessionUpdate": "compaction_update", "compactionId": "c" });
        update.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        table.update(update);
    };
    compaction(json!({ "status": "in_progress" }));
    for piece in ["要点: ", half] {
        let content = json!({ "type": "text", "text": piece });
        compaction(json!({ "sessionUpdate": "compaction_summary_chunk", "content": content }));
    }
    let kept = || format!("{:?}", lock(&table.memory.items));
    // 1 秒ごとの保存が、届いている途中に当たっても
    table.chats.save().unwrap();
    assert!(!kept().contains(half), "{}", kept());
    table.answer("session/prompt", json!({ "stopReason": "cancelled" }));
    assert!(!kept().contains(half), "{}", kept());
    let items = table.items();
    let [_, Item::Tool(_), said, Item::Compaction(compaction), ..] = &items[..] else { panic!("{items:?}") };
    assert_eq!((said, compaction.summary.as_str()), (&agent("鍵は ••••••"), "要点: ••••••"));
    assert_eq!(table.chats.detail(table.chat, 2).unwrap().unwrap().log, "PW=••••••");
}

#[test]
fn a_secret_asked_for_again_or_after_a_stop_does_not_wait_in_vain() {
    let table = Table::new();
    table.ready(json!([]));
    let waiting = |count: usize| {
        while table.view().secrets.len() != count {
            thread::sleep(Duration::from_millis(2));
        }
        table.view().secrets
    };
    let ask = |name: &str| table.chats.ask_secret(table.chat, name, "何\u{202e}に", Duration::from_secs(60));
    thread::scope(|scope| {
        let first = scope.spawn(|| ask("K\u{200b}EY\n1"));
        assert_eq!((waiting(1)[0].name.as_str(), waiting(1)[0].detail.as_str()), ("KEY 1", "何に"));
        // 時間切れなどで、伝えずに終わった後の、頼み直し
        let again = scope.spawn(|| ask("KEY 1"));
        assert_eq!(first.join().unwrap(), Ok(None));
        assert_eq!(waiting(1).len(), 1);
        table.chats.stop(table.chat).unwrap();
        assert_eq!(again.join().unwrap(), Ok(None));
    });
}
