//! 画面に見せるもの: 会話の長さ・画像・会話の中の検索。

use super::*;

fn usage(used: u64, size: u64, cost: Option<f64>) -> Value {
    let cost = cost.map(|amount| json!({ "amount": amount, "currency": "USD" }));
    json!({ "sessionUpdate": "usage_update", "used": used, "size": size, "cost": cost })
}

#[test]
fn the_length_of_a_chat_stays_until_the_agent_forgets_it() {
    let table = Table::new();
    table.ready(json!([]));
    assert_eq!(table.view().usage, None);
    table.update(usage(10, 100, Some(0.5)));
    // 費用が書かれていなければ、前のまま。使える長さが分からないものは、出さない
    table.update(usage(20, 100, None));
    table.update(usage(30, 0, None));
    let known = Some(Usage { used: 20, size: 100, cost: Some(Cost { amount: 0.5, currency: "USD".into() }) });
    assert_eq!(table.view().usage, known);
    let table = table.reopened();
    assert_eq!(table.view().usage, known);
    table.chats.clear(table.chat).unwrap();
    assert_eq!(table.view().usage, None);
}

#[test]
fn a_picture_in_a_reply_is_kept_apart_from_the_words() {
    let table = Table::new();
    table.ready(json!([]));
    table.chats.send(table.chat, "描いて").unwrap();
    table.update(message("描きました"));
    let picture = json!({ "type": "image", "mimeType": "image/png", "data": "eA==" });
    table.update(json!({ "sessionUpdate": "agent_message_chunk", "content": picture }));
    table.update(message("どうですか"));
    let drawn = Item::Image { mime: "image/png".into() };
    assert_eq!(table.items(), [user("描いて"), agent("描きました"), drawn, agent("どうですか")]);
    // 中身は大きいので、見るときにだけ読む
    let content = vec![Content::Image { mime: "image/png".into(), data: "eA==".into() }];
    let detail = Some(Detail { content, ..Detail::default() });
    assert_eq!(table.chats.detail(table.chat, 3), Ok(detail.clone()));
    let table = table.reopened();
    assert_eq!(table.chats.detail(table.chat, 3), Ok(detail));
}

#[test]
fn what_is_sought_is_found_however_old_it_is() {
    let table = Table::new();
    table.ready(json!([]));
    table.chats.send(table.chat, "初めの指示").unwrap();
    for i in 0..1200 {
        let title = if i % 400 == 0 { "npm run Build" } else { "ls" };
        table.update(json!({ "sessionUpdate": "tool_call", "toolCallId": format!("t{i}"), "title": title }));
    }
    table.update(message("**build** が"));
    // 届いたばかりで、まだ保存していないものも見つかる
    table.update(message("通りました"));
    let found = |text: &str, most| -> Vec<u32> {
        table.chats.search(table.chat, text, most).unwrap().into_iter().map(|one| one.number).collect()
    };
    assert_eq!(found("初めの", 9), [1]);
    assert_eq!(found("build", 9), [2, 402, 802, 1202]);
    assert_eq!(found("build", 2), [802, 1202]);
    assert_eq!(found("buildが通り", 9), [1202]);
    assert_eq!(found("無い言葉", 9), [0; 0]);
}
