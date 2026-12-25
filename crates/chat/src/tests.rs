mod draft;
mod secret;

use std::{sync::Weak, thread};

use super::*;

mod branch;
mod handoff;
mod queue;
mod quota;
mod rewind;
mod shown;
mod team;

type Kept = BTreeMap<(ChatId, u32), (Item, Option<Detail>)>;

/// 手元だけの保存先。`full` の間は、書けない。
#[derive(Default)]
struct Memory {
    chats: Mutex<BTreeMap<ChatId, Chat>>,
    items: Mutex<Kept>,
    /// 戻して取っておいたもの（まとまりの番号）
    aside: Mutex<BTreeMap<(ChatId, u32), u32>>,
    /// サブエージェントの中のもの（そのサブエージェントの番号）
    within: Mutex<BTreeMap<(ChatId, u32), u32>>,
    bodies: Mutex<BTreeMap<(ChatId, u32), Body>>,
    full: Mutex<bool>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap()
}

impl ChatRepository for Memory {
    fn load(&self) -> Result<Vec<Chat>, StoreError> {
        Ok(lock(&self.chats).values().cloned().collect())
    }
    fn add(&self, task: TaskId, agent: &str) -> Result<ChatId, StoreError> {
        let mut chats = lock(&self.chats);
        let id = ChatId(chats.keys().last().map_or(1, |last| last.0 + 1));
        chats.insert(id, Chat { id, task, agent: agent.into(), notes: Notes::default(), last: 0 });
        Ok(id)
    }
    fn save(&self, chat: ChatId, notes: &Notes, items: &[Written]) -> Result<(), StoreError> {
        if *lock(&self.full) {
            return Err(StoreError::Full);
        }
        // 保存先を通るものは、読み戻せる形でなければならない
        let notes: Notes = serde_json::from_str(&serde_json::to_string(notes).unwrap()).unwrap();
        let mut chats = lock(&self.chats);
        let Some(kept) = chats.get_mut(&chat) else { return Ok(()) };
        kept.notes = notes;
        for Written { number, within, item, detail } in items {
            let item: Item = serde_json::from_str(&serde_json::to_string(item).unwrap()).unwrap();
            kept.last = kept.last.max(*number);
            let mut all = lock(&self.items);
            let before = all.get(&(chat, *number)).and_then(|(_, detail)| detail.clone());
            all.insert((chat, *number), (item, detail.cloned().or(before)));
            if let Some(within) = within {
                lock(&self.within).insert((chat, *number), *within);
            }
        }
        Ok(())
    }
    fn items(&self, chat: ChatId, within: Option<u32>, before: u32, count: u32) -> Result<Vec<Numbered>, StoreError> {
        let numbers: Vec<_> =
            lock(&self.items).range((chat, 0)..(chat, before)).map(|((_, number), _)| *number).collect();
        let all = numbers.into_iter().filter_map(|number| self.item(chat, number).unwrap());
        let own: Vec<_> = all.filter(|one| one.within == within).collect();
        Ok(own[own.len().saturating_sub(count as usize)..].to_vec())
    }
    fn item(&self, chat: ChatId, number: u32) -> Result<Option<Numbered>, StoreError> {
        let key = (chat, number);
        if lock(&self.aside).contains_key(&key) {
            return Ok(None);
        }
        let within = lock(&self.within).get(&key).copied();
        Ok(lock(&self.items).get(&key).map(|(item, _)| Numbered { number, within, item: item.clone() }))
    }
    fn detail(&self, chat: ChatId, number: u32) -> Result<Option<Detail>, StoreError> {
        Ok(lock(&self.items).get(&(chat, number)).and_then(|(_, detail)| detail.clone()))
    }
    fn fork(&self, chat: ChatId, last: u32, notes: &Notes) -> Result<ChatId, StoreError> {
        let Chat { task, agent, .. } = lock(&self.chats)[&chat].clone();
        let id = self.add(task, &agent)?;
        let new = Chat { id, task, agent, notes: notes.clone(), last };
        lock(&self.chats).insert(id, new);
        let copied: Vec<_> = {
            let all = lock(&self.items);
            let own = all.range((chat, 0)..=(chat, last));
            own.map(|((_, number), one)| ((id, *number), one.clone())).collect()
        };
        lock(&self.items).extend(copied);
        let within: Vec<_> =
            lock(&self.within).range((chat, 0)..=(chat, last)).map(|(key, own)| (key.1, *own)).collect();
        lock(&self.within).extend(within.into_iter().map(|(number, own)| ((id, number), own)));
        let bodies: Vec<_> =
            lock(&self.bodies).range((chat, 0)..=(chat, u32::MAX)).map(|(key, body)| (key.1, body.clone())).collect();
        lock(&self.bodies).extend(bodies.into_iter().map(|(number, body)| ((id, number), body)));
        Ok(id)
    }
    fn set_agent(&self, chat: ChatId, agent: &str) -> Result<(), StoreError> {
        lock(&self.chats).get_mut(&chat).unwrap().agent = agent.into();
        Ok(())
    }
    fn swap(&self, chat: ChatId, notes: &Notes, Swap { from, to, group, back }: Swap) -> Result<(), StoreError> {
        let mut aside = lock(&self.aside);
        let leaving: Vec<_> = lock(&self.items).range((chat, from)..=(chat, to)).map(|(key, _)| *key).collect();
        for key in leaving {
            aside.entry(key).or_insert(group);
        }
        aside.retain(|(of, _), own| *of != chat || Some(*own) != back);
        lock(&self.chats).get_mut(&chat).unwrap().notes = notes.clone();
        Ok(())
    }
    fn remove(&self, chat: ChatId) -> Result<(), StoreError> {
        lock(&self.chats).remove(&chat);
        lock(&self.items).retain(|(of, _), _| *of != chat);
        lock(&self.bodies).retain(|(of, _), _| *of != chat);
        Ok(())
    }
    fn sent(&self, chat: ChatId, before: u32, count: u32) -> Result<Vec<Numbered>, StoreError> {
        let mut all = self.items(chat, None, before, u32::MAX)?;
        all.retain(|one| matches!(one.item, Item::User { .. }));
        Ok(all.split_off(all.len().saturating_sub(count as usize)))
    }
    fn put_body(&self, chat: ChatId, id: u32, body: &Body) -> Result<(), StoreError> {
        lock(&self.bodies).insert((chat, id), body.clone());
        Ok(())
    }
    fn body(&self, chat: ChatId, id: u32) -> Result<Option<Body>, StoreError> {
        Ok(lock(&self.bodies).get(&(chat, id)).cloned())
    }
    fn small(&self, chat: ChatId, id: u32) -> Result<Option<String>, StoreError> {
        Ok(self.body(chat, id)?.map(|body| body.small))
    }
    fn remove_body(&self, chat: ChatId, id: u32) -> Result<(), StoreError> {
        lock(&self.bodies).remove(&(chat, id));
        Ok(())
    }
    fn move_bodies(&self, from: ChatId, to: ChatId) -> Result<(), StoreError> {
        let mut bodies = lock(&self.bodies);
        *bodies = std::mem::take(&mut *bodies)
            .into_iter()
            .map(|((of, id), body)| ((if of == from { to } else { of }, id), body))
            .collect();
        Ok(())
    }
}

