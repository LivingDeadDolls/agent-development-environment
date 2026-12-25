//! 順番を待っている指示。直す・並べ替える・取り消す・作業の途中で渡す。

use serde_json::{Value, json};

use super::{Asked, Session, draft::check, now};
use crate::{
    ChatError, Way, acp,
    draft::{Attached, Attachment},
    model::{Item, Note, Permission, Phase, Waiting},
};

impl Session {
    /// 指示を送る。まだ動いていなければ、順番を待つ。
    pub fn send(&mut self, text: &str, attachments: Vec<Attachment>, way: Way) -> Result<(), ChatError> {
        match way {
            Way::Queue => {
                self.line_up(text, attachments)?;
                self.paused = false;
                self.stop_waiting();
                self.advance()
            }
            Way::Now => self.send_now(text, attachments),
            Way::Instead(number) => self.send_instead(number, text, attachments),
        }
    }

    /// 途中で終わった作業を続ける。待っている指示より先に、`text` を送る。
    pub fn go_on(&mut self, text: &str) -> Result<(), ChatError> {
        if self.busy() {
            return Err(ChatError::Busy);
        }
        let id = self.line_up(text, vec![])?;
        self.paused = false;
        self.move_waiting(id, 0)
    }

    /// 待っている指示を、1 つにまとめる。直している途中か、渡している途中のものがあれば断る。
    pub fn merge(&mut self) -> Result<(), ChatError> {
        let queue = &mut self.chat.notes.queue;
        if self.held.is_some() || queue.len() < 2 || queue.iter().any(|one| one.handed) {
            return Err(ChatError::NotWaiting);
        }
        check(queue.iter().flat_map(|one| &one.attachments).map(|one| &one.kind))?;
        let rest = queue.split_off(1);
        for Waiting { text, attachments, .. } in rest {
            queue[0].text = [&queue[0].text, &text].map(String::as_str).join("\n\n").trim().into();
            queue[0].attachments.extend(attachments);
        }
        self.advance()
    }

    /// 指示を、作業の途中でも、すぐに渡す。作業していなければ、順番を待たせずに送るだけ。
    fn send_now(&mut self, text: &str, attachments: Vec<Attachment>) -> Result<(), ChatError> {
        if self.phase == Phase::Working && !self.chat.notes.can.steer {
            return Err(ChatError::Unable);
        }
        let id = self.line_up(text, attachments)?;
        self.deliver(id)
    }

    /// 止まった作業を続ける。待っている指示があれば、それを送る。無ければ、`text` を送る。
    pub fn resume(&mut self, text: &str) -> Result<(), ChatError> {
        if matches!(self.phase, Phase::Working | Phase::Stopping) {
            return Err(ChatError::Busy);
        }
        self.paused = false;
        if self.chat.notes.queue.is_empty() { self.send(text, vec![], Way::Queue) } else { self.advance() }
    }

    /// 許可の確認に、断る代わりの指示で答える。断ったうえで、指示を次に渡す。
    fn send_instead(&mut self, number: u32, text: &str, attachments: Vec<Attachment>) -> Result<(), ChatError> {
        let at = self.asks.iter().position(|(one, _)| *one == number).ok_or(ChatError::NotAsking)?;
        let Some(Item::Permission(Permission { options, .. })) = self.kept.get(&number).map(|kept| &kept.item) else {
            return Err(ChatError::NotAsking);
        };
        let refusing = |kind: &str| options.iter().find(|option| option.kind == kind);
        let refusal = refusing("reject_once").or(refusing("reject_always")).map(|option| option.id.clone());
        let id = self.line_up(text, attachments)?;
        if let Some(option) = refusal {
            self.answer(number, &option.into())?;
        } else {
            // 断る選択肢が無ければ、答えずに終える
            let ask = self.asks.remove(at);
            self.leave_unanswered(ask);
        }
        // すぐには渡さない。断ると往復ごと止める相手では、渡したものも一緒に捨てられる
        self.instead = self.chat.notes.can.steer.then_some(id);
        self.move_waiting(id, 0)
    }

