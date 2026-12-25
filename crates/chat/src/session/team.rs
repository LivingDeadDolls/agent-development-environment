//! サブエージェント。親と同じ口から、別の番号の会話として届く。やり取りは同じ会話の中に、どのサブエージェントのものかを付けて持つ
//! （戻す・分岐する・消すときに、一緒に付いてくる）。

use std::mem;

use serde_json::Value;

use super::{Asked, Kept, Session, Thread, now};
use crate::{
    ChatError, acp,
    model::{Item, Permission, Progress, Subagent},
    ports::Numbered,
};

impl Kept {
    pub(super) fn is_running_subagent(&self) -> bool {
        matches!(&self.item, Item::Subagent(one) if one.progress == Progress::InProgress)
    }

    fn numbered(&self, number: u32) -> Numbered {
        Numbered { number, within: self.within, item: self.item.clone() }
    }
}

impl Session {
    /// サブエージェントの知らせ。初めて動き出したら、やり取りに足す。
    pub(super) fn subagent(&mut self, update: &Value) {
        let Some(session) = update["sessionId"].as_str() else { return };
        if let Some(number) = self.chat.notes.subagents.get(session).copied() {
            return self.change_subagent(number, |one| acp::update_subagent(update, one));
        }
        // 会話の続きを始めると、もう終わっているものも届く。動き出すまでは、聞いたことだけを覚えておく
        let mut one = self.strangers.remove(session).unwrap_or_else(acp::blank_subagent);
        acp::update_subagent(update, &mut one);
        if one.progress != Progress::InProgress {
            self.strangers.insert(session.into(), one);
            return;
        }
        one.since = now();
        let number = self.push(Item::Subagent(one), None);
        self.chat.notes.subagents.insert(session.into(), number);
        self.show();
    }

    fn change_subagent(&mut self, number: u32, change: impl FnOnce(&mut Subagent)) {
        let Some(Kept { item: Item::Subagent(one), unsaved, .. }) = self.keep(number) else { return };
        let was = one.progress;
        change(one);
        if was != Progress::InProgress && one.progress == Progress::InProgress {
            one.since = now();
        }
        *unsaved = true;
        // 往復が終わった後も裏で続けていたものが、全部終わった
        if was == Progress::InProgress && !self.busy() {
            self.changes += 1;
            self.change_over();
        }
        self.show_item(number);
        self.show();
    }

    /// `params` が、知っているサブエージェントの会話のことなら、その中のこととして `act` を行う。違えば false。
    pub(super) fn within(&mut self, params: &Value, act: impl FnOnce(&mut Self)) -> bool {
        // 前のやり取りは、こちらにもある
        let replaying = self.asked.values().any(|asked| matches!(asked, Asked::Again { replays: true }));
        let number = params["sessionId"].as_str().and_then(|session| self.chat.notes.subagents.get(session).copied());
        let Some(number) = number.filter(|_| !replaying) else { return false };
        let own = Thread { within: Some(number), ..Thread::default() };
        let own = self.threads.remove(&number).unwrap_or(own);
        let outer = mem::replace(&mut self.thread, own);
        act(self);
        let own = mem::replace(&mut self.thread, outer);
        self.threads.insert(number, own);
        true
    }

    /// サブエージェントの会話に届いたもの。モード・名前・長さなど、会話そのものの値になるものは混ぜない。
    pub(super) fn update_within(&mut self, update: &Value) {
        match update["sessionUpdate"].as_str().unwrap_or_default() {
            "session_message" => self.requested(update),
            "config_option_update" => {
                if let (Some(number), Some(model)) = (self.thread.within, acp::model(&update["configOptions"])) {
                    self.change_subagent(number, |one| one.model = model);
                }
            }
            "subagent_update"
            | "agent_message_chunk"
            | "agent_thought_chunk"
            | "tool_call"
            | "tool_call_update"
            | "plan"
            | "notice" => self.update(update),
            _ => {}
        }
    }

    /// 親が頼んだ文。親に返した文も同じ形で届くが、それは、このサブエージェントの返事として出ている。
    fn requested(&mut self, update: &Value) {
        let (Some(id), Some(to)) = (update["messageId"].as_str(), update["recipientSessionId"].as_str()) else {
            return;
        };
        let blocks = update["content"].as_array().into_iter().flatten();
        let text = blocks.filter_map(acp::markdown).collect::<Vec<_>>().join("\n\n");
        if text.trim().is_empty() || self.chat.notes.subagents.get(to).copied() != self.thread.within {
            return;
        }
        let item = Item::User { text, attachments: vec![], spot: None, steered: false, files: None };
        let known = self.thread.messages.get(id).copied();
        if let Some((number, kept)) = known.and_then(|number| Some((number, self.keep(number)?))) {
            (kept.item, kept.unsaved) = (item, true);
            return self.show_item(number);
        }
        let number = self.push(item, None);
        self.thread.messages.insert(id.into(), number);
    }

    pub(super) fn running_subagents(&self) -> Vec<Numbered> {
        let running = self.kept.iter().filter(|(_, kept)| kept.is_running_subagent());
        running.map(|(number, kept)| kept.numbered(*number)).collect()
    }

    /// 答えを待っているもののうち、サブエージェントの中のもの。許可なら、頼まれた道具も。
    pub(super) fn asked_within(&self) -> Vec<Numbered> {
        let found = |number: u32| self.kept.get(&number).map(|kept| kept.numbered(number));
        let asks = self.asks.iter().filter_map(|(number, _)| found(*number)).filter(|one| one.within.is_some());
        asks.flat_map(|one| match one.item {
            Item::Permission(Permission { tool, .. }) => [Some(one), found(tool)],
            _ => [Some(one), None],
        })
        .flatten()
        .collect()
    }

    /// サブエージェント 1 つを止める。止まったことは、エージェントから届く。
    pub fn stop_subagent(&mut self, number: u32) -> Result<(), ChatError> {
        let kept = self.kept.get(&number).filter(|kept| kept.is_running_subagent());
        let stoppable = kept.is_some_and(|kept| matches!(&kept.item, Item::Subagent(one) if one.stoppable));
        let mut all = self.chat.notes.subagents.iter();
        let session = all.find(|(_, own)| **own == number).map(|(session, _)| session.clone());
        let session = session.filter(|_| stoppable).ok_or(ChatError::Unable)?;
        // 答えを待っている確認は、答えずに終える
        let own = |ask: &(u32, Value)| self.kept.get(&ask.0).is_some_and(|kept| kept.within == Some(number));
        let (leave, stay): (Vec<_>, Vec<_>) = mem::take(&mut self.asks).into_iter().partition(own);
        self.asks = stay;
        for ask in leave {
            self.leave_unanswered(ask);
        }
        self.cancel(Some(&session));
        self.show();
        Ok(())
    }

    /// 動いているサブエージェントを、全部止める。親だけを止めても、裏で動いているものは残る。
    pub(super) fn cancel_subagents(&self) {
        for (session, number) in &self.chat.notes.subagents {
            if self.kept.get(number).is_some_and(Kept::is_running_subagent) {
                self.cancel(Some(session));
            }
        }
    }
}
