//! 会話の書きかけの指示と、それに付けるもの。

use std::path::Path;

use chat::{Added, Attached, Body, ChatId, Numbered};
use kernel::{Arg, Message};

use crate::{Core, errors::chat_error, phrases};

/// 前に送った指示を、画面が 1 回に読む数。
const SENT: u32 = 50;

fn picture(name: String, path: Option<&str>, image: adapter_image::Attached) -> Added {
    let adapter_image::Attached { mime, data, small, width, height, bytes } = image;
    let kind = Attached::Image { width, height, bytes, path: path.map(str::to_owned) };
    Added { name, kind, body: Some(Body { mime: mime.into(), data, small }) }
}

/// 利用者が選んだファイルかフォルダ（絶対パス）。`images` なら、画像は中身を渡す。ほかは場所だけで、エージェントが読む。
pub(crate) fn added(path: &str, images: bool) -> Result<Added, Message> {
    let at = Path::new(path);
    let info = std::fs::metadata(at).ok().filter(|info| at.is_absolute() && (info.is_file() || info.is_dir()));
    let folder = info.ok_or_else(|| phrases::error_chat_file(Arg::Text(path.into())))?.is_dir();
    let name = at.file_name().unwrap_or(at.as_os_str()).to_string_lossy().into_owned();
    Ok(match images.then(|| adapter_image::attached(at)).flatten() {
        Some(image) => picture(name, Some(path), image),
        None => Added { name, kind: Attached::File { path: path.into(), folder }, body: None },
    })
}

impl Core {
    /// 画像を受け取れるか。まだ分からなければ、受け取れるとみなす（だめなら、送るときに知らせる）。
    fn takes_images(&self, chat: ChatId) -> Result<bool, Message> {
        Ok(self.find_chat(chat)?.notes.takes.is_none_or(|takes| takes.images))
    }

    pub(crate) fn added_files(&self, chat: ChatId, paths: &[String]) -> Result<Vec<Added>, Message> {
        let images = self.takes_images(chat)?;
        paths.iter().map(|path| added(path, images)).collect()
    }

    /// ファイルかフォルダ（絶対パス）を、書きかけの指示に付ける。
    pub fn attach_files(&self, chat: ChatId, paths: &[String]) -> Result<(), Message> {
        let added = self.added_files(chat, paths)?;
        self.chats()?.attach(chat, added).map_err(|e| chat_error(e, chat))
    }

    /// ファイルになっていない画像（クリップボードのものなど。base64）を、書きかけの指示に付ける。
    pub fn attach_image(&self, chat: ChatId, name: String, data: &str) -> Result<(), Message> {
        if !self.takes_images(chat)? {
            return Err(phrases::error_chat_no_images());
        }
        let image = adapter_image::attached_data(data).ok_or_else(phrases::error_chat_image)?;
        self.chats()?.attach(chat, vec![picture(name, None, image)]).map_err(|e| chat_error(e, chat))
    }

    pub fn detach(&self, chat: ChatId, id: u32) -> Result<(), Message> {
        self.chats()?.detach(chat, id).map_err(|e| chat_error(e, chat))
    }

    /// 付けた画像の URL。`small` なら、小さいもの。画像でなければ None。
    pub fn attached_image(&self, chat: ChatId, id: u32, small: bool) -> Result<Option<String>, Message> {
        let (chats, failed) = (self.chats()?, |e| chat_error(e, chat));
        if small {
            let small = chats.small(chat, id).map_err(failed)?;
            return Ok(small.map(|data| format!("data:image/jpeg;base64,{data}")));
        }
        let body = chats.body(chat, id).map_err(failed)?;
        Ok(body.map(|Body { mime, data, .. }| format!("data:{mime};base64,{data}")))
    }

    /// 書きかけの文を覚える。
    pub fn keep_chat_draft(&self, chat: ChatId, text: &str) -> Result<(), Message> {
        self.chats()?.keep_draft(chat, text).map_err(|e| chat_error(e, chat))
    }

    /// 書きかけの指示を、付けたものと一緒に送る。`text` は、画面が持っている今の文。
    /// 画像の変換を待つ間に、タブを閉じていたら、送らずに書きかけのまま残す（見えない所で動くと、確認待ちに気づけない）。
    pub fn send_chat_draft(&self, chat: ChatId, text: &str) -> Result<(), Message> {
        if self.chat_tab(&self.find_chat(chat)?).is_none() {
            return self.keep_chat_draft(chat, text);
        }
        self.wake_chat(chat)?;
        self.chats()?.send_draft(chat, text).map_err(|e| chat_error(e, chat))?;
        self.typed.add(self.find_chat(chat)?.task);
        Ok(())
    }

