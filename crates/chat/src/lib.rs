//! エージェントとの会話。ACP（Agent Client Protocol）で話し、やり取りを自分のデータとして持つ。
//! 画面が付いていなくても進む。どのエージェントかは知らない。

mod acp;
mod checkpoint;
mod draft;
mod find;
mod hidden;
mod model;
mod ports;
mod session;

pub use checkpoint::{Changed, Checkpoints, How, KEPT_FOR, Plan, Planned, Snapshot, Span, Work};
pub use draft::{Added, Attached, Attachment, Body, Command, Draft, LONG, MOST, Source, TOTAL, Takes, place};
pub use model::{
    Allow, Born, Brief, Can, Chat, ChatId, Choice, Compaction, Content, Cost, Detail, End, Field, FieldKind, Front,
    Held, Item, Next, Note, Notes, Permission, Phase, Pick, Place, Problem, ProblemKind, Progress, Question, Quota,
    Spot, Status, Step, Subagent, Tool, Undo, Usage, View, Waiting,
};
pub use ports::{Agent, Agents, ChatRepository, Exit, Numbered, OnExit, OnLine, Start, Swap, Written};
pub use session::{Aim, Change, Due, Listener, ListenerId, SecretAsk};

use std::{
    collections::BTreeMap,
    sync::{
        Arc, Condvar, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicU64, Ordering},
        mpsc::{Sender, channel},
    },
    thread,
    time::{Duration, Instant},
};

use find::Sought;
use hidden::Hidden;
use kernel::{StoreError, TaskId};
use serde::Serialize;
use serde_json::{Value, json};
use session::{Job, Recorded, Session};

/// 会話の中を探すときに、1 回に読むやり取りの数。
const PAGE: u32 = 500;

/// できなかった理由。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChatError {
    Unknown,
    /// 送る文が空
    Blank,
    /// もう答えたか、答えを待っていない
    NotAsking,
    /// 選べない答え
    Answer,
    /// 選べない値
    Option,
    /// もう送ったか、取り消した指示
    NotWaiting,
    /// 作業の途中なので、できない
    Busy,
    /// 相手のエージェントには、できない
    Unable,
    /// 作業フォルダの記録が無いか、読めない
    Unrecorded,
    /// 見せた後に、作業フォルダが変わった
    Stale,
    /// 添付が多すぎる
    TooMany,
    /// 添付が大きすぎる
    TooLarge,
    /// 抜き出した文が長すぎる
    TooLong,
    /// 取っておいた書きかけが、もう無い
    NotShelved,
    Store(StoreError),
}

impl From<StoreError> for ChatError {
    fn from(e: StoreError) -> Self {
        Self::Store(e)
    }
}

/// 指示の渡し方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    /// 作業の途中なら、順番を待つ
    Queue,
    /// 作業の途中でも、すぐに渡す。相手が受け取れなければ断る
    Now,
    /// 許可の確認（やり取りの番号）を断り、代わりに伝える
    Instead(u32),
}

/// 待っている指示 1 つにすること。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QueueChange {
    Rewrite {
        id: u64,
        text: String,
    },
    /// `place` は、0 から
    Move {
        id: u64,
        place: usize,
    },
    Remove {
        id: u64,
    },
    /// 今すぐ渡す
    Deliver {
        id: u64,
    },
    /// 全部を、1 つにまとめる
    Merge,
    /// 利用者が直している間、送らずに待つ。None なら、直すのをやめた
    Hold {
        id: Option<u64>,
    },
}

/// 1 つの会話の席。
struct Live {
    session: Mutex<Session>,
    /// 何かが届いたか、変わった
    moved: Condvar,
}

impl Live {
    fn lock(&self) -> MutexGuard<'_, Session> {
        self.session.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn with<T>(&self, act: impl FnOnce(&mut Session) -> T) -> T {
        let done = act(&mut self.lock());
        self.moved.notify_all();
        done
    }

    /// 会話を手放す。記録を残している途中なら、終わるまで待つ（片付けた後に、また書かれないように）。
    fn discard(&self) {
        self.with(|session| {
            session.recorder = None;
            session.close();
        });
        self.when_recorded();
    }

    /// 頼んである記録を、残し終えるまで待つ。
    fn when_recorded(&self) {
        let session = self.lock();
        let waiting = |session: &mut Session| session.recording > 0;
        drop(self.moved.wait_timeout_while(session, RECORDING, waiting));
    }
}

