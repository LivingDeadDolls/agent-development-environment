//! 会話のペインと、相手のエージェント。エージェントを動かすのは、プラグインの宣言の `agent_run`。

use std::path::Path;

use chat::{Chat, ChatId, Chats, Detail, Due, Listener, ListenerId, Numbered, QueueChange, Start};
use kernel::{Arg, Message, TaskId};
use layout::{Layout, Pane};
use serde::Deserialize;
use serde_json::{Value, json};
use terminal::{Front, Status, TerminalId};

use crate::{
    Change, Core,
    commands::{self, broken},
    errors::{chat_error, store_error, task_error},
    panes::CHAT,
    phrases,
    plugins::Installed,
};

/// 画面が 1 回に読む、古いやり取りの数。
const PAGE: u32 = 100;
/// 会話の中を探したときに返す、やり取りの数の上限。
const FOUND: usize = 1000;

/// 会話のペインの `data`。`chat` が無ければ、`agent`（無ければ、最後に使ったもの）との新しい会話。
#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Shown {
    chat: Option<ChatId>,
    agent: Option<String>,
}

/// ペインに出ている会話。
pub(crate) fn chat_in(pane: &Pane) -> Option<ChatId> {
    pane.data["chat"].as_i64().filter(|_| pane.kind == CHAT).map(ChatId)
}

fn front(chat::Front { title, status, message, changes, result }: chat::Front) -> Front {
    let known = |status| match status {
        chat::Status::Working => Status::Working,
        chat::Status::Blocked => Status::Blocked,
        chat::Status::Done => Status::Done,
        chat::Status::Error => Status::Error,
    };
    let (status, result) = (status.map(known), result.map(known));
    let busy = matches!(status, Some(Status::Working | Status::Blocked));
    Front { busy, title, status, message, changes, result, ..Front::default() }
}

impl Core {
    /// 会話の相手にできる、有効なプラグイン。有効にした順。
    fn agents(&self) -> Vec<String> {
        let talks = |id: &String| self.enabled(id).is_some_and(|(_, manifest)| manifest.agent_run.is_some());
        self.load_config().config.plugins.enabled.into_iter().filter(talks).collect()
    }

    pub(crate) fn pick_agent(&self, name: Option<String>) -> Result<String, Message> {
        let agents = self.agents();
        if let Some(name) = name {
            let unknown = || phrases::error_chat_agent(Arg::Text(name.clone()));
            return agents.contains(&name).then(|| name.clone()).ok_or_else(unknown);
        }
        let mut all = self.chats()?.list().map_err(store_error)?;
        all.sort_by_key(|chat| std::cmp::Reverse(chat.notes.updated));
        let last = all.into_iter().filter(|chat| chat.notes.updated > 0).map(|chat| chat.agent);
        last.chain(agents.clone()).find(|agent| agents.contains(agent)).ok_or_else(phrases::error_chat_no_agent)
    }

    /// 会話のペインの中身を決める。どのペインにも、必ず会話がある。
    pub(crate) fn chat_content(&self, task: TaskId, data: Value) -> Result<Value, Message> {
        let unknown = || phrases::error_chat_unknown(Arg::Text(data.to_string()));
        let shown = if data.is_null() { Ok(Shown::default()) } else { serde_json::from_value(data.clone()) };
        let Shown { chat, agent } = shown.map_err(|_| unknown())?;
        let chats = self.chats()?;
        let (chat, agent) = match chat {
            Some(chat) => {
                let found = chats.find(chat).map_err(|e| chat_error(e, chat))?;
                if found.task != task {
                    return Err(unknown());
                }
                (chat, found.agent)
            }
            None => {
                let agent = self.pick_agent(agent)?;
                (chats.add(task, &agent).map_err(store_error)?, agent)
            }
        };
        Ok(json!({ "chat": chat, "agent": agent }))
    }

    /// 会話が出ているペイン。いくつもあれば、初めのもの。
    pub(crate) fn chat_tab(&self, chat: &Chat) -> Option<TerminalId> {
        let layout = self.layout(chat.task).ok()?;
        let pane = layout.panes().into_iter().find(|pane| chat_in(pane) == Some(chat.id))?.id;
        Some(TerminalId { task: chat.task, number: pane })
    }

    /// ペインから外れた会話の、エージェントを止める。何も話していなければ、会話も消す（書きかけの指示があれば、残す）。
    pub(crate) fn release_chat(&self, task: TaskId, chat: ChatId, left: &Layout) {
        if left.panes().into_iter().any(|pane| chat_in(pane) == Some(chat)) {
            return;
        }
        let Ok(chats) = self.chats() else { return };
        let released = match chats.find(chat) {
            Ok(Chat { task: of, notes, .. }) if of == task && notes.updated == 0 && !notes.has_unsent() => {
                chats.remove(chat)
            }
            Ok(_) => chats.close(chat),
            Err(e) => Err(e),
        };
        if let Err(e) = released {
            log::error!("could not release a chat: {e:?}");
        }
    }

    /// 書きかけの指示を、代わりに出す新しい会話に持っていく。できなければ、元の会話に残る。
    pub(crate) fn move_draft(&self, from: ChatId, to: ChatId) {
        if let Err(e) = self.chats().map(|chats| chats.move_draft(from, to)) {
            log::error!("could not move a draft: {e:?}");
        }
    }

