//! 会話 1 つの今。エージェントから届く 1 行ごとに、やり取りと状態を進める。

use std::{
    collections::{BTreeMap, HashMap},
    mem,
    sync::{Arc, mpsc::Sender},
    time::{SystemTime, UNIX_EPOCH},
};

use kernel::StoreError;
use serde::Serialize;
use serde_json::{Value, json};

use crate::{
    ChatError, acp,
    checkpoint::Snapshot,
    draft::{Command, Draft},
    hidden::Hidden,
    model::{
        Can, Chat, Choice, Compaction, Content, Detail, End, Front, Item, Note, Permission, Phase, Problem,
        ProblemKind, Progress, Question, Status, Subagent, Tool, View,
    },
    ports::{Agent, ChatRepository, Exit, Numbered, Written},
};

mod branch;
mod draft;
mod handoff;
mod queue;
mod quota;
mod record;
mod rewind;
mod secret;
mod team;

pub(crate) use record::{Job, Recorded};
pub use rewind::Aim;

/// 足りないものがあって始められないときの、スクリプトの終了コード（plugins/README.md）。
const SETUP: i32 = 3;
/// 画面が付いたときに渡す、最後のほうのやり取りの数。
const PAGE: u32 = 100;
/// 名前と、状態の説明の、文字数の上限。
const BRIEF: usize = 100;

/// ACP の失敗の番号。
const AUTH_REQUIRED: i64 = -32000;
const NOT_FOUND: i64 = -32002;
const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;
const QUOTA_EXCEEDED: i64 = -32003;

/// 画面に届くもの。
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Change<'a> {
    /// 付いたときに、必ず最初に届く。今の状態と、最後のほうのやり取り
    Start {
        view: Box<View>,
        items: Vec<Numbered>,
        /// 書きかけの指示の文。この後は、画面が持つ。伝え直すときは None（画面が持っているものを、そのまま使う）
        draft: Option<String>,
        commands: Vec<Command>,
    },
    View(&'a View),
    /// `/` で呼べるもの
    Commands(&'a [Command]),
    /// 書きかけの指示に、外から足す文
    Insert(&'a str),
    /// 足したか、変わった
    Item {
        number: u32,
        item: &'a Item,
    },
    /// 返事か、考えている内容の続き
    Text {
        number: u32,
        text: &'a str,
    },
}

pub use secret::SecretAsk;

pub type Listener = Box<dyn Fn(&Change) + Send>;
/// 付いている画面の番号。
pub type ListenerId = u64;

/// エージェントに頼んで、返事を待っていること。
enum Asked {
    Initialize,
    New,
    /// 前の会話の続き。`replays` なら、返事の前に、前のやり取りがもう一度届く
    Again {
        replays: bool,
    },
    /// 始めるときに、選んであった値に合わせている
    Match {
        id: String,
        name: String,
        value: Value,
    },
    /// 利用者が値を変えた。断られたら、`before` に戻す
    Choose {
        id: String,
        before: Value,
        value: Value,
    },
    Prompt,
    /// 作業の途中で、待っている指示を渡した
    Steer {
        id: u64,
    },
    /// 別の会話を写して始める
    Fork,
}

/// 利用者が触らなくても、すること。するかどうかを設定で決めるものは、つなぐ側が決める。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Due {
    /// 相手が替わったので、動かす
    Start,
    /// 契約の枠が戻ったので、続ける
    GoOn,
    /// 契約の枠を使い切った。戻ったら続けるか
    RanOut,
    /// アプリを終えたときに、作業の途中だった。続けるか
    Interrupted,
}

/// 手元に置いている、やり取り 1 つ。
struct Kept {
    item: Item,
    /// サブエージェントの中のものなら、そのサブエージェントの番号
    within: Option<u32>,
    /// None なら、中身が無いか、まだ読んでいない（保存してあるものは変えない）
    detail: Option<Detail>,
    unsaved: bool,
    /// 残さない値の書き出しかもしれず、続きが届くまで除けている文字（`Hidden::join`）
    held: String,
}

impl Kept {
    /// 終わっていない道具・要約・サブエージェントか。
    fn is_going(&self) -> bool {
        match &self.item {
            Item::Tool(Tool { progress, .. })
            | Item::Compaction(Compaction { progress, .. })
            | Item::Subagent(Subagent { progress, .. }) => !progress.is_over(),
            _ => false,
        }
    }
}

/// 続きが届いている所。会話そのものと、サブエージェントごとに 1 つ。
#[derive(Default)]
struct Thread {
    /// サブエージェントのものなら、その番号
    within: Option<u32>,
    open: Option<Open>,
    /// 今の往復の作業リスト
    plan: Option<u32>,
    /// エージェントが付けた、道具の呼び出しの番号 → やり取りの中の番号
    tools: HashMap<String, u32>,
    /// エージェントが付けた、親が頼んだ文の番号 → やり取りの中の番号
    messages: HashMap<String, u32>,
}

/// 続きが届いている発言。
struct Open {
    number: u32,
    thought: bool,
    /// エージェントが付けた番号
    message: Option<String>,
}

pub(crate) struct Session {
    pub chat: Chat,
    repository: Arc<dyn ChatRepository>,
    /// `initialize` で名乗る、アプリの名前と版
    client: Arc<Value>,
    /// 残さない値
    hidden: Arc<Hidden>,
    /// 利用者に頼んでいる、秘密の値
    wanted_secrets: Vec<secret::Wanted>,
    agent: Option<Box<dyn Agent>>,
    /// エージェントを起動した回数。前のものから遅れて届いたものを見分ける
    pub run: u64,
    folder: String,
    phase: Phase,
    problem: Option<Problem>,
    /// 変わったばかりか、まだ変わりうるもの。ほかは保存先にだけある
    kept: BTreeMap<u32, Kept>,
    /// 今届いたものを足す所。サブエージェントのものを読む間だけ、`threads` のものと入れ替える
    thread: Thread,
    threads: HashMap<u32, Thread>,
    /// まだ動き出していないサブエージェント（エージェントの側での番号）
    strangers: HashMap<String, Subagent>,
    /// 答えを待っているもの。やり取りの中の番号と、エージェントが付けた番号
    asks: Vec<(u32, Value)>,
    asked: BTreeMap<u64, Asked>,
    last_asked: u64,
    /// 始めるときに合わせる値
    wanted: BTreeMap<String, Value>,
    /// 値を `session/set_mode` で変える、前からあるエージェント
    by_mode: bool,
    /// `/` で呼べるもの。起動すると届く
    commands: Vec<Command>,
    /// アプリを開いてからの、最後の結果
    result: Option<Status>,
    /// 結果の説明
    summary: String,
    changes: u32,
    /// `chat` に、保存していない変更がある
    unsaved: bool,
    /// 替えた相手を、まだ保存していない
    agent_unsaved: bool,
    due: Option<Due>,
    /// 付いている画面と、見ているサブエージェント（会話そのものなら None）
    listeners: Vec<(ListenerId, Option<u32>, Listener)>,
    /// 最後に待たせた指示の番号
    last_waiting: u64,
    /// 利用者が直している、待っている指示。ほかのタブへ移っても、直しかけのまま待つ
    held: Option<u64>,
    /// 失敗した後や、開き直した後は、利用者が送るまで、待っているものを送らない
    paused: bool,
    /// 許可を断って伝える指示。相手が作業を続けたら渡し、終わったら、ふつうに送る
    instead: Option<u64>,
    /// 送ったばかりで、まだ何も返ってきていない指示（やり取りの中の番号）
    quiet: Option<u32>,
    /// 会話の長さ（トークン）
    used: Option<u64>,
    compacting: Option<branch::Compacting>,
    /// 作業フォルダの様子を残す口。無ければ、残さない
    pub recorder: Option<Sender<Job>>,
    /// 残し終えていない頼みの数
    pub recording: u32,
    /// 残すのに時間がかかりすぎた
    slow: bool,
    preparing: Option<record::Preparing>,
    /// 今の往復の前の、作業フォルダの様子
    before: Option<Snapshot>,
    /// 会話とファイルを戻している途中
    pub moving: bool,
    /// エージェントの考えた、次の指示の候補。無ければ空
    suggestion: String,
}

pub(crate) fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs() as i64)
}