/// 頼んである記録を、残し終えるのを待つ時間。
const RECORDING: Duration = Duration::from_secs(15);

/// 作業フォルダの様子を、頼まれた順に残すスレッドを動かす。口を手放すと終わる。
fn recorder(live: &Arc<Live>, chat: ChatId, checkpoints: Arc<dyn Checkpoints>) -> Sender<Job> {
    let (ask, jobs) = channel::<Job>();
    let live = Arc::downgrade(live);
    thread::spawn(move || {
        for job in jobs {
            let done = match &job {
                Job::Before { folder, .. } => checkpoints.take(folder, chat).map(Recorded::Before),
                Job::After { folder, before, .. } => checkpoints.finish(folder, chat, before).map(Recorded::After),
            };
            let Some(live) = live.upgrade() else { break };
            live.with(|session| session.recorded(&job, done));
        }
    });
    ask
}

/// 会話を戻した結果。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Moved {
    /// 戻した指示の文。元に戻したときは空
    pub text: String,
    /// 戻せなかったファイル
    pub left: Vec<String>,
}

type All = BTreeMap<ChatId, Arc<Live>>;

/// 全部の会話。
pub struct Chats {
    repository: Arc<dyn ChatRepository>,
    agents: Box<dyn Agents>,
    /// 無ければ、作業フォルダの様子は残さない
    checkpoints: Option<Arc<dyn Checkpoints>>,
    client: Arc<Value>,
    hidden: Arc<Hidden>,
    /// 初めて使うときに読む
    all: Mutex<Option<All>>,
    last_listener: AtomicU64,
}

impl Chats {
    /// `name` と `version` は、エージェントに名乗る、アプリの名前と版。
    pub fn new(
        repository: Arc<dyn ChatRepository>,
        agents: Box<dyn Agents>,
        checkpoints: Option<Arc<dyn Checkpoints>>,
        name: &str,
        version: &str,
    ) -> Self {
        let client = Arc::new(json!({ "name": name, "title": name, "version": version }));
        let hidden = Arc::default();
        Self {
            repository,
            agents,
            checkpoints,
            client,
            hidden,
            all: Mutex::default(),
            last_listener: AtomicU64::default(),
        }
    }

    fn session(&self, chat: Chat) -> Session {
        Session::new(chat, self.repository.clone(), self.client.clone(), self.hidden.clone())
    }

    /// 会話に残さない値を足す。エージェントが出しても、伏せたものを記録し、見せる。
    pub fn hide(&self, values: &[String]) {
        self.hidden.add(values);
    }

    /// 会話に残さない値があれば、伏せたもの。無ければ None。
    pub fn masked(&self, text: &str) -> Option<String> {
        self.hidden.masked(text)
    }

    fn with_all<T>(&self, act: impl FnOnce(&mut All) -> T) -> Result<T, StoreError> {
        let mut all = self.all.lock().unwrap_or_else(PoisonError::into_inner);
        if all.is_none() {
            let mut read = BTreeMap::new();
            for chat in self.repository.load()? {
                let mut session = self.session(chat);
                session.recover()?;
                read.insert(session.chat.id, seat(session));
            }
            *all = Some(read);
        }
        Ok(act(all.get_or_insert_default()))
    }

    fn get(&self, chat: ChatId) -> Result<Arc<Live>, ChatError> {
        self.with_all(|all| all.get(&chat).cloned())?.ok_or(ChatError::Unknown)
    }

    pub fn list(&self) -> Result<Vec<Chat>, StoreError> {
        let all: Vec<_> = self.with_all(|all| all.values().cloned().collect())?;
        Ok(all.iter().map(|live| live.lock().chat.clone()).collect())
    }

    pub fn find(&self, chat: ChatId) -> Result<Chat, ChatError> {
        Ok(self.get(chat)?.lock().chat.clone())
    }

    /// 新しい会話を足す。エージェントは、まだ動かさない。
    pub fn add(&self, task: TaskId, agent: &str) -> Result<ChatId, StoreError> {
        self.with_all(|all| {
            let id = self.repository.add(task, agent)?;
            let chat = Chat { id, task, agent: agent.into(), notes: Notes::default(), last: 0 };
            all.insert(id, seat(self.session(chat)));
            Ok(id)
        })?
    }