    /// 列の最後に並べて、書き留める。番号を返す。
    fn line_up(&mut self, text: &str, attachments: Vec<Attachment>) -> Result<u64, ChatError> {
        if text.trim().is_empty() && attachments.is_empty() {
            return Err(ChatError::Blank);
        }
        // 前の指示の番号は、使い回さない（直している間に送られたものと、取り違えないように）
        let newest = self.chat.notes.queue.iter().map(|one| one.id).max().unwrap_or_default();
        self.last_waiting = self.last_waiting.max(newest) + 1;
        let id = self.last_waiting;
        let notes = &mut self.chat.notes;
        let text = text.trim_end().into();
        notes.queue.push(Waiting { id, text, attachments, handed: false, returned: false });
        (notes.seen, notes.updated) = (true, now());
        self.unsaved = true;
        // 書き留めてから送る
        if let Err(e) = self.save() {
            self.chat.notes.queue.pop();
            return Err(ChatError::Store(e));
        }
        Ok(id)
    }

    /// 待っているものを、受けられるなら送る。変わったものを、画面に出して保存する。
    fn advance(&mut self) -> Result<(), ChatError> {
        self.pump();
        self.show();
        self.try_save();
        Ok(())
    }

    /// 待っている指示の位置。もう送ったものと、渡している途中のものは、変えられない。
    fn place(&self, id: u64) -> Result<usize, ChatError> {
        let found = self.chat.notes.queue.iter().position(|one| one.id == id && !one.handed);
        found.ok_or(ChatError::NotWaiting)
    }

    /// 待っている指示を書き換える。
    pub fn rewrite(&mut self, id: u64, text: &str) -> Result<(), ChatError> {
        let at = self.place(id)?;
        if text.trim().is_empty() && self.chat.notes.queue[at].attachments.is_empty() {
            return Err(ChatError::Blank);
        }
        self.chat.notes.queue[at].text = text.trim_end().into();
        self.release(id);
        self.advance()
    }

    /// 待っている指示を取り消す。
    pub fn withdraw(&mut self, id: u64) -> Result<(), ChatError> {
        let at = self.place(id)?;
        self.chat.notes.queue.remove(at);
        self.release(id);
        self.advance()
    }

    /// 待っている指示を、`place` 番目（0 から）に動かす。
    pub fn move_waiting(&mut self, id: u64, place: usize) -> Result<(), ChatError> {
        let at = self.place(id)?;
        let queue = &mut self.chat.notes.queue;
        let one = queue.remove(at);
        queue.insert(place.min(queue.len()), one);
        self.advance()
    }

    /// 利用者が直している間、送らずに待つ。None なら、直すのをやめた。
    pub fn hold(&mut self, id: Option<u64>) -> Result<(), ChatError> {
        if let Some(id) = id {
            self.place(id)?;
        }
        self.held = id;
        self.advance()
    }

    pub(super) fn release(&mut self, id: u64) {
        if self.held == Some(id) {
            self.held = None;
        }
    }

    /// 待っている指示を、今すぐ渡す。作業していなければ、最初に送る。
    pub fn deliver(&mut self, id: u64) -> Result<(), ChatError> {
        let at = self.place(id)?;
        self.release(id);
        if self.phase != Phase::Working {
            self.paused = false;
            return self.move_waiting(id, 0);
        }
        if !self.chat.notes.can.steer {
            return Err(ChatError::Unable);
        }
        let Waiting { text, attachments, .. } = &self.chat.notes.queue[at];
        // 渡せないものが付いていることは、順番が来たときに知らせる
        let Ok(prompt) = self.prompt(text, attachments) else { return self.move_waiting(id, 0) };
        self.chat.notes.queue[at].handed = true;
        let params = json!({
            "sessionId": self.chat.notes.session,
            "prompt": prompt,
            // ちょうど作業が終わったところなら、受け取らずに返してもらう。こちらから、ふつうの指示として送り直す
            "_meta": { "steering": { "idleBehavior": "promptRequired" } },
        });
        self.ask(Asked::Steer { id }, acp::STEER, params);
        self.advance()
    }