/// 起動したエージェント 1 つの、届いた行と、しゃべらせる口。
struct Started {
    heard: Arc<Mutex<Vec<Value>>>,
    say: OnLine,
    end: Option<OnExit>,
    alive: Weak<()>,
}

#[derive(Clone, Default)]
struct Fakes(Arc<Mutex<Vec<Started>>>);

struct Fake {
    heard: Arc<Mutex<Vec<Value>>>,
    _alive: Arc<()>,
}

impl Agent for Fake {
    fn write(&self, line: String) {
        assert!(!line.contains('\n'), "1 行に 1 件");
        lock(&self.heard).push(serde_json::from_str(&line).unwrap());
    }
}

impl Agents for Fakes {
    fn start(&self, start: &Start, say: OnLine, end: OnExit) -> Result<Box<dyn Agent>, String> {
        if start.folder == "/gone" {
            return Err("gone".into());
        }
        let (heard, alive) = (Arc::new(Mutex::new(vec![])), Arc::new(()));
        lock(&self.0).push(Started { heard: heard.clone(), say, end: Some(end), alive: Arc::downgrade(&alive) });
        Ok(Box::new(Fake { heard, _alive: alive }))
    }
}

/// 会話 1 つと、その相手。
struct Table {
    chats: Chats,
    memory: Arc<Memory>,
    fakes: Fakes,
    chat: ChatId,
}

impl Table {
    fn new() -> Self {
        let (memory, fakes) = (Arc::new(Memory::default()), Fakes::default());
        let chats = Chats::new(memory.clone(), Box::new(fakes.clone()), None, "app", "1");
        let chat = chats.add(TaskId(1), "x").unwrap();
        Self { chats, memory, fakes, chat }
    }