/// 初めの行を、印を除いて短くする。
fn brief(text: &str) -> String {
    let line = text.lines().map(|line| line.trim_start_matches(['#', '>', '-', '*', ' ', '`'])).find(|l| !l.is_empty());
    line.unwrap_or_default().replace("**", "").replace('`', "").trim().chars().take(BRIEF).collect()
}

/// エージェントが返した失敗の説明。
fn explained(error: &Value) -> String {
    let message = acp::plain(error["message"].as_str().unwrap_or_default());
    match &error["data"] {
        Value::Null => message,
        Value::String(detail) => format!("{message}\n{}", acp::plain(detail)),
        data => match data["details"].as_str().or(data["message"].as_str()) {
            Some(detail) if detail != message => format!("{message}\n{}", acp::plain(detail)),
            _ => message,
        },
    }
}

impl Session {
    pub fn new(chat: Chat, repository: Arc<dyn ChatRepository>, client: Arc<Value>, hidden: Arc<Hidden>) -> Self {
        let paused = !chat.notes.queue.is_empty();
        Self {
            chat,
            repository,
            client,
            hidden,
            wanted_secrets: vec![],
            agent: None,
            run: 0,
            folder: String::new(),
            phase: Phase::Idle,
            problem: None,
            kept: BTreeMap::new(),
            thread: Thread::default(),
            threads: HashMap::new(),
            strangers: HashMap::new(),
            asks: vec![],
            asked: BTreeMap::new(),
            last_asked: 0,
            wanted: BTreeMap::new(),
            by_mode: false,
            commands: vec![],
            result: None,
            summary: String::new(),
            changes: 0,
            unsaved: false,
            agent_unsaved: false,
            due: None,
            listeners: vec![],
            last_waiting: 0,
            held: None,
            paused,
            instead: None,
            quiet: None,
            used: None,
            compacting: None,
            recorder: None,
            recording: 0,
            slow: false,
            preparing: None,
            before: None,
            moving: false,
            suggestion: String::new(),
        }
    }

    // ---- 画面 ----

    pub fn view(&self) -> View {
        View {
            agent: self.chat.agent.clone(),
            title: self.chat.notes.title.clone(),
            phase: self.phase,
            since: self.chat.notes.turn,
            options: self.chat.notes.options.clone(),
            takes: self.chat.notes.takes,
            attachments: self.chat.notes.draft.attachments.clone(),
            queue: self.chat.notes.queue.clone(),
            held: self.held,
            asks: self.asks.iter().map(|(number, _)| *number).collect(),
            secrets: self.secret_asks(),
            asked: self.asked_within(),
            subagents: self.running_subagents(),
            problem: self.problem.clone(),
            can: self.chat.notes.can,
            origin: self.chat.notes.origin,
            usage: self.chat.notes.usage.clone(),
            born: self.chat.notes.born,
            next: self.chat.notes.next.as_ref().map(|next| next.agent.clone()),
            briefing: self.chat.notes.brief.as_ref().is_some_and(|brief| brief.given.is_none()),
            quota: self.chat.notes.quota.clone(),
            undo: self.chat.notes.undo.is_some(),
            suggestion: self.suggestion.clone(),
            shelf: self.chat.notes.shelf.iter().map(Draft::title).collect(),
        }
    }