    /// ペインの中の会話が、作業の途中か。
    pub(crate) fn chats_busy(&self, task: TaskId, panes: &[u32]) -> bool {
        let (Ok(layout), Ok(chats)) = (self.layout(task), self.chats()) else { return false };
        let inside = layout.panes().into_iter().filter(|pane| panes.contains(&pane.id)).filter_map(chat_in);
        inside.into_iter().any(|chat| chats.is_busy(chat))
    }

    /// 会話のペインのものを、その会話の状態にする。`seen` は、利用者が見ているペイン。
    pub(crate) fn fill_chat_fronts(&self, task: TaskId, panes: &[u32], seen: &[u32], fronts: &mut [Front]) {
        let (Ok(layout), Ok(chats)) = (self.layout(task), self.chats()) else { return };
        for pane in layout.panes() {
            let at = panes.iter().position(|id| *id == pane.id);
            if let (Some(chat), Some(at)) = (chat_in(pane), at) {
                fronts[at] = front(chats.front(chat, seen.contains(&pane.id)));
            }
        }
    }

    /// 状態を知らせているか、結果の出た会話の、相手と、出ているペインと、その状態。
    pub(crate) fn shown_chats(&self) -> Result<Vec<(String, TerminalId, Front)>, Message> {
        let all = self.chats()?.fronts().map_err(store_error)?.into_iter();
        Ok(all
            .filter_map(|(chat, now)| Some((self.chat_tab(&chat)?, chat.agent, front(now))))
            .map(|(tab, agent, now)| (agent, tab, now))
            .collect())
    }

    /// `shown_chats` の、相手を除いたもの。
    pub(crate) fn chat_fronts(&self) -> Result<Vec<(TerminalId, Front)>, Message> {
        Ok(self.shown_chats()?.into_iter().map(|(_, tab, now)| (tab, now)).collect())
    }

    pub(crate) fn find_chat(&self, chat: ChatId) -> Result<Chat, Message> {
        self.chats()?.find(chat).map_err(|e| chat_error(e, chat))
    }

    /// 相手のプラグインのスクリプトを動かすのに要るもの。`script` は、宣言からそのファイルを選ぶ。
    fn agent_script(
        &self,
        chat: &Chat,
        script: impl FnOnce(plugin::Manifest) -> Option<String>,
    ) -> Result<Start, Message> {
        let agent = || Arg::Text(chat.agent.clone());
        let config = self.config_now()?;
        let Some(Installed { folder: plugin, manifest, .. }) = self.plugin(&chat.agent) else {
            return Err(phrases::error_chat_agent(agent()));
        };
        if !config.plugins.enabled.contains(&chat.agent) {
            return Err(phrases::error_plugin_off(agent()));
        }
        let manifest = manifest.map_err(|problem| broken(&chat.agent, problem))?;
        let folder = self.tasks()?.folder(chat.task).map_err(task_error)?;
        if !Path::new(&folder).is_dir() {
            return Err(phrases::error_project_folder_missing(Arg::Text(folder)));
        }
        // ターミナルの中と同じように、プラグインのスキルなどを使えるようにする
        let mut env = self.plugin_env(&config);
        env.extend(self.script_env(
            &config,
            &manifest.id,
            &manifest.settings,
            Some(chat.task),
            self.chat_tab(chat),
            None,
        )?);
        let project = self.tasks()?.project_folder(chat.task).map_err(task_error)?;
        env.extend(self.project_env(&config, &project, true)?);
        let program = script(manifest).ok_or_else(|| phrases::error_chat_agent(agent()))?;
        Ok(Start { program: plugin.join(program), folder, env, suggests: config.chat.suggest })
    }

    /// エージェントが動いていなければ、動かす。
    pub fn wake_chat(&self, chat: ChatId) -> Result<(), Message> {
        let chats = self.chats()?;
        if chats.is_running(chat).map_err(|e| chat_error(e, chat))? {
            return Ok(());
        }
        let start = self.agent_script(&self.find_chat(chat)?, |manifest| manifest.agent_run)?;
        // 前に渡した値のうち、まだあるもの
        chats.hide(&self.secrets.values());
        chats.start(chat, start).map_err(|e| chat_error(e, chat))
    }

    /// エージェントに足りないものを入れてから、動かす。入れ終わるまで待つ。
    pub(crate) fn set_up_chat(&self, chat: ChatId) -> Result<(), Message> {
        let found = self.find_chat(chat)?;
        let Start { program, folder, env, .. } = self.agent_script(&found, |manifest| manifest.agent_setup)?;
        adapter_plugin_folder::run(&program, &[], Path::new(&folder), &env).map_err(|problem| {
            log::error!("the setup of the agent {} failed", found.agent);
            phrases::error_plugin_failed(Arg::Text(found.agent), Arg::Text(problem))
        })?;
        self.wake_chat(chat)
    }

    /// 利用者が、待っている指示を直している間、送らずに待つ。None なら、直すのをやめた。
    pub fn hold_waiting(&self, chat: ChatId, id: Option<u64>) -> Result<(), Message> {
        self.chats()?.change_queue(chat, QueueChange::Hold { id }).map_err(|e| chat_error(e, chat))
    }