    /// アプリを開き直す。
    fn reopened(self) -> Self {
        let Self { memory, fakes, chat, chats } = self;
        chats.save().unwrap();
        drop(chats);
        Self { chats: Chats::new(memory.clone(), Box::new(fakes.clone()), None, "app", "1"), memory, fakes, chat }
    }

    fn start(&self) {
        let start = Start { folder: "/w".into(), ..Start::default() };
        self.chats.start(self.chat, start).unwrap();
    }

    /// 最後に起動したエージェントに、しゃべらせる。
    fn say(&self, message: Value) {
        let last = lock(&self.fakes.0).len() - 1;
        self.say_to(last, message);
    }

    /// `nth` 番目（0 から）に起動したエージェントに、しゃべらせる。
    fn say_to(&self, nth: usize, message: Value) {
        // 届いたものの処理の中で、書き込みが起きる。一覧のロックは、その間は持たない
        let say: *const OnLine = &lock(&self.fakes.0)[nth].say;
        // SAFETY: 起動したものは、この試験の間は消えない
        unsafe { (*say)(&message.to_string()) };
    }

    fn update(&self, update: Value) {
        self.say(json!({ "method": "session/update", "params": { "sessionId": "s1", "update": update } }));
    }

    /// エージェントに届いたもの。読んだら空になる。
    fn heard(&self) -> Vec<Value> {
        std::mem::take(&mut *lock(&lock(&self.fakes.0).last().unwrap().heard))
    }

    /// 最後に頼まれたことに、答える。
    fn answer(&self, method: &str, result: Value) -> Value {
        let asked = self.heard().into_iter().rfind(|one| one["method"] == method).expect(method);
        self.say(json!({ "jsonrpc": "2.0", "id": asked["id"], "result": result }));
        asked["params"].clone()
    }

    fn refuse(&self, method: &str, code: i64) {
        let asked = self.heard().into_iter().rfind(|one| one["method"] == method).expect(method);
        self.say(
            json!({ "id": asked["id"], "error": { "code": code, "message": "no", "data": { "details": "why" } } }),
        );
    }

    /// 指示を受けられるまで進める。
    fn ready(&self, options: Value) {
        self.start();
        self.answer("initialize", json!({ "protocolVersion": 1, "agentCapabilities": { "loadSession": true } }));
        self.answer("session/new", json!({ "sessionId": "s1", "configOptions": options }));
    }

    fn send_now(&self, text: &str) -> Result<(), ChatError> {
        self.chats.send_with(self.chat, text, vec![], Way::Now)
    }

    fn send_instead(&self, number: u32, text: &str) -> Result<(), ChatError> {
        self.chats.send_with(self.chat, text, vec![], Way::Instead(number))
    }

    fn view(&self) -> View {
        self.chats.view(self.chat).unwrap()
    }

    fn items(&self) -> Vec<Item> {
        self.chats.items(self.chat, None, u32::MAX, 100).unwrap().into_iter().map(|one| one.item).collect()
    }

    fn status(&self, seen: bool) -> (Option<Status>, Option<String>) {
        let Front { status, message, .. } = self.chats.front(self.chat, seen);
        (status, message)
    }

    fn end(&self, exit: Exit) {
        let end = lock(&self.fakes.0).last_mut().unwrap().end.take().unwrap();
        end(exit);
    }
}

fn message(text: &str) -> Value {
    json!({ "sessionUpdate": "agent_message_chunk", "content": { "type": "text", "text": text } })
}

fn user(text: &str) -> Item {
    Item::User { text: text.into(), attachments: vec![], spot: None, steered: false, files: None }
}

fn agent(text: &str) -> Item {
    Item::Agent { text: text.into() }
}

fn select(id: &str, value: &str, picks: &[&str]) -> Value {
    let picks: Vec<_> = picks.iter().map(|one| json!({ "value": one, "name": one })).collect();
    json!({ "id": id, "name": id, "type": "select", "currentValue": value, "options": picks })
}

