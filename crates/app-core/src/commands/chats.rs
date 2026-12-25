//! エージェントとの会話。

use std::time::Duration;

use chat::{Chat, ChatId, Choice, Content, FieldKind, Item, Numbered, Permission, Question};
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
    /// 指示を送る。片付けたタスクのものなら、一覧に戻る。
    /// `files` は、付けるもの（絶対パス）。
    fn tell_chat(&self, chat: ChatId, text: &str, files: &[String]) -> Result<(), Message> {
        let added = self.added_files(chat, files)?;
        self.wake_chat(chat)?;
        self.chats()?.send_with(chat, text, added).map_err(|e| chat_error(e, chat))?;
        self.typed.add(self.find_chat(chat)?.task);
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
                    self.tell_chat(chat, &text.unwrap_or_default(), &files)?;
                }
                Ok(json!(chat))
            }
            "send" => {
                let Send { chat, text, files } = ask.read()?;
                self.tell_chat(self.shown_chat(&chat, by)?, &text, &files)?;
                DONE
            }
            "draft" => {
                let Send { chat, text, files } = ask.read()?;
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
                let Read { chat, turns } = ask.read()?;
                Ok(self.transcript(&self.chat_named(&chat)?, turns)?.into())
            }
            "wait" => {
                let Wait { chat, seconds } = ask.read()?;
                let chat = self.chat_named(&chat)?.id;
                let limit = Duration::from_secs(seconds.unwrap_or(PATIENCE));
                Ok(json!(self.chats()?.wait(chat, limit).map_err(|e| chat_error(e, chat))?))
            }
            "answer" => self.answer_chat(ask),
            "stop" => {
                let chat = self.chat_named(&ask.read::<OfChat>()?.chat)?.id;
                Ok(json!(self.chats()?.stop(chat).map_err(|e| chat_error(e, chat))?))
            }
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
            _ => ask.unknown(),
        }
    }

    /// `name` の指す会話。閉じてあれば、後ろのタブに出す（出ていない所でエージェントを動かすと、確認待ちにも気づけず、止めることもできない）。
    fn shown_chat(&self, name: &str, by: &By) -> Result<ChatId, Message> {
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
        let title = if notes.title.is_empty() { notes.draft.title() } else { notes.title.clone() };
        Ok(json!({
            "chat": id, "task": task, "tab": self.chat_tab_name(chat), "agent": agent, "status": status,
            "title": title, "updated": notes.updated, "draft": !notes.draft.is_empty(),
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
        let found = self.chats()?.items(chat, number.saturating_add(1), 1).map_err(|e| chat_error(e, chat))?;
        Ok(found.into_iter().find(|one| one.number == number).map(|one| one.item))
    }

    /// やり取りを、文字にする。`turns` が無ければ、最後の返事だけ。答えを待っていれば、終わりに、その中身を足す。
    fn transcript(&self, chat: &Chat, turns: Option<usize>) -> Result<String, Message> {
        let chats = self.chats()?;
        let failed = |e| chat_error(e, chat.id);
        let (mut all, mut left) = (vec![], turns.unwrap_or(1));
        let mut before = u32::MAX;
        'pages: loop {
            let page = chats.items(chat.id, before, 100).map_err(failed)?;
            let Some(first) = page.first().map(|one| one.number) else { break };
            for one in page.into_iter().rev() {
                let started = matches!(one.item, Item::User { .. });
                all.push(one);
                left -= usize::from(started);
                if left == 0 {
                    break 'pages;
                }
            }
            before = first;
        }
        let asks = chats.view(chat.id).map_err(failed)?.asks;
        let mut parts = vec![];
        for Numbered { number, item } in all.into_iter().rev() {
            let part = match item {
                Item::Agent { text } => Some(text),
                Item::User { text, attachments } if turns.is_some() => {
                    let names = attachments.into_iter().map(|one| format!("[{}]", one.name));
                    let all: Vec<_> = [text].into_iter().filter(|text| !text.is_empty()).chain(names).collect();
                    Some(quoted(&all.join("\n")))
                }
                Item::Tool(tool) if turns.is_some() => Some(format!("- {}", tool.title.replace('\n', " "))),
                Item::Permission(asked) if asks.contains(&number) => Some(self.permission_text(chat, number, &asked)?),
                Item::Question(asked) if asks.contains(&number) => Some(self.question_text(number, &asked)),
                Item::End { detail, .. } if !detail.is_empty() => {
                    Some(self.text(&phrases::chat_failed(Arg::Text(detail))))
                }
                _ => None,
            };
            parts.extend(part.filter(|part| !part.trim().is_empty()));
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
                Content::Other { .. } => None,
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
