//! エージェントとの会話。

use std::{collections::BTreeSet, time::Duration};

use chat::{Chat, ChatId, Choice, Content, Draft, FieldKind, Item, Numbered, Permission, Progress, Question, Way};
use kernel::{Arg, Message, TaskId};
use layout::{Content as Shown, Layout};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::{Ask, DONE, config::wrong};
use crate::{
    Core,
    drafts::Context,
    errors::{chat_error, store_error, task_error},
    events::By,
    panes::CHAT,
    phrases,
};

/// `chat.wait` が待つ時間（秒）の、書かなかったときの値。
const PATIENCE: u64 = 600;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct List {
    task: Option<TaskId>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Open {
    task: TaskId,
    /// 相手のプラグイン。無ければ、最後に使ったもの
    agent: Option<String>,
    /// 初めの指示
    text: Option<String>,
    /// 初めの指示に付けるもの（絶対パス）
    #[serde(default)]
    files: Vec<String>,
}

/// `chat` は、会話の番号か、会話の出ているタブの名前。
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OfChat {
    chat: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Send {
    chat: String,
    text: String,
    /// 作業の途中でも、すぐに渡す
    #[serde(default)]
    now: bool,
    /// 付けるもの（絶対パス）
    #[serde(default)]
    files: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Read {
    chat: String,
    /// 指示と作業も含めて出す、最後の往復の数。無ければ、最後の返事だけ
    turns: Option<usize>,
    /// 読むサブエージェント（`chat.subagents` の番号）。無ければ、会話そのもの
    subagent: Option<u32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Stop {
    chat: String,
    /// これだけを止める。無ければ、全部
    subagent: Option<u32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Wait {
    chat: String,
    seconds: Option<u64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Answer {
    chat: String,
    /// 許可なら選択肢の番号か名前、質問なら答えか、欄ごとの値（JSON）。空なら、質問に答えない
    answer: Value,
    /// 何番のやり取りに答えるか。無ければ、待っているうちの初めのもの
    ask: Option<u32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Set {
    chat: String,
    option: String,
    value: Value,
}

impl Core {
    /// 指示を送る。`files` は、付けるもの（絶対パス）。
    pub(super) fn tell_chat(&self, chat: ChatId, text: &str, files: &[String], way: Way) -> Result<(), Message> {
        let added = self.added_files(chat, files)?;
        self.wake_chat(chat)?;
        self.chats()?.send_with(chat, text, added, way).map_err(|e| chat_error(e, chat))?;
        self.used_chat(chat)
    }

    /// 新しいタスクを、会話で始める。用意してあるもの（`send_to_many`）があれば、付けたものと一緒に、そこから送る。
    pub(crate) fn start_chat(&self, task: TaskId, agent: &str, text: &str, by: &By) -> Result<(), Message> {
        let ready = |chat: &Chat| chat.task == task && chat.agent == agent && chat.notes.updated == 0;
        let ready = self.chats()?.list().map_err(store_error)?.into_iter().find(ready);
        let data = ready.map_or_else(|| json!({ "agent": agent }), |chat| json!({ "chat": chat.id }));
        let tab = self.open_behind(task, "", Some(Shown { kind: CHAT.into(), data }), by, Layout::add)?;
        let chat = self.chat_named(tab.as_str().unwrap_or_default())?;
        if text.is_empty() && chat.notes.draft.is_empty() {
            return Ok(());
        }
        self.send_chat_draft(chat.id, text, Way::Queue)
    }

    /// 会話に頼んだ。片付けたタスクのものなら、一覧に戻る。
    pub(crate) fn used_chat(&self, chat: ChatId) -> Result<(), Message> {
        self.watched.typed(self.find_chat(chat)?.task);
        Ok(())
    }

    pub(super) fn chat_command(&self, action: &str, ask: Ask) -> Result<Value, Message> {
        let by = ask.by;
        match action {
            "list" => {
                let List { task } = ask.read()?;
                let mut chats = self.chats()?.list().map_err(store_error)?;
                chats.retain(|chat| task.is_none_or(|task| chat.task == task));
                chats.iter().map(|chat| self.chat_row(chat)).collect()
            }
            "open" => {
                let Open { task, agent, text, files } = ask.read()?;
                self.tasks()?.folder(task).map_err(task_error)?;
                let content = Shown { kind: CHAT.into(), data: json!({ "agent": agent }) };
                let tab = self.open_behind(task, "", Some(content), by, Layout::add)?;
                let chat = self.chat_named(tab.as_str().unwrap_or_default())?.id;
                if text.is_some() || !files.is_empty() {
                    self.tell_chat(chat, &text.unwrap_or_default(), &files, Way::Queue)?;
                }
                Ok(json!(chat))
            }
            "send" => {
                let Send { chat, text, now, files } = ask.read()?;
                let way = if now { Way::Now } else { Way::Queue };
                self.tell_chat(self.shown_chat(&chat, by)?, &text, &files, way)?;
                DONE
            }
            "draft" => {
                let Send { chat, text, files, .. } = ask.read()?;
                let chat = self.chat_named(&chat)?.id;
                self.attach_files(chat, &files)?;
                self.chats()?.insert(chat, &text).map_err(|e| chat_error(e, chat))?;
                DONE
            }
            "attach" => {
                let context: Context = ask.read()?;
                let chat = match (&context.to, context.task) {
                    (Some(chat), _) => self.find_chat(self.shown_chat(chat, by)?)?,
                    (None, Some(task)) => match self.chat_to_add(task)? {
                        Some(chat) => chat,
                        None => {
                            let tab = self.open_behind(task, "", Some(CHAT.into()), by, Layout::add)?;
                            self.chat_named(tab.as_str().unwrap_or_default())?
                        }
                    },
                    (None, None) => return Err(phrases::error_chat_unknown(Arg::Text(String::new()))),
                };
                self.attach_context(&chat, context)?;
                Ok(self.chat_tab_name(&chat).into())
            }
            "secret" => self.ask_secret(ask.read()?),
            "read" => {
                let Read { chat, turns, subagent } = ask.read()?;
                Ok(self.transcript(&self.chat_named(&chat)?, subagent, turns)?.into())
            }
            "wait" => {
                let Wait { chat, seconds } = ask.read()?;
                let chat = self.chat_named(&chat)?.id;
                let limit = Duration::from_secs(seconds.unwrap_or(PATIENCE));
                Ok(json!(self.chats()?.wait(chat, limit).map_err(|e| chat_error(e, chat))?))
            }
            "answer" => self.answer_chat(ask),
            "stop" => {
                let Stop { chat, subagent } = ask.read()?;
                let (chats, chat) = (self.chats()?, self.chat_named(&chat)?.id);
                let failed = |e| chat_error(e, chat);
                if let Some(number) = subagent {
                    chats.stop_subagent(chat, number).map_err(failed)?;
                    return DONE;
                }
                Ok(json!(chats.stop(chat).map_err(failed)?))
            }
            "subagents" => self.subagents(self.chat_named(&ask.read::<OfChat>()?.chat)?.id),
            "options" => {
                let chat = self.chat_named(&ask.read::<OfChat>()?.chat)?;
                let option = |Choice { id, name, value, picks, .. }: Choice| {
                    let picks: Vec<_> = picks.into_iter().map(|pick| pick.value).collect();
                    json!({ "option": id, "value": value, "choices": picks.join(", "), "name": name })
                };
                Ok(chat.notes.options.into_iter().map(option).collect())
            }
            "set" => {
                let Set { chat, option, value } = ask.read()?;
                let chat = self.chat_named(&chat)?;
                let Some(found) = chat.notes.options.iter().find(|choice| choice.id == option) else {
                    return Err(phrases::error_chat_option(Arg::Text(option)));
                };
                // CLI からは、文字で届く
                let value = match value.as_str() {
                    Some("true") if found.value.is_boolean() => true.into(),
                    Some("false") if found.value.is_boolean() => false.into(),
                    _ => value,
                };
                if !found.takes(&value) {
                    let choices: Vec<_> = found.picks.iter().map(|pick| pick.value.clone()).collect();
                    return Err(wrong(&option, &value, found.value.is_boolean(), &choices));
                }
                self.chats()?.choose(chat.id, &option, value).map_err(|e| chat_error(e, chat.id))?;
                DONE
            }
            "setup" => {
                let chat = self.shown_chat(&ask.read::<OfChat>()?.chat, by)?;
                self.set_up_chat(chat)?;
                DONE
            }
            _ => self.chat_operation(action, ask),
        }
    }

    /// `name` の指す会話。閉じてあれば、後ろのタブに出す（出ていない所でエージェントを動かすと、確認待ちにも気づけず、止めることもできない）。
    pub(super) fn shown_chat(&self, name: &str, by: &By) -> Result<ChatId, Message> {
        let chat = self.chat_named(name)?;
        if self.chat_tab(&chat).is_none() {
            let content = Shown { kind: CHAT.into(), data: json!({ "chat": chat.id }) };
            self.open_behind(chat.task, "", Some(content), by, Layout::add)?;
        }
        Ok(chat.id)
    }

    fn chat_row(&self, chat: &Chat) -> Result<Value, Message> {
        let status = self.chats()?.front(chat.id, false).status;
        let Chat { id, task, agent, notes, .. } = chat;
        let unsent = [&notes.draft].into_iter().chain(notes.shelf.iter().rev()).map(Draft::title);
        let named = [notes.title.clone()].into_iter().chain(unsent).find(|title| !title.is_empty());
        Ok(json!({
            "chat": id, "task": task, "tab": self.chat_tab_name(chat), "agent": agent, "status": status,
            "title": named.unwrap_or_default(), "updated": notes.updated, "draft": notes.has_unsent(),
        }))
    }

    fn answer_chat(&self, ask: Ask) -> Result<Value, Message> {
        let Answer { chat, answer, ask } = ask.read()?;
        let (chats, chat) = (self.chats()?, self.chat_named(&chat)?.id);
        let failed = |e| chat_error(e, chat);
        let waiting = chats.view(chat).map_err(failed)?.asks;
        let number = ask.or(waiting.first().copied()).ok_or_else(|| failed(chat::ChatError::NotAsking))?;
        let answer = match (self.chat_item(chat, number)?, answer) {
            (Some(Item::Permission(asked)), Value::String(text)) => {
                let found = asked.options.iter().find(|option| option.id == text || option.name == text);
                found.map_or(text, |option| option.id.clone()).into()
            }
            (Some(Item::Question(asked)), Value::String(text)) => typed(&asked, &text),
            (_, answer) => answer,
        };
        chats.answer(chat, number, &answer).map_err(failed)?;
        DONE
    }

    fn chat_item(&self, chat: ChatId, number: u32) -> Result<Option<Item>, Message> {
        Ok(self.chats()?.item(chat, number).map_err(|e| chat_error(e, chat))?.map(|one| one.item))
    }

    /// サブエージェントの一覧。その中で動いているものも、作られた順に並べる。
    fn subagents(&self, chat: ChatId) -> Result<Value, Message> {
        let chats = self.chats()?;
        let failed = |e| chat_error(e, chat);
        let running = chats.view(chat).map_err(failed)?.subagents;
        let numbers: BTreeSet<_> = chats.find(chat).map_err(failed)?.notes.subagents.into_values().collect();
        let mut rows = vec![];
        for number in numbers {
            let Some(Item::Subagent(one)) = self.chat_item(chat, number)? else { continue };
            // 途中でアプリが終わったものは、動いていたときのまま残っている
            let gone = !one.progress.is_over() && running.iter().all(|other| other.number != number);
            let state = if gone { json!(Progress::Cancelled) } else { json!(one.progress) };
            rows.push(json!({
                "subagent": number, "state": state, "title": one.title, "detail": one.detail, "model": one.model,
            }));
        }
        Ok(rows.into())
    }

    /// 会話そのものか、`within` 番のサブエージェントのやり取りを、文字にする。`turns` が無ければ、最後の返事だけ。
    /// 答えを待っていれば、終わりに、その中身を足す。
    pub(super) fn transcript(&self, chat: &Chat, within: Option<u32>, turns: Option<usize>) -> Result<String, Message> {
        let chats = self.chats()?;
        let failed = |e| chat_error(e, chat.id);
        let (mut all, mut left) = (vec![], turns.unwrap_or(1));
        let mut before = u32::MAX;
        'pages: loop {
            let page = chats.items(chat.id, within, before, 100).map_err(failed)?;
            let Some(first) = page.first().map(|one| one.number) else { break };
            for one in page.into_iter().rev() {
                let started = matches!(one.item, Item::User { steered: false, .. });
                all.push(one);
                left -= usize::from(started);
                if left == 0 {
                    break 'pages;
                }
            }
            before = first;
        }
        let mut parts = vec![];
        for Numbered { number, item, .. } in all.into_iter().rev() {
            let part = match item {
                Item::Agent { text } => Some(text),
                Item::User { text, attachments, .. } if turns.is_some() => {
                    let names = attachments.into_iter().map(|one| format!("[{}]", one.name));
                    let all: Vec<_> = [text].into_iter().filter(|text| !text.is_empty()).chain(names).collect();
                    Some(quoted(&all.join("\n")))
                }
                Item::Tool(tool) if turns.is_some() => Some(format!("- {}", tool.title.replace('\n', " "))),
                Item::Subagent(one) if turns.is_some() => {
                    Some(self.text(&phrases::chat_subagent_line(Arg::Number(number.into()), Arg::Text(one.title))))
                }
                Item::End { detail, .. } if !detail.is_empty() => {
                    Some(self.text(&phrases::chat_failed(Arg::Text(detail))))
                }
                _ => None,
            };
            parts.extend(part.filter(|part| !part.trim().is_empty()));
        }
        // サブエージェントの確認にも、会話のほうから答えられる
        for number in chats.view(chat.id).map_err(failed)?.asks {
            let Some(Numbered { within: from, item, .. }) = chats.item(chat.id, number).map_err(failed)? else {
                continue;
            };
            if within.is_some() && within != from {
                continue;
            }
            if let Some(from) = from.filter(|_| within.is_none())
                && let Some(Item::Subagent(one)) = self.chat_item(chat.id, from)?
            {
                parts.push(self.text(&phrases::chat_subagent_line(Arg::Number(from.into()), Arg::Text(one.title))));
            }
            match item {
                Item::Permission(asked) => parts.push(self.permission_text(chat, number, &asked)?),
                Item::Question(asked) => parts.push(self.question_text(number, &asked)),
                _ => {}
            }
        }
        Ok(parts.join("\n\n"))
    }

    /// 許可を求めている中身と、選べるもの。
    fn permission_text(&self, chat: &Chat, number: u32, asked: &Permission) -> Result<String, Message> {
        let title = match self.chat_item(chat.id, asked.tool)? {
            Some(Item::Tool(tool)) => tool.title,
            _ => String::new(),
        };
        let mut lines = vec![self.text(&phrases::chat_asks_permission(Arg::Number(number.into()), Arg::Text(title)))];
        if let Some(detail) = self.chat_detail(chat.id, asked.tool)? {
            if !detail.input.is_null() {
                lines.push(detail.input.to_string());
            }
            lines.extend(detail.content.into_iter().filter_map(|content| match content {
                Content::Text { text } => Some(text),
                Content::Diff { path, old, new } => {
                    Some(format!("{path}\n{}{}", marked(&old.unwrap_or_default(), '-'), marked(&new, '+')))
                }
                Content::Image { .. } | Content::Other { .. } => None,
            }));
        }
        lines.extend(asked.options.iter().map(|option| format!("- {}: {}", option.id, option.name)));
        Ok(lines.join("\n"))
    }

    /// 質問と、欄ごとの選べるもの。
    fn question_text(&self, number: u32, asked: &Question) -> String {
        let title = phrases::chat_asks_question(Arg::Number(number.into()), Arg::Text(asked.message.clone()));
        let mut lines = vec![self.text(&title)];
        for field in &asked.fields {
            let about = [&field.key, &field.title, &field.detail].into_iter().filter(|text| !text.is_empty());
            lines.push(about.cloned().collect::<Vec<_>>().join(" / "));
            lines.extend(field.picks.iter().map(|pick| format!("- {}: {}", pick.value, pick.detail)));
        }
        lines.join("\n")
    }
}

/// 行ごとに、前に印を付ける。
fn marked(text: &str, mark: char) -> String {
    text.lines().map(|line| format!("{mark}{line}\n")).collect()
}

/// 指示を、Markdown の引用にする。
fn quoted(text: &str) -> String {
    text.lines().map(|line| format!("> {line}")).collect::<Vec<_>>().join("\n")
}

/// CLI で打った答え。JSON の表なら、そのまま。文字なら、入る初めの欄の値にする。
fn typed(asked: &Question, text: &str) -> Value {
    if text.is_empty() {
        return Value::Null;
    }
    if let Ok(Value::Object(content)) = serde_json::from_str(text) {
        return content.into();
    }
    let value = |kind| match kind {
        FieldKind::Text | FieldKind::One => Some(json!(text)),
        FieldKind::Many => Some(text.split(',').map(str::trim).collect()),
        FieldKind::Number | FieldKind::Integer | FieldKind::Switch => serde_json::from_str(text).ok(),
    };
    let one = |field: &chat::Field| Some(Map::from_iter([(field.key.clone(), value(field.kind)?)]));
    let fitting = asked.fields.iter().filter_map(one).find(|content| asked.takes(content));
    fitting.map_or_else(|| text.into(), Value::Object)
}
