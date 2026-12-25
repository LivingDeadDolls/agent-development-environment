//! 同じ指示を、いくつかのエージェントに送る。相手ごとに、worktree のあるタスクを作る（同じフォルダで作業させると、互いの変更がぶつかる）。

use chat::{ChatError, ChatId, Draft};
use kernel::{Arg, Message};
use task::{Launch, Place, Plan, Task};

use crate::{
    Change, Core,
    errors::{chat_error, task_error},
    making::TALK,
    phrases,
};

impl Core {
    /// 書きかけの指示を、付けたものと一緒に、`agents` のそれぞれに送る。`text` は、画面が持っている今の文。
    /// 返すのは、足したタスク。まだ使えないので、続けて、別のスレッドでそれぞれの `make_task` を呼ぶ。
    pub fn send_to_many(&self, chat: ChatId, text: &str, agents: &[String]) -> Result<Vec<Task>, Message> {
        let (chats, from) = (self.chats()?, self.find_chat(chat)?);
        let failed = |e| chat_error(e, chat);
        let draft = Draft { text: text.into(), ..from.notes.draft };
        if draft.is_empty() || agents.is_empty() {
            return Err(failed(ChatError::Blank));
        }
        // 1 つでも使えなければ、何も作らない
        for agent in agents {
            self.pick_agent(Some(agent.clone()))?;
        }
        let own = self.board()?.tasks.into_iter().find(|task| task.id == from.task);
        let own = own.ok_or_else(|| task_error(task::TaskError::UnknownTask))?;
        // 今いるブランチの続きとして始める。既定のブランチなら、origin の最新から（手元のものは、古いことがある）
        let usual = self.repository(from.task).ok().and_then(|at| at.base_name(None)).unwrap_or_default();
        let base = self.current_branch(from.task).filter(|now| usual.trim_start_matches("origin/") != now);
        let base = base.unwrap_or_default();
        let mut all = vec![];
        for agent in agents {
            let title = phrases::chat_many_task(Arg::Text(self.plugin_name(agent)), Arg::Text(draft.title()));
            let launch = Launch { command: format!("{TALK}{agent}"), prompt: text.into() };
            let place = Place::New { branch: String::new(), base: base.clone() };
            let task = self.new_task(own.project, &self.text(&title), Plan { place, launch: Some(launch) })?;
            let new = chats.add_like(chat, task.id, agent).map_err(failed)?;
            chats.copy_draft(chat, new).map_err(failed)?;
            all.push(task);
        }
        // 作るのを途中でやめても、書いたものと付けたものを使い直せるように、元の会話に取っておく
        chats.shelve(chat, text).map_err(failed)?;
        self.tell(Change::Board);
        Ok(all)
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, os::unix::fs::PermissionsExt, path::Path, process::Command};

    use chat::{Attached, Item};
    use serde_json::{Value, json};

    use super::*;

    /// 頼まれたことを、そのまま返すエージェント。
    const AGENT: &str = r##"#!/bin/sh
while IFS= read -r line; do
  id=$(printf %s "$line" | sed -n 's/.*"id":\([0-9]*\).*/\1/p')
  case $line in
    *'"initialize"'*) echo '{"id":'$id',"result":{"protocolVersion":1,"agentCapabilities":{"promptCapabilities":{"embeddedContext":true}}}}' ;;
    *'"session/new"'*) echo '{"id":'$id',"result":{"sessionId":"s"}}' ;;
    *'"session/prompt"'*) echo '{"id":'$id',"result":{"stopReason":"end_turn"}}' ;;
  esac