    /// 会話を、やり取りごと消す。
    pub fn remove(&self, chat: ChatId) -> Result<(), ChatError> {
        self.get(chat)?.discard();
        self.repository.remove(chat)?;
        self.with_all(|all| drop(all.remove(&chat)))?;
        Ok(())
    }

    /// 消えたタスクの会話を手放し、エージェントを止める。保存してあるものは、タスクと一緒に消えている。
    pub fn forget_task(&self, task: TaskId) {
        let gone = self.with_all(|all| all.extract_if(.., |_, live| live.lock().chat.task == task).collect::<Vec<_>>());
        gone.into_iter().flatten().for_each(|(_, live)| live.discard());
    }

    /// タスクの会話の、エージェントを全部止める。会話は残る。
    pub fn close_task(&self, task: TaskId) -> Result<(), StoreError> {
        let all: Vec<_> = self.with_all(|all| all.values().cloned().collect())?;
        all.iter().filter(|live| live.lock().chat.task == task).for_each(|live| live.with(Session::close));
        Ok(())
    }

    /// エージェントが動いているか。
    pub fn is_running(&self, chat: ChatId) -> Result<bool, ChatError> {
        Ok(self.get(chat)?.lock().running())
    }

    /// エージェントを動かす。もう動いていれば、何もしない。起動できなかったことは、会話の状態（`Problem`）になる。
    pub fn start(&self, chat: ChatId, start: Start) -> Result<(), ChatError> {
        let live = self.get(chat)?;
        live.with(|session| {
            // 戻している途中なら、済んでから動かす
            if session.running() || session.moving {
                return;
            }
            if session.recorder.is_none() {
                session.recorder = self.checkpoints.clone().map(|checkpoints| recorder(&live, chat, checkpoints));
            }
            let run = session.run;
            // 弱い参照で持つ。強いと、エージェントと会話が互いを持ち合い、会話を手放してもエージェントが残る
            let (line, exit) = (Arc::downgrade(&live), Arc::downgrade(&live));
            let (hidden, hidden_too) = (self.hidden.clone(), self.hidden.clone());
            let started = self.agents.start(
                &start,
                Box::new(move |text| {
                    let masked = hidden.masked(text);
                    let text = masked.as_deref().unwrap_or(text);
                    if let Some(live) = line.upgrade() {
                        live.with(|session| {
                            if session.run == run {
                                session.receive(text)
                            }
                        });
                    }
                }),
                Box::new(move |mut said| {
                    said.said = hidden_too.masked(&said.said).unwrap_or(said.said);
                    if let Some(live) = exit.upgrade() {
                        live.with(|session| {
                            if session.run == run {
                                session.exited(said)
                            }
                        });
                    }
                }),
            );
            match started {
                Ok(agent) => session.begin(agent, start.folder, start.suggests),
                Err(detail) => session.fail(ProblemKind::Failed, detail),
            }
        });
        Ok(())
    }

    /// エージェントを止める。会話は残り、次に指示を送ると、続きから始まる。
    pub fn close(&self, chat: ChatId) -> Result<(), ChatError> {
        self.get(chat)?.with(Session::close);
        Ok(())
    }

    /// 画面を付ける。`listener` には、今の状態と最後のほうのやり取りが、すぐに届く。ロックの中で呼ぶので、
    /// 中で待ったり、`Chats` を呼んだりしない。`within` は、見るサブエージェントの番号。会話そのものなら None。
    pub fn listen(&self, chat: ChatId, within: Option<u32>, listener: Listener) -> Result<ListenerId, ChatError> {
        let id = self.last_listener.fetch_add(1, Ordering::Relaxed);
        self.get(chat)?.with(|session| session.listen(id, within, listener))?;
        Ok(id)
    }

    pub fn leave(&self, chat: ChatId, id: ListenerId) {
        if let Ok(live) = self.get(chat) {
            live.with(|session| session.leave(id));
        }
    }

    /// 全部の画面を外す。画面が、外すと言わずに消えたときに使う。
    pub fn leave_all(&self) {
        let all = self.with_all(|all| all.values().cloned().collect::<Vec<_>>());
        all.into_iter().flatten().for_each(|live| live.with(Session::leave_all));
    }

