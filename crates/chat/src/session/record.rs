//! 往復の前と後に、作業フォルダの様子を残す。残すのは別のスレッドで、ここは頼むことと、受け取ることだけ。

use std::time::{Duration, Instant};

use serde_json::Value;

use super::{Asked, Kept, Session};
use crate::{
    checkpoint::{Snapshot, Work},
    draft::Attachment,
    model::{End, Item, Note, Phase},
    ports::Swap,
};

/// 前の様子を残し終えるのを待つ時間。これより長くかかるフォルダでは、残すのをやめる。
const PATIENCE: Duration = Duration::from_secs(10);

/// 頼むこと。`number` は、結果を書くやり取りの番号。
pub(crate) enum Job {
    /// 往復の前（初めの指示に書く）
    Before { number: u32, folder: String },
    /// 往復の後（往復の終わりに書く）
    After { number: u32, folder: String, before: Snapshot },
}

/// 残したもの。
pub(crate) enum Recorded {
    /// git で管理していないフォルダなら None
    Before(Option<Snapshot>),
    After(Work),
}

/// 前の様子を残し終えるのを待っている、送る指示。
pub(super) struct Preparing {
    number: u32,
    params: Value,
    since: Instant,
    /// この指示から、会話の名前を付けた
    named: bool,
}

impl Session {
    /// 前の様子を残してから、指示を渡す。
    pub(super) fn prepare(&mut self, number: u32, params: Value, named: bool) {
        let asked = self
            .recorder
            .as_ref()
            .filter(|_| !self.slow)
            .is_some_and(|recorder| recorder.send(Job::Before { number, folder: self.folder.clone() }).is_ok());
        if asked {
            self.recording += 1;
            self.preparing = Some(Preparing { number, params, since: Instant::now(), named });
        } else {
            self.ask(Asked::Prompt, "session/prompt", params);
        }
    }

    /// 1 秒ごとに呼ぶ。待ちすぎていたら、残すのをやめて、指示を渡す。
    pub fn tick(&mut self) {
        if self.preparing.as_ref().is_some_and(|one| one.since.elapsed() > PATIENCE) {
            self.slow = true;
            let quiet = self.quiet;
            self.push(Item::Note { note: Note::Unrecorded, name: String::new(), value: String::new() }, None);
            self.quiet = quiet;
            self.deliver_prepared();
        }
    }

    fn deliver_prepared(&mut self) {
        if let Some(Preparing { params, .. }) = self.preparing.take() {
            self.ask(Asked::Prompt, "session/prompt", params);
        }
    }

    /// 往復が終わった。`number` は、往復の終わりの番号。
    pub(super) fn record_end(&mut self, number: u32) {
        let (Some(before), Some(recorder)) = (self.before.take(), &self.recorder) else { return };
        if recorder.send(Job::After { number, folder: self.folder.clone(), before }).is_ok() {
            self.recording += 1;
        }
    }

    /// 残し終えたか、できなかった。
    pub(crate) fn recorded(&mut self, job: &Job, done: Result<Recorded, String>) {
        self.recording = self.recording.saturating_sub(1);
        let done = done.inspect_err(|e| log::warn!("chat {} could not record the folder: {e}", self.chat.id.0)).ok();
        match (job, done) {
            (Job::Before { number, .. }, done) => {
                // 待つのをやめて渡した後や、止めた後に届いたものは、もう「前」ではない
                if self.preparing.as_ref().is_none_or(|one| one.number != *number) {
                    return;
                }
                if let Some(Recorded::Before(Some(snapshot))) = done {
                    self.before = Some(snapshot.clone());
                    if let Some(Kept { item: Item::User { files, .. }, unsaved, .. }) = self.keep(*number) {
                        (*files, *unsaved) = (Some(snapshot), true);
                    }
                }
                self.deliver_prepared();
            }
            (Job::After { number, .. }, Some(Recorded::After(now))) => {
                if let Some(Kept { item: Item::End { work, .. }, unsaved, .. }) = self.keep(*number) {
                    (*work, *unsaved) = (Some(now), true);
                    self.show_item(*number);
                    self.try_save();
                    self.tidy();
                }
            }
            _ => {}
        }
    }

    /// まだ渡していない指示があれば、送らなかったことにして返す。やり取りに残すと、相手が読んだように見える。
    pub(super) fn take_back(&mut self) -> Option<(String, Vec<Attachment>)> {
        let Preparing { number, named, .. } = self.preparing.take()?;
        (self.before, self.quiet, self.phase) = (None, None, Phase::Ready);
        let item = self.keep(number).map(|kept| kept.item.clone());
        let Some(Item::User { text, attachments, spot, .. }) = item else {
            self.finish(End::Stopped, String::new());
            return None;
        };
        let notes = &mut self.chat.notes;
        (notes.turn, notes.end) = (None, spot);
        notes.groups += 1;
        if named {
            (notes.title, notes.updated) = (String::new(), 0);
        }
        if let Some(brief) = notes.brief.as_mut().filter(|brief| brief.given == Some(number)) {
            brief.given = None;
        }
        self.kept.remove(&number);
        let swap = Swap { from: number, to: number, group: notes.groups, back: None };
        let hidden = self.repository.swap(self.chat.id, &self.chat.notes, swap).and_then(|()| self.retell());
        if let Err(e) = hidden {
            log::error!("chat {} could not take back a prompt: {e:?}", self.chat.id.0);
        }
        Some((text, attachments))
    }
}
