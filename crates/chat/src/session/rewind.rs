//! 前の指示まで戻して、やり直す。戻した分は消さずに取っておき、元に戻すときに入れ替える。

use std::mem;

use super::{PAGE, Session, handoff::agent_before};
use crate::{
    ChatError,
    checkpoint::{Snapshot, Span, Work},
    draft::Attachment,
    model::{Brief, Held, Item, Note, Notes, Undo, Waiting},
    ports::{Numbered, Swap},
};

/// 戻す先。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aim {
    /// `0` 番の指示のすぐ前
    Before(u32),
    /// 最後に戻したときの、戻す前
    Undo,
}

/// 戻すのに要るもの。
#[derive(Debug)]
pub(crate) struct Course {
    /// 戻した先の、作業フォルダの様子。残していなければ None
    pub target: Option<Snapshot>,
    /// 戻す範囲で、エージェント（か、前に戻したとき）が変えた間
    pub spans: Vec<Span>,
}

impl Session {
    /// `from` 番からの、見えているやり取りの全部。
    pub(super) fn since(&self, from: u32) -> Result<Vec<Numbered>, ChatError> {
        let (mut all, mut before) = (vec![], u32::MAX);
        loop {
            let mut page = self.repository.items(self.chat.id, None, before, PAGE)?;
            let Some(first) = page.first().map(|one| one.number) else { break };
            page.retain(|one| one.number >= from);
            all.splice(0..0, page);
            if first <= from {
                break;
            }
            before = first;
        }
        Ok(all)
    }

    /// 戻してよいかを確かめ、要るものを返す。作業の途中なら断る。
    pub fn course(&mut self, aim: Aim) -> Result<Course, ChatError> {
        if self.busy() {
            return Err(ChatError::Busy);
        }
        self.save()?;
        let span = |item: &Item| match item {
            Item::End { work: Some(work), .. } => Some(Span { from: work.from.clone(), to: work.to.tree.clone() }),
            _ => None,
        };
        let (target, mut spans, from) = match aim {
            Aim::Before(number) => {
                let all = self.since(number)?;
                let Some(Item::User { files, spot, steered: false, .. }) =
                    all.first().filter(|one| one.number == number).map(|one| &one.item)
                else {
                    return Err(ChatError::Unable);
                };
                // 位置を知らされていないのが、相手の側での初めの指示なら、何も話していない会話から始めればよい
                if (spot.is_none() || !self.chat.notes.can.fork) && self.asked_before(number)? {
                    return Err(ChatError::Unable);
                }
                (files.clone(), vec![], number)
            }
            Aim::Undo => {
                let undo = self.chat.notes.undo.as_ref().ok_or(ChatError::Unable)?;
                let held = undo.files.clone();
                let own = held.as_ref().and_then(|Held { before, after }| {
                    Some(Span { from: before.tree.clone(), to: after.as_ref()?.tree.clone() })
                });
                (held.map(|held| held.before), own.into_iter().collect(), undo.last + 1)
            }
        };
        spans.extend(self.since(from)?.iter().filter_map(|one| span(&one.item)));
        Ok(Course { target, spans })
    }

    /// `since`（UNIX 秒）の後に終わった往復で、エージェントが変えた間。戻したことによる変更も含む。
    pub fn worked_since(&mut self, since: i64) -> Result<Vec<Span>, ChatError> {
        self.save()?;
        let held = self.chat.notes.undo.as_ref().and_then(|undo| undo.files.as_ref());
        let moved = held.and_then(|Held { before, after }| {
            let after = after.as_ref().filter(|after| after.time >= since)?;
            Some(Span { from: before.tree.clone(), to: after.tree.clone() })
        });
        let (mut all, mut before) = (Vec::from_iter(moved), u32::MAX);
        loop {
            let page = self.repository.items(self.chat.id, None, before, PAGE)?;
            let Some(first) = page.first().map(|one| one.number) else { return Ok(all) };
            for one in page.into_iter().rev() {
                let Item::End { work: Some(Work { from, to, .. }), .. } = one.item else { continue };
                if to.time < since {
                    return Ok(all);
                }
                all.push(Span { from, to: to.tree });
            }
            before = first;
        }
    }

    /// `number` 番のやり取りが入っている往復で、変わったもの。まだ終わっていないか、残していなければ None。
    pub fn work_of(&self, number: u32) -> Result<Option<Work>, ChatError> {
        let end = self.since(number)?.into_iter().find_map(|one| match one.item {
            Item::End { work, .. } => Some(work),
            _ => None,
        });
        Ok(end.flatten())
    }

    /// 相手の側での同じ会話の中で、`number` 番より前に、指示があるか。
    fn asked_before(&self, number: u32) -> Result<bool, ChatError> {
        let mut before = number;
        loop {
            let page = self.repository.items(self.chat.id, None, before, PAGE)?;
            let Some(first) = page.first().map(|one| one.number) else { return Ok(false) };
            for one in page.into_iter().rev() {
                match one.item {
                    Item::User { .. } => return Ok(true),
                    // 相手の側は、ここから新しい会話になっている
                    Item::Note { note: Note::Fresh | Note::Cleared | Note::Switched, .. } => return Ok(false),
                    _ => {}
                }
            }
            before = first;
        }
    }