    /// 画面を付ける。`listener` の中で待ったり、`Core` を呼んだりしない。`within` は、見るサブエージェントの番号。
    pub fn listen_chat(&self, chat: ChatId, within: Option<u32>, listener: Listener) -> Result<ListenerId, Message> {
        self.chats()?.listen(chat, within, listener).map_err(|e| chat_error(e, chat))
    }

    pub fn leave_chat(&self, chat: ChatId, listener: ListenerId) {
        if let Ok(chats) = self.chats() {
            chats.leave(chat, listener);
        }
    }

    pub fn leave_all_chats(&self) {
        if let Ok(chats) = self.chats() {
            chats.leave_all();
        }
    }

    /// `before` より前のやり取りを、新しいほうから 1 画面分。番号の順。`within` は、見るサブエージェントの番号。
    pub fn chat_items(&self, chat: ChatId, within: Option<u32>, before: u32) -> Result<Vec<Numbered>, Message> {
        self.chats()?.items(chat, within, before, PAGE).map_err(|e| chat_error(e, chat))
    }

    /// `text` が入っているかもしれないやり取り。番号の順で、多すぎれば、新しいほうだけ。
    pub fn search_chat(&self, chat: ChatId, text: &str) -> Result<Vec<Numbered>, Message> {
        self.chats()?.search(chat, text, FOUND).map_err(|e| chat_error(e, chat))
    }

    /// 道具の呼び出しの中身。
    pub fn chat_detail(&self, chat: ChatId, number: u32) -> Result<Option<Detail>, Message> {
        self.chats()?.detail(chat, number).map_err(|e| chat_error(e, chat))
    }

    /// 届いたものを保存して、エージェントを止める。アプリを終えるときに呼ぶ。
    pub fn quit_chats(&self) {
        if let Ok(chats) = self.chats() {
            chats.quit();
        }
    }

    /// 届いたものを保存する。1 秒ごとに呼ぶ。
    pub fn save_chats(&self) -> Result<(), Message> {
        self.secrets.sweep();
        self.run_due_chats();
        // 保存先を開けていないことは、一覧が知らせている
        self.chats().map_or(Ok(()), |chats| chats.save().map_err(store_error))
    }

    /// 要点に付ける説明。
    pub(crate) fn brief_intro(&self, chat: ChatId) -> String {
        self.text(&phrases::chat_brief(Arg::Number(chat.0)))
    }

    /// 利用者が触らなくても進めるもの（相手を替えた後、枠が戻った後など）を進める。タブに出ていない会話は、動かさない。
    pub(crate) fn run_due_chats(&self) {
        for (chat, due) in self.chats().map(Chats::due).unwrap_or_default() {
            let Some(tab) = self.find_chat(chat).ok().and_then(|chat| self.chat_tab(&chat)) else { continue };
            if let Err(e) = self.run_due_chat(chat, tab, due) {
                log::warn!("could not go on with chat {}: {}", chat.0, e.key);
            }
        }
    }

    fn run_due_chat(&self, chat: ChatId, tab: TerminalId, due: Due) -> Result<(), Message> {
        let settings = self.load_config().config.chat;
        let failed = |e| chat_error(e, chat);
        match due {
            Due::Start => {
                self.mark_agent(tab, chat)?;
                self.wake_chat(chat)
            }
            Due::RanOut if settings.continue_after_limit => self.chats()?.wait_for_quota(chat, true).map_err(failed),
            Due::Interrupted if !settings.continue_after_restart => Ok(()),
            Due::GoOn | Due::Interrupted => {
                self.wake_chat(chat)?;
                self.chats()?.go_on(chat, &self.text(&phrases::chat_continue_prompt())).map_err(failed)
            }
            Due::RanOut => Ok(()),
        }
    }

    /// タブに出ている印を、今の相手のものにする。
    pub(crate) fn mark_agent(&self, tab: TerminalId, chat: ChatId) -> Result<(), Message> {
        self.set_pane_data(tab.task, tab.number, json!({ "chat": chat }))?;
        self.tell(Change::Layout { task: tab.task });
        Ok(())
    }

    /// 契約の枠を使い切った会話を、枠が戻ったら続けるか、続けないか。
    pub fn wait_for_quota(&self, chat: ChatId, on: bool) -> Result<(), Message> {
        self.chats()?.wait_for_quota(chat, on).map_err(|e| chat_error(e, chat))
    }

    /// タスクの、話したことがあるか、書きかけの指示がある会話の数。
    pub(crate) fn chats_of(&self, task: TaskId) -> Result<usize, Message> {
        let chats = self.chats()?.list().map_err(store_error)?;
        let kept = |chat: &&Chat| chat.task == task && (chat.notes.updated > 0 || chat.notes.has_unsent());
        Ok(chats.iter().filter(kept).count())
    }

    /// アプリを終えると止まる、作業の途中の会話の数。
    pub fn working_chats(&self) -> usize {
        let working = |chats: &Chats| Some(chats.list().ok()?.iter().filter(|chat| chats.is_busy(chat.id)).count());
        self.chats().ok().and_then(working).unwrap_or_default()
    }