    /// 会話そのもの（None）か、`within` 番のサブエージェントのやり取りの、`before` より前の、最後の `count` 個。番号の順。
    pub fn items(
        &self,
        chat: ChatId,
        within: Option<u32>,
        before: u32,
        count: u32,
    ) -> Result<Vec<Numbered>, ChatError> {
        Ok(self.get(chat)?.with(|session| session.items(within, before, count))?)
    }

    /// `number` 番のやり取り。サブエージェントの中のものでもよい。
    pub fn item(&self, chat: ChatId, number: u32) -> Result<Option<Numbered>, ChatError> {
        Ok(self.get(chat)?.with(|session| session.item(number))?)
    }

    /// サブエージェント（やり取りの `number` 番）だけを止める。
    pub fn stop_subagent(&self, chat: ChatId, number: u32) -> Result<(), ChatError> {
        self.get(chat)?.with(|session| session.stop_subagent(number))
    }

    /// `text` が入っているかもしれないやり取りの、最後の `most` 個。番号の順。どこに入っているかは、描く側が決める。
    pub fn search(&self, chat: ChatId, text: &str, most: usize) -> Result<Vec<Numbered>, ChatError> {
        let (live, sought) = (self.get(chat)?, Sought::new(text));
        let (mut found, mut before) = (vec![], u32::MAX);
        while found.len() < most {
            // 読むたびにロックを手放す。長い会話を探している間も、返事が届くように
            let page = live.with(|session| session.items(None, before, PAGE))?;
            let Some(first) = page.first().map(|one| one.number) else { break };
            before = first;
            found.extend(page.into_iter().rev().filter(|one| sought.may_be_in(&one.item)));
        }
        found.truncate(most);
        found.reverse();
        Ok(found)
    }

    /// 道具の呼び出しの中身。
    pub fn detail(&self, chat: ChatId, number: u32) -> Result<Option<Detail>, ChatError> {
        Ok(self.get(chat)?.with(|session| session.detail(number))?)
    }

    pub fn view(&self, chat: ChatId) -> Result<View, ChatError> {
        Ok(self.get(chat)?.lock().view())
    }

    /// `seen` は、利用者が見ているか。見たら、結果（完了・エラー）は消える。
    pub fn front(&self, chat: ChatId, seen: bool) -> Front {
        self.get(chat).map(|live| live.lock().front(seen)).unwrap_or_default()
    }

    /// 状態を知らせているか、結果の出た会話と、その状態。
    pub fn fronts(&self) -> Result<Vec<(Chat, Front)>, StoreError> {
        let all: Vec<_> = self.with_all(|all| all.values().cloned().collect())?;
        let telling = |live: &Arc<Live>| {
            let mut session = live.lock();
            let front = session.front(false);
            (front.status.is_some() || front.result.is_some()).then(|| (session.chat.clone(), front))
        };
        Ok(all.iter().filter_map(telling).collect())
    }

    /// 指示を受けて、作業しているか。
    pub fn is_busy(&self, chat: ChatId) -> bool {
        self.get(chat).is_ok_and(|live| live.lock().busy())
    }

    /// 指示を送る。作業の途中か、まだ動いていなければ、順番を待つ。書きかけの指示には触らない。
    pub fn send(&self, chat: ChatId, text: &str) -> Result<(), ChatError> {
        self.send_with(chat, text, vec![], Way::Queue)
    }

    pub fn send_with(&self, chat: ChatId, text: &str, added: Vec<Added>, way: Way) -> Result<(), ChatError> {
        self.get(chat)?.with(|session| session.send_with(text, added, way))
    }

    /// 書きかけの指示を、付けたものと一緒に送る。`text` は、画面が持っている今の文。
    pub fn send_draft(&self, chat: ChatId, text: &str, way: Way) -> Result<(), ChatError> {
        self.get(chat)?.with(|session| session.send_draft(text, way))
    }

    /// 書きかけの文を覚える。
    pub fn keep_draft(&self, chat: ChatId, text: &str) -> Result<(), ChatError> {
        Ok(self.get(chat)?.with(|session| session.keep_draft(text))?)
    }

    /// 書きかけの指示に、文を足す。送らない。
    pub fn insert(&self, chat: ChatId, text: &str) -> Result<(), ChatError> {
        self.get(chat)?.with(|session| session.insert(text));
        Ok(())
    }

    /// 書きかけの指示に付ける。
    pub fn attach(&self, chat: ChatId, added: Vec<Added>) -> Result<(), ChatError> {
        self.get(chat)?.with(|session| session.attach(added))
    }

