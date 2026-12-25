//! 会話を前の指示まで戻す・元に戻す。1 往復ごとの変更を見る。

use std::path::{Path, PathBuf};

use chat::{Aim, Chat, ChatId, How, Moved, Plan, Planned};
use kernel::{Message, TaskId};
use serde::Deserialize;
use serde_json::{Value, json};

use super::Ask;
use crate::{
    Core,
    errors::{chat_error, store_error},
    phrases,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rewind {
    chat: String,
    /// どの指示の前まで戻すか（`chat.turns` の番号）
    number: u32,
    /// エージェントが変えたファイルも戻す
    #[serde(default)]
    files: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Undo {
    chat: String,
    #[serde(default)]
    files: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Changes {
    chat: String,
    number: u32,
}

fn mark(how: How) -> &'static str {
    match how {
        How::Added => "added",
        How::Changed => "changed",
        How::Deleted => "deleted",
        How::Unsaved => "unsaved",
    }
}

impl Core {
    pub(super) fn chat_move(&self, action: &str, ask: Ask) -> Result<Value, Message> {
        match action {
            "rewind" => {
                let Rewind { chat, number, files } = ask.read()?;
                let chat = self.chat_named(&chat)?.id;
                self.move_from_outside(chat, Some(number), files)
            }
            "undo" => {
                let Undo { chat, files } = ask.read()?;
                let chat = self.chat_named(&chat)?.id;
                self.move_from_outside(chat, None, files)
            }
            "changes" => {
                let Changes { chat, number } = ask.read()?;
                let chat = self.chat_named(&chat)?;
                let folder = self.chat_folder(&chat)?.display().to_string();
                let changed = self.chats()?.changed(chat.id, &folder, number).map_err(|e| chat_error(e, chat.id))?;
                Ok(changed.into_iter().map(|one| json!({ "how": mark(one.how), "path": one.path })).collect())
            }
            _ => ask.unknown(),
        }
    }

    /// 戻し、そのままにしたファイル（会話の外でも変わったもの、戻せなかったもの）を返す。
    fn move_from_outside(&self, chat: ChatId, number: Option<u32>, files: bool) -> Result<Value, Message> {
        let plan = if files { self.plan_chat(chat, number)? } else { None };
        if files && plan.is_none() {
            return Err(phrases::error_chat_unrecorded());
        }
        let Plan { files, seen, .. } = plan.unwrap_or_default();
        let (kept, moving): (Vec<Planned>, Vec<Planned>) = files.into_iter().partition(|one| one.outside);
        let paths = |all: Vec<Planned>| all.into_iter().map(|one| one.path).collect::<Vec<_>>();
        let Moved { text, left } = self.move_chat(chat, number, &paths(moving), &seen)?;
        let kept = [paths(kept), left].concat();
        Ok(json!({ "text": text, "kept": kept }))
    }

    fn chat_folder(&self, chat: &Chat) -> Result<PathBuf, Message> {
        self.work_folder(chat.task)
    }

    /// 戻すと変わるファイル。作業フォルダの記録が無ければ None。`number` は、どの指示の前まで戻すか。None なら、前に戻したのを、元に戻す。
    pub fn plan_chat(&self, chat: ChatId, number: Option<u32>) -> Result<Option<Plan>, Message> {
        let found = self.find_chat(chat)?;
        let folder = self.chat_folder(&found)?;
        let beside = self.beside(&found, &folder)?;
        let folder = folder.display().to_string();
        self.chats()?.plan(chat, &folder, aim(number), &beside).map_err(|e| chat_error(e, chat))
    }

    /// 戻す。`files` は、一緒に戻すファイル、`seen` は、それを決めたときの様子（`Plan::seen`）。
    pub fn move_chat(&self, chat: ChatId, number: Option<u32>, files: &[String], seen: &str) -> Result<Moved, Message> {
        let found = self.find_chat(chat)?;
        let folder = self.chat_folder(&found)?;
        let chats = self.chats()?;
        // 作業の途中のファイルまで、書き換えてしまう
        if !files.is_empty() && self.beside(&found, &folder)?.iter().any(|other| chats.is_busy(*other)) {
            return Err(phrases::error_chat_folder_busy());
        }
        let folder = folder.display().to_string();
        let moved = chats.move_to(chat, &folder, aim(number), Some((files, seen))).map_err(|e| chat_error(e, chat))?;
        if let Some(tab) = self.chat_tab(&found) {
            // 相手を替える前まで戻ることがある
            let same = self.find_chat(chat).is_ok_and(|now| now.agent == found.agent);
            let marked = if same { Ok(()) } else { self.mark_agent(tab, chat) };
            // 打ち始める前に、相手の側でも戻しておく。起動できなくても、会話は戻っていて、送ったときにもう一度試す
            if let Err(e) = marked.and_then(|()| self.wake_chat(chat)) {
                log::warn!("could not start the agent after a rewind: {}", e.key);
            }
        }
        Ok(moved)
    }

    /// 同じ作業ツリーで話している、ほかの会話。
    fn beside(&self, chat: &Chat, folder: &Path) -> Result<Vec<ChatId>, Message> {
        let own = top_of(folder);
        let same = |other: &Chat| {
            other.id != chat.id && self.work_folder(other.task).is_ok_and(|folder| top_of(&folder) == own)
        };
        let all = self.chats()?.list().map_err(store_error)?;
        Ok(all.iter().filter(|other| same(other)).map(|other| other.id).collect())
    }

    /// もう無い会話などの、作業フォルダの記録を片付ける。起動したときに呼ぶ。
    pub fn sweep_chat_records(&self) {
        if let (Ok(chats), Ok(board)) = (self.chats(), self.board()) {
            board.projects.iter().for_each(|project| chats.sweep_records(&project.path));
        }
    }

    /// タスクの会話の、作業フォルダの記録を片付ける。`folder` は、同じリポジトリの中のフォルダ。
    pub(crate) fn forget_chat_records(&self, chats: &[ChatId], folder: &str) {
        if let Ok(all) = self.chats() {
            chats.iter().for_each(|chat| all.forget_records(*chat, folder));
        }
    }

    /// タスクの会話の番号と、記録を片付けるときに使うフォルダ（worktree を消しても残る、元のプロジェクトのもの）。
    pub(crate) fn chat_records(&self, task: TaskId) -> Option<(Vec<ChatId>, String)> {
        let folder = self.tasks().ok()?.project_folder(task).ok()?;
        let all = self.chats().ok()?.list().ok()?;
        Some((all.iter().filter(|chat| chat.task == task).map(|chat| chat.id).collect(), folder))
    }
}

/// 作業ツリーの一番上。git で管理していなければ、そのフォルダ。
fn top_of(folder: &Path) -> PathBuf {
    let real = folder.canonicalize().unwrap_or_else(|_| folder.into());
    let top = real.ancestors().find(|at| at.join(".git").exists()).map(Path::to_owned);
    top.unwrap_or(real)
}

fn aim(number: Option<u32>) -> Aim {
    number.map_or(Aim::Undo, Aim::Before)
}
