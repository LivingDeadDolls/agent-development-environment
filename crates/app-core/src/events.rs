//! 出来事のときに、有効なプラグインのスクリプト（宣言の `[[events]]`）を動かす。何がどの出来事になるかは routes.rs。
//!
//! 動くのは、アプリが動いている間に起きたことだけで、1 つの出来事につき 1 回。失敗しても、途中でアプリを終えても、やり直さない。

use std::{
    cell::OnceCell,
    collections::BTreeMap,
    path::Path,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        mpsc::{Receiver, channel},
    },
    thread,
    time::Duration,
};

use kernel::TaskId;
use plugin::{Manifest, On};
use serde_json::{Value, json};
use terminal::{Front, Status, TerminalId, Watch};

use crate::{
    Core,
    control::BY,
    plugins::{Installed, misused},
};

/// 出来事の名前。1 つのスクリプトで、いくつもの出来事を受けられるように。
const EVENT: &str = "TASK_EVENT";
/// タスクだけの作業フォルダ。無いタスクと、タスクを消しても残すときには、渡さない。
const WORKTREE: &str = "TASK_WORKTREE";

/// 1 つのスクリプトを動かしておく時間。超えたら止める。
const LIMIT: Duration = Duration::from_secs(10 * 60);
/// 1 つのプラグインで、同時に動かす数。終わらないスクリプトが、たまり続けないように。
const MOST: usize = if cfg!(test) { 2 } else { 32 };

/// 出来事のスクリプトがしたことなら、そこまでに動いたもの（`<プラグイン>/<出来事>`）。同じものは、もう動かさない
/// （タスクを作ったときに別のタスクを作るものなどが、終わらなくなる）。
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct By(Vec<String>);

impl By {
    /// CLI が引数に足したものを、取り出す。
    pub fn take(args: &mut Value) -> Self {
        let by = args.as_object_mut().and_then(|args| args.remove("by"));
        Self(by.as_ref().and_then(Value::as_str).unwrap_or_default().split_whitespace().map(Into::into).collect())
    }

    /// 出来事のスクリプトがしたことではない。そうでなければ、画面を切り替えない: 出来事は、利用者が打っている途中にも
    /// 起きるので、続きが別のタブに入ってしまう。
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// スクリプトに渡す環境変数。スクリプトが呼んだ CLI が、これを引数に足す。
    pub fn env(&self) -> Option<(String, String)> {
        (!self.is_empty()).then(|| (BY.into(), self.text()))
    }

    /// `take` で読める形。
    pub fn text(&self) -> String {
        self.0.join(" ")
    }

    fn and(&self, one: String) -> Self {
        Self(self.0.iter().cloned().chain([one]).collect())
    }
}

#[derive(Default)]
pub(crate) struct Events {
    /// 中のプログラムの状態のうち、もう出来事にしたもの
    watch: Mutex<Watch>,
    /// 会話のもの。端末ホストにつながっているかに関わらず、いつも見られるので、分けて覚える
    chats: Mutex<Watch>,
    /// 出来事のスクリプトが作ったタブ
    // shortcut: アプリを開き直すと忘れるので、その後に終わった作業では、もう 1 回だけ動く。困ったら、並びと一緒に保存する
    made: Mutex<BTreeMap<TerminalId, By>>,
    /// 動いているスクリプトの数（プラグインごと）
    running: Arc<Mutex<BTreeMap<String, usize>>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Events {
    /// 出来事のスクリプトが、タブを作った。
    pub fn made(&self, tab: TerminalId, by: &By) {
        if !by.is_empty() {
            lock(&self.made).insert(tab, by.clone());
        }
    }

    pub fn maker(&self, tab: TerminalId) -> By {
        lock(&self.made).get(&tab).cloned().unwrap_or_default()
    }
}

impl Core {
    /// 中のプログラムの状態のうち、変わって落ち着いたものを配る。1 秒ごとに呼ぶ。知らせと違い、利用者が見ているタブのことも配る。
    pub(crate) fn settle(&self, fronts: &[(TerminalId, Front)]) {
        self.settle_in(&self.events.watch, fronts);
    }

    /// 会話の状態で、`settle` と同じことをする。
    pub(crate) fn settle_chats(&self, fronts: &[(TerminalId, Front)]) {
        self.settle_in(&self.events.chats, fronts);
    }

