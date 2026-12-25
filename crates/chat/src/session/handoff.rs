//! 相手を替える・別の会話に引き継ぐ。前のやり取りを覚えていない相手に、指示と一緒に、これまでの要点を渡す。

use std::mem;

use kernel::StoreError;

use super::{Due, PAGE, Session, branch::Copied};
use crate::{
    ChatError, acp,
    draft::{Attached, Attachment},
    model::{Born, Brief, Can, Choice, Compaction, Item, Next, Note, Notes, Progress, Question, Spot, Tool},
    ports::Numbered,
};

/// 渡す量の上限（バイト）。英語なら 12,000 トークンほど、日本語なら 20,000 トークンほど。
const ROOM: usize = 48_000;
/// そのうち、1 つの発言の上限。長いものは、初めと終わりだけを渡す。
const LONGEST: usize = 8_000;
/// 初めの指示を探す範囲。その前には、アプリからの知らせしか無い。
const OPENING: u32 = 20;

impl Session {
    /// 相手を替える。作業の途中なら、終わってから。今の相手を選ぶと、替えるのをやめる。
    pub fn switch(&mut self, agent: &str, intro: String) -> Result<(), ChatError> {
        let next = Some(Next { agent: agent.into(), intro }).filter(|next| next.agent != self.chat.agent);
        self.chat.notes.next = next;
        self.change_over();
        self.show();
        self.save().map_err(ChatError::Store)
    }

    /// 替えることになっていれば、替える。裏で続いている作業もあれば、それが終わってから。
    pub(super) fn change_over(&mut self) {
        if self.busy() {
            return;
        }
        let Some(Next { agent, intro }) = self.chat.notes.next.take() else { return };
        self.part();
        let last = self.chat.last;
        let before = self.become_agent(agent.clone());
        let notes = &mut self.chat.notes;
        (notes.session, notes.from, notes.end, notes.quota, notes.usage) = (None, None, None, None, None);
        if !notes.title.is_empty() {
            notes.brief = Some(Brief { chat: self.chat.id, last, intro, given: None });
            self.push(Item::Note { note: Note::Switched, name: agent, value: before }, None);
        } else if let Some(brief) = &mut notes.brief {
            // まだ何も話していない。元の会話から引き継いだものは、写しではなく、要点で渡す
            brief.given = None;
        }
        (self.problem, self.due) = (None, Some(Due::Start));
        self.show();
    }

    /// 作業を止めずに、横で質問するための会話のもと。最後に終わった往復までを写し、写せなければ、要点を渡す。
    pub fn aside(&mut self, intro: String) -> Result<Notes, ChatError> {
        self.save()?;
        let Copied { last, spot } = self.end_of(None).unwrap_or(Copied { last: self.chat.last, spot: None });
        let notes = &self.chat.notes;
        let whole =
            notes.session.clone().filter(|_| notes.turn.is_none()).map(|session| Spot { session, cursor: None });
        let from = spot.or(whole).filter(|_| notes.can.fork);
        // 写したものは、もう覚えている。写せなかったら、また渡す（`start_over`）
        let given = from.is_some().then_some(0);
        Ok(Notes {
            options: notes.options.clone(),
            can: notes.can,
            takes: notes.takes,
            seen: true,
            end: from.clone().filter(|from| from.cursor.is_some()),
            from,
            origin: Some(self.chat.id),
            born: Born::Side,
            brief: Some(Brief { chat: self.chat.id, last, intro, given }),
            ..Notes::default()
        })
    }

    /// 相手だけを替えて、前の相手を返す。選ばせるものの値は、相手ごとに違う。
    pub(super) fn become_agent(&mut self, agent: String) -> String {
        let options = self.options_of(&agent);
        let before = mem::replace(&mut self.chat.agent, agent);
        let notes = &mut self.chat.notes;
        notes.chosen.insert(before.clone(), mem::replace(&mut notes.options, options));
        (notes.can, notes.takes) = (Can::default(), None);
        self.commands.clear();
        self.agent_unsaved = true;
        before
    }

    /// この会話で、`agent` に選んであったもの。まだ話していなければ空。
    pub fn options_of(&self, agent: &str) -> Vec<Choice> {
        let notes = &self.chat.notes;
        if agent == self.chat.agent {
            return notes.options.clone();
        }
        notes.chosen.get(agent).cloned().unwrap_or_default()
    }