    /// 付いている画面に、初めから伝え直す（やり取りを入れ替えた後）。書きかけの文は、画面が持っているものを使う。
    fn retell(&mut self) -> Result<(), StoreError> {
        self.save()?;
        for (_, within, listener) in &self.listeners {
            let items = self.repository.items(self.chat.id, *within, u32::MAX, PAGE)?;
            listener(&Change::Start {
                view: Box::new(self.view()),
                items,
                draft: None,
                commands: self.commands.clone(),
            });
        }
        Ok(())
    }

    /// `within` は、見るサブエージェントの番号。会話そのものなら None。
    pub fn listen(&mut self, id: ListenerId, within: Option<u32>, listener: Listener) -> Result<(), StoreError> {
        let items = self.items(within, u32::MAX, PAGE)?;
        let (draft, commands) = (Some(self.chat.notes.draft.text.clone()), self.commands.clone());
        listener(&Change::Start { view: Box::new(self.view()), items, draft, commands });
        self.listeners.push((id, within, listener));
        Ok(())
    }

    pub fn leave(&mut self, id: ListenerId) {
        self.listeners.retain(|(other, ..)| *other != id);
    }

    pub fn leave_all(&mut self) {
        self.listeners.clear();
    }

    /// `before` より前の、最後の `count` 個。
    pub fn items(&mut self, within: Option<u32>, before: u32, count: u32) -> Result<Vec<Numbered>, StoreError> {
        self.save()?;
        self.repository.items(self.chat.id, within, before, count)
    }

    pub fn item(&mut self, number: u32) -> Result<Option<Numbered>, StoreError> {
        self.save()?;
        self.repository.item(self.chat.id, number)
    }

    pub fn detail(&mut self, number: u32) -> Result<Option<Detail>, StoreError> {
        if let Some(Kept { detail: Some(detail), .. }) = self.kept.get(&number) {
            return Ok(Some(detail.clone()));
        }
        self.repository.detail(self.chat.id, number)
    }

    /// 利用者が見ていれば、結果はもう出さない。
    pub fn front(&mut self, seen: bool) -> Front {
        let notes = &mut self.chat.notes;
        if seen && !notes.seen && notes.ended.is_some() {
            notes.seen = true;
            self.unsaved = true;
        }
        let (status, message) = self.status();
        let title = Some(self.chat.notes.title.clone()).filter(|title| !title.is_empty());
        let result = self.result.filter(|_| !self.busy() && self.asks.is_empty());
        let message = Some(message).filter(|text| !text.is_empty());
        Front { title, status, message, changes: self.changes, result }
    }

    fn status(&self) -> (Option<Status>, String) {
        if let Some((number, _)) = self.asks.first() {
            return (Some(Status::Blocked), self.asking(*number));
        }
        if let Some(ask) = self.secret_asks().first() {
            return (Some(Status::Blocked), ask.name.clone());
        }
        let title = |kept: &Kept| match &kept.item {
            Item::Tool(tool) if !tool.progress.is_over() => Some(brief(&tool.title)),
            Item::Subagent(one) if one.progress == Progress::InProgress => Some(brief(&one.title)),
            _ => None,
        };
        let Chat { notes, .. } = &self.chat;
        if self.busy() {
            return (Some(Status::Working), self.kept.values().rev().find_map(title).unwrap_or_default());
        }
        if let Some(problem) = self.problem.as_ref().filter(|_| !notes.queue.is_empty()) {
            return (Some(Status::Error), brief(&problem.detail));
        }
        (notes.ended.filter(|_| !notes.seen).and_then(End::status), self.summary.clone())
    }

    /// 答えを待っている中身。
    fn asking(&self, number: u32) -> String {
        let item = |number: &u32| self.kept.get(number).map(|kept| &kept.item);
        match item(&number) {
            Some(Item::Permission(Permission { tool, .. })) => match item(tool) {
                Some(Item::Tool(tool)) => brief(&tool.title),
                _ => String::new(),
            },
            Some(Item::Question(question)) => brief(&question.message),
            _ => String::new(),
        }
    }

    /// 指示を受けて、作業しているか。答えを待っている間と、サブエージェントが裏で続けている間も含む。
    pub fn busy(&self) -> bool {
        self.moving
            || self.kept.values().any(Kept::is_running_subagent)
            || match self.phase {
                Phase::Working | Phase::Stopping => true,
                Phase::Starting => !self.paused && !self.chat.notes.queue.is_empty(),
                Phase::Idle | Phase::Ready => false,
            }
    }

    /// 待つのをやめてよければ、今の状態。何もしていなければ None。
    pub fn settled(&self) -> Option<Option<Status>> {
        if !self.asks.is_empty() || !self.secret_asks().is_empty() {
            Some(Some(Status::Blocked))
        } else if self.busy() || (self.recording > 0 && !self.slow) {
            // 往復の後の様子を残し終えるまで待つ。その前に変えたファイルは、エージェントが変えたように見える
            None
        } else if self.problem.is_some() {
            Some(Some(Status::Error))
        } else {
            Some(self.chat.notes.ended.and_then(End::status))
        }
    }

    /// やり取りが変わったことを、それが出ている画面に伝える。
    fn tell(&self, within: Option<u32>, change: &Change) {
        self.listeners.iter().filter(|(_, seen, _)| *seen == within).for_each(|(.., listener)| listener(change));
    }

    /// 状態が変わった。
    fn show(&mut self) {
        self.unsaved = true;
        if !self.listeners.is_empty() {
            let view = self.view();
            self.listeners.iter().for_each(|(.., listener)| listener(&Change::View(&view)));
        }
    }

    fn show_item(&self, number: u32) {
        if let Some(Kept { item, within, .. }) = self.kept.get(&number) {
            self.tell(*within, &Change::Item { number, item });
        }
    }

    // ---- 保存 ----