    /// タブの名前か、会話の番号の指す会話。
    pub(crate) fn chat_named(&self, name: &str) -> Result<Chat, Message> {
        let unknown = || phrases::error_chat_unknown(Arg::Text(name.into()));
        if let Ok(number) = name.parse() {
            return self.find_chat(ChatId(number));
        }
        let tab = self.tab(name)?;
        let layout = self.layout(tab.task)?;
        let shown = layout.panes().into_iter().find(|pane| pane.id == tab.number).and_then(chat_in);
        self.find_chat(shown.ok_or_else(unknown)?)
    }

    pub(crate) fn chat_tab_name(&self, chat: &Chat) -> Option<String> {
        self.chat_tab(chat).map(commands::name)
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    /// 決まった返事をするエージェント。頼まれたことの番号だけを読む。
    const AGENT: &str = r##"#!/bin/sh
[ -e "$TASK_PLUGIN_DATA/ready" ] || { echo '部品が要ります' >&2; exit 3; }
echo '{"method":"_options","params":{"mode":"'"$PLUGIN_MODE"'"}}'
option() { printf '{"id":"mode","name":"Mode","type":"select","currentValue":"%s","options":[{"value":"ask","name":"Ask"},{"value":"plan","name":"Plan"}]}' "$1"; }
say() { echo '{"method":"session/update","params":{"sessionId":"s","update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"'"$1"'"}}}}'; }
while IFS= read -r line; do
  id=$(printf %s "$line" | sed -n 's/.*"id":\([0-9]*\).*/\1/p')
  case $line in
    *'"initialize"'*) echo '{"id":'$id',"result":{"protocolVersion":1,"agentCapabilities":{"sessionCapabilities":{"fork":{},"resume":{}}},"_meta":{"steering":{"supported":true}}}}' ;;
    *'"session/new"'* | *'"session/fork"'* | *'"session/resume"'*)
      echo '{"id":'$id',"result":{"sessionId":"s","configOptions":['"$(option ask)"']}}'
      echo '{"method":"session/update","params":{"sessionId":"s","update":{"sessionUpdate":"available_commands_update","availableCommands":[{"name":"compact"}]}}}' ;;
    *'"_session/steering"'*) echo '{"id":'$id',"result":{"outcome":"injected"}}' ;;
    *'"session/set_config_option"'*) echo '{"id":'$id',"result":{"configOptions":['"$(option plan)"']}}' ;;
    *'"text":"ask"'*)
      prompt=$id
      echo '{"id":"q","method":"session/request_permission","params":{"sessionId":"s","toolCall":{"toolCallId":"t","title":"rm x","rawInput":{"command":"rm x"}},"options":[{"optionId":"y","name":"Allow once","kind":"allow_once"}]}}' ;;
    *'"text":"write"'*) echo agent >> a.txt; echo agent > b.txt; say '書きました'; echo '{"id":'$id',"result":{"stopReason":"end_turn"}}' ;;
    *'"optionId":"y"'*) say '消しました'; echo '{"id":'$prompt',"result":{"stopReason":"end_turn"}}' ;;
    *'"session/prompt"'*)
      say "$PLUGIN_MODE $TASK_ID $TASK_TAB $EXTRA $(basename "$(pwd -P)")"
      echo '{"id":'$id',"result":{"stopReason":"end_turn"}}' ;;
  esac