    /// 付けた、抜き出した文のコメントを変える。
    pub fn annotate(&self, chat: ChatId, id: u32, note: &str) -> Result<(), ChatError> {
        self.get(chat)?.with(|session| session.annotate(id, note))
    }

    /// 付けたものを外す。
    pub fn detach(&self, chat: ChatId, id: u32) -> Result<(), ChatError> {
        self.get(chat)?.with(|session| session.detach(id))
    }

    /// 添付の中身。
    pub fn body(&self, chat: ChatId, id: u32) -> Result<Option<Body>, ChatError> {
        Ok(self.repository.body(chat, id)?)
    }

    /// 添付の画像の、小さく見せるもの。
    pub fn small(&self, chat: ChatId, id: u32) -> Result<Option<String>, ChatError> {
        Ok(self.repository.small(chat, id)?)
    }

    /// 書きかけの指示を、付けたものごと取っておく。`text` は、画面が持っている今の文。
    pub fn shelve(&self, chat: ChatId, text: &str) -> Result<(), ChatError> {
        self.get(chat)?.with(|session| session.shelve(text))
    }

    /// 取っておいた `at` 番目を、書きかけに戻す。今の書きかけがあれば、代わりに取っておく。返すのは、戻した文。
    pub fn unshelve(&self, chat: ChatId, at: usize, text: &str) -> Result<String, ChatError> {
        self.get(chat)?.with(|session| session.unshelve(at, text))
    }

    /// 書きかけの指示を、まだ何も書いていない、ほかの会話に写す。
    pub fn copy_draft(&self, from: ChatId, to: ChatId) -> Result<(), ChatError> {
        let (old, new) = (self.get(from)?, self.get(to)?);
        let Notes { draft, attached, .. } = old.lock().chat.notes.clone();
        for one in &draft.attachments {
            if let Some(body) = self.repository.body(from, one.id)? {
                self.repository.put_body(to, one.id, &body)?;
            }
        }
        Ok(new.with(|session| session.take_over(draft, vec![], attached))?)
    }

    /// 書きかけの指示と、取っておいたものを、まだ何も書いていない、ほかの会話に移す。
    pub fn move_draft(&self, from: ChatId, to: ChatId) -> Result<(), ChatError> {
        let (old, new) = (self.get(from)?, self.get(to)?);
        let notes = old.lock().chat.notes.clone();
        if notes.has_unsent() {
            let Notes { draft, shelf, attached, .. } = notes;
            // 付けたものの中身は、会話ごとに全部が移る
            self.repository.move_bodies(from, to)?;
            new.with(|session| session.take_over(draft, shelf, attached))?;
            old.with(|session| session.take_over(Draft::default(), vec![], attached))?;
        }
        Ok(())
    }

    /// 利用者の指示だけを、`before` より前から、最後の `count` 個。番号の順。
    pub fn sent(&self, chat: ChatId, before: u32, count: u32) -> Result<Vec<Numbered>, ChatError> {
        Ok(self.get(chat)?.with(|session| session.sent(before, count))?)
    }

    /// 待っている指示にすること。
    pub fn change_queue(&self, chat: ChatId, change: QueueChange) -> Result<(), ChatError> {
        self.get(chat)?.with(|session| match change {
            QueueChange::Rewrite { id, text } => session.rewrite(id, &text),
            QueueChange::Move { id, place } => session.move_waiting(id, place),
            QueueChange::Remove { id } => session.withdraw(id),
            QueueChange::Deliver { id } => session.deliver(id),
            QueueChange::Merge => session.merge(),
            QueueChange::Hold { id } => session.hold(id),
        })
    }

    /// 止まった作業を続ける。待っている指示があれば、それを送る。無ければ、`text` を送る。
    pub fn resume(&self, chat: ChatId, text: &str) -> Result<(), ChatError> {
        self.get(chat)?.with(|session| session.resume(text))
    }

    /// 会話を要約させて、短くする。
    pub fn compact(&self, chat: ChatId) -> Result<(), ChatError> {
        self.get(chat)?.with(Session::compact)
    }

    /// エージェントの側だけを、新しい会話にする。前のやり取りは残る。エージェントは止まる。
    pub fn clear(&self, chat: ChatId) -> Result<(), ChatError> {
        self.get(chat)?.with(Session::clear)
    }