    /// 会話を戻す。返すのは、戻した指示の文（元に戻したときは空）。`now` は、ファイルも戻すときの、戻す前の様子。
    pub fn move_to(&mut self, aim: Aim, now: Option<Snapshot>) -> Result<String, ChatError> {
        self.save()?;
        let (from, back, (text, attachments)) = match aim {
            Aim::Before(number) => (number, None, self.asked_at(number)?),
            Aim::Undo => {
                let undo = self.chat.notes.undo.clone().ok_or(ChatError::Unable)?;
                (undo.start, Some(undo), (String::new(), vec![]))
            }
        };
        let leaving = self.since(from)?;
        let asked = |one: &&Numbered| matches!(one.item, Item::User { steered: false, .. });
        let turns = leaving.iter().filter(asked).count() as u32;
        let old = self.chat.notes.clone();
        let group = old.groups + 1;
        let undo = Undo {
            group,
            start: from,
            last: self.chat.last,
            turns,
            session: old.session.clone(),
            from: old.from.clone(),
            end: old.end.clone(),
            title: old.title.clone(),
            files: now.map(|before| Held { before, after: None }),
            agent: self.chat.agent.clone(),
            brief: old.brief.clone(),
        };
        // 戻す範囲で相手を替えていたら、その前の相手に戻る
        let agent = match &back {
            None => agent_before(&leaving),
            Some(undo) => Some(undo.agent.clone()).filter(|agent| !agent.is_empty()),
        };
        // 上限が戻ったら続けるのも、戻す前の続き
        let (undo, going) = (Some(undo), vec![]);
        let (turn, ended, next, quota, usage) = (None, None, None, None, None);
        let mut notes = Notes { groups: group, undo, going, turn, ended, seen: true, next, quota, usage, ..old };
        let swap = Swap { from, to: u32::MAX, group, back: back.as_ref().map(|back| back.group) };
        match back {
            None => {
                let spot = match leaving.into_iter().next().map(|one| one.item) {
                    Some(Item::User { spot, .. }) => spot,
                    _ => None,
                };
                (notes.session, notes.from, notes.end) = (None, spot.clone(), spot);
                // 替える前まで戻れば、要点は要らない。渡した指示ごと戻すなら、また渡す
                let own = self.chat.id;
                notes.brief = notes.brief.take().filter(|brief| brief.chat != own || brief.last < from).map(|brief| {
                    let given = brief.given.filter(|given| *given < from);
                    Brief { given, ..brief }
                });
            }
            Some(Undo { session, from, end, title, brief, .. }) => {
                (notes.session, notes.from, notes.end, notes.title) = (session, from, end, title);
                notes.brief = brief;
                // 戻した後に何も話していなければ、入れ替えて見るものが無い
                if turns == 0 && notes.undo.as_ref().is_some_and(|undo| undo.files.is_none()) {
                    notes.undo = None;
                }
            }
        }
        self.part();
        // 裏で動いていたものが、止まったことを書き留める。元に戻すと、また見える
        self.save()?;
        self.repository.swap(self.chat.id, &notes, swap)?;
        self.chat.notes = notes;
        if let Some(agent) = agent.filter(|agent| *agent != self.chat.agent) {
            self.become_agent(agent);
        }
        self.kept.clear();
        (self.quiet, self.compacting, self.problem) = (None, None, None);
        (self.result, self.summary) = (None, String::new());
        (self.paused, self.held) = (false, None);
        if self.chat.notes.undo.is_some() {
            self.push(Item::Rewound { turns }, None);
        }
        // 戻した指示は、直して送れるように、書きかけに足す。待たせた指示も、戻す前の続きとして書いたものなので、勝手には送らない
        let queue = mem::take(&mut self.chat.notes.queue).into_iter();
        let (mut texts, mut added) = (vec![text.clone()], attachments);
        for Waiting { text, attachments, .. } in queue {
            texts.push(text);
            added.extend(attachments);
        }
        // 前にも戻していれば、もう入っているものがある
        let draft = &mut self.chat.notes.draft.attachments;
        added.retain(|one| draft.iter().all(|own| own.id != one.id));
        draft.extend(added);
        self.show();
        self.save()?;
        self.retell()?;
        texts.retain(|text| !text.is_empty());
        if !texts.is_empty() {
            self.insert(&texts.join("\n\n"));
        }
        Ok(text)
    }

    /// 戻し終えたか、戻せなかった。その間に届いた指示があれば、送る。
    pub fn moved(&mut self) {
        self.moving = false;
        self.pump();
        self.show();
    }

    /// `number` 番の指示の、文と、付けたもの。
    fn asked_at(&self, number: u32) -> Result<(String, Vec<Attachment>), ChatError> {
        match self.repository.item(self.chat.id, number)? {
            Some(Numbered { within: None, item: Item::User { text, attachments, .. }, .. }) => Ok((text, attachments)),
            _ => Err(ChatError::Unable),
        }
    }

    /// ファイルを戻し終えた後の様子。元に戻すときに、ここまでの分が、こちらのしたことだと分かるように。
    pub fn moved_files(&mut self, after: Snapshot) {
        if let Some(Undo { files: Some(held), .. }) = &mut self.chat.notes.undo {
            held.after = Some(after);
            self.unsaved = true;
            self.try_save();
        }
    }
}