done
"##;

    fn plugin(core: &Core, data: &Path, id: &str) {
        let folder = data.join("plugins").join(id);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("plugin.toml"), format!("id = '{id}'\nname = 'Agent {id}'\nagent_run = './a.sh'\n"))
            .unwrap();
        fs::write(folder.join("a.sh"), AGENT).unwrap();
        fs::set_permissions(folder.join("a.sh"), PermissionsExt::from_mode(0o755)).unwrap();
        core.run("plugin.enable", json!({ "plugin": id })).unwrap();
    }

    fn git(folder: &Path, args: &[&str]) {
        let who = ["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false"];
        assert!(Command::new("git").arg("-C").arg(folder).args(who).args(args).status().unwrap().success());
    }

    #[test]
    fn a_prompt_goes_to_each_agent_in_its_own_worktree_with_what_is_attached() {
        let data = tempfile::tempdir().unwrap();
        let web = data.path().canonicalize().unwrap().join("web");
        fs::create_dir(&web).unwrap();
        let core = Core::open(data.path(), "/no/such/program".into(), "".into());
        for id in ["x", "y"] {
            plugin(&core, data.path(), id);
        }
        let project = core.add_project(web.to_str().unwrap()).unwrap().id;
        git(&web, &["init", "-q", "-b", "main"]);
        git(&web, &["commit", "-q", "--allow-empty", "-m", "first"]);
        let task = core.new_task(project, "a", Plan::default()).unwrap().id;
        let chat = core.run("chat.open", json!({ "task": task, "agent": "x" })).unwrap();
        let chat = ChatId(chat.as_i64().unwrap());
        core.run("chat.attach", json!({ "to": chat.0.to_string(), "text": "let a;", "name": "a.rs" })).unwrap();

        let many = |text: &str, agents: &[&str]| {
            core.send_to_many(chat, text, &agents.iter().map(ToString::to_string).collect::<Vec<_>>())
        };
        assert_eq!(many("- 直して", &["x", "typo"]).unwrap_err().key, "error-chat-agent");
        assert_eq!(core.board().unwrap().tasks.len(), 1, "使えない相手があれば、何も作らない");
        let tasks = many("- 直して\nお願い", &["x", "y"]).unwrap();
        let notes = core.find_chat(chat).unwrap().notes;
        assert!(notes.draft.is_empty());
        assert_eq!((notes.shelf[0].text.as_str(), notes.shelf[0].attachments.len()), ("- 直して\nお願い", 1));
        for (task, agent) in tasks.iter().zip(["x", "y"]) {
            let (words, name) = (task.title.find("直して"), task.title.find(&format!("Agent {agent}")));
            assert!(words.is_some() && words < name, "{}", task.title);
            core.make_task(task.id).unwrap();
            let row = core.run("chat.list", json!({ "task": task.id })).unwrap()[0].clone();
            assert_eq!((&row["agent"], row["tab"].is_string()), (&json!(agent), true));
            let new = ChatId(row["chat"].as_i64().unwrap());
            core.run("chat.wait", json!({ "chat": new.0.to_string(), "seconds": 30 })).unwrap();
            let sent = core.chats().unwrap().sent(new, u32::MAX, 9).unwrap();
            let [Item::User { text, attachments, .. }] =
                &sent.iter().map(|one| one.item.clone()).collect::<Vec<_>>()[..]
            else {
                panic!("{sent:?}")
            };
            assert_eq!(text, "- 直して\nお願い", "ターミナルに渡すときの、前の空白は付かない");
            assert!(matches!(attachments[0].kind, Attached::Excerpt { .. }));
            assert_eq!(core.attached_text(new, attachments[0].id), Ok(Some("let a;".into())));
            assert_ne!(core.work_folder(task.id).unwrap(), web);
            assert_eq!(core.layout(task.id).unwrap().panes().len(), 1);
        }
        assert_eq!(many("", &["x"]).unwrap_err().key, "error-chat-blank");
    }

    #[test]
    fn a_new_task_can_start_with_a_chat() {
        let data = tempfile::tempdir().unwrap();
        let core = Core::open(data.path(), "/no/such/program".into(), "".into());
        plugin(&core, data.path(), "x");
        let project = core.add_project(data.path().to_str().unwrap()).unwrap().id;
        let add = |agent: &str| {
            core.run("task.add", json!({ "title": "a", "project": project, "agent": agent, "prompt": "直して" }))
        };
        assert_eq!(add("chat.typo").unwrap_err().key, "error-chat-agent");
        let task = add("chat.x").unwrap();
        let list = || core.run("chat.list", json!({ "task": task })).unwrap();
        // 名前は、エージェントが指示を受け取ったときに付く
        core.run("chat.wait", json!({ "chat": list()[0]["chat"].to_string(), "seconds": 30 })).unwrap();
        let rows = list();
        assert_eq!((&rows[0]["title"], &rows[1]), (&json!("直して"), &Value::Null));
        let tabs = core.run("tab.list", Value::Null).unwrap();
        let kinds: Vec<_> = tabs.as_array().unwrap().iter().map(|tab| tab["kind"].clone()).collect();
        assert_eq!(kinds, ["chat"], "初めのターミナルの代わりに、会話が出る");
    }
}
