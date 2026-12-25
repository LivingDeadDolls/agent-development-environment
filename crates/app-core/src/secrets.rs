//! 鍵やパスワードなどを、会話に残さずにエージェントに渡す。
//! 値は、利用者だけが読めるファイルに 1 日だけ置き、エージェントには、その場所だけを伝える。会話の記録・ログ・引数には入れない。

use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use chat::{Added, Attached, Chat, ChatId, Source};
use kernel::{Arg, Message};
use serde::Deserialize;
use serde_json::Value;

use crate::{Core, errors::chat_error, phrases};

/// 利用者の答えを待つ時間（秒）の、書かなかったときの値。
const PATIENCE: u64 = 600;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AskSecret {
    /// 値の名前（`API_KEY` など）
    name: String,
    /// 何に使うか
    #[serde(default)]
    detail: String,
    /// 頼む会話。無ければ、呼んだタブの会話
    to: Option<String>,
    tab: Option<String>,
    seconds: Option<u64>,
}

impl Core {
    /// 値をファイルに置き、その場所を返す。エージェントが値を出しても、会話には残らないようにする。
    fn put_secret(&self, name: &str, value: &str) -> Result<PathBuf, Message> {
        if value.trim().is_empty() {
            return Err(phrases::error_chat_blank());
        }
        // 理由に、値は入らない（ファイルの作成と書き込みの失敗だけ）
        let path = self.secrets.put(name, value).map_err(|e| phrases::error_chat_secret(Arg::Text(e.to_string())))?;
        self.chats()?.hide(&self.secrets.values());
        Ok(path)
    }

    /// 秘密の値の場所を、書きかけの指示に付ける。
    pub fn attach_secret(&self, chat: ChatId, name: &str, value: &str) -> Result<(), Message> {
        let path = self.put_secret(name, value)?;
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let place = path.to_string_lossy().into_owned();
        let text = self.text(&phrases::chat_secret_text(Arg::Text(name.clone()), Arg::Text(place.clone())));
        let added = Added::excerpt(Source::Secret, &name, &chat::place("", &place), &text, "");
        self.chats()?.attach(chat, vec![added]).map_err(|e| {
            self.secrets.remove(&path);
            chat_error(e, chat)
        })
    }

    /// 外した添付が秘密の値なら、ファイルも消す。
    pub(crate) fn drop_secret(&self, chat: &Chat, id: u32) {
        for one in chat.notes.draft.attachments.iter().filter(|one| one.id == id) {
            if let Attached::Excerpt { source: Source::Secret, uri, .. } = &one.kind {
                self.secrets.remove(Path::new(uri.trim_start_matches("file://")));
            }
        }
    }

    /// エージェントに頼まれた値を渡す。断るなら None。
    pub fn answer_secret(&self, chat: ChatId, id: u64, value: Option<&str>) -> Result<(), Message> {
        let ask =
            self.chats()?.view(chat).map_err(|e| chat_error(e, chat))?.secrets.into_iter().find(|one| one.id == id);
        let name = ask.map(|one| one.name).unwrap_or_default();
        let path = value.map(|value| self.put_secret(&name, value)).transpose()?;
        let place = path.as_ref().map(|path| path.to_string_lossy().into_owned());
        self.chats()?.answer_secret(chat, id, place).map_err(|e| {
            // 頼んだ側は、もう待っていない
            path.iter().for_each(|path| self.secrets.remove(path));
            chat_error(e, chat)
        })
    }

    /// 利用者に値を入力してもらい、値の入ったファイルの場所を返す。
    pub(crate) fn ask_secret(&self, ask: AskSecret) -> Result<Value, Message> {
        let AskSecret { name, detail, to, tab, seconds } = ask;
        let chat = self.chat_named(&to.or(tab).unwrap_or_default())?;
        if self.chat_tab(&chat).is_none() {
            return Err(phrases::error_chat_unknown(Arg::Text(chat.id.0.to_string())));
        }
        let limit = Duration::from_secs(seconds.unwrap_or(PATIENCE));
        let path = self.chats()?.ask_secret(chat.id, &name, &detail, limit).map_err(|e| chat_error(e, chat.id))?;
        path.map(Value::from).ok_or_else(phrases::error_chat_secret_refused)
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, os::unix::fs::PermissionsExt};

    use serde_json::json;

    use super::*;

    const VALUE: &str = "sk-test-\"0123456789\"-very-secret";

    /// 渡されたファイルの中身を、そのまま言い返してしまうエージェント。値は、2 つに分けて届く。
    const AGENT: &str = r##"#!/bin/sh
say() { python3 -c 'import json, sys; print(json.dumps({"method": "session/update", "params": {"sessionId": "s", "update": {"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": sys.argv[1]}}}}), flush=True)' "$1"; }
while IFS= read -r line; do
  id=$(printf %s "$line" | sed -n 's/.*"id":\([0-9]*\).*/\1/p')
  case $line in
    *'"initialize"'*) echo '{"id":'$id',"result":{"protocolVersion":1}}' ;;
    *'"session/new"'*) echo '{"id":'$id',"result":{"sessionId":"s"}}' ;;
    *'"session/prompt"'*)
      printf %s "$line" >> "$TASK_PLUGIN_DATA/heard"
      path=$(printf %s "$line" | grep -oE 'file://[^"\\]*API_KEY' | head -1 | sed 's,file://,,')
      value=$(cat "$path")
      say "全部: $value 半分: "
      say "$(printf %s "$value" | cut -c 1-10)"
      say "$(printf %s "$value" | cut -c 11-)"
      echo "$value" >&2
      echo '{"id":'$id',"result":{"stopReason":"end_turn"}}' ;;
  esac