    /// 前に送った指示を、`before` より前から、新しいほうを 1 回分。番号の順。
    pub fn sent_prompts(&self, chat: ChatId, before: u32) -> Result<Vec<Numbered>, Message> {
        self.chats()?.sent(chat, before, SENT).map_err(|e| chat_error(e, chat))
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use serde_json::{Value, json};

    use super::*;

    /// 会話の相手のプラグイン `id` を足す。中のスクリプトは、すぐに終わる。
    fn plugin(core: &Core, data: &Path, id: &str) {
        let folder = data.join("plugins").join(id);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("plugin.toml"), format!("id = '{id}'\nagent_run = './none.sh'\n")).unwrap();
        core.run("plugin.enable", json!({ "plugin": id })).unwrap();
    }

    #[test]
    fn a_draft_stays_when_its_tab_is_closed_and_follows_when_the_agent_is_changed() {
        let data = tempfile::tempdir().unwrap();
        let work = data.path().join("work");
        fs::create_dir(&work).unwrap();
        fs::write(work.join("資料.txt"), "x").unwrap();
        let core = Core::open(data.path(), "/no/such/program".into(), "".into());
        let project = core.add_project(work.to_str().unwrap()).unwrap();
        let task = core.add_task(project.id, "a", None).unwrap().task.id;
        plugin(&core, data.path(), "x");
        plugin(&core, data.path(), "y");
        let run = |id: &str, args: Value| core.run(id, args);
        let list = || run("chat.list", json!({ "task": task })).unwrap();

        let chat = run("chat.open", json!({ "task": task, "agent": "x" })).unwrap();
        let id = ChatId(chat.as_i64().unwrap());
        let file = work.join("資料.txt");
        run("chat.draft", json!({ "chat": chat.to_string(), "text": "\n見て", "files": [file] })).unwrap();
        let none = json!({ "chat": chat.to_string(), "text": "", "files": [work.join("none")] });
        assert_eq!(run("chat.draft", none).unwrap_err().key, "error-chat-file");
        assert_eq!(core.attach_image(id, "a.png".into(), "!").unwrap_err().key, "error-chat-image");
        assert_eq!((&list()[0]["title"], &list()[0]["draft"]), (&json!("見て"), &json!(true)));

        // 相手を替えると、別の会話になる。書きかけは、そこへ移り、空になった元の会話は消える
        let tab = list()[0]["tab"].clone();
        let pane = tab.as_str().unwrap().split_once('.').unwrap().1.parse().unwrap();
        core.set_pane_data(task, pane, json!({ "agent": "y" })).unwrap();
        let all = list();
        let [moved] = &all.as_array().unwrap()[..] else { panic!("{all}") };
        assert_eq!((&moved["agent"], &moved["title"]), (&json!("y"), &json!("見て")));
        assert_ne!(moved["chat"], chat);

        // タブを閉じても、書きかけは残る。空にして閉じると、会話ごと消える
        run("tab.close", json!({ "tab": tab })).unwrap();
        assert_eq!((&list()[0]["tab"], &list()[0]["draft"]), (&Value::Null, &json!(true)));
        assert_eq!(core.chats_of(task), Ok(1), "タスクを消す前に、確かめる");
        let id = ChatId(moved["chat"].as_i64().unwrap());
        // 閉じた後に届いた頼みでは、動き出さない
        core.send_chat_draft(id, "書き足した").unwrap();
        assert_eq!((&list()[0]["title"], list()[0]["updated"].as_i64()), (&json!("書き足した"), Some(0)));
        let draft = core.find_chat(id).unwrap().notes.draft;
        let Attached::File { path, folder: false } = &draft.attachments[0].kind else { panic!() };
        assert_eq!(path, file.to_str().unwrap());
        core.detach(id, draft.attachments[0].id).unwrap();
        core.keep_chat_draft(id, "").unwrap();
        let tab = run("tab.open", json!({ "task": task, "kind": "chat", "data": { "chat": id } })).unwrap();
        run("tab.close", json!({ "tab": tab })).unwrap();
        assert_eq!(list(), json!([]));
    }
}