    /// 変わったものを保存する。できなければ手元に残り、次に呼んだときに、もう一度試す。
    pub fn save(&mut self) -> Result<(), StoreError> {
        if self.agent_unsaved {
            self.repository.set_agent(self.chat.id, &self.chat.agent)?;
            self.agent_unsaved = false;
        }
        let changed = self.kept.iter().filter(|(_, kept)| kept.unsaved);
        let changed: Vec<_> = changed
            .map(|(number, Kept { item, within, detail, .. })| Written {
                number: *number,
                within: *within,
                item,
                detail: detail.as_ref(),
            })
            .collect();
        if changed.is_empty() && !self.unsaved {
            return Ok(());
        }
        self.repository.save(self.chat.id, &self.chat.notes, &changed)?;
        self.unsaved = false;
        self.kept.values_mut().for_each(|kept| kept.unsaved = false);
        Ok(())
    }

    /// 保存できなくても、会話は続ける。1 秒ごとの保存（`Chats::save`）が、もう一度試して、できないことを知らせる。
    fn try_save(&mut self) {
        let _ = self.save();
    }

    /// もう変わらないものを、手元から手放す。保存できていないものは残る。
    fn tidy(&mut self) {
        let asks = self.asks.iter().map(|(number, _)| *number);
        // 続きが届いているもの。手放すと、続きが別の発言になる
        let open = self.threads.values().chain([&self.thread]);
        let open = open.flat_map(|one| [one.open.as_ref().map(|open| open.number), one.plan]).flatten();
        let needed: Vec<_> = asks.chain(open).collect();
        self.kept
            .retain(|number, kept| kept.unsaved || kept.is_going() || !kept.held.is_empty() || needed.contains(number));
    }

    /// 前に起動したときの続き。裏で動いていたものは、アプリと一緒に止まっている。往復の途中だったら、そこで終わったことにする。
    pub fn recover(&mut self) -> Result<(), StoreError> {
        for number in mem::take(&mut self.chat.notes.going) {
            self.keep(number);
        }
        let interrupted = self.chat.notes.turn.is_some();
        if interrupted {
            for Numbered { number, within, item } in self.repository.items(self.chat.id, None, u32::MAX, PAGE)? {
                self.kept.insert(number, Kept { item, within, detail: None, unsaved: false, held: String::new() });
            }
            self.finish(End::Closed, String::new());
        }
        self.cancel_tools();
        self.change_over();
        self.due = interrupted.then_some(Due::Interrupted);
        self.save()?;
        self.tidy();
        Ok(())
    }

    // ---- やり取り ----

    fn push(&mut self, item: Item, detail: Option<Detail>) -> u32 {
        self.thread.open = None;
        let within = self.thread.within;
        // 裏のサブエージェントから何か届いても、送った指示への返事ではない
        if within.is_none() {
            self.quiet = None;
        }
        self.chat.last += 1;
        let number = self.chat.last;
        self.kept.insert(number, Kept { item, within, detail, unsaved: true, held: String::new() });
        self.show_item(number);
        number
    }

    /// 手元に無ければ、保存先から読む。
    fn keep(&mut self, number: u32) -> Option<&mut Kept> {
        if !self.kept.contains_key(&number) {
            // 戻して見えなくなったものは、無いものとして扱う
            let Numbered { within, item, .. } = self.repository.item(self.chat.id, number).ok()??;
            let detail = self.repository.detail(self.chat.id, number).ok()?;
            let kept = Kept { item, within, detail, unsaved: false, held: String::new() };
            self.kept.insert(number, kept);
        }
        self.kept.get_mut(&number)
    }

    fn say(&mut self, thought: bool, chunk: &Value) {
        if let Some(Content::Image { mime, data }) = acp::image(&chunk["content"]) {
            let detail = Detail { content: vec![Content::Image { mime: mime.clone(), data }], ..Detail::default() };
            self.push(Item::Image { mime }, Some(detail));
            return;
        }
        let Some(text) = acp::markdown(&chunk["content"]).filter(|text| !text.is_empty()) else { return };
        let message = chunk["messageId"].as_str();
        if let Some(open) = &self.thread.open
            && open.thought == thought
            && (message.is_none() || open.message.is_none() || open.message.as_deref() == message)
            && let Some(Kept { item: Item::Agent { text: all } | Item::Thought { text: all }, unsaved, held, .. }) =
                self.kept.get_mut(&open.number)
        {
            let (number, before) = (open.number, all.len());
            *unsaved = true;
            if self.hidden.join(all, held, &text) {
                return self.show_item(number);
            }
            let more = all[before..].to_owned();
            return self.tell(self.thread.within, &Change::Text { number, text: &more });
        }
        let (mut all, mut held) = (String::new(), String::new());
        self.hidden.join(&mut all, &mut held, &text);
        let number = self.push(if thought { Item::Thought { text: all } } else { Item::Agent { text: all } }, None);
        self.withhold(number, held);
        self.thread.open = Some(Open { number, thought, message: message.map(str::to_owned) });
    }

    /// 道具の呼び出しを足すか、書かれている項目だけを変えて、その番号を返す。
    /// 知らない呼び出しの続き（題が無い）は、`needed` でなければ捨てる。
    fn tool(&mut self, update: &Value, needed: bool) -> Option<u32> {
        let (call, folder, hidden) = (update["toolCallId"].as_str()?, self.folder.clone(), self.hidden.clone());
        if let Some(&number) = self.thread.tools.get(call) {
            let Kept { item: Item::Tool(tool), detail, unsaved, held, .. } = self.keep(number)? else { return None };
            let detail = detail.get_or_insert_default();
            detail.log.push_str(&mem::take(held));
            acp::update_tool(update, &folder, tool, detail);
            hidden.join(&mut detail.log, held, "");
            *unsaved = true;
            self.show_item(number);
            return Some(number);
        }
        if !needed && update["title"].is_null() {
            return None;
        }
        let (mut tool, mut detail, mut held) = (acp::blank_tool(), Detail::default(), String::new());
        acp::update_tool(update, &folder, &mut tool, &mut detail);
        hidden.join(&mut detail.log, &mut held, "");
        let number = self.push(Item::Tool(tool), Some(detail));
        self.withhold(number, held);
        self.thread.tools.insert(call.into(), number);
        Some(number)
    }

