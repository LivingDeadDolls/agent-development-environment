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