    /// 渡した指示を、エージェントが受け取ったか。
    pub(super) fn handed(&mut self, id: u64, answer: Result<&Value, &Value>) {
        // 渡している間に止めたら、もう無い（入力欄に戻してある）
        let Some(at) = self.chat.notes.queue.iter().position(|one| one.id == id) else { return };
        match answer.ok().and_then(|answer| answer["outcome"].as_str()) {
            Some("injected" | "startedNewTurn") => {
                let Waiting { text, attachments, .. } = self.chat.notes.queue.remove(at);
                // この往復の初めの指示の、位置を待っているかは変わらない。書いている途中の返事も、そのまま続く
                let (quiet, open) = (self.quiet, self.thread.open.take().filter(|open| open.message.is_some()));
                self.push(Item::User { text, attachments, spot: None, steered: true, files: None }, None);
                (self.quiet, self.thread.open) = (quiet, open);
                self.chat.notes.updated = now();
            }
            outcome => {
                // 受け取らなかったものは、順番に戻る
                self.chat.notes.queue[at].handed = false;
                if outcome == Some("promptRequired") {
                    // 続けて渡したものは、渡した順に送る
                    let one = self.chat.notes.queue.remove(at);
                    let after = self.chat.notes.queue.iter().take_while(|one| one.returned).count();
                    self.chat.notes.queue.insert(after, Waiting { returned: true, ..one });
                }
                self.pump();
            }
        }
        self.show();
        self.try_save();
    }

    /// 待っている指示があり、受けられるなら、1 つ送る。直している途中のものと、受け取ったか分からないものは、追い越さない。
    pub(super) fn pump(&mut self) {
        // 替えるのを待っていたら、先に替える。前の相手には送らない
        self.change_over();
        let queue = &self.chat.notes.queue;
        let next = queue.first().filter(|one| self.held != Some(one.id) && !queue.iter().any(|one| one.handed));
        // 戻している途中に送ると、戻した分と一緒に隠れる
        let changing = self.moving || self.chat.notes.next.is_some();
        if self.phase != Phase::Ready || self.paused || next.is_none() || changing {
            return;
        }
        let Waiting { text, attachments, .. } = self.chat.notes.queue.remove(0);
        let named = self.chat.notes.title.is_empty();
        if named {
            let name = attachments.first().map(|one| one.name.as_str());
            let named: &str = if text.is_empty() { name.unwrap_or_default() } else { &text };
            self.chat.notes.title = super::brief(&acp::plain(named));
        }
        let prompt = self.prompt(&text, &attachments);
        let spot = self.chat.notes.end.clone().filter(|_| prompt.is_ok());
        let item = Item::User { text: text.clone(), attachments, spot, steered: false, files: None };
        let number = self.push(item, None);
        let mut blocks = match prompt {
            Ok(prompt) => prompt,
            Err(note) => {
                self.push(Item::Note { note, name: String::new(), value: String::new() }, None);
                return self.pump();
            }
        };
        self.chat.notes.end = None;
        self.suggestion.clear();
        self.quiet = Some(number);
        (self.chat.notes.turn, self.chat.notes.updated) = (Some(now()), now());
        self.phase = Phase::Working;
        self.changes += 1;
        self.thread.plan = None;
        if let (Some(brief), Some(blocks)) = (self.briefing(&text, number), blocks.as_array_mut()) {
            blocks.insert(0, json!({ "type": "text", "text": brief }));
        }
        let params = json!({ "sessionId": self.chat.notes.session, "prompt": blocks });
        self.prepare(number, params, named);
    }

    /// エージェントに渡す形。送れなければ、その理由。
    fn prompt(&self, text: &str, attachments: &[Attachment]) -> Result<Value, Note> {
        let images = attachments.iter().any(|one| matches!(one.kind, Attached::Image { .. }));
        let takes = self.chat.notes.takes.unwrap_or_default();
        if images && !takes.images {
            return Err(Note::NoImages);
        }
        let body = |id| {
            let read = self.repository.body(self.chat.id, id);
            read.inspect_err(|e| log::error!("could not read an attachment: {e:?}")).ok().flatten()
        };
        acp::prompt(text, attachments, takes, body).ok_or(Note::Lost)
    }
}