    /// 終わっていない道具の呼び出し・要約・サブエージェントを、止められたことにする。
    fn cancel_tools(&mut self) {
        let mut stopped = vec![];
        for (number, kept) in &mut self.kept {
            if let Item::Tool(Tool { progress, .. })
            | Item::Compaction(Compaction { progress, .. })
            | Item::Subagent(Subagent { progress, .. }) = &mut kept.item
                && !progress.is_over()
            {
                *progress = Progress::Cancelled;
                kept.unsaved = true;
                stopped.push(*number);
            }
        }
        stopped.into_iter().for_each(|number| self.show_item(number));
    }

    fn update(&mut self, update: &Value) {
        // 前のやり取りは、こちらにもある
        let replaying = self.asked.values().any(|asked| matches!(asked, Asked::Again { replays: true }));
        match update["sessionUpdate"].as_str().unwrap_or_default() {
            "config_option_update" => self.offer(update),
            "current_mode_update" if self.by_mode => {
                if let Some(choice) = self.chat.notes.options.iter_mut().find(|choice| choice.id == acp::MODE) {
                    choice.value = update["currentModeId"].clone();
                    self.show();
                }
            }
            "session_info_update" => {
                let title = brief(&acp::plain(update["title"].as_str().unwrap_or_default()));
                if !title.is_empty() && title != self.chat.notes.title {
                    self.chat.notes.title = title;
                    self.show();
                }
            }
            "available_commands_update" => {
                self.commands = acp::commands(&update["availableCommands"]);
                self.chat.notes.can.compact = self.commands.iter().any(|one| one.name == acp::COMPACT);
                self.show();
                self.tell(None, &Change::Commands(&self.commands));
            }
            "cursor_update" => self.mark(update),
            "usage_update" => self.measured(update),
            _ if replaying => {}
            "prompt_suggestions_update" => {
                self.suggestion = acp::suggestion(update);
                self.show();
            }
            "subagent_update" => self.subagent(update),
            "compaction_update" | "compaction_summary_chunk" => self.compaction(update),
            "agent_message_chunk" => self.say(false, update),
            "agent_thought_chunk" => self.say(true, update),
            "tool_call" | "tool_call_update" => drop(self.tool(update, false)),
            "plan" => {
                let item = Item::Plan { steps: acp::steps(&update["entries"]) };
                match self.thread.plan.and_then(|number| Some((number, self.kept.get_mut(&number)?))) {
                    Some((number, kept)) => {
                        (kept.item, kept.unsaved) = (item, true);
                        self.show_item(number);
                    }
                    None => self.thread.plan = Some(self.push(item, None)),
                }
            }
            "notice" => {
                let text = |name: &str| acp::plain(update[name].as_str().unwrap_or_default());
                let (severity, title, detail) = (text("severity"), text("title"), text("description"));
                self.push(Item::Notice { severity, title, detail }, None);
            }
            // user_message_chunk は、こちらが送ったものの写し。ほかは、まだ出し方が無い
            _ => {}
        }
    }

    // ---- エージェントとのやりとり ----

    fn write(&self, message: &Value) {
        if let Some(agent) = &self.agent {
            agent.write(message.to_string());
        }
    }

    /// その番号の会話の作業を、止めるように頼む。
    fn cancel(&self, session: Option<&str>) {
        self.write(&json!({ "jsonrpc": "2.0", "method": "session/cancel", "params": { "sessionId": session } }));
    }

    fn ask(&mut self, what: Asked, method: &str, params: Value) {
        self.last_asked += 1;
        self.write(&json!({ "jsonrpc": "2.0", "id": self.last_asked, "method": method, "params": params }));
        self.asked.insert(self.last_asked, what);
    }

    fn reply(&self, id: &Value, result: Value) {
        self.write(&json!({ "jsonrpc": "2.0", "id": id, "result": result }));
    }

