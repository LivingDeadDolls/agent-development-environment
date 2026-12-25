//! 会話の途中からの分岐と、会話の要約。エージェントの側での位置を覚えておき、そこまでを写して始める。

use std::mem;

use serde_json::{Value, json};

use super::{Asked, Kept, PAGE, Session, handoff::agent_before, now};
use crate::{
    ChatError, Way, acp,
    model::{Compaction, Item, Note, Notes, Progress, Spot, Usage},
};

/// 写す範囲。`last` 番までで、エージェントの側では `spot` まで。
pub(super) struct Copied {
    pub last: u32,
    pub spot: Option<Spot>,
}

/// 今の要約の、エージェントが付けた番号と、やり取りの中の番号。
pub(super) type Compacting = (String, u32);

impl Session {
    /// 会話の中の位置を知らされた。指示を送って、まだ何も返ってきていなければ、その指示のすぐ前。ほかは、今の終わり。
    pub(super) fn mark(&mut self, update: &Value) {
        let (Some(cursor), Some(session)) = (acp::cursor(update), self.chat.notes.session.clone()) else { return };
        let here = Spot { session, cursor: Some(cursor) };
        if let Some(number) = self.quiet
            && let Some(Kept { item: Item::User { spot, .. }, unsaved, .. }) = self.keep(number)
        {
            (*spot, *unsaved) = (Some(here), true);
            return self.show_item(number);
        }
        self.chat.notes.end = Some(here);
        self.unsaved = true;
    }

    /// 別の会話を写して始める。写せない相手なら、新しい会話にする。
    pub(super) fn copy_session(&mut self, from: Spot) {
        if !self.chat.notes.can.fork {
            return self.start_over();
        }
        let mut params = json!({ "cwd": self.folder, "mcpServers": [], "sessionId": from.session });
        if let Some(cursor) = from.cursor {
            params["cursorId"] = cursor.into();
        }
        self.ask(Asked::Fork, "session/fork", params);
    }

    /// `at` 番のやり取りが入っている往復の終わりまでを写した、新しい会話のもと。無ければ、最後に終わった往復まで。
    /// 返すのは、写すやり取りの最後の番号と、新しい会話の `Notes` と、そのときの相手。
    pub fn branch(&mut self, at: Option<u32>) -> Result<(u32, Notes, String), ChatError> {
        self.save()?;
        let Copied { last, spot } = self.end_of(at)?;
        let newest = self.end_of(None)?.last;
        let notes = &self.chat.notes;
        // 一番終わりなら、位置を知らされていなくても写せる
        let whole = last == newest && notes.turn.is_none() && notes.can.fork;
        let whole = notes.session.clone().filter(|_| whole).map(|session| Spot { session, cursor: None });
        let from = spot.or(whole).ok_or(ChatError::Unable)?;
        // 後で相手を替えていたら、そのときの相手と続ける
        let agent = agent_before(&self.since(last + 1)?).unwrap_or_else(|| self.chat.agent.clone());
        let going = self.kept.iter().filter(|(number, kept)| **number <= last && kept.is_going());
        let notes = Notes {
            title: notes.title.clone(),
            options: self.options_of(&agent),
            going: going.map(|(number, _)| *number).collect(),
            can: notes.can,
            updated: now(),
            seen: true,
            end: Some(from.clone()).filter(|from| from.cursor.is_some()),
            from: Some(from),
            origin: Some(self.chat.id),
            subagents: notes.subagents.clone(),
            takes: notes.takes,
            attached: notes.attached,
            ..Notes::default()
        };
        Ok((last, notes, agent))
    }