#[test]
fn a_prompt_waits_for_the_agent_and_the_reply_is_kept_as_it_is_written() {
    let table = Table::new();
    table.chats.send(table.chat, "直して\n2 行目").unwrap();
    assert_eq!(table.view().queue.len(), 1);
    table.start();
    let hello = table.answer("initialize", json!({ "protocolVersion": 1, "agentCapabilities": {} }));
    assert_eq!((&hello["protocolVersion"], &hello["clientInfo"]["name"]), (&json!(1), &json!("app")));
    assert_eq!(table.view().phase, Phase::Starting);
    assert_eq!(table.status(false).0, Some(Status::Working));
    let place = table.answer("session/new", json!({ "sessionId": "s1" }));
    assert_eq!(place, json!({ "cwd": "/w", "mcpServers": [] }));

    let seen = Arc::new(Mutex::new(vec![]));
    let log = seen.clone();
    let listener = move |change: &Change| lock(&log).push(serde_json::to_value(change).unwrap());
    let id = table.chats.listen(table.chat, None, Box::new(listener)).unwrap();
    let think = json!({ "sessionUpdate": "agent_thought_chunk", "content": { "type": "text", "text": "うーん" } });
    for update in [think, message("は"), message("い。"), json!({ "sessionUpdate": "new_kind" })] {
        table.update(update);
    }
    // ほかの会話（サブエージェントなど）のもの
    table.say(json!({ "method": "session/update", "params": { "sessionId": "s2", "update": message("x") } }));
    let thought = Item::Thought { text: "うーん".into() };
    assert_eq!(table.items(), [user("直して\n2 行目"), thought, agent("はい。")]);
    table.chats.leave(table.chat, id);
    let prompt = table.answer("session/prompt", json!({ "stopReason": "end_turn" }));
    assert_eq!(prompt["prompt"], json!([{ "type": "text", "text": "直して\n2 行目" }]));

    let changes = lock(&seen);
    assert_eq!(changes[0]["start"]["items"].as_array().unwrap().len(), 1);
    let brief: Vec<_> = changes[1..].iter().map(|one| one.as_object().unwrap().keys().next().unwrap()).collect();
    assert_eq!(brief, ["item", "item", "text"]);
    assert_eq!(changes[3], json!({ "text": { "number": 3, "text": "い。" } }));

    let Some(Item::End { result: End::Done, .. }) = table.items().pop() else { panic!() };
    let front = table.chats.front(table.chat, false);
    assert_eq!((front.title.as_deref(), front.message.as_deref()), (Some("直して"), Some("はい。")));
    assert_eq!([false, true, false].map(|seen| table.status(seen).0), [Some(Status::Done), None, None]);
}

#[test]
fn prompts_sent_while_working_are_delivered_in_order_and_come_back_when_stopped() {
    let table = Table::new();
    table.ready(json!([]));
    let send = |text: &str| table.chats.send(table.chat, text).unwrap();
    ["1", "2", "3", "4"].iter().for_each(|text| send(text));
    assert_eq!(table.chats.send(table.chat, " \n"), Err(ChatError::Blank));
    let queue = || table.view().queue.into_iter().map(|one| one.text).collect::<Vec<_>>();
    assert_eq!(queue(), ["2", "3", "4"]);
    table.answer("session/prompt", json!({ "stopReason": "end_turn" }));
    assert_eq!(queue(), ["3", "4"]);
    // 失敗した後は、次に送るまで進まない
    table.refuse("session/prompt", -32603);
    let Some(Item::End { result: End::Failed, detail, .. }) = table.items().pop() else { panic!() };
    assert_eq!(detail, "no\nwhy");
    // 見ると印は消えるが、結果は、次の作業が始まるまで残る
    let result = |seen| table.chats.front(table.chat, seen).result;
    assert_eq!(result(false), Some(Status::Error));
    assert_eq!((queue().len(), table.status(false).0), (2, Some(Status::Error)));
    send("5");
    assert_eq!((queue(), result(true)), (vec!["4".to_owned(), "5".to_owned()], None));
    assert_eq!(table.chats.stop(table.chat).unwrap(), ["4", "5"]);
    assert_eq!((queue().len(), table.view().phase), (0, Phase::Stopping));
    let heard = table.heard();
    assert_eq!(heard.last().unwrap()["method"], "session/cancel");
    let prompt = heard.iter().find(|one| one["method"] == "session/prompt").unwrap();
    assert_eq!(prompt["params"]["prompt"][0]["text"], "3");
    // 止めている間に送ったものは、止まったら届く
    send("6");
    assert_eq!(queue(), ["6"]);
    table.say(json!({ "id": prompt["id"], "result": { "stopReason": "cancelled" } }));
    let [.., Item::End { result: End::Stopped, .. }, last] = &table.items()[..] else { panic!() };
    assert_eq!((last, table.view().phase), (&user("6"), Phase::Working));
    table.answer("session/prompt", json!({ "stopReason": "cancelled" }));
    assert_eq!((table.view().phase, table.status(false).0), (Phase::Ready, None));
}