    /// `number` 番として渡す指示に付ける要点。「/」で始まるものはエージェントのコマンドなので、次の指示に付ける。
    pub(super) fn briefing(&mut self, text: &str, number: u32) -> Option<String> {
        let brief = self.chat.notes.brief.as_ref().filter(|brief| brief.given.is_none() && !text.starts_with('/'))?;
        let digest = self.digest(brief).inspect_err(|e| log::warn!("could not read the chat to hand over: {e:?}"));
        if let (Ok(Some(_)), Some(brief)) = (&digest, &mut self.chat.notes.brief) {
            brief.given = Some(number);
        }
        digest.ok().flatten()
    }

    /// 説明・初めの指示・新しいほうから入るだけのやり取り。渡すものが無ければ None。
    fn digest(&self, Brief { chat, last, intro, .. }: &Brief) -> Result<Option<String>, StoreError> {
        let (mut parts, mut room, mut before, mut cut) = (vec![], ROOM, last.saturating_add(1), false);
        'pages: loop {
            let page = self.repository.items(*chat, None, before, PAGE)?;
            let Some(first) = page.first().map(|one| one.number) else { break };
            for one in page.into_iter().rev() {
                let Some(text) = told(&one.item) else { continue };
                if text.len() > room {
                    cut = true;
                    break 'pages;
                }
                room -= text.len();
                parts.push(text);
                // これより前のことは、要約に入っている
                if matches!(one.item, Item::Compaction(_)) {
                    break 'pages;
                }
            }
            before = first;
        }
        if cut {
            parts.push("…".into());
            let opening = self.repository.items(*chat, None, OPENING, OPENING)?.into_iter().map(|one| one.item);
            parts.extend(opening.filter(|item| matches!(item, Item::User { .. })).find_map(|item| told(&item)));
        }
        if parts.is_empty() {
            return Ok(None);
        }
        parts.push(intro.clone());
        parts.reverse();
        Ok(Some(parts.join("\n\n")))
    }
}

/// `items` の中で初めに相手を替えたときの、替える前の相手。
pub(super) fn agent_before(items: &[Numbered]) -> Option<String> {
    items.iter().find_map(|one| match &one.item {
        Item::Note { note: Note::Switched, value, .. } => Some(value.clone()),
        _ => None,
    })
}

/// 次の相手に渡す文字。読んだだけのファイルなどは、渡さない（要れば、また読む）。
fn told(item: &Item) -> Option<String> {
    let text = match item {
        Item::User { text, attachments, .. } => {
            let place = |one: &Attachment| match &one.kind {
                Attached::File { path, .. } | Attached::Image { path: Some(path), .. } => format!("[{path}]"),
                Attached::Excerpt { uri, note, .. } => {
                    [&format!("[{}]", one.name), uri, note].map(String::as_str).join(" ").trim_end().into()
                }
                Attached::Image { path: None, .. } => format!("[{}]", one.name),
            };
            let text = Some(acp::clipped(text.clone(), LONGEST)).filter(|text| !text.is_empty());
            quoted(&text.into_iter().chain(attachments.iter().map(place)).collect::<Vec<_>>().join("\n"))
        }
        Item::Agent { text } => acp::clipped(text.clone(), LONGEST),
        Item::Tool(Tool { title, kind, progress: Progress::Completed, .. })
            if ["edit", "delete", "move", "execute"].contains(&kind.as_str()) =>
        {
            format!("- {}", title.lines().next().unwrap_or_default())
        }
        Item::Question(Question { message, answer: Some(answer), .. }) if !answer.is_empty() => {
            let answers: Vec<_> = answer.values().map(ToString::to_string).collect();
            format!("{message}\n\n{}", quoted(&answers.join("\n")))
        }
        Item::Compaction(Compaction { summary, .. }) => acp::clipped(summary.clone(), ROOM / 2),
        _ => return None,
    };
    Some(text).filter(|text| !text.trim().is_empty())
}

/// 利用者の書いたものを、Markdown の引用にする。
fn quoted(text: &str) -> String {
    text.lines().map(|line| format!("> {line}")).collect::<Vec<_>>().join("\n")
}
