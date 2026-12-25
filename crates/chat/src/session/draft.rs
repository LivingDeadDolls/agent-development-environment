//! 書きかけの指示。文は、打っている間は画面が持ち、落ち着いたら届く。添付は、いつもここが持つ。

use kernel::StoreError;

use super::{Change, Session};
use crate::{
    ChatError, Way,
    draft::{Added, Attached, Attachment, Draft, LONG, MOST, TOTAL},
    ports::Numbered,
};

/// 1 回の指示に付けられるか。
pub(super) fn check<'a>(all: impl Iterator<Item = &'a Attached> + Clone) -> Result<(), ChatError> {
    if all.clone().count() > MOST {
        return Err(ChatError::TooMany);
    }
    if all.clone().any(|one| matches!(one, Attached::Excerpt { bytes, .. } if *bytes > LONG as u64)) {
        return Err(ChatError::TooLong);
    }
    if all.map(Attached::bytes).sum::<u64>() > TOTAL { Err(ChatError::TooLarge) } else { Ok(()) }
}

impl Session {
    /// 打つのが止まるたびに届くので、すぐに書く（急にアプリが終わっても、残るように）。
    pub fn keep_draft(&mut self, text: &str) -> Result<(), StoreError> {
        let draft = &mut self.chat.notes.draft.text;
        if draft != text {
            *draft = text.into();
            self.unsaved = true;
        }
        self.save()
    }

    /// 文を足す。画面が付いていれば、画面に渡す（打っている途中の文は、画面だけが持っている）。
    pub fn insert(&mut self, text: &str) {
        if self.listeners.iter().all(|(_, within, _)| within.is_some()) {
            let before = self.chat.notes.draft.text.trim_end();
            let all: Vec<_> = [before, text].into_iter().filter(|part| !part.is_empty()).collect();
            self.chat.notes.draft.text = all.join("\n");
            self.unsaved = true;
        } else {
            self.tell(None, &Change::Insert(text));
        }
    }

    /// 番号を付け、中身を保存する。
    fn put(&mut self, added: Vec<Added>) -> Result<Vec<Attachment>, ChatError> {
        let mut all = vec![];
        for Added { name, kind, body } in added {
            self.chat.notes.attached += 1;
            let id = self.chat.notes.attached;
            if let Some(body) = &body {
                self.repository.put_body(self.chat.id, id, body)?;
            }
            all.push(Attachment { id, name, kind });
        }
        self.unsaved = true;
        Ok(all)
    }

    /// 書きかけの指示に付ける。
    pub fn attach(&mut self, added: Vec<Added>) -> Result<(), ChatError> {
        let before = self.chat.notes.draft.attachments.iter().map(|one| &one.kind);
        check(before.chain(added.iter().map(|one| &one.kind)))?;
        let added = self.put(added)?;
        self.chat.notes.draft.attachments.extend(added);
        self.show();
        Ok(self.save()?)
    }

    /// 抜き出した文に付けたコメントを変える。
    pub fn annotate(&mut self, id: u32, comment: &str) -> Result<(), ChatError> {
        for one in &mut self.chat.notes.draft.attachments {
            if let Attached::Excerpt { note, .. } = &mut one.kind
                && one.id == id
            {
                *note = comment.trim().into();
            }
        }
        self.show();
        Ok(self.save()?)
    }

    pub fn detach(&mut self, id: u32) -> Result<(), ChatError> {
        self.chat.notes.draft.attachments.retain(|one| one.id != id);
        // 戻したことがあれば、やり取りの中の指示にも付いているものかもしれない
        if self.chat.notes.groups == 0 {
            self.repository.remove_body(self.chat.id, id)?;
        }
        self.show();
        Ok(self.save()?)
    }

    /// 書きかけの指示を送る。`text` は、画面が持っている今の文。送れなければ、書きかけのまま残る。
    pub fn send_draft(&mut self, text: &str, way: Way) -> Result<(), ChatError> {
        let Draft { attachments, .. } = std::mem::take(&mut self.chat.notes.draft);
        let checked = check(attachments.iter().map(|one| &one.kind));
        let sent = checked.and_then(|()| self.send(text, attachments.clone(), way));
        if sent.is_err() {
            self.chat.notes.draft = Draft { text: text.into(), attachments };
        }
        sent
    }

    /// 書きかけの指示とは別のものを、添付と一緒に送る。
    pub fn send_with(&mut self, text: &str, added: Vec<Added>, way: Way) -> Result<(), ChatError> {
        check(added.iter().map(|one| &one.kind))?;
        let attachments = self.put(added)?;
        self.send(text, attachments, way)
    }

    /// ほかの会話の書きかけと、取っておいたものを、引き継ぐ。`attached` は、そこで添付に付けた最後の番号。
    pub fn take_over(&mut self, draft: Draft, shelf: Vec<Draft>, attached: u32) -> Result<(), StoreError> {
        let notes = &mut self.chat.notes;
        (notes.draft, notes.shelf, notes.attached) = (draft, shelf, attached);
        self.show();
        self.save()
    }

    /// 書きかけの指示を、付けたものごと取っておき、入力欄を空にする。`text` は、画面が持っている今の文。
    pub fn shelve(&mut self, text: &str) -> Result<(), ChatError> {
        let notes = &mut self.chat.notes;
        let draft = Draft { text: text.into(), ..notes.draft.clone() };
        if draft.is_empty() {
            return Err(ChatError::Blank);
        }
        let before = (std::mem::take(&mut notes.draft), notes.shelf.clone());
        notes.shelf.push(draft);
        self.rearranged(before)
    }

    /// 書きかけと棚を、入れ替えた。書けなければ、元に戻す（画面も、打った文を戻す）。
    fn rearranged(&mut self, before: (Draft, Vec<Draft>)) -> Result<(), ChatError> {
        self.unsaved = true;
        if let Err(e) = self.save() {
            (self.chat.notes.draft, self.chat.notes.shelf) = before;
            return Err(e.into());
        }
        self.show();
        Ok(())
    }

    /// 取っておいた `at` 番目を、入力欄に戻す。今の書きかけがあれば、代わりに取っておく。返すのは、戻した文。
    pub fn unshelve(&mut self, at: usize, text: &str) -> Result<String, ChatError> {
        let notes = &mut self.chat.notes;
        if at >= notes.shelf.len() {
            return Err(ChatError::NotShelved);
        }
        let before = (notes.draft.clone(), notes.shelf.clone());
        let back = notes.shelf.remove(at);
        let text = text.into();
        let now = Draft { text, ..std::mem::replace(&mut notes.draft, back) };
        if !now.is_empty() {
            notes.shelf.push(now);
        }
        self.rearranged(before)?;
        Ok(self.chat.notes.draft.text.clone())
    }

    /// 利用者の指示だけを、`before` より前から、最後の `count` 個。
    pub fn sent(&mut self, before: u32, count: u32) -> Result<Vec<Numbered>, StoreError> {
        self.save()?;
        self.repository.sent(self.chat.id, before, count)
    }
}