done
"##;

    struct Room {
        data: tempfile::TempDir,
        core: Core,
        task: i64,
    }

    impl Room {
        fn new() -> Self {
            let data = tempfile::tempdir().unwrap();
            let core = Core::open(data.path(), "/no/such/program".into(), "".into());
            let work = data.path().join("work");
            std::fs::create_dir(&work).unwrap();
            let project = core.add_project(work.to_str().unwrap()).unwrap();
            let task = core.add_task(project.id, "a", None).unwrap().task.id.0;
            Self { data, core, task }
        }

        fn plugin(&self, id: &str, more: &str) {
            let folder = self.data.path().join("plugins").join(id);
            std::fs::create_dir_all(&folder).unwrap();
            let manifest = format!(
                "id = '{id}'\n{more}\nenv = {{ EXTRA = 'extra' }}\n[[settings]]\nkey = 'mode'\ntitle = 'M'\ndefault = 'plan'\n"
            );
            std::fs::write(folder.join("plugin.toml"), manifest).unwrap();
            for (name, body) in [("agent.sh", AGENT), ("setup.sh", "#!/bin/sh\n: > \"$TASK_PLUGIN_DATA/ready\"\n")] {
                std::fs::write(folder.join(name), body).unwrap();
                std::fs::set_permissions(folder.join(name), PermissionsExt::from_mode(0o755)).unwrap();
            }
            self.run("plugin.enable", json!({ "plugin": id })).unwrap();
        }

        fn run(&self, id: &str, args: Value) -> Result<Value, Message> {
            self.core.run(id, args)
        }

        fn key(&self, id: &str, args: Value) -> String {
            self.run(id, args).unwrap_err().key
        }

        fn problem(&self, chat: &Value) -> Option<(chat::ProblemKind, String)> {
            let id = ChatId(chat.as_i64().unwrap());
            self.core.chats().unwrap().wait(id, std::time::Duration::from_secs(20)).unwrap();
            let view = self.core.chats().unwrap().view(id).unwrap();
            view.problem.map(|problem| (problem.kind, problem.detail))
        }
    }

    const AGENTS: &str = "agent_run = './agent.sh'\nagent_setup = './setup.sh'";

    #[test]
    fn a_chat_is_a_tab_that_talks_to_the_agent_of_a_plugin() {
        let room = Room::new();
        let Room { task, .. } = room;
        assert_eq!(room.key("chat.open", json!({ "task": task })), "error-chat-no-agent");
        room.plugin("plain", "");
        room.plugin("x", AGENTS);
        assert_eq!(room.key("chat.open", json!({ "task": task, "agent": "plain" })), "error-chat-agent");
        // 足りないものは、頼まれてから入れる。待っていた指示は、その後に届く
        let chat = room.run("chat.open", json!({ "task": task, "text": "hi" })).unwrap();
        let name = chat.to_string();
        assert_eq!(room.problem(&chat), Some((chat::ProblemKind::Setup, "部品が要ります".into())));
        room.run("chat.setup", json!({ "chat": name })).unwrap();
        assert_eq!(room.run("chat.wait", json!({ "chat": name, "seconds": 30 })).unwrap(), "done");
        let tabs = room.run("tab.list", Value::Null).unwrap();
        let tab = tabs.as_array().unwrap().iter().find(|tab| tab["kind"] == "chat").unwrap();
        assert_eq!((&tab["data"], &tab["status"]), (&json!({ "chat": chat, "agent": "x" }), &json!("done")));
        let active: Vec<_> =
            room.core.active().unwrap().into_iter().map(|one| (one.task, one.agent, one.title, one.status)).collect();
        assert_eq!(active, [(TaskId(task), Some("x".into()), Some("hi".into()), Some(Status::Done))]);
        let said = format!("plan {task} {} extra work", tab["tab"].as_str().unwrap());
        assert_eq!(room.run("chat.read", json!({ "chat": tab["tab"] })).unwrap(), said);
        assert_eq!(room.run("chat.read", json!({ "chat": name, "turns": 5 })).unwrap(), format!("> hi\n\n{said}"));
        let listed = json!([{ "chat": chat, "task": task, "tab": tab["tab"], "agent": "x", "status": "done", "title": "hi", "draft": false }]);
        let mut list = room.run("chat.list", json!({ "task": task })).unwrap();
        list[0].as_object_mut().unwrap().remove("updated");
        assert_eq!(list, listed);
        let options = json!([{ "option": "mode", "value": "plan", "choices": "ask, plan", "name": "Mode" }]);
        assert_eq!(room.run("chat.options", json!({ "chat": name })).unwrap(), options);
        let set = |option: &str, value: &str| json!({ "chat": name, "option": option, "value": value });
        assert_eq!(room.key("chat.set", set("mode", "all")), "error-config-choice");
        assert_eq!(room.key("chat.set", set("typo", "ask")), "error-chat-option");
        room.run("chat.set", set("mode", "ask")).unwrap();

        // 許可の確認。答えるまで、閉じる前に確かめる。片付けたタスクで話すと、一覧に戻る
        let archived = || room.core.board().unwrap().tasks[0].archived.is_some();
        room.run("task.archive", json!({ "task": task })).unwrap();
        assert!(archived());
        room.run("chat.send", json!({ "chat": name, "text": "ask" })).unwrap();
        room.core.tidy(&[], false, &[], 0).unwrap();
        assert!(!archived());
        assert_eq!(room.run("chat.wait", json!({ "chat": name, "seconds": 30 })).unwrap(), "blocked");
        let read = room.run("chat.read", json!({ "chat": name })).unwrap();
        let read = read.as_str().unwrap();
        assert!(read.contains("rm x") && read.contains("{\"command\":\"rm x\"}\n- y: Allow once"), "{read}");
        assert_eq!(room.key("tab.close", json!({ "tab": tab["tab"] })), "error-busy");
        assert_eq!(room.core.working_chats(), 1);
        room.run("chat.answer", json!({ "chat": name, "answer": "Allow once" })).unwrap();
        assert_eq!(room.run("chat.wait", json!({ "chat": name, "seconds": 30 })).unwrap(), "done");
        assert_eq!(room.run("chat.read", json!({ "chat": name })).unwrap(), "消しました");
        assert_eq!(room.key("chat.answer", json!({ "chat": name, "answer": "y" })), "error-chat-not-asking");

        // 閉じても会話は残り、開き直せる
        room.run("tab.close", json!({ "tab": tab["tab"] })).unwrap();
        let running = |chat: &Value| room.core.chats().unwrap().is_running(ChatId(chat.as_i64().unwrap()));
        assert_eq!(running(&chat), Ok(false));
        assert_eq!(room.run("chat.list", Value::Null).unwrap()[0]["tab"], Value::Null);
        let again = json!({ "task": task, "kind": "chat", "data": { "chat": chat } });
        let tab = room.run("tab.open", again).unwrap();
        assert_eq!(room.run("chat.read", json!({ "chat": tab })).unwrap(), "消しました");
        room.run("tab.close", json!({ "tab": tab })).unwrap();
        // 閉じた会話に送ると、タブに出してから動く
        room.run("chat.send", json!({ "chat": name, "text": "b" })).unwrap();
        assert!(room.run("chat.list", Value::Null).unwrap()[0]["tab"].is_string());
        assert_eq!(room.run("chat.wait", json!({ "chat": name, "seconds": 30 })).unwrap(), "done");
        assert_eq!(room.key("task.remove", json!({ "task": task })), "error-task-chats");
        room.run("task.remove", json!({ "task": task, "force": true })).unwrap();
        assert_eq!(room.key("chat.read", json!({ "chat": name })), "error-chat-unknown");
    }

    #[test]
    fn a_chat_is_steered_forked_cleared_and_removed_from_outside() {
        let room = Room::new();
        let task = room.task;
        room.plugin("x", AGENTS);
        room.run("chat.open", json!({ "task": task, "text": "one" })).unwrap();
        let chat = room.run("chat.list", Value::Null).unwrap()[0]["chat"].clone();
        let name = chat.to_string();
        room.problem(&chat);
        room.run("chat.setup", json!({ "chat": name })).unwrap();
        let wait = |name: &str| room.run("chat.wait", json!({ "chat": name, "seconds": 30 })).unwrap();
        assert_eq!(wait(&name), "done");

        // 許可を待っている間に、待たせた指示を変える
        room.run("chat.send", json!({ "chat": name, "text": "ask" })).unwrap();
        assert_eq!(wait(&name), "blocked");
        for text in ["a", "b"] {
            room.run("chat.send", json!({ "chat": name, "text": text })).unwrap();
        }
        let queue = || room.run("chat.queue", json!({ "chat": name })).unwrap();
        let [a, b] = [0, 1].map(|i| queue()[i]["waiting"].clone());
        assert_eq!(room.key("chat.requeue", json!({ "chat": name, "waiting": a })), "error-command-arguments");
        room.run("chat.requeue", json!({ "chat": name, "waiting": b, "text": "B", "place": 1 })).unwrap();
        assert_eq!(queue(), json!([{ "waiting": b, "text": "B" }, { "waiting": a, "text": "a" }]));
        room.run("chat.unqueue", json!({ "chat": name, "waiting": a })).unwrap();
        assert_eq!(room.key("chat.unqueue", json!({ "chat": name, "waiting": a })), "error-chat-not-waiting");
        for (id, more) in [("chat.clear", json!({})), ("chat.restart", json!({})), ("chat.continue", json!({}))] {
            let mut args = json!({ "chat": name });
            args.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            assert_eq!(room.key(id, args), "error-chat-busy", "{id}");
        }
        assert_eq!(room.key("chat.remove", json!({ "chat": name })), "error-busy");
        // 途中で渡したものは、待たずに、やり取りに並ぶ
        room.run("chat.send", json!({ "chat": name, "text": "now", "now": true })).unwrap();
        room.run("chat.answer", json!({ "chat": name, "answer": "y" })).unwrap();
        assert_eq!(wait(&name), "done");
        assert_eq!(queue(), json!([]));
        let read = room.run("chat.read", json!({ "chat": name, "turns": 2 })).unwrap();
        let read = read.as_str().unwrap();
        assert!(read.starts_with("> ask") && read.contains("> now") && read.contains("> B"), "{read}");
        let turns = room.run("chat.turns", json!({ "chat": name })).unwrap();
        let brief = |one: &Value| (one["text"].clone(), one["result"].clone());
        let turned: Vec<_> = turns.as_array().unwrap().iter().map(brief).collect();
        assert_eq!(turned, ["one", "ask", "B"].map(|text| (json!(text), json!("done"))));

        // 分岐は、別のタブになる。元の会話は変わらない
        assert_eq!(room.key("chat.fork", json!({ "chat": name, "at": turns[0]["number"] })), "error-chat-unable");
        let fork = room.run("chat.fork", json!({ "chat": name })).unwrap();
        let list = room.run("chat.list", Value::Null).unwrap();
        assert_eq!((list[1]["chat"].clone(), list[1]["title"].clone()), (fork.clone(), json!("one")));
        assert!(list[0]["tab"].is_string() && list[1]["tab"].is_string() && list[0]["tab"] != list[1]["tab"]);
        let forked = fork.to_string();
        room.run("chat.continue", json!({ "chat": forked })).unwrap();
        assert_eq!(wait(&forked), "done");
        let turns = |name: &str| room.run("chat.turns", json!({ "chat": name })).unwrap().as_array().unwrap().len();
        assert_eq!((turns(&forked), turns(&name)), (4, 3));

        // 記憶だけを消しても、やり取りは残る。消した会話は、タブごと無くなる
        room.run("chat.clear", json!({ "chat": name })).unwrap();
        assert_eq!(turns(&name), 3);
        room.run("chat.compact", json!({ "chat": name })).unwrap();
        assert_eq!(wait(&name), "done");
        room.run("chat.restart", json!({ "chat": name })).unwrap();
        room.run("chat.remove", json!({ "chat": name })).unwrap();
        let left = room.run("chat.list", Value::Null).unwrap();
        assert_eq!((left.as_array().unwrap().len(), &left[0]["chat"]), (1, &fork));
        let tabs = room.run("tab.list", Value::Null).unwrap();
        assert_eq!(tabs.as_array().unwrap().iter().filter(|tab| tab["kind"] == "chat").count(), 1);
        // 閉じた会話は、前に出すと、タブで開き直す
        room.run("tab.close", json!({ "tab": left[0]["tab"] })).unwrap();
        room.run("chat.show", json!({ "chat": forked })).unwrap();
        let shown = room.run("chat.list", Value::Null).unwrap()[0]["tab"].clone();
        let tabs = room.run("tab.list", Value::Null).unwrap();
        assert!(tabs.as_array().unwrap().iter().any(|tab| tab["tab"] == shown && tab["front"] == true));
    }

    #[test]
    fn a_chat_and_the_files_it_changed_go_back_and_forth_from_outside() {
        let room = Room::new();
        let work = room.data.path().join("work");
        let git = |args: &[&str]| {
            let out = std::process::Command::new("git").arg("-C").arg(&work).args(args).output().unwrap();
            assert!(out.status.success(), "{out:?}");
            String::from_utf8(out.stdout).unwrap()
        };
        let read = |name: &str| std::fs::read_to_string(work.join(name)).unwrap_or_default();
        git(&["init", "-q"]);
        std::fs::write(work.join("a.txt"), "1\n").unwrap();
        room.plugin("x", AGENTS);
        let chat = room.run("chat.open", json!({ "task": room.task, "text": "write" })).unwrap();
        let name = chat.to_string();
        room.problem(&chat);
        room.run("chat.setup", json!({ "chat": name })).unwrap();
        let wait = |name: &str| room.run("chat.wait", json!({ "chat": name, "seconds": 30 })).unwrap();
        assert_eq!(wait(&name), "done");
        let turns = || room.run("chat.turns", json!({ "chat": name })).unwrap();
        let first = turns()[0]["number"].clone();
        let changed = room.run("chat.changes", json!({ "chat": name, "number": first })).unwrap();
        assert_eq!(changed, json!([{ "how": "changed", "path": "a.txt" }, { "how": "added", "path": "b.txt" }]));

        // 同じフォルダで、ほかの会話が作業していたら、ファイルには触らない
        let other = room.run("chat.open", json!({ "task": room.task, "text": "ask" })).unwrap().to_string();
        assert_eq!(wait(&other), "blocked");
        let back = json!({ "chat": name, "number": first, "files": true });
        assert_eq!(room.key("chat.rewind", back.clone()), "error-chat-folder-busy");
        room.run("chat.stop", json!({ "chat": other })).unwrap();
        room.run("chat.stop", json!({ "chat": other })).unwrap();

        // 利用者も触ったファイルは残して、教える
        std::fs::write(work.join("b.txt"), "mine\n").unwrap();
        let moved = room.run("chat.rewind", back.clone()).unwrap();
        assert_eq!(moved, json!({ "text": "write", "kept": ["b.txt"] }));
        assert_eq!((read("a.txt"), read("b.txt")), ("1\n".into(), "mine\n".into()));
        assert_eq!(turns(), json!([]));
        assert_eq!(room.key("chat.rewind", back), "error-chat-unable");
        let moved = room.run("chat.undo", json!({ "chat": name, "files": true })).unwrap();
        assert_eq!(moved, json!({ "text": "", "kept": [] }));
        assert_eq!((read("a.txt"), read("b.txt")), ("1\nagent\n".into(), "mine\n".into()));
        assert_eq!(turns()[0]["number"], first);
        // 会話を消すと、記録も消える
        let records = || git(&["for-each-ref"]).lines().count();
        let before = records();
        room.run("chat.remove", json!({ "chat": name })).unwrap();
        assert_eq!(records(), before - 1);
        room.run("task.remove", json!({ "task": room.task, "force": true })).unwrap();
        assert_eq!(records(), 0);
    }

    #[test]
    fn without_a_repository_only_the_chat_goes_back() {
        let room = Room::new();
        room.plugin("x", AGENTS);
        let chat = room.run("chat.open", json!({ "task": room.task, "text": "write" })).unwrap();
        let name = chat.to_string();
        room.problem(&chat);
        room.run("chat.setup", json!({ "chat": name })).unwrap();
        assert_eq!(room.run("chat.wait", json!({ "chat": name, "seconds": 30 })).unwrap(), "done");
        let first = room.run("chat.turns", json!({ "chat": name })).unwrap()[0]["number"].clone();
        let back = |files: bool| json!({ "chat": name, "number": first, "files": files });
        assert_eq!(room.key("chat.rewind", back(true)), "error-chat-unrecorded");
        let moved = room.run("chat.rewind", back(false)).unwrap();
        assert_eq!(moved, json!({ "text": "write", "kept": [] }));
        assert_eq!(std::fs::read_to_string(room.data.path().join("work/a.txt")).unwrap(), "agent\n");
    }

    #[test]
    fn a_chat_goes_on_with_another_agent_that_is_told_what_was_said() {
        let room = Room::new();
        ["x", "y"].iter().for_each(|id| room.plugin(id, AGENTS));
        let chat = room.run("chat.open", json!({ "task": room.task, "agent": "x", "text": "one" })).unwrap();
        let name = chat.to_string();
        room.problem(&chat);
        room.run("chat.setup", json!({ "chat": name })).unwrap();
        let wait = |name: &str| room.run("chat.wait", json!({ "chat": name, "seconds": 30 })).unwrap();
        assert_eq!(wait(&name), "done");
        assert_eq!(room.key("chat.switch", json!({ "chat": name, "agent": "z" })), "error-chat-agent");
        room.run("chat.switch", json!({ "chat": name, "agent": "y" })).unwrap();
        // タブの印も替わる
        let shown = room.run("tab.list", Value::Null).unwrap().as_array().unwrap().last().unwrap()["data"].clone();
        assert_eq!(shown, json!({ "chat": chat, "agent": "y" }));
        room.run("chat.send", json!({ "chat": name, "text": "two" })).unwrap();
        assert!(room.problem(&chat).is_some(), "新しい相手の部品は、まだ無い");
        room.run("chat.setup", json!({ "chat": name })).unwrap();
        assert_eq!(wait(&name), "done");
        assert_eq!(room.run("chat.turns", json!({ "chat": name })).unwrap().as_array().unwrap().len(), 2);

        // 引き継ぐと、元の会話はそのままで、別のタブに出る
        let new = room.run("chat.hand", json!({ "chat": name, "text": "three" })).unwrap();
        assert_eq!(wait(&new.to_string()), "done");
        let list = room.run("chat.list", Value::Null).unwrap();
        let brief = |one: &Value| (one["chat"].clone(), one["agent"].clone(), one["title"].clone());
        assert_eq!(brief(&list[0]), (chat, json!("y"), json!("one")));
        assert_eq!(brief(&list[1]), (new, json!("y"), json!("three")));
        assert_ne!(list[0]["tab"], list[1]["tab"]);
        // 返事を、元の会話の入力欄に持って帰る
        let reply = room.run("chat.read", json!({ "chat": list[1]["chat"].to_string() })).unwrap();
        room.run("chat.bring", json!({ "chat": list[1]["chat"].to_string() })).unwrap();
        let draft = room.core.find_chat(ChatId(list[0]["chat"].as_i64().unwrap())).unwrap().notes.draft;
        assert_eq!(json!(draft.text), reply);
        assert_eq!(room.key("chat.bring", json!({ "chat": name })), "error-chat-unable");
        // 替える前まで戻すと、タブの印も、前の相手に戻る
        let first = room.run("chat.turns", json!({ "chat": name })).unwrap()[0]["number"].clone();
        room.run("chat.rewind", json!({ "chat": name, "number": first })).unwrap();
        let tabs = room.run("tab.list", Value::Null).unwrap();
        let own = tabs.as_array().unwrap().iter().find(|tab| tab["data"]["chat"] == list[0]["chat"]).unwrap();
        assert_eq!(own["data"]["agent"], "x");
    }

    #[test]
    fn an_unused_chat_goes_away_with_its_tab_and_its_agent_can_be_changed() {
        let room = Room::new();
        let task = TaskId(room.task);
        room.plugin("x", AGENTS);
        room.plugin("y", AGENTS);
        let chat = room.run("chat.open", json!({ "task": task })).unwrap();
        let count = || room.run("chat.list", Value::Null).unwrap().as_array().unwrap().len();
        let tab = room.core.chat_tab(&room.core.find_chat(ChatId(chat.as_i64().unwrap())).unwrap()).unwrap();
        let shown = |data: Value| room.core.set_pane_data(task, tab.number, data).map_err(|e| e.key);
        let layout = shown(json!({ "agent": "y" })).unwrap();
        let data = &layout.panes().into_iter().find(|pane| pane.id == tab.number).unwrap().data;
        assert_eq!((data["agent"].as_str(), count()), (Some("y"), 1), "前のものは消える");
        assert_ne!(data["chat"], chat);
        for wrong in [json!({ "chat": 99 }), json!({ "typo": 1 }), json!({ "agent": "z" }), json!("x")] {
            assert!(shown(wrong.clone()).unwrap_err().starts_with("error-chat-"), "{wrong}");
        }
        // ほかのタスクの会話は出せない
        let project = room.core.board().unwrap().projects[0].id;
        let other = room.core.add_task(project, "b", None).unwrap().task.id;
        let refused = room.run("tab.open", json!({ "task": other, "kind": "chat", "data": { "chat": data["chat"] } }));
        assert_eq!(refused.unwrap_err().key, "error-chat-unknown");
        room.run("tab.close", json!({ "tab": commands::name(tab) })).unwrap();
        assert_eq!(count(), 0);
        // 無効にしたプラグインとは、話せない
        let chat = room.run("chat.open", json!({ "task": task, "agent": "x" })).unwrap().to_string();
        room.run("plugin.disable", json!({ "plugin": "x" })).unwrap();
        assert_eq!(room.key("chat.send", json!({ "chat": chat, "text": "a" })), "error-plugin-off");
    }
}