    /// `at` 番のやり取りが入っている往復の終わりまでを写した、新しい会話を足す。無ければ、最後に終わった往復まで。
    /// エージェントの側は、新しい会話を始めるときに写す。元の会話は変わらない。
    pub fn fork(&self, chat: ChatId, at: Option<u32>) -> Result<ChatId, ChatError> {
        let live = self.get(chat)?;
        let (last, notes, agent) = live.with(|session| session.branch(at))?;
        let task = live.lock().chat.task;
        self.with_all(|all| {
            let id = self.repository.fork(chat, last, &notes)?;
            self.repository.set_agent(id, &agent)?;
            let chat = Chat { id, task, agent, notes, last };
            let mut session = self.session(chat);
            // 写したものの中で、まだ続いている作業は、元の会話のもの
            session.recover()?;
            all.insert(id, seat(session));
            Ok(id)
        })?
    }

    /// 相手を `agent` に替える。作業の途中なら、終わってから。前の相手の記憶は引き継げないので、次の指示に、これまでの要点を付ける。
    /// `intro` は、要点の初めに付ける説明。
    pub fn switch(&self, chat: ChatId, agent: &str, intro: String) -> Result<(), ChatError> {
        self.get(chat)?.with(|session| session.switch(agent, intro))
    }

    /// `chat` の要点を引き継ぐ、新しい会話を足す。元の会話は変わらない。要点は、初めの指示に付く。
    pub fn hand(&self, chat: ChatId, agent: &str, intro: String) -> Result<ChatId, ChatError> {
        let read = |session: &mut Session| {
            session.save().map(|()| (session.chat.task, session.chat.last, session.options_of(agent)))
        };
        let (task, last, options) = self.get(chat)?.with(read)?;
        let brief = Some(Brief { chat, last, intro, given: None });
        let born = Born::Handed;
        self.start_from(task, agent, Notes { brief, options, origin: Some(chat), born, ..Notes::default() })
    }

    /// 元の作業を止めずに、横で質問するための、新しい会話を足す。最後に終わった往復までの文脈を引き継ぐ。
    pub fn aside(&self, chat: ChatId, intro: String) -> Result<ChatId, ChatError> {
        let read = |session: &mut Session| {
            session.aside(intro).map(|notes| (session.chat.task, session.chat.agent.clone(), notes))
        };
        let (task, agent, notes) = self.get(chat)?.with(read)?;
        self.start_from(task, &agent, notes)
    }

    /// `task` に、新しい会話を足す。相手が `chat` と同じなら、選んであるもの（モデルなど）も同じにする。
    pub fn add_like(&self, chat: ChatId, task: TaskId, agent: &str) -> Result<ChatId, ChatError> {
        let Chat { agent: own, notes: Notes { options, can, takes, .. }, .. } = self.find(chat)?;
        let notes = Notes { options, can, takes, ..Notes::default() };
        self.start_from(task, agent, if own == agent { notes } else { Notes::default() })
    }

    fn start_from(&self, task: TaskId, agent: &str, notes: Notes) -> Result<ChatId, ChatError> {
        self.with_all(|all| {
            let id = self.repository.add(task, agent)?;
            self.repository.save(id, &notes, &[])?;
            let chat = Chat { id, task, agent: agent.into(), notes, last: 0 };
            all.insert(id, seat(self.session(chat)));
            Ok(id)
        })?
    }

    /// 途中で終わった作業を続ける。待っている指示があっても、先に `text` を送る。
    pub fn go_on(&self, chat: ChatId, text: &str) -> Result<(), ChatError> {
        self.get(chat)?.with(|session| session.go_on(text))
    }

    /// 契約の枠を使い切った会話を、枠が戻ったら続けるか、続けないか。
    pub fn wait_for_quota(&self, chat: ChatId, on: bool) -> Result<(), ChatError> {
        self.get(chat)?.with(|session| session.wait_for_quota(on))
    }

    /// 利用者が触らなくても、今すること。1 回だけ返す。
    pub fn due(&self) -> Vec<(ChatId, Due)> {
        let all = self.with_all(|all| all.values().cloned().collect::<Vec<_>>()).unwrap_or_default();
        let due = |live: Arc<Live>| {
            let mut session = live.lock();
            session.take_due().map(|due| (session.chat.id, due))
        };
        all.into_iter().filter_map(due).collect()
    }