    /// `at` 番か、その後で、初めに往復が終わった所。無ければ、最後に終わった所。
    pub(super) fn end_of(&self, at: Option<u32>) -> Result<Copied, ChatError> {
        let (mut before, mut found) = (u32::MAX, None);
        loop {
            // 新しいほうから見ていく
            let page = self.repository.items(self.chat.id, None, before, PAGE)?;
            let Some(first) = page.first().map(|one| one.number) else { return found.ok_or(ChatError::Unable) };
            for one in page.into_iter().rev() {
                if at.is_some_and(|at| one.number < at) {
                    return found.ok_or(ChatError::Unable);
                }
                if let Item::End { spot, .. } = one.item {
                    found = Some(Copied { last: one.number, spot });
                    if at.is_none() {
                        return found.ok_or(ChatError::Unable);
                    }
                }
            }
            before = first;
        }
    }

    /// エージェントの側だけを、新しい会話にする。前のやり取りは残るが、エージェントは覚えていない。作業の途中なら断る。
    pub fn clear(&mut self) -> Result<(), ChatError> {
        if self.busy() {
            return Err(ChatError::Busy);
        }
        self.part();
        let notes = &mut self.chat.notes;
        (notes.session, notes.from, notes.end, notes.quota, notes.usage) = (None, None, None, None, None);
        self.push(Item::Note { note: Note::Cleared, name: String::new(), value: String::new() }, None);
        self.show();
        self.save().map_err(ChatError::Store)
    }

    // ---- 要約 ----

    /// 会話を要約させる。
    pub fn compact(&mut self) -> Result<(), ChatError> {
        if !self.chat.notes.can.compact {
            return Err(ChatError::Unable);
        }
        // 待っている指示があると、そちらが先に送られる
        if self.busy() || !self.chat.notes.queue.is_empty() {
            return Err(ChatError::Busy);
        }
        self.send(&format!("/{}", acp::COMPACT), vec![], Way::Queue)
    }

    /// 要約の知らせ。初めて聞く番号なら、やり取りに足す。
    pub(super) fn compaction(&mut self, update: &Value) {
        let Some(id) = update["compactionId"].as_str() else { return };
        let known = self.compacting.as_ref().filter(|(known, _)| known == id).map(|(_, number)| *number);
        let number = known.unwrap_or_else(|| {
            let blank = Compaction {
                progress: Progress::InProgress,
                summary: String::new(),
                error: String::new(),
                before: self.used,
                after: None,
            };
            let number = self.push(Item::Compaction(blank), None);
            self.compacting = Some((id.into(), number));
            number
        });
        self.change_compaction(number, |compaction| {
            if update["sessionUpdate"] == "compaction_summary_chunk" {
                compaction.summary.push_str(&acp::markdown(&update["content"]).unwrap_or_default());
            } else {
                acp::update_compaction(update, compaction);
            }
        });
    }

    fn change_compaction(&mut self, number: u32, change: impl FnOnce(&mut Compaction)) {
        let hidden = self.hidden.clone();
        let Some(Kept { item: Item::Compaction(compaction), unsaved, held, .. }) = self.keep(number) else { return };
        compaction.summary.push_str(&mem::take(held));
        change(compaction);
        hidden.join(&mut compaction.summary, held, "");
        *unsaved = true;
        self.show_item(number);
    }

    /// 会話の長さが届いた。要約の後に初めて届いたものは、要約した後の長さ。
    pub(super) fn measured(&mut self, update: &Value) {
        let Some(used) = update["used"].as_u64() else { return };
        self.used = Some(used);
        if let Some(now) = acp::usage(update) {
            let before = self.chat.notes.usage.take();
            // 費用は、往復の終わりにだけ届く相手がいる
            self.chat.notes.usage = Some(Usage { cost: now.cost.or(before.and_then(|before| before.cost)), ..now });
            self.show();
        }
        let Some((_, number)) = self.compacting else { return };
        let mut settled = false;
        self.change_compaction(number, |compaction| {
            // 終わる前に届くのは、要約に使った分も入った長さ
            if compaction.progress.is_over() && compaction.after.is_none() {
                compaction.after = Some(used).filter(|used| compaction.before.is_none_or(|before| *used < before));
                settled = true;
            }
        });
        if settled {
            self.compacting = None;
        }
    }
}