#[test]
fn an_agent_that_does_not_stop_is_let_go_and_what_it_says_later_is_ignored() {
    let table = Table::new();
    table.ready(json!([]));
    table.chats.send(table.chat, "a").unwrap();
    table.update(
        json!({ "sessionUpdate": "tool_call", "toolCallId": "t", "title": "npm test", "status": "in_progress" }),
    );
    assert_eq!(table.status(false).1.as_deref(), Some("npm test"));
    table.chats.stop(table.chat).unwrap();
    assert!(lock(&table.fakes.0)[0].alive.upgrade().is_some());
    table.chats.stop(table.chat).unwrap();
    assert!(lock(&table.fakes.0)[0].alive.upgrade().is_none());
    table.update(message("late"));
    table.end(Exit { code: Some(1), said: "late".into() });
    let [_, Item::Tool(tool), Item::End { result: End::Stopped, .. }] = &table.items()[..] else { panic!() };
    assert_eq!((tool.progress, table.view().phase), (Progress::Cancelled, Phase::Idle));
}

#[test]
fn a_permission_is_asked_with_what_is_wanted_and_answered_once() {
    let table = Table::new();
    table.ready(json!([]));
    table.chats.send(table.chat, "a").unwrap();
    table.heard();
    let options = json!([
        { "optionId": "y", "name": "Allow once", "kind": "allow_once" },
        { "optionId": "n", "name": "Reject", "kind": "reject_once" },
    ]);
    let call =
        json!({ "toolCallId": "t", "title": "`rm -rf build`", "kind": "execute", "rawInput": { "command": "rm" } });
    let ask = |id: Value, session: &str| {
        let params = json!({ "sessionId": session, "toolCall": call, "options": options });
        table.say(json!({ "id": id, "method": "session/request_permission", "params": params }));
    };
    ask(json!("q1"), "s1");
    assert_eq!(table.status(true), (Some(Status::Blocked), Some("rm -rf build".into())));
    let [asked] = table.view().asks[..] else { panic!() };
    let answer = |answer: Value| table.chats.answer(table.chat, asked, &answer);
    assert_eq!(answer(json!("maybe")), Err(ChatError::Answer));
    assert_eq!(answer(json!("y")), Ok(()));
    assert_eq!(answer(json!("n")), Err(ChatError::NotAsking));
    let selected = json!({ "outcome": { "outcome": "selected", "optionId": "y" } });
    assert_eq!(table.heard(), [json!({ "jsonrpc": "2.0", "id": "q1", "result": selected })]);
    let [_, Item::Tool(_), Item::Permission(permission)] = &table.items()[..] else { panic!() };
    assert_eq!((permission.tool, permission.answer.as_deref()), (2, Some("y")));
    let detail = table.chats.detail(table.chat, 2).unwrap().unwrap();
    assert_eq!(detail.input, json!({ "command": "rm" }));

    // 答える前に止めた・頼んだほうが取り下げた
    let cancelled = json!({ "outcome": { "outcome": "cancelled" } });
    ask(json!(7), "s1");
    table.say(json!({ "method": "$/cancel_request", "params": { "requestId": 7 } }));
    ask(json!(8), "s1");
    table.chats.stop(table.chat).unwrap();
    ask(json!(9), "s1");
    let replies: Vec<_> = table.heard().into_iter().filter(|one| one["result"] == cancelled).collect();
    assert_eq!(replies.iter().map(|one| one["id"].clone()).collect::<Vec<_>>(), [7, 8, 9]);
    assert!(table.view().asks.is_empty());
    ask(json!(10), "s2");
    assert_eq!(table.heard()[0]["error"]["code"], -32601);
}

#[test]
fn a_question_takes_only_answers_that_fit_its_fields() {
    let table = Table::new();
    table.ready(json!([]));
    let ask = |id: u32| {
        let color = json!({ "type": "string", "oneOf": [{ "const": "red", "title": "Red" }] });
        let schema = json!({ "type": "object", "properties": { "color": color, "other": { "type": "string" } } });
        let params = json!({ "sessionId": "s1", "mode": "form", "message": "何色？", "requestedSchema": schema });
        table.say(json!({ "id": id, "method": "elicitation/create", "params": params }));
        table.view().asks[0]
    };
    let first = ask(1);
    assert_eq!(table.status(false), (Some(Status::Blocked), Some("何色？".into())));
    let answer = |number: u32, answer: Value| table.chats.answer(table.chat, number, &answer);
    for wrong in [json!({ "color": "blue" }), json!({ "typo": "red" }), json!({ "other": 1 }), json!("red")] {
        assert_eq!(answer(first, wrong), Err(ChatError::Answer));
    }
    answer(first, json!({ "color": "red" })).unwrap();
    answer(ask(2), Value::Null).unwrap();
    let replies: Vec<_> = table.heard().into_iter().filter_map(|one| one.get("result").cloned()).collect();
    assert_eq!(replies, [json!({ "action": "accept", "content": { "color": "red" } }), json!({ "action": "decline" })]);
    let odd = json!({ "properties": { "a": { "type": "object" } } });
    let params = json!({ "sessionId": "s1", "mode": "form", "message": "?", "requestedSchema": odd });
    table.say(json!({ "id": 3, "method": "elicitation/create", "params": params }));
    assert_eq!(table.heard()[0]["error"]["code"], -32602);
}