    fn settle_in(&self, watch: &Mutex<Watch>, fronts: &[(TerminalId, Front)]) {
        let one = |(id, front): &(TerminalId, Front)| {
            // `status` だけを見ると、見ているタブの結果は、気づく前に消えている
            let status = front.result.or(front.status).filter(|status| *status != Status::Working)?;
            Some((*id, (status, front.message.clone(), front.changes)))
        };
        let now: BTreeMap<_, _> = fronts.iter().filter_map(one).collect();
        let settled = lock(watch).step(now.clone(), &[]).new;
        settled.into_iter().for_each(|tab| self.route_status(tab, now[&tab].0));
    }

    /// `on` のスクリプトを、全部のプラグインで動かし始める。待たない。返すものは、1 つ失敗するたびに届き、全部が終わると切れる。
    /// `worktree` は、タスクだけの作業フォルダがあれば、それを伝えるか。
    pub(crate) fn run_hooks(
        &self,
        on: On,
        task: TaskId,
        tab: Option<TerminalId>,
        by: &By,
        worktree: bool,
    ) -> Receiver<()> {
        let (running, ended) = channel();
        let folders = |tasks: &task::Tasks| Some((tasks.folder(task).ok()?, tasks.project_folder(task).ok()?));
        // もう無いタスクのことは、伝えない
        let Some((folder, project)) = self.tasks().ok().and_then(folders) else { return ended };
        let event = json!(on).as_str().unwrap_or_default().to_owned();
        let failed = |plugin: &str, why: &str| {
            log::error!("the event {event} failed in the plugin {plugin}: {why}");
            let _ = running.send(());
        };
        let config = self.load_config().config;
        // 値を出すコマンドを動かすことがあるので、使うものがあるときだけ。タブの状態は、1 秒ごとに見る所から来るので、待たせない
        let own = OnceCell::new();
        // 初めからあった worktree には、作ったときの準備（.env を写すなど）をしない
        let new = OnceCell::new();
        let housed = || {
            let made = *new.get_or_init(|| self.made_worktree(task).ok().flatten());
            worktree && made.is_some_and(|made| made || on != On::TaskAdded)
        };
        let one = |plugin: &str| format!("{plugin}/{event}");
        let able = |plugin: &Installed| config.plugins.enabled.contains(&plugin.id) && !by.0.contains(&one(&plugin.id));
        for Installed { id, folder: home, manifest, .. } in self.installed().into_iter().filter(able) {
            let Ok(Manifest { events, settings, .. }) = manifest else { continue };
            for hook in events.into_iter().filter(|hook| hook.on == on) {
                // 黙って既定の値で動かさない
                if let Some((key, _)) = settings.iter().find_map(|s| misused(&config, Some(&project), &id, s)) {
                    failed(&id, &format!("the value of {key} cannot be used"));
                    continue;
                }
                if !Path::new(&folder).is_dir() {
                    failed(&id, "the folder of the task is missing");
                    continue;
                }
                let Ok(own) = own.get_or_init(|| self.project_env(&config, &project, tab.is_none())) else {
                    failed(&id, "an environment variable of the project could not be read");
                    continue;
                };
                let count = self.events.running.clone();
                if *lock(&count).entry(id.clone()).and_modify(|n| *n += 1).or_insert(1) > MOST {
                    *lock(&count).entry(id.clone()).or_default() -= 1;
                    failed(&id, &format!("{MOST} of its scripts are still running"));
                    continue;
                }
                let mut env = self.control.env(Some(task), tab);
                env.extend(own.clone());
                env.extend(self.given(&config, Some(&project), &id, &settings));
                env.extend(by.and(one(&id)).env());
                env.insert(EVENT.into(), event.clone());
                env.extend((folder != project && housed()).then(|| (WORKTREE.into(), folder.clone())));
                let (script, folder, event, id) = (home.join(hook.run), folder.clone(), event.clone(), id.clone());
                let running = running.clone();
                thread::spawn(move || {
                    if let Err(why) = adapter_plugin_folder::run_within(LIMIT, &script, Path::new(&folder), &env) {
                        log::error!("the event {event} failed in the plugin {id}: {why}");
                        let _ = running.send(());
                    }
                    *lock(&count).entry(id).or_default() -= 1;
                    drop(running);
                });
            }
        }
        ended
    }
}

#[cfg(test)]
mod tests;
