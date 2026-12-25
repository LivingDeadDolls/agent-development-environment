//! エージェントとの会話。ACP（Agent Client Protocol）で話し、やり取りを自分のデータとして持つ。
//! 画面が付いていなくても進む。どのエージェントかは知らない。

mod acp;
mod find;
mod model;
mod ports;
mod session;

pub use model::{
    Allow, Can, Chat, ChatId, Choice, Compaction, Content, Cost, Detail, End, Field, FieldKind, Front, Item, Note,
    Notes, Permission, Phase, Pick, Place, Problem, ProblemKind, Progress, Question, Spot, Status, Step, Tool, Usage,
    View, Waiting,
};
pub use ports::{Agent, Agents, ChatRepository, Exit, Numbered, OnExit, OnLine, Start, Written};
pub use session::{Change, Listener, ListenerId};

use std::{
    collections::BTreeMap,
    sync::{
        Arc, Condvar, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

use find::Sought;
use kernel::{StoreError, TaskId};
use serde_json::{Value, json};
use session::Session;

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
    Store(StoreError),
}

impl From<StoreError> for ChatError {
    fn from(e: StoreError) -> Self {
        Self::Store(e)
    }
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
}

type All = BTreeMap<ChatId, Arc<Live>>;

/// 全部の会話。
pub struct Chats {
    repository: Arc<dyn ChatRepository>,
    agents: Box<dyn Agents>,
    client: Arc<Value>,
    /// 初めて使うときに読む
    all: Mutex<Option<All>>,
    last_listener: AtomicU64,
}

impl Chats {
    /// `name` と `version` は、エージェントに名乗る、アプリの名前と版。
    pub fn new(repository: Arc<dyn ChatRepository>, agents: Box<dyn Agents>, name: &str, version: &str) -> Self {
        let client = Arc::new(json!({ "name": name, "title": name, "version": version }));
        Self { repository, agents, client, all: Mutex::default(), last_listener: AtomicU64::default() }
    }

    fn with_all<T>(&self, act: impl FnOnce(&mut All) -> T) -> Result<T, StoreError> {
        let mut all = self.all.lock().unwrap_or_else(PoisonError::into_inner);
        if all.is_none() {
            let mut read = BTreeMap::new();
            for chat in self.repository.load()? {
                let mut session = Session::new(chat, self.repository.clone(), self.client.clone());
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
            all.insert(id, seat(Session::new(chat, self.repository.clone(), self.client.clone())));
            Ok(id)
        })?
    }

    /// 会話を、やり取りごと消す。
    pub fn remove(&self, chat: ChatId) -> Result<(), ChatError> {
        self.get(chat)?.with(Session::close);
        self.repository.remove(chat)?;
        self.with_all(|all| drop(all.remove(&chat)))?;
        Ok(())
    }

    /// 消えたタスクの会話を手放し、エージェントを止める。保存してあるものは、タスクと一緒に消えている。
    pub fn forget_task(&self, task: TaskId) {
        let gone = self.with_all(|all| all.extract_if(.., |_, live| live.lock().chat.task == task).collect::<Vec<_>>());
        gone.into_iter().flatten().for_each(|(_, live)| live.with(Session::close));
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
            if session.running() {
                return;
            }
            let run = session.run;
            // 弱い参照で持つ。強いと、エージェントと会話が互いを持ち合い、会話を手放してもエージェントが残る
            let (line, exit) = (Arc::downgrade(&live), Arc::downgrade(&live));
            let started = self.agents.start(
                &start,
                Box::new(move |text| {
                    if let Some(live) = line.upgrade() {
                        live.with(|session| {
                            if session.run == run {
                                session.receive(text)
                            }
                        });
                    }
                }),
                Box::new(move |said| {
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
                Ok(agent) => session.begin(agent, start.folder),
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
    /// 中で待ったり、`Chats` を呼んだりしない。
    pub fn listen(&self, chat: ChatId, listener: Listener) -> Result<ListenerId, ChatError> {
        let id = self.last_listener.fetch_add(1, Ordering::Relaxed);
        self.get(chat)?.with(|session| session.listen(id, listener))?;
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

    /// `before` より前の、最後の `count` 個のやり取り。番号の順。
    pub fn items(&self, chat: ChatId, before: u32, count: u32) -> Result<Vec<Numbered>, ChatError> {
        Ok(self.get(chat)?.with(|session| session.items(before, count))?)
    }

    /// `text` が入っているかもしれないやり取りの、最後の `most` 個。番号の順。どこに入っているかは、描く側が決める。
    pub fn search(&self, chat: ChatId, text: &str, most: usize) -> Result<Vec<Numbered>, ChatError> {
        let (live, sought) = (self.get(chat)?, Sought::new(text));
        let (mut found, mut before) = (vec![], u32::MAX);
        while found.len() < most {
            // 読むたびにロックを手放す。長い会話を探している間も、返事が届くように
            let page = live.with(|session| session.items(before, PAGE))?;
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

    /// 指示を送る。作業の途中か、まだ動いていなければ、順番を待つ。
    pub fn send(&self, chat: ChatId, text: &str) -> Result<(), ChatError> {
        self.get(chat)?.with(|session| session.send(text))
    }

    /// 指示を、作業の途中でも、すぐに渡す。相手が受け取れなければ断る。
    pub fn send_now(&self, chat: ChatId, text: &str) -> Result<(), ChatError> {
        self.get(chat)?.with(|session| session.send_now(text))
    }

    /// 許可の確認（やり取りの `number` 番）を断り、代わりの指示を渡す。
    pub fn send_instead(&self, chat: ChatId, number: u32, text: &str) -> Result<(), ChatError> {
        self.get(chat)?.with(|session| session.send_instead(number, text))
    }

    /// 待っている指示にすること。
    pub fn change_queue(&self, chat: ChatId, change: QueueChange) -> Result<(), ChatError> {
        self.get(chat)?.with(|session| match change {
            QueueChange::Rewrite { id, text } => session.rewrite(id, &text),
            QueueChange::Move { id, place } => session.move_waiting(id, place),
            QueueChange::Remove { id } => session.withdraw(id),
            QueueChange::Deliver { id } => session.deliver(id),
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
        let (last, notes) = live.with(|session| session.branch(at))?;
        let Chat { task, agent, .. } = live.lock().chat.clone();
        self.with_all(|all| {
            let id = self.repository.fork(chat, last, &notes)?;
            let chat = Chat { id, task, agent, notes, last };
            all.insert(id, seat(Session::new(chat, self.repository.clone(), self.client.clone())));
            Ok(id)
        })?
    }

    /// 止める。待っていた指示は、送らずに返す。止めている途中にもう一度呼ぶと、エージェントのプロセスごと止める。
    pub fn stop(&self, chat: ChatId) -> Result<Vec<String>, ChatError> {
        Ok(self.get(chat)?.with(Session::stop))
    }

    /// 許可の確認か、質問（やり取りの `number` 番）に答える。許可なら選択肢の番号、質問なら欄ごとの値。質問に答えないなら null。
    pub fn answer(&self, chat: ChatId, number: u32, answer: &Value) -> Result<(), ChatError> {
        self.get(chat)?.with(|session| session.answer(number, answer))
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

    /// 1 秒ごとに呼ぶ。届いたものを保存する。
    pub fn save(&self) -> Result<(), StoreError> {
        let all: Vec<_> = self.with_all(|all| all.values().cloned().collect())?;
        // 1 つ保存できなくても、ほかのものは試す
        all.iter().map(|live| live.lock().save()).fold(Ok(()), Result::and)
    }
}

fn seat(session: Session) -> Arc<Live> {
    Arc::new(Live { session: Mutex::new(session), moved: Condvar::new() })
}

#[cfg(test)]
mod tests;