#[test]
fn a_conversation_goes_on_after_the_app_is_reopened() {
    let table = Table::new();
    table.ready(json!([select("mode", "ask", &["ask", "plan"])]));
    table.chats.choose(table.chat, "mode", json!("plan")).unwrap();
    table.chats.send(table.chat, "a").unwrap();
    table.chats.send(table.chat, "b").unwrap();
    table.update(
        json!({ "sessionUpdate": "tool_call", "toolCallId": "t", "title": "npm test", "status": "in_progress" }),
    );
    let table = table.reopened();
    // 途中で終わったことが分かる
    let [_, Item::Tool(tool), Item::End { result: End::Closed, .. }] = &table.items()[..] else { panic!() };
    assert_eq!((tool.progress, table.status(false).0), (Progress::Cancelled, Some(Status::Error)));
    assert_eq!((table.view().phase, table.view().queue.len()), (Phase::Idle, 1));
    // 選んだ値のまま、待っていたものから続ける。前のやり取りが届いても、二重に並べない
    table.chats.resume(table.chat, "").unwrap();
    table.start();
    table.answer("initialize", json!({ "protocolVersion": 1, "agentCapabilities": { "loadSession": true } }));
    table.update(message("前の返事"));
    let load = table.answer("session/load", json!({ "configOptions": [select("mode", "ask", &["ask", "plan"])] }));
    assert_eq!(load["sessionId"], "s1");
    let set = table
        .answer("session/set_config_option", json!({ "configOptions": [select("mode", "plan", &["ask", "plan"])] }));
    assert_eq!(set, json!({ "sessionId": "s1", "configId": "mode", "value": "plan" }));
    let prompt = table.answer("session/prompt", json!({ "stopReason": "end_turn" }));
    assert_eq!(prompt["prompt"][0]["text"], "b");
    assert_eq!(table.items().len(), 5);
    // 開き直しただけなら、何も足さない
    let table = table.reopened();
    assert_eq!((table.items().len(), table.status(false).0), (5, Some(Status::Done)));
}

#[test]
fn what_cannot_be_continued_is_started_over_and_said_so() {
    let fresh = Item::Note { note: Note::Fresh, name: String::new(), value: String::new() };
    for (found, talked) in [(true, true), (false, true), (true, false)] {
        let table = Table::new();
        table.ready(json!([]));
        if talked {
            table.chats.send(table.chat, "a").unwrap();
            table.answer("session/prompt", json!({ "stopReason": "end_turn" }));
        }
        let before = table.items();
        let table = table.reopened();
        table.start();
        table.answer("initialize", json!({ "protocolVersion": 1, "agentCapabilities": { "loadSession": found } }));
        if found {
            table.refuse("session/load", -32002);
        }
        table.answer("session/new", json!({ "sessionId": "s2" }));
        // まだ何も話していなければ、引き継ぐものが無いので、言わない
        let said = if talked { [before, vec![fresh.clone()]].concat() } else { vec![] };
        assert_eq!((table.items(), table.view().phase), (said, Phase::Ready));
    }
    // ほかの失敗なら、前のやり取りを捨てない
    let table = Table::new();
    table.ready(json!([]));
    let table = table.reopened();
    table.start();
    table.answer("initialize", json!({ "protocolVersion": 1, "agentCapabilities": { "loadSession": true } }));
    table.refuse("session/load", -32603);
    let problem = table.view().problem.unwrap();
    assert_eq!((problem.kind, problem.detail.as_str()), (ProblemKind::Failed, "no\nwhy"));
    assert_eq!(table.items(), []);
}

