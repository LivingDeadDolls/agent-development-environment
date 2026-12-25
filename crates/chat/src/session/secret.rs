//! エージェントが利用者に頼む、秘密の値。値そのものは、ここには来ない（ファイルの場所だけを返す）。

use serde::Serialize;

use super::Session;
use crate::ChatError;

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
        self.last_asked += 1;
        let ask = SecretAsk { id: self.last_asked, name: name.into(), detail: detail.into() };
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

    /// エージェントが止まった。待っている側に、断ったと伝える。
    pub(super) fn refuse_secrets(&mut self) {
        self.wanted_secrets.iter_mut().for_each(|one| one.answer = one.answer.take().or(Some(None)));
    }
}
