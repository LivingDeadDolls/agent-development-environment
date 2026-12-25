//! 会話の操作（待っている指示の変更、続ける、分岐、要約、削除など）。

use chat::{Chat, ChatId, Item, Numbered, QueueChange, Way};
use kernel::{Arg, Message};
use layout::{Content, Layout, Side};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Ask, Change, DONE};
use crate::{Core, errors::chat_error, panes::CHAT, phrases};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OfChat {
    chat: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Instead {
    chat: String,
    text: String,
    /// 何番のやり取りを断るか。無ければ、待っているうちの初めのもの
    ask: Option<u32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Requeue {
    chat: String,
    /// 待っている指示の番号
    waiting: u64,
    /// 新しい中身
    text: Option<String>,
    /// 何番目にするか（1 から）
    place: Option<usize>,
    /// 作業の途中でも、すぐに渡す
    #[serde(default)]
    now: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Unqueue {
    chat: String,
    waiting: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Fork {
    chat: String,
    /// どの往復まで写すか（`chat.turns` の番号）。無ければ、最後に終わったものまで
    at: Option<u32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GoOn {
    chat: String,
    /// 契約の枠が戻ってから続ける
    #[serde(default)]
    later: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Switch {
    chat: String,
    /// 新しい相手のプラグイン
    agent: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Hand {
    chat: String,
    /// 引き継ぐ相手のプラグイン。無ければ、同じ相手
    agent: Option<String>,
    /// 初めの指示
    text: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Remove {
    chat: String,
    #[serde(default)]
    force: bool,
}

/// 1 往復。
#[derive(Debug)]
struct Turn {
    /// 初めの指示の、やり取りの中の番号
    number: u32,
    text: String,
    /// 終わり方。まだ終わっていなければ None
    result: Option<chat::End>,
}

impl Core {
    pub(super) fn chat_operation(&self, action: &str, ask: Ask) -> Result<Value, Message> {
        let by = ask.by;
        let done = |chat: ChatId, result: Result<(), chat::ChatError>| match result {
            Ok(()) => DONE,
            Err(e) => Err(chat_error(e, chat)),
        };
        match action {
            "show" => {
                let chat = self.shown_chat(&ask.read::<OfChat>()?.chat, by)?;
                let Some(tab) = self.chat_tab_name(&self.find_chat(chat)?) else { return DONE };
                self.tab_command("focus", Ask { id: "tab.focus", args: json!({ "tab": tab }), by })
            }
            "instead" => {
                let Instead { chat, text, ask } = ask.read()?;
                let (chats, chat) = (self.chats()?, self.chat_named(&chat)?.id);
                let waiting = chats.view(chat).map_err(|e| chat_error(e, chat))?.asks.first().copied();
                let number = ask.or(waiting).ok_or_else(|| chat_error(chat::ChatError::NotAsking, chat))?;
                chats.send_with(chat, &text, vec![], Way::Instead(number)).map_err(|e| chat_error(e, chat))?;
                self.used_chat(chat).map(|()| Value::Null)
            }
            "queue" => {
                let chat = self.chat_named(&ask.read::<OfChat>()?.chat)?;
                Ok(chat.notes.queue.iter().map(|one| json!({ "waiting": one.id, "text": one.text })).collect())
            }
            "requeue" => {
                let unclear = phrases::error_command_arguments(Arg::Text(ask.id.into()));
                let Requeue { chat, waiting: id, text, place, now } = ask.read()?;
                if text.is_none() && place.is_none() && !now {
                    return Err(unclear);
                }
                let chat = self.chat_named(&chat)?.id;
                let changes = [
                    text.map(|text| QueueChange::Rewrite { id, text }),
                    place.map(|place| QueueChange::Move { id, place: place.saturating_sub(1) }),
                    now.then_some(QueueChange::Deliver { id }),
                ];
                for change in changes.into_iter().flatten() {
                    self.chats()?.change_queue(chat, change).map_err(|e| chat_error(e, chat))?;
                }
                // 相手が動いていなければ、起動して届ける
                if now {
                    let chat = self.shown_chat(&chat.0.to_string(), by)?;
                    self.wake_chat(chat)?;
                    self.used_chat(chat)?;
                }
                DONE
            }
            "unqueue" => {
                let Unqueue { chat, waiting: id } = ask.read()?;
                let chat = self.chat_named(&chat)?.id;
                done(chat, self.chats()?.change_queue(chat, QueueChange::Remove { id }))
            }
            "continue" => {
                let GoOn { chat, later } = ask.read()?;
                let chat = self.shown_chat(&chat, by)?;
                if later {
                    return self.wait_for_quota(chat, true).map(|()| Value::Null);
                }
                self.wake_chat(chat)?;
                let resumed = self.chats()?.resume(chat, &self.text(&phrases::chat_continue_prompt()));
                resumed.map_err(|e| chat_error(e, chat))?;
                self.used_chat(chat).map(|()| Value::Null)
            }
            "turns" => {
                let chat = self.chat_named(&ask.read::<OfChat>()?.chat)?;
                let row = |Turn { number, text, result }: Turn| {
                    let line = text.trim().lines().next().unwrap_or_default();
                    json!({ "number": number, "result": result, "text": line })
                };
                Ok(self.turns(&chat)?.into_iter().map(row).collect())
            }
            "fork" => {
                let Fork { chat, at } = ask.read()?;
                let chat = self.chat_named(&chat)?;
                let new = self.chats()?.fork(chat.id, at).map_err(|e| chat_error(e, chat.id))?;
                let content = Content { kind: CHAT.into(), data: json!({ "chat": new }) };
                self.open_behind(chat.task, "", Some(content), by, Layout::add)?;
                // すぐに写し終える。後にすると、元の会話で続けて話した分まで写ることがある
                if let Err(e) = self.wake_chat(new) {
                    log::warn!("could not start the agent of a forked chat: {}", e.key);
                }
                Ok(json!(new))
            }
            "switch" => {
                let Switch { chat, agent } = ask.read()?;
                let chat = self.shown_chat(&chat, by)?;
                let (agent, intro) = (self.pick_agent(Some(agent))?, self.brief_intro(chat));
                self.chats()?.switch(chat, &agent, intro).map_err(|e| chat_error(e, chat))?;
                self.run_due_chats();
                DONE
            }
            "again" => {
                let chat = self.chat_named(&ask.read::<OfChat>()?.chat)?;
                let new =
                    self.chats()?.add_like(chat.id, chat.task, &chat.agent).map_err(|e| chat_error(e, chat.id))?;
                let content = Content { kind: CHAT.into(), data: json!({ "chat": new }) };
                self.open_behind(chat.task, "", Some(content), by, Layout::add)?;
                Ok(json!(new))
            }
            "side" => {
                let chat = self.chat_named(&ask.read::<OfChat>()?.chat)?;
                let intro = self.brief_intro(chat.id);
                let new = self.chats()?.aside(chat.id, intro).map_err(|e| chat_error(e, chat.id))?;
                let content = Content { kind: CHAT.into(), data: json!({ "chat": new }) };
                // 元の会話の右に並べる。閉じてあれば、ふつうのタブで開く
                let beside = self.chat_tab(&chat).map(|tab| tab.number);
                self.open_behind(chat.task, "", Some(content), by, |layout, new| match beside {
                    Some(pane) => layout.split(pane, Side::Right, new),
                    None => layout.add(new),
                })?;
                Ok(json!(new))
            }
            "bring" => {
                let chat = self.chat_named(&ask.read::<OfChat>()?.chat)?;
                let origin = chat.notes.origin.ok_or_else(|| chat_error(chat::ChatError::Unable, chat.id))?;
                let reply = self.transcript(&chat, None, None)?;
                done(origin, self.chats()?.insert(origin, &reply))
            }
            "merge" => {
                let chat = self.chat_named(&ask.read::<OfChat>()?.chat)?.id;
                done(chat, self.chats()?.change_queue(chat, QueueChange::Merge))
            }
            "hand" => {
                let Hand { chat, agent, text } = ask.read()?;
                let chat = self.chat_named(&chat)?;
                let agent = self.pick_agent(agent.or(Some(chat.agent)))?;
                let intro = self.brief_intro(chat.id);
                let new = self.chats()?.hand(chat.id, &agent, intro).map_err(|e| chat_error(e, chat.id))?;
                let content = Content { kind: CHAT.into(), data: json!({ "chat": new }) };
                self.open_behind(chat.task, "", Some(content), by, Layout::add)?;
                if let Some(text) = text {
                    self.tell_chat(new, &text, &[], Way::Queue)?;
                }
                Ok(json!(new))
            }
            "compact" => {
                let chat = self.shown_chat(&ask.read::<OfChat>()?.chat, by)?;
                // できない相手なら、起動する前に断る
                self.chats()?.compact(chat).map_err(|e| chat_error(e, chat))?;
                self.used_chat(chat)?;
                self.wake_chat(chat).map(|()| Value::Null)
            }
            "clear" => {
                let chat = self.chat_named(&ask.read::<OfChat>()?.chat)?.id;
                done(chat, self.chats()?.clear(chat))
            }
            "restart" => {
                let chat = self.shown_chat(&ask.read::<OfChat>()?.chat, by)?;
                let chats = self.chats()?;
                if chats.is_busy(chat) {
                    return Err(phrases::error_chat_busy());
                }
                chats.close(chat).map_err(|e| chat_error(e, chat))?;
                self.wake_chat(chat).map(|()| Value::Null)
            }
            "remove" => {
                let Remove { chat, force } = ask.read()?;
                let chat = self.chat_named(&chat)?;
                if !force && self.chats()?.is_busy(chat.id) {
                    return Err(phrases::error_busy());
                }
                self.remove_chat(&chat).map(|()| Value::Null)
            }
            _ => self.chat_move(action, ask),
        }
    }

    /// 会話を消す。出ているタブは閉じる。
    fn remove_chat(&self, chat: &Chat) -> Result<(), Message> {
        while let Some(tab) = self.chat_tab(chat) {
            self.close_pane(tab.task, tab.number)?;
        }
        match self.chats()?.remove(chat.id) {
            // 何も話していないものは、タブと一緒に消えている
            Ok(()) | Err(chat::ChatError::Unknown) => {}
            Err(e) => return Err(chat_error(e, chat.id)),
        }
        // 記録は、元のプロジェクトのリポジトリにある（worktree が先に消えていても、片付けられる）
        if let Ok(folder) = self.tasks()?.project_folder(chat.task) {
            self.forget_chat_records(&[chat.id], &folder);
        }
        self.tell(Change::Layout { task: chat.task });
        Ok(())
    }

    /// 会話の、往復の全部。古いものから。
    fn turns(&self, chat: &Chat) -> Result<Vec<Turn>, Message> {
        let (mut all, mut before): (Vec<Numbered>, _) = (vec![], u32::MAX);
        loop {
            let page = self.chat_items(chat.id, None, before)?;
            let Some(first) = page.first() else { break };
            before = first.number;
            all.splice(0..0, page);
        }
        let mut turns: Vec<Turn> = vec![];
        for Numbered { number, item, .. } in all {
            match item {
                Item::User { text, steered: false, .. } => turns.push(Turn { number, text, result: None }),
                Item::End { result, .. } => {
                    if let Some(turn) = turns.last_mut() {
                        turn.result = Some(result);
                    }
                }
                _ => {}
            }
        }
        Ok(turns)
    }
}