#[test]
fn the_reason_an_agent_cannot_be_started_is_shown_and_the_prompt_waits() {
    let kind = |table: &Table| table.view().problem.map(|problem| problem.kind);
    let table = Table::new();
    table.chats.send(table.chat, "a").unwrap();
    table.chats.start(table.chat, Start { folder: "/gone".into(), ..Start::default() }).unwrap();
    assert_eq!(table.status(false), (Some(Status::Error), Some("gone".into())));
    for (code, expected) in [(Some(3), ProblemKind::Setup), (Some(1), ProblemKind::Failed), (None, ProblemKind::Failed)]
    {
        table.start();
        assert_eq!(kind(&table), None);
        table.end(Exit { code, said: "Node.js が要ります".into() });
        assert_eq!((kind(&table), table.view().queue.len()), (Some(expected), 1));
    }
    table.start();
    table.refuse("initialize", -32603);
    table.start();
    table.answer("initialize", json!({ "protocolVersion": 2 }));
    assert_eq!(kind(&table), Some(ProblemKind::Version));
    table.start();
    table.answer("initialize", json!({ "protocolVersion": 1 }));
    table.refuse("session/new", -32000);
    assert_eq!(kind(&table), Some(ProblemKind::Auth));
    assert!(lock(&table.fakes.0).last().unwrap().alive.upgrade().is_none());
    table.ready(json!([]));
    assert_eq!((kind(&table), table.view().phase), (None, Phase::Working));
    // 途中で落ちた
    table.end(Exit { code: Some(1), said: "boom".into() });
    let Some(Item::End { result: End::Failed, detail, .. }) = table.items().pop() else { panic!() };
    assert_eq!((detail.as_str(), table.view().phase), ("boom", Phase::Idle));
}

#[test]
fn values_wanted_from_the_start_are_set_in_the_order_the_agent_lists_them() {
    let table = Table::new();
    table.start();
    let wanted = json!({ "mode": "plan", "effort": "high", "model": "big", "typo": "x" });
    table.say(json!({ "method": "_options", "params": wanted }));
    table.say(json!("not a message"));
    let options = |model: &str, efforts: &[&str]| {
        json!([
            select("model", model, &["small", "big"]),
            select("effort", "low", efforts),
            select("mode", "ask", &["ask"])
        ])
    };
    table.answer("initialize", json!({ "protocolVersion": 1 }));
    table.answer("session/new", json!({ "sessionId": "s1", "configOptions": options("small", &["low"]) }));
    table.chats.send(table.chat, "a").unwrap();
    // モデルを変えると、effort が選べるようになる
    let first = table.answer("session/set_config_option", json!({ "configOptions": options("big", &["low", "high"]) }));
    assert_eq!(first["configId"], "model");
    assert_eq!(table.view().phase, Phase::Starting, "合わせ終えるまで、指示を送らない");
    table.refuse("session/set_config_option", -32603);
    let unset = |name: &str, value: &str| Item::Note { note: Note::Unset, name: name.into(), value: value.into() };
    assert_eq!(table.items(), [unset("effort", "high"), unset("mode", "plan"), unset("typo", "x"), user("a")]);

    // 利用者が選んだ値は、断られたら戻る
    assert_eq!(table.chats.choose(table.chat, "model", json!("huge")), Err(ChatError::Option));
    table.chats.choose(table.chat, "model", json!("small")).unwrap();
    assert_eq!(table.view().options[0].value, "small");
    table.refuse("session/set_config_option", -32602);
    assert_eq!(table.view().options[0].value, "big");
}

#[test]
fn an_older_agent_changes_its_mode_with_the_older_method() {
    let table = Table::new();
    table.start();
    table.say(json!({ "method": "_options", "params": { "mode": "plan" } }));
    table.answer("initialize", json!({ "protocolVersion": 1 }));
    let modes = json!({ "currentModeId": "ask", "availableModes": [{ "id": "ask", "name": "Ask" }, { "id": "plan", "name": "Plan" }] });
    table.answer("session/new", json!({ "sessionId": "s1", "modes": modes }));
    assert_eq!(table.answer("session/set_mode", json!({})), json!({ "sessionId": "s1", "modeId": "plan" }));
    assert_eq!((table.view().options[0].value.clone(), table.items()), (json!("plan"), vec![]));
    table.update(json!({ "sessionUpdate": "current_mode_update", "currentModeId": "ask" }));
    assert_eq!(table.view().options[0].value, "ask");
}

#[test]
fn a_plan_is_updated_in_place_until_the_next_prompt() {
    let table = Table::new();
    table.ready(json!([]));
    let plan = |status: &str| {
        let entries = json!([{ "content": "直す", "priority": "high", "status": status }]);
        table.update(json!({ "sessionUpdate": "plan", "entries": entries }));
    };
    let shown = |progress| Item::Plan { steps: vec![Step { text: "直す".into(), progress }] };
    for text in ["a", "b"] {
        table.chats.send(table.chat, text).unwrap();
        plan("pending");
        table.update(message("x"));
        plan("completed");
        table.answer("session/prompt", json!({ "stopReason": "end_turn" }));
    }
    let done = shown(Progress::Completed);
    let items = table.items();
    assert_eq!([&items[1], &items[5]], [&done, &done]);
    assert_eq!(items.len(), 8);
}

