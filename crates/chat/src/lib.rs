//! エージェントとの会話。ACP（Agent Client Protocol）で話し、やり取りを自分のデータとして持つ。
//! 画面が付いていなくても進む。どのエージェントかは知らない。

mod acp;
mod draft;
mod hidden;
mod model;
mod ports;
mod session;

pub use draft::{Added, Attached, Attachment, Body, Command, Draft, LONG, MOST, Source, TOTAL, Takes, place};
pub use model::{
    Allow, Chat, ChatId, Choice, Content, Detail, End, Field, FieldKind, Front, Item, Note, Notes, Permission, Phase,
    Pick, Place, Problem, ProblemKind, Progress, Question, Status, Step, Tool, View, Waiting,
};
pub use ports::{Agent, Agents, ChatRepository, Exit, Numbered, OnExit, OnLine, Start, Written};
pub use session::{Change, Listener, ListenerId, SecretAsk};

use std::{
    collections::BTreeMap,
    sync::{
        Arc, Condvar, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

use hidden::Hidden;
use kernel::{StoreError, TaskId};
use serde_json::{Value, json};
use session::Session;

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
    /// 添付が多すぎる
    TooMany,
    /// 添付が大きすぎる
    TooLarge,
    /// 抜き出した文が長すぎる
    TooLong,
    Store(StoreError),
}

impl From<StoreError> for ChatError {
    fn from(e: StoreError) -> Self {
        Self::Store(e)
    }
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
    hidden: Arc<Hidden>,
    /// 初めて使うときに読む
    all: Mutex<Option<All>>,
    last_listener: AtomicU64,
}

impl Chats {
    /// `name` と `version` は、エージェントに名乗る、アプリの名前と版。
    pub fn new(repository: Arc<dyn ChatRepository>, agents: Box<dyn Agents>, name: &str, version: &str) -> Self {
        let client = Arc::new(json!({ "name": name, "title": name, "version": version }));
        let hidden = Arc::default();
        Self { repository, agents, client, hidden, all: Mutex::default(), last_listener: AtomicU64::default() }
    }

    fn session(&self, chat: Chat) -> Session {
        Session::new(chat, self.repository.clone(), self.client.clone(), self.hidden.clone())
    }

    /// 会話に残さない値を、全部入れ替える。エージェントが出しても、伏せたものを記録し、見せる。
    pub fn hide(&self, values: &[String]) {
        self.hidden.set(values);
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
        self.send_with(chat, text, vec![])
    }

    pub fn send_with(&self, chat: ChatId, text: &str, added: Vec<Added>) -> Result<(), ChatError> {
        self.get(chat)?.with(|session| session.send_with(text, added))
    }

    /// 書きかけの指示を、付けたものと一緒に送る。`text` は、画面が持っている今の文。
    pub fn send_draft(&self, chat: ChatId, text: &str) -> Result<(), ChatError> {
        self.get(chat)?.with(|session| session.send_draft(text))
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

    /// 書きかけの指示を、まだ何も書いていない、ほかの会話に移す。
    pub fn move_draft(&self, from: ChatId, to: ChatId) -> Result<(), ChatError> {
        let (old, new) = (self.get(from)?, self.get(to)?);
        let Notes { draft, attached, .. } = old.lock().chat.notes.clone();
        if !draft.is_empty() {
            self.repository.move_bodies(from, to)?;
            new.with(|session| session.take_over(draft, attached))?;
            old.with(|session| session.take_over(Draft::default(), attached))?;
        }
        Ok(())
    }

    /// 利用者の指示だけを、`before` より前から、最後の `count` 個。番号の順。
    pub fn sent(&self, chat: ChatId, before: u32, count: u32) -> Result<Vec<Numbered>, ChatError> {
        Ok(self.get(chat)?.with(|session| session.sent(before, count))?)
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
