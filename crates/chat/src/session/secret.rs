//! エージェントが利用者に頼む、秘密の値。値そのものは、ここには来ない（ファイルの場所だけを返す）。

use serde::Serialize;

use super::Session;
use crate::{ChatError, acp, hidden::MARK, model::Item};

/// 頼まれていること 1 つ。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SecretAsk {
    pub id: u64,
    pub name: String,
    /// 何に使うか。無ければ空
    pub detail: String,
}

/// 頼んだ側が、まだ受け取っていないもの。
pub(super) struct Wanted {
    ask: SecretAsk,
    /// 値の入ったファイルの場所。断ったら None。答えるまでは、外側が None
    answer: Option<Option<String>>,
}

impl Session {
    /// 答えを待っているもの。頼まれた順。
    pub(super) fn secret_asks(&self) -> Vec<SecretAsk> {
        self.wanted_secrets.iter().filter(|one| one.answer.is_none()).map(|one| one.ask.clone()).collect()
    }

    pub fn ask_secret(&mut self, name: &str, detail: &str) -> u64 {
        // エージェントの書いた文字なので、見た目を偽れるものを除く
        let (name, detail) = (acp::plain(name).replace('\n', " "), acp::plain(detail));
        // 同じ名前で頼み直したら、前に頼んだ側は、もう待っていない（コマンドの時間切れなどで、伝えずに終わる）
        for one in self.wanted_secrets.iter_mut().filter(|one| one.ask.name == name) {
            one.answer.get_or_insert(None);
        }
        self.last_asked += 1;
        let ask = SecretAsk { id: self.last_asked, name, detail };
        let id = ask.id;
        self.wanted_secrets.push(Wanted { ask, answer: None });
        self.changes += 1;
        self.show();
        id
    }

    pub fn answer_secret(&mut self, id: u64, path: Option<String>) -> Result<(), ChatError> {
        let waiting = |one: &&mut Wanted| one.ask.id == id && one.answer.is_none();
        self.wanted_secrets.iter_mut().find(waiting).ok_or(ChatError::NotAsking)?.answer = Some(path);
        self.changes += 1;
        self.show();
        Ok(())
    }

    /// 答えが出ていれば、受け取る。
    pub fn take_secret(&mut self, id: u64) -> Option<Option<String>> {
        let at = self.wanted_secrets.iter().position(|one| one.ask.id == id)?;
        self.wanted_secrets[at].answer.is_some().then(|| self.wanted_secrets.remove(at).answer).flatten()
    }

    /// 待つのをやめた。
    pub fn forget_secret(&mut self, id: u64) {
        self.wanted_secrets.retain(|one| one.ask.id != id);
        self.show();
    }

    /// エージェントか、その作業が止まった。待っている側に、断ったと伝える。
    pub(super) fn refuse_secrets(&mut self) {
        self.wanted_secrets.iter_mut().for_each(|one| one.answer = one.answer.take().or(Some(None)));
    }

    /// 足したばかりのやり取りから除けた、残さない値の書き出しかもしれない文字を、覚えておく。
    pub(super) fn withhold(&mut self, number: u32, held: String) {
        if let Some(kept) = self.kept.get_mut(&number) {
            kept.held = held;
        }
    }

    /// 続きを待って除けていた文字は、もう値かどうか分からないので、伏せて足す。
    pub(super) fn let_go(&mut self) {
        let mut changed = vec![];
        for (number, kept) in self.kept.iter_mut().filter(|(_, kept)| !kept.held.is_empty()) {
            kept.held.clear();
            kept.unsaved = true;
            match &mut kept.item {
                Item::Agent { text } | Item::Thought { text } => text.push_str(MARK),
                Item::Compaction(compaction) => compaction.summary.push_str(MARK),
                _ => kept.detail.get_or_insert_default().log.push_str(MARK),
            }
            changed.push(*number);
        }
        changed.into_iter().for_each(|number| self.show_item(number));
    }
}