    /// `aim` に戻すと変わるファイル。作業フォルダの記録が無ければ None。`folder` は、作業フォルダ。
    /// `beside` は、同じ作業フォルダの、ほかの会話。
    pub fn plan(&self, chat: ChatId, folder: &str, aim: Aim, beside: &[ChatId]) -> Result<Option<Plan>, ChatError> {
        let live = self.get(chat)?;
        live.when_recorded();
        let course = live.with(|session| session.course(aim))?;
        let (Some(target), Some(checkpoints)) = (course.target, &self.checkpoints) else { return Ok(None) };
        let Some(now) = checkpoints.take(folder, chat).map_err(unrecorded)? else { return Ok(None) };
        let mut others = vec![];
        for other in beside {
            let live = self.get(*other)?;
            live.when_recorded();
            others.extend(live.with(|session| session.worked_since(target.time))?);
        }
        let compare = |from: &str, to: &str| checkpoints.compare(folder, from, to);
        let files = checkpoint::plan(compare, &target.tree, &course.spans, &others, &now).map_err(unrecorded)?;
        Ok(Some(Plan { files, seen: now.tree, committed: target.head != now.head }))
    }

    /// 会話を `aim` に戻す。エージェントは止まり、次に動かすと、そこから始まる。
    /// `files` は、一緒に戻すファイルと、それを決めたときの様子（`Plan::seen`）。その後に変わっていたら、何もせずに断る。
    pub fn move_to(
        &self,
        chat: ChatId,
        folder: &str,
        aim: Aim,
        files: Option<(&[String], &str)>,
    ) -> Result<Moved, ChatError> {
        let live = self.get(chat)?;
        live.when_recorded();
        let course = live.with(|session| {
            let course = session.course(aim)?;
            session.moving = true;
            Ok::<_, ChatError>(course)
        })?;
        let done = self.moving(&live, folder, aim, course.target, files.filter(|(files, _)| !files.is_empty()));
        live.with(Session::moved);
        done
    }

    fn moving(
        &self,
        live: &Live,
        folder: &str,
        aim: Aim,
        target: Option<Snapshot>,
        files: Option<(&[String], &str)>,
    ) -> Result<Moved, ChatError> {
        let Some((files, seen)) = files else {
            let text = live.with(|session| session.move_to(aim, None))?;
            return Ok(Moved { text, left: vec![] });
        };
        let (target, checkpoints) = target.zip(self.checkpoints.as_ref()).ok_or(ChatError::Unrecorded)?;
        let chat = live.lock().chat.id;
        let now = checkpoints.take(folder, chat).map_err(unrecorded)?.ok_or(ChatError::Unrecorded)?;
        if now.tree != seen {
            return Err(ChatError::Stale);
        }
        // 元に戻すのに要るものを書き留めてから、ファイルに触る。途中で落ちても、戻す前の様子が分かる
        let text = live.with(|session| session.move_to(aim, Some(now.clone())))?;
        let left = checkpoints.restore(folder, &now.tree, &target.tree, files);
        let left = left.unwrap_or_else(|e| {
            log::error!("could not restore files: {e}");
            files.to_vec()
        });
        if let Ok(Some(after)) = checkpoints.take(folder, chat) {
            live.with(|session| session.moved_files(after));
        }
        Ok(Moved { text, left })
    }

    /// `number` 番のやり取りが入っている往復で、エージェントが変えたファイル。
    pub fn changed(&self, chat: ChatId, folder: &str, number: u32) -> Result<Vec<Changed>, ChatError> {
        let live = self.get(chat)?;
        live.when_recorded();
        let work = live.with(|session| session.work_of(number))?.ok_or(ChatError::Unrecorded)?;
        let checkpoints = self.checkpoints.as_ref().ok_or(ChatError::Unrecorded)?;
        checkpoints.compare(folder, &work.from, &work.to.tree).map_err(unrecorded)
    }

    /// 会話の、作業フォルダの記録を片付ける。会話を消すときに呼ぶ。`folder` は、同じリポジトリの中なら、どこでもよい。
    pub fn forget_records(&self, chat: ChatId, folder: &str) {
        if let Some(checkpoints) = &self.checkpoints {
            checkpoints.forget(folder, chat);
        }
    }