#[test]
fn a_tool_that_goes_on_after_the_turn_is_still_updated() {
    let table = Table::new();
    table.ready(json!([]));
    table.chats.send(table.chat, "a").unwrap();
    let tool = |id: &str, status: &str, title: Value| {
        table
            .update(json!({ "sessionUpdate": "tool_call_update", "toolCallId": id, "title": title, "status": status }));
    };
    tool("t", "in_progress", json!("server"));
    tool("u", "completed", json!("build"));
    table.answer("session/prompt", json!({ "stopReason": "end_turn" }));
    tool("t", "completed", Value::Null);
    // 手元から手放したもの
    tool("u", "failed", Value::Null);
    tool("unknown", "completed", Value::Null);
    let items = table.items();
    let progress =
        |item: &Item| if let Item::Tool(tool) = item { Some((tool.title.clone(), tool.progress)) } else { None };
    let tools: Vec<_> = items.iter().filter_map(progress).collect();
    assert_eq!(tools, [("server".into(), Progress::Completed), ("build".into(), Progress::Failed)]);
    // 指示を待たずに始めたものも、止められる
    tool("v", "in_progress", json!("by itself"));
    assert_eq!(table.chats.stop(table.chat).unwrap(), Vec::<String>::new());
    assert_eq!(table.heard().last().unwrap()["method"], "session/cancel");
    assert_eq!(progress(table.items().last().unwrap()), Some(("by itself".into(), Progress::Cancelled)));
    assert_eq!(table.view().phase, Phase::Ready);
}

#[test]
fn nothing_is_sent_that_could_not_be_written_down_and_a_full_disk_loses_nothing() {
    let table = Table::new();
    table.ready(json!([]));
    *lock(&table.memory.full) = true;
    assert_eq!(table.chats.send(table.chat, "a"), Err(ChatError::Store(StoreError::Full)));
    assert_eq!((table.view().queue.len(), table.view().phase), (0, Phase::Ready));
    *lock(&table.memory.full) = false;
    table.chats.send(table.chat, "a").unwrap();
    *lock(&table.memory.full) = true;
    table.update(message("返事"));
    table.answer("session/prompt", json!({ "stopReason": "end_turn" }));
    assert_eq!(table.chats.save(), Err(StoreError::Full));
    *lock(&table.memory.full) = false;
    table.chats.save().unwrap();
    let table = table.reopened();
    assert_eq!(table.items()[..2], [user("a"), agent("返事")]);
    assert_eq!(table.items().len(), 3);
}

#[test]
fn waiting_ends_when_the_work_is_over_or_an_answer_is_needed() {
    let table = Table::new();
    let wait = |limit| table.chats.wait(table.chat, Duration::from_millis(limit)).unwrap();
    assert_eq!(wait(0), None);
    table.ready(json!([]));
    table.chats.send(table.chat, "a").unwrap();
    assert_eq!(wait(50), Some(Status::Working));
    thread::scope(|scope| {
        let waiting = scope.spawn(|| wait(20_000));
        thread::sleep(Duration::from_millis(50));
        table.answer("session/prompt", json!({ "stopReason": "end_turn" }));
        assert_eq!(waiting.join().unwrap(), Some(Status::Done));
    });
    // 見た後でも、終わったことが分かる
    table.chats.front(table.chat, true);
    assert_eq!(wait(0), Some(Status::Done));
}

#[test]
fn closing_or_removing_lets_go_of_the_agent() {
    let table = Table::new();
    let alive = |i: usize| lock(&table.fakes.0)[i].alive.upgrade().is_some();
    table.ready(json!([]));
    table.start();
    assert_eq!(lock(&table.fakes.0).len(), 1, "2 つは動かさない");
    table.chats.close(table.chat).unwrap();
    assert!(!alive(0) && !table.chats.is_running(table.chat).unwrap());
    table.start();
    table.chats.close_task(TaskId(2)).unwrap();
    assert!(alive(1));
    table.chats.close_task(TaskId(1)).unwrap();
    assert!(!alive(1));
    table.start();
    table.chats.remove(table.chat).unwrap();
    assert!(!alive(2));
    assert_eq!(table.chats.find(table.chat), Err(ChatError::Unknown));
    let chat = table.chats.add(TaskId(1), "x").unwrap();
    table.chats.start(chat, Start::default()).unwrap();
    table.chats.forget_task(TaskId(1));
    assert!(!alive(3) && table.chats.list().unwrap().is_empty());
}