done
"##;

    /// `folder` の中のファイルのうち、値の入っているもの。
    fn holding(folder: &Path) -> Vec<PathBuf> {
        let mut found = vec![];
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                found.extend(holding(&path));
            } else if let Ok(bytes) = fs::read(&path) {
                // JSON の中の書き方と、値の一部も探す
                let has = |part: &str| bytes.windows(part.len()).any(|now| now == part.as_bytes());
                if has("0123456789") || has("very-secret") {
                    found.push(path);
                }
            }
        }
        found
    }

    #[test]
    fn a_secret_reaches_the_agent_as_a_file_and_is_kept_nowhere_else() {
        let data = tempfile::tempdir().unwrap();
        crate::init_log(data.path());
        let work = data.path().join("work");
        fs::create_dir(&work).unwrap();
        let core = Core::open(data.path(), "/no/such/program".into(), "".into());
        let project = core.add_project(work.to_str().unwrap()).unwrap();
        let task = core.add_task(project.id, "a", None).unwrap().task.id;
        let folder = data.path().join("plugins/x");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("plugin.toml"), "id = 'x'\nagent_run = './agent.sh'\n").unwrap();
        fs::write(folder.join("agent.sh"), AGENT).unwrap();
        fs::set_permissions(folder.join("agent.sh"), PermissionsExt::from_mode(0o755)).unwrap();
        core.run("plugin.enable", json!({ "plugin": "x" })).unwrap();
        let chat = ChatId(core.run("chat.open", json!({ "task": task })).unwrap().as_i64().unwrap());

        core.attach_secret(chat, "API_KEY", VALUE).unwrap();
        let place = core.secrets.folder.clone();
        assert!(!place.starts_with(data.path()));
        core.send_chat_draft(chat, "使って", chat::Way::Queue).unwrap();
        let wait = json!({ "chat": chat.0.to_string(), "seconds": 60 });
        assert_eq!(core.run("chat.wait", wait).unwrap(), "done");
        let read = core.run("chat.read", json!({ "chat": chat.0.to_string(), "turns": 5 })).unwrap();
        // 届いて、使えて、言い返しても残らない
        assert!(read.as_str().unwrap().contains("全部: •••••• 半分: ••••••"), "{read}");
        core.save_chats().unwrap();
        core.quit_chats();
        assert_eq!(holding(data.path()), Vec::<PathBuf>::new(), "値が残っている");
        let heard = fs::read_dir(data.path().join("plugin-data/x")).unwrap().count();
        assert_eq!(heard, 1, "エージェントに届いた");
        assert_eq!(holding(&place).len(), 1);

        // 送る前に外すと、ファイルも消える
        core.attach_secret(chat, "OTHER", VALUE).unwrap();
        assert_eq!(holding(&place).len(), 2);
        let id = core.find_chat(chat).unwrap().notes.draft.attachments[0].id;
        core.detach(chat, id).unwrap();
        assert_eq!(holding(&place).len(), 1);
        assert_eq!(core.attach_secret(chat, "x", " \n").unwrap_err().key, "error-chat-blank");
        fs::remove_dir_all(place).unwrap();
    }

    #[test]
    fn an_agent_can_ask_the_user_for_a_secret_and_wait() {
        let data = tempfile::tempdir().unwrap();
        let core = Core::open(data.path(), "/no/such/program".into(), "".into());
        let project = core.add_project(data.path().to_str().unwrap()).unwrap();
        let task = core.add_task(project.id, "a", None).unwrap().task.id;
        let folder = data.path().join("plugins/x");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("plugin.toml"), "id = 'x'\nagent_run = './none.sh'\n").unwrap();
        core.run("plugin.enable", json!({ "plugin": "x" })).unwrap();
        let tab = core.run("tab.open", json!({ "task": task, "kind": "chat" })).unwrap();
        let chat = core.chat_named(tab.as_str().unwrap()).unwrap().id;
        let ask = || core.run("chat.secret", json!({ "name": "API_KEY", "detail": "配布に使う", "tab": tab }));
        let answer = |value: Option<&str>| {
            let waiting = || core.chats().unwrap().view(chat).unwrap().secrets;
            while waiting().is_empty() {
                std::thread::sleep(Duration::from_millis(5));
            }
            assert_eq!((waiting()[0].name.as_str(), waiting()[0].detail.as_str()), ("API_KEY", "配布に使う"));
            assert_eq!(core.chats().unwrap().front(chat, false).status, Some(chat::Status::Blocked));
            core.answer_secret(chat, waiting()[0].id, value).unwrap();
        };
        std::thread::scope(|scope| {
            scope.spawn(|| answer(Some(VALUE)));
            let path = ask().unwrap();
            assert_eq!(fs::read_to_string(path.as_str().unwrap()).unwrap(), VALUE);
        });
        std::thread::scope(|scope| {
            scope.spawn(|| answer(None));
            assert_eq!(ask().unwrap_err().key, "error-chat-secret-refused");
        });
        let late = json!({ "name": "API_KEY", "to": tab, "seconds": 0 });
        assert_eq!(core.run("chat.secret", late).unwrap_err().key, "error-chat-secret-refused");
        assert!(core.chats().unwrap().view(chat).unwrap().secrets.is_empty());
        assert_eq!(core.answer_secret(chat, 9, None).unwrap_err().key, "error-chat-not-asking");
        assert_eq!(core.run("chat.secret", json!({ "name": "a" })).unwrap_err().key, "error-tab-unknown");
        fs::remove_dir_all(&core.secrets.folder).unwrap();
    }
}