    /// もう無い会話と、使っていない会話の記録を片付ける。`folder` は、リポジトリの中のフォルダ。
    pub fn sweep_records(&self, folder: &str) {
        let since = session::now() - KEPT_FOR;
        let alive = |chat| match self.find(chat) {
            Ok(chat) => chat.notes.updated >= since,
            // 一覧を読めないだけなら、消さない
            Err(e) => e != ChatError::Unknown,
        };
        if let Some(checkpoints) = &self.checkpoints {
            checkpoints.sweep(folder, &alive);
        }
    }

    /// 止める。待っていた指示は、送らずに返す。止めている途中にもう一度呼ぶと、エージェントのプロセスごと止める。
    pub fn stop(&self, chat: ChatId) -> Result<Vec<String>, ChatError> {
        Ok(self.get(chat)?.with(Session::stop))
    }

    /// 許可の確認か、質問（やり取りの `number` 番）に答える。許可なら選択肢の番号、質問なら欄ごとの値。質問に答えないなら null。
    pub fn answer(&self, chat: ChatId, number: u32, answer: &Value) -> Result<(), ChatError> {
        self.get(chat)?.with(|session| session.answer(number, answer))
    }

    /// 秘密の値を利用者に頼み、値の入ったファイルの場所が届くまで待つ。断られたか、時間が過ぎたら None。
    pub fn ask_secret(
        &self,
        chat: ChatId,
        name: &str,
        detail: &str,
        limit: Duration,
    ) -> Result<Option<String>, ChatError> {
        let (live, start) = (self.get(chat)?, Instant::now());
        let id = live.with(|session| session.ask_secret(name, detail));
        let mut session = live.lock();
        loop {
            if let Some(answer) = session.take_secret(id) {
                return Ok(answer);
            }
            let left = limit.saturating_sub(start.elapsed());
            if left.is_zero() {
                session.forget_secret(id);
                return Ok(None);
            }
            session = live.moved.wait_timeout(session, left).unwrap_or_else(PoisonError::into_inner).0;
        }
    }

    /// 頼まれた秘密の値に答える。`path` は値の入ったファイルの場所で、断るなら None。
    pub fn answer_secret(&self, chat: ChatId, id: u64, path: Option<String>) -> Result<(), ChatError> {
        self.get(chat)?.with(|session| session.answer_secret(id, path))
    }

    /// 選ばせるもの（モデルなど）の値を変える。
    pub fn choose(&self, chat: ChatId, option: &str, value: Value) -> Result<(), ChatError> {
        self.get(chat)?.with(|session| session.choose(option, value))
    }

    /// 作業が終わるか、答えが要るまで待つ。返すのは、そのときの状態。時間が過ぎたら `Working`。
    pub fn wait(&self, chat: ChatId, limit: Duration) -> Result<Option<Status>, ChatError> {
        let (live, start) = (self.get(chat)?, Instant::now());
        let mut session = live.lock();
        loop {
            if let Some(status) = session.settled() {
                return Ok(status);
            }
            let left = limit.saturating_sub(start.elapsed());
            if left.is_zero() {
                return Ok(Some(Status::Working));
            }
            session = live.moved.wait_timeout(session, left).unwrap_or_else(PoisonError::into_inner).0;
        }
    }

    /// アプリを終えるときに呼ぶ。届いたものを保存して、エージェントを止める。往復の途中だったことは、次に開いたときに分かる。
    pub fn quit(&self) {
        let all = self.with_all(|all| all.values().cloned().collect::<Vec<_>>());
        all.into_iter().flatten().for_each(|live| live.lock().quit());
    }

    /// 1 秒ごとに呼ぶ。届いたものを保存する。記録を待ちすぎている指示は、待たずに渡す。
    pub fn save(&self) -> Result<(), StoreError> {
        let all: Vec<_> = self.with_all(|all| all.values().cloned().collect())?;
        // 1 つ保存できなくても、ほかのものは試す
        let save = |session: &mut Session| {
            session.tick();
            session.save()
        };
        all.iter().map(|live| save(&mut live.lock())).fold(Ok(()), Result::and)
    }
}

fn unrecorded(e: String) -> ChatError {
    log::warn!("a checkpoint could not be used: {e}");
    ChatError::Unrecorded
}

fn seat(session: Session) -> Arc<Live> {
    Arc::new(Live { session: Mutex::new(session), moved: Condvar::new() })
}

#[cfg(test)]
mod tests;