    fn refuse(&self, id: &Value, code: i64, message: &str) {
        self.write(&json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } }));
    }

    pub fn running(&self) -> bool {
        self.agent.is_some()
    }

    /// 起動した。`folder` は、エージェントが作業するフォルダ。`suggests` なら、次の指示の候補を出してもらう。
    pub fn begin(&mut self, agent: Box<dyn Agent>, folder: String, suggests: bool) {
        (self.agent, self.folder) = (Some(agent), folder);
        (self.phase, self.problem) = (Phase::Starting, None);
        // 替えた相手を動かした。タブの印は、まだ替わっていない
        self.due = self.due.filter(|due| *due == Due::Start);
        // 前に選んだ値のまま、続ける
        self.wanted = self.chat.notes.options.iter().map(|one| (one.id.clone(), one.value.clone())).collect();
        self.ask(Asked::Initialize, "initialize", acp::introduction(&self.client, suggests));
        self.show();
    }

    /// 始められなかった。待っている指示は残る。
    pub fn fail(&mut self, kind: ProblemKind, detail: String) {
        self.part();
        self.problem = Some(Problem { kind, detail });
        self.changes += 1;
        self.show();
        self.try_save();
    }

    /// エージェントを手放す（動いていれば止まる）。
    fn part(&mut self) {
        self.agent = None;
        self.run += 1;
        self.phase = Phase::Idle;
        self.preparing = None;
        self.asks.clear();
        self.suggestion.clear();
        self.refuse_secrets();
        self.asked.clear();
        // 渡している途中のものは、返事が来ないので、順番に戻す
        self.chat.notes.queue.iter_mut().for_each(|one| one.handed = false);
        (self.thread, self.threads, self.strangers) = Default::default();
        self.cancel_tools();
    }

    /// エージェントを止める。往復の途中なら、そこで終わる。
    pub fn close(&mut self) {
        self.part();
        self.finish(End::Stopped, String::new());
        self.change_over();
        self.show();
        self.try_save();
        self.tidy();
    }

    /// アプリが終わる。終わったことにはせず、保存だけして、エージェントを手放す。
    pub fn quit(&mut self) {
        self.try_save();
        self.agent = None;
        self.run += 1;
    }

    /// エージェントが、自分で終わった。
    pub fn exited(&mut self, Exit { code, said }: Exit) {
        let said = acp::plain(&said);
        match self.phase {
            Phase::Starting => {
                self.fail(if code == Some(SETUP) { ProblemKind::Setup } else { ProblemKind::Failed }, said);
            }
            phase => {
                // 理由（said）は、往復の途中だったときだけ見せる
                log::warn!("the agent of chat {} ended by itself: {code:?}", self.chat.id.0);
                self.part();
                self.finish(if phase == Phase::Stopping { End::Stopped } else { End::Failed }, said);
                self.paused = !self.chat.notes.queue.is_empty();
                self.change_over();
                self.show();
                self.try_save();
                self.tidy();
            }
        }
    }

    pub fn receive(&mut self, line: &str) {
        let Ok(message) = serde_json::from_str::<Value>(line) else {
            // 中身は書かない（会話が入っていることがある）
            return log::warn!("the agent of chat {} wrote a line that is not JSON", self.chat.id.0);
        };
        let params = &message["params"];
        match (message["method"].as_str(), message.get("id")) {
            (Some(method), Some(id)) => self.request(method, id, params),
            (Some(method), None) => self.notice(method, params),
            (None, Some(id)) => {
                // こちらが付けた番号は、いつも数
                if let Some(asked) = id.as_u64().and_then(|id| self.asked.remove(&id)) {
                    self.answered(asked, message.get("result").ok_or(&message["error"]));
                }
            }
            (None, None) => {}
        }
    }

    /// 会話そのもののことか。
    fn is_ours(&self, params: &Value) -> bool {
        self.chat.notes.session.as_deref().is_some_and(|own| params["sessionId"] == own)
    }

    fn notice(&mut self, method: &str, params: &Value) {
        match method {
            "session/update" if self.is_ours(params) => {
                let last = self.chat.last;
                self.update(&params["update"]);
                // 許可を断った後も、作業が続いている
                if self.chat.last != last
                    && let Some(id) = self.instead.take()
                {
                    let _ = self.deliver(id);
                }
            }
            "session/update" => {
                self.within(params, |own| own.update_within(&params["update"]));
            }
            // 頼んだほうが、答えを要らなくなった
            "$/cancel_request" => {
                if let Some(at) = self.asks.iter().position(|(_, id)| *id == params["requestId"]) {
                    let ask = self.asks.remove(at);
                    self.leave_unanswered(ask);
                    self.show();
                }
            }
            // スクリプトが、エージェントを動かす前に書く、初めの値（plugins/README.md）
            "_options" if self.chat.notes.session.is_none() => {
                for (id, value) in params.as_object().into_iter().flatten() {
                    self.wanted.entry(id.clone()).or_insert_with(|| value.clone());
                }
            }
            _ => {}
        }
    }

    fn request(&mut self, method: &str, id: &Value, params: &Value) {
        if self.is_ours(params) {
            self.demand(method, id, params);
        } else if !self.within(params, |own| own.demand(method, id, params)) {
            self.refuse(id, METHOD_NOT_FOUND, "Method not found");
        }
    }

    /// 利用者の答えが要ることを頼まれた。
    fn demand(&mut self, method: &str, id: &Value, params: &Value) {
        let item = match method {
            "session/request_permission" => {
                let options = acp::allows(&params["options"]);
                match self.tool(&params["toolCall"], true) {
                    Some(tool) if !options.is_empty() => Item::Permission(Permission { tool, options, answer: None }),
                    _ => return self.refuse(id, INVALID_PARAMS, "Invalid params"),
                }
            }
            "elicitation/create" if params["mode"] == "form" => {
                let Some(fields) = acp::fields(&params["requestedSchema"]) else {
                    return self.refuse(id, INVALID_PARAMS, "Unsupported form");
                };
                let message = acp::plain(params["message"].as_str().unwrap_or_default());
                Item::Question(Question { message, fields, answer: None })
            }
            _ => return self.refuse(id, METHOD_NOT_FOUND, "Method not found"),
        };
        let ask = (self.push(item, None), id.clone());
        if self.phase == Phase::Stopping {
            return self.leave_unanswered(ask);
        }
        self.asks.push(ask);
        self.changes += 1;
        self.show();
        self.try_save();
    }

    /// 答えずに終える。
    fn leave_unanswered(&self, (number, id): (u32, Value)) {
        let question = matches!(self.kept.get(&number), Some(Kept { item: Item::Question(_), .. }));
        let cancelled = json!({ "outcome": { "outcome": "cancelled" } });
        self.reply(&id, if question { json!({ "action": "cancel" }) } else { cancelled });
    }

    fn answered(&mut self, asked: Asked, answer: Result<&Value, &Value>) {
        match (asked, answer) {
            (Asked::Initialize, Ok(result)) if result["protocolVersion"] != acp::VERSION => {
                self.fail(ProblemKind::Version, String::new());
            }
            (Asked::Initialize, Ok(result)) => {
                let can = &result["agentCapabilities"];
                self.chat.notes.can = Can { compact: self.chat.notes.can.compact, ..acp::can(result) };
                self.chat.notes.takes = Some(acp::takes(can));
                let place = json!({ "cwd": self.folder, "mcpServers": [] });
                let mut params = place.clone();
                params["sessionId"] = json!(self.chat.notes.session);
                if let Some(from) = self.chat.notes.from.clone() {
                    self.copy_session(from);
                } else if self.chat.notes.session.is_none() {
                    self.ask(Asked::New, "session/new", place);
                } else if can["sessionCapabilities"]["resume"].is_object() {
                    self.ask(Asked::Again { replays: false }, "session/resume", params);
                } else if can["loadSession"] == true {
                    self.ask(Asked::Again { replays: true }, "session/load", params);
                } else {
                    self.start_over();
                }
            }
            (Asked::Again { .. }, Err(error)) if error["code"] == NOT_FOUND => self.start_over(),
            // 写す元が、もう無いか、写せない位置
            (Asked::Fork, Err(error)) if [NOT_FOUND, INVALID_PARAMS].iter().any(|code| error["code"] == *code) => {
                self.start_over();
            }
            (Asked::Steer { id }, answer) => self.handed(id, answer),
            (Asked::Initialize | Asked::New | Asked::Again { .. } | Asked::Fork, Err(error)) => {
                let kind = if error["code"] == AUTH_REQUIRED { ProblemKind::Auth } else { ProblemKind::Failed };
                self.fail(kind, explained(error));
            }
            (asked @ (Asked::New | Asked::Again { .. } | Asked::Fork), Ok(result)) => {
                match result["sessionId"].as_str() {
                    Some(session) => self.chat.notes.session = Some(session.into()),
                    None if !matches!(asked, Asked::Again { .. }) => {
                        return self.fail(ProblemKind::Failed, String::new());
                    }
                    None => {}
                }
                self.chat.notes.from = None;
                self.offer(result);
                self.settle();
            }
            (Asked::Match { id, value, .. }, Ok(result)) => {
                // `session/set_mode` の返事には、変えた後の値が無い
                if let Some(choice) = self.chat.notes.options.iter_mut().find(|choice| choice.id == id) {
                    choice.value = value;
                }
                self.offer(result);
                self.settle();
            }
            (Asked::Match { name, value, .. }, Err(_)) => {
                self.miss(name, &value);
                self.settle();
            }
            (Asked::Choose { .. }, Ok(result)) => self.offer(result),
            (Asked::Choose { id, before, value }, Err(_)) => {
                let Some(choice) = self.chat.notes.options.iter_mut().find(|choice| choice.id == id) else { return };
                choice.value = before;
                let name = choice.name.clone();
                self.miss(name, &value);
                self.show();
            }
            (Asked::Prompt, answer) => {
                let (end, detail) = match answer {
                    Ok(result) => match result["stopReason"].as_str().unwrap_or_default() {
                        "cancelled" => (End::Stopped, String::new()),
                        "refusal" => (End::Refused, String::new()),
                        "max_tokens" | "max_turn_requests" => (End::Limit, String::new()),
                        _ => (End::Done, String::new()),
                    },
                    Err(_) if self.phase == Phase::Stopping => (End::Stopped, String::new()),
                    Err(error) if error["code"] == QUOTA_EXCEEDED => {
                        self.ran_out(error);
                        (End::Quota, explained(error))
                    }
                    Err(error) => (End::Failed, explained(error)),
                };
                if end != End::Quota {
                    self.chat.notes.quota = None;
                }
                self.phase = Phase::Ready;
                self.finish(end, detail);
                // 止めた後に待っているのは、止めてから送ったもの。失敗した後は、次に送るまで待つ（同じ理由で、続けて失敗しやすい）
                self.paused = !matches!(end, End::Done | End::Stopped) && !self.chat.notes.queue.is_empty();
                self.change_over();
                self.pump();
                self.show();
                self.try_save();
                self.tidy();
            }
        }
    }

    /// 前のやり取りを引き継げないので、エージェントの側では、新しい会話にする。
    fn start_over(&mut self) {
        let notes = &mut self.chat.notes;
        (notes.session, notes.from, notes.end, notes.usage) = (None, None, None, None);
        // 要点を渡してあったなら、また渡す
        if let Some(brief) = &mut notes.brief {
            brief.given = None;
        }
        // まだ何も話していなければ、引き継ぐものが無い
        if !self.chat.notes.title.is_empty() {
            self.push(Item::Note { note: Note::Fresh, name: String::new(), value: String::new() }, None);
        }
        self.ask(Asked::New, "session/new", json!({ "cwd": self.folder, "mcpServers": [] }));
    }

    /// 選ばせるものと、その今の値が届いた。
    fn offer(&mut self, given: &Value) {
        if given["configOptions"].is_array() {
            self.chat.notes.options = acp::choices(&given["configOptions"]);
            self.by_mode = false;
        } else if let Some(mode) = acp::mode(&given["modes"]) {
            self.chat.notes.options = vec![mode];
            self.by_mode = true;
        }
        self.show();
    }

    /// 選んであった値に合わせ終えたら、指示を受け始める。1 つ変えると、ほかの選択肢が変わることがあるので、
    /// エージェントが並べた順に、1 つずつ合わせる。
    fn settle(&mut self) {
        while let Some(choice) = self.chat.notes.options.iter().find(|one| self.wanted.contains_key(&one.id)).cloned() {
            let value = self.wanted.remove(&choice.id).unwrap_or_default();
            if value == choice.value {
                continue;
            }
            let Choice { ref id, ref name, .. } = choice;
            if choice.takes(&value) {
                return self.set(id, value.clone(), Asked::Match { id: id.clone(), name: name.clone(), value });
            }
            self.miss(name.clone(), &value);
        }
        for (id, value) in mem::take(&mut self.wanted) {
            self.miss(id, &value);
        }
        self.phase = Phase::Ready;
        self.pump();
        self.show();
        self.try_save();
    }

    /// 選んだ値にできなかった。黙って続けると、権限を絞ったつもりのエージェントが、絞らずに動く。
    fn miss(&mut self, name: String, value: &Value) {
        let value = value.as_str().map_or_else(|| value.to_string(), str::to_owned);
        self.push(Item::Note { note: Note::Unset, name, value }, None);
    }

    fn set(&mut self, id: &str, value: Value, asked: Asked) {
        let session = self.chat.notes.session.clone();
        if self.by_mode {
            return self.ask(asked, "session/set_mode", json!({ "sessionId": session, "modeId": value }));
        }
        let mut params = json!({ "sessionId": session, "configId": id, "value": value });
        if value.is_boolean() {
            params["type"] = "boolean".into();
        }
        self.ask(asked, "session/set_config_option", params);
    }

    // ---- 利用者がすること ----

    /// 往復を終える。始まっていなければ、何もしない。
    fn finish(&mut self, result: End, detail: String) {
        self.let_go();
        let Some(start) = self.chat.notes.turn.take() else { return };
        self.instead = None;
        // 終わった後も、裏で続いているものがある。サブエージェントの確認は、まだ答えを待っている
        let within = |kept: &Kept| kept.within.is_some();
        let stays = |ask: &(u32, Value)| result == End::Done && self.kept.get(&ask.0).is_some_and(within);
        let (stay, leave): (Vec<_>, Vec<_>) = mem::take(&mut self.asks).into_iter().partition(stays);
        self.asks = stay;
        for ask in leave {
            self.leave_unanswered(ask);
        }
        if result != End::Done {
            self.cancel_tools();
        }
        let said = |kept: &Kept| match &kept.item {
            Item::Agent { text } if kept.within.is_none() => Some(brief(text)),
            _ => None,
        };
        self.result = result.status();
        self.summary = if detail.is_empty() {
            self.kept.values().rev().find_map(said).unwrap_or_default()
        } else {
            brief(&detail)
        };
        // 開き直したときに終わったことにしたものは、いつ終わったか分からない
        let seconds = if result == End::Closed { 0 } else { now() - start };
        let spot = self.chat.notes.end.clone();
        let number = self.push(Item::End { result, seconds, detail, spot, work: None }, None);
        self.record_end(number);
        let going = self.kept.iter().filter(|(_, kept)| kept.is_going()).map(|(number, _)| *number).collect();
        let notes = &mut self.chat.notes;
        notes.going = going;
        (notes.ended, notes.seen, notes.updated) = (Some(result), false, now());
        self.changes += 1;
        self.unsaved = true;
    }

    /// 止める。まだ渡していない指示は、送らずに返す（添付は、書きかけの指示に戻す）。止めている途中にもう一度呼ぶと、エージェントのプロセスごと止める。
    pub fn stop(&mut self) -> Vec<String> {
        self.stop_waiting();
        self.refuse_secrets();
        let queue = mem::take(&mut self.chat.notes.queue).into_iter();
        let mut waiting = vec![];
        for (text, attachments) in self.take_back().into_iter().chain(queue.map(|one| (one.text, one.attachments))) {
            waiting.push(text);
            self.chat.notes.draft.attachments.extend(attachments);
        }
        waiting.retain(|text| !text.is_empty());
        self.held = None;
        match self.phase {
            // 往復が終わった後に、エージェントが自分で続けている作業も止まる
            Phase::Working | Phase::Ready => {
                self.cancel_subagents();
                self.cancel(self.chat.notes.session.as_deref());
                for ask in mem::take(&mut self.asks) {
                    self.leave_unanswered(ask);
                }
                self.cancel_tools();
                if self.phase == Phase::Working {
                    self.phase = Phase::Stopping;
                }
            }
            Phase::Starting | Phase::Stopping => self.close(),
            Phase::Idle => {}
        }
        // 裏で続いていたものが止まって、替えられるようになった
        self.change_over();
        self.show();
        self.try_save();
        waiting
    }

    /// 許可の確認か、質問に答える。許可なら選択肢の番号、質問なら欄ごとの値。質問に答えないなら null。
    pub fn answer(&mut self, number: u32, answer: &Value) -> Result<(), ChatError> {
        let at = self.asks.iter().position(|(one, _)| *one == number).ok_or(ChatError::NotAsking)?;
        let kept = self.kept.get_mut(&number).ok_or(ChatError::NotAsking)?;
        let result = match (&mut kept.item, answer) {
            (Item::Permission(ask), Value::String(id)) if ask.options.iter().any(|option| option.id == *id) => {
                ask.answer = Some(id.clone());
                json!({ "outcome": { "outcome": "selected", "optionId": id } })
            }
            (Item::Question(ask), Value::Null) => {
                ask.answer = Some(serde_json::Map::new());
                json!({ "action": "decline" })
            }
            (Item::Question(ask), Value::Object(content)) if ask.takes(content) => {
                ask.answer = Some(content.clone());
                json!({ "action": "accept", "content": content })
            }
            _ => return Err(ChatError::Answer),
        };
        kept.unsaved = true;
        let (_, id) = self.asks.remove(at);
        self.reply(&id, result);
        self.changes += 1;
        self.show_item(number);
        self.show();
        self.try_save();
        Ok(())
    }

    /// 選ばせるものの値を変える。エージェントが動いていなければ、次に始めるときに合わせる。
    pub fn choose(&mut self, id: &str, value: Value) -> Result<(), ChatError> {
        let choice = self.chat.notes.options.iter_mut().find(|choice| choice.id == id && choice.takes(&value));
        let choice = choice.ok_or(ChatError::Option)?;
        let before = mem::replace(&mut choice.value, value.clone());
        match self.phase {
            Phase::Idle => {}
            Phase::Starting => drop(self.wanted.insert(id.into(), value)),
            Phase::Ready | Phase::Working | Phase::Stopping => {
                self.set(id, value.clone(), Asked::Choose { id: id.into(), before, value });
            }
        }
        self.show();
        self.save().map_err(ChatError::Store)
    }
}
