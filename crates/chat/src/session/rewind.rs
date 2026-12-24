//! 前の指示まで戻して、やり直す。戻した分は消さずに取っておき、元に戻すときに入れ替える。

use super::{PAGE, Session};
use crate::{
    ChatError,
    checkpoint::{Snapshot, Span, Work},
    model::{Held, Item, Notes, Undo},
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
    fn since(&self, from: u32) -> Result<Vec<Numbered>, ChatError> {
        let (mut all, mut before) = (vec![], u32::MAX);
        loop {
            let mut page = self.repository.items(self.chat.id, before, PAGE)?;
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
                // 位置を知らされていないのが、一番初めの指示なら、何も話していない会話から始めればよい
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

    /// `number` 番のやり取りが入っている往復で、変わったもの。まだ終わっていないか、残していなければ None。
    pub fn work_of(&self, number: u32) -> Result<Option<Work>, ChatError> {
        let end = self.since(number)?.into_iter().find_map(|one| match one.item {
            Item::End { work, .. } => Some(work),
            _ => None,
        });
        Ok(end.flatten())
    }

    /// `number` 番より前に、指示があるか。
    fn asked_before(&self, number: u32) -> Result<bool, ChatError> {
        let mut before = number;
        loop {
            let page = self.repository.items(self.chat.id, before, PAGE)?;
            let Some(first) = page.first() else { return Ok(false) };
            if page.iter().any(|one| matches!(one.item, Item::User { .. })) {
                return Ok(true);
            }
            before = first.number;
        }
    }

    /// 会話を戻す。返すのは、戻した指示の文（元に戻したときは空）。`now` は、ファイルも戻すときの、戻す前の様子。
    pub fn move_to(&mut self, aim: Aim, now: Option<Snapshot>) -> Result<String, ChatError> {
        self.save()?;
        let (from, back, text) = match aim {
            Aim::Before(number) => (number, None, self.text_of(number)?),
            Aim::Undo => {
                let undo = self.chat.notes.undo.clone().ok_or(ChatError::Unable)?;
                (undo.start, Some(undo), String::new())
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
        };
        let mut notes = Notes { groups: group, undo: Some(undo), turn: None, ended: None, seen: true, ..old };
        let swap = Swap { from, group, back: back.as_ref().map(|back| back.group) };
        match back {
            None => {
                let spot = match leaving.into_iter().next().map(|one| one.item) {
                    Some(Item::User { spot, .. }) => spot,
                    _ => None,
                };
                (notes.session, notes.from, notes.end) = (None, spot.clone(), spot);
            }
            Some(Undo { session, from, end, title, .. }) => {
                (notes.session, notes.from, notes.end, notes.title) = (session, from, end, title);
                // 戻した後に何も話していなければ、入れ替えて見るものが無い
                if turns == 0 && notes.undo.as_ref().is_some_and(|undo| undo.files.is_none()) {
                    notes.undo = None;
                }
            }
        }
        self.part();
        self.repository.swap(self.chat.id, &notes, swap)?;
        self.chat.notes = notes;
        self.kept.clear();
        (self.plan, self.quiet, self.compacting, self.problem) = (None, None, None, None);
        (self.result, self.summary) = (None, String::new());
        // 待たせた指示は、戻す前の続きとして書いたもの。勝手には送らない
        self.paused = !self.chat.notes.queue.is_empty();
        if self.chat.notes.undo.is_some() {
            self.push(Item::Rewound { turns }, None);
        }
        self.show();
        self.save()?;
        self.retell()?;
        Ok(text)
    }

    fn text_of(&self, number: u32) -> Result<String, ChatError> {
        match self.repository.items(self.chat.id, number + 1, 1)?.pop() {
            Some(Numbered { number: found, item: Item::User { text, .. } }) if found == number => Ok(text),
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
