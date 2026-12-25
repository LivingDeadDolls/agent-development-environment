//! 会話の書きかけの指示と、それに付けるもの。

use std::path::Path;

use chat::{Added, Attached, Body, Chat, ChatId, Numbered, Source, Way, place};
use kernel::{Arg, Message, TaskId};
use serde::Deserialize;

use crate::{Core, chats::chat_in, commands::focused, errors::chat_error, phrases};

/// 前に送った指示を、画面が 1 回に読む数。
const SENT: u32 = 50;

/// ほかの画面や CLI から、書きかけの指示に付ける文脈。
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Context {
    /// 付ける会話。無ければ、`task` で使っているもの（それも無ければ、新しく開く）
    pub to: Option<String>,
    pub task: Option<TaskId>,
    /// どこから抜き出したか。画面のアイコンになる
    #[serde(default)]
    pub source: Source,
    /// 出す名前。空なら、`at` の終わりの部分
    #[serde(default)]
    pub name: String,
    /// 元の場所。作業フォルダから見たパスと行（`src/a.rs:3-10`）か、URL。空でもよい
    #[serde(default)]
    pub at: String,
    pub text: String,
    /// 利用者のコメント
    #[serde(default)]
    pub note: String,
    /// 一緒に付ける画像（base64）
    pub image: Option<String>,
}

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

    fn added_image(&self, chat: ChatId, name: String, data: &str) -> Result<Added, Message> {
        if !self.takes_images(chat)? {
            return Err(phrases::error_chat_no_images());
        }
        Ok(picture(name, None, adapter_image::attached_data(data).ok_or_else(phrases::error_chat_image)?))
    }

    /// ファイルになっていない画像（クリップボードのものなど。base64）を、書きかけの指示に付ける。
    pub fn attach_image(&self, chat: ChatId, name: String, data: &str) -> Result<(), Message> {
        let added = self.added_image(chat, name, data)?;
        self.chats()?.attach(chat, vec![added]).map_err(|e| chat_error(e, chat))
    }

    /// 文脈を付ける会話。前に出ているもの、同じグループのもの、最後に動いたもの、の順に選ぶ。1 つも無ければ None。
    pub(crate) fn chat_to_add(&self, task: TaskId) -> Result<Option<Chat>, Message> {
        let (layout, chats) = (self.layout(task)?, self.chats()?);
        let front = focused(&layout);
        let shown = layout.groups.iter().flat_map(|group| {
            let active = Some(group.id) == layout.active;
            group.panes().into_iter().filter_map(move |pane| {
                let chat = chats.find(chat_in(pane)?).ok()?;
                Some(((Some(pane.id) == front, active, chat.notes.updated), chat))
            })
        });
        Ok(shown.max_by_key(|(order, _)| *order).map(|(_, chat)| chat))
    }

    pub(crate) fn attach_context(&self, chat: &Chat, context: Context) -> Result<(), Message> {
        let Context { source, name, at, text, note, image, .. } = context;
        let name = if name.is_empty() { at.rsplit('/').next().unwrap_or_default().into() } else { name };
        // 渡してある秘密の値が、ターミナルの出力などに入っていることがある
        let chats = self.chats()?;
        let [text, note] = [text, note].map(|text| chats.masked(&text).unwrap_or(text));
        let mut added = vec![];
        if !text.trim().is_empty() {
            let folder = self.work_folder(chat.task)?;
            added.push(Added::excerpt(source, &name, &place(&folder.to_string_lossy(), &at), &text, &note));
        }
        if let Some(image) = image {
            added.push(self.added_image(chat.id, name, &image)?);
        }
        if added.is_empty() {
            return Err(phrases::error_chat_blank());
        }
        self.chats()?.attach(chat.id, added).map_err(|e| chat_error(e, chat.id))
    }

    /// 付けた、抜き出した文。
    pub fn attached_text(&self, chat: ChatId, id: u32) -> Result<Option<String>, Message> {
        Ok(self.chats()?.body(chat, id).map_err(|e| chat_error(e, chat))?.map(|body| body.data))
    }

    /// 付けた、抜き出した文のコメントを変える。
    pub fn annotate(&self, chat: ChatId, id: u32, note: &str) -> Result<(), Message> {
        self.chats()?.annotate(chat, id, note).map_err(|e| chat_error(e, chat))
    }

    pub fn detach(&self, chat: ChatId, id: u32) -> Result<(), Message> {
        self.drop_secret(&self.find_chat(chat)?, id);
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
    pub fn send_chat_draft(&self, chat: ChatId, text: &str, way: Way) -> Result<(), Message> {
        if self.chat_tab(&self.find_chat(chat)?).is_none() {
            return self.keep_chat_draft(chat, text);
        }
        self.wake_chat(chat)?;
        self.chats()?.send_draft(chat, text, way).map_err(|e| chat_error(e, chat))?;
        self.used_chat(chat)
    }

    /// 書きかけの指示を、付けたものごと取っておく。`text` は、画面が持っている今の文。
    pub fn shelve_draft(&self, chat: ChatId, text: &str) -> Result<(), Message> {
        self.chats()?.shelve(chat, text).map_err(|e| chat_error(e, chat))
    }

    /// 取っておいた `at` 番目を、書きかけに戻す。今の書きかけがあれば、代わりに取っておく。返すのは、戻した文。
    pub fn unshelve_draft(&self, chat: ChatId, at: usize, text: &str) -> Result<String, Message> {
        self.chats()?.unshelve(chat, at, text).map_err(|e| chat_error(e, chat))
    }

    /// 前に送った指示を、`before` より前から、新しいほうを 1 回分。番号の順。
    pub fn sent_prompts(&self, chat: ChatId, before: u32) -> Result<Vec<Numbered>, Message> {
        self.chats()?.sent(chat, before, SENT).map_err(|e| chat_error(e, chat))
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, path::PathBuf};

    use serde_json::{Value, json};

    use super::*;

    /// 会話の相手のプラグイン `id` を足す。中のスクリプトは、すぐに終わる。
    fn plugin(core: &Core, data: &Path, id: &str) {
        let folder = data.join("plugins").join(id);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("plugin.toml"), format!("id = '{id}'\nagent_run = './none.sh'\n")).unwrap();
        core.run("plugin.enable", json!({ "plugin": id })).unwrap();
    }

    /// 作業フォルダが `work` のタスク。
    fn room(data: &Path) -> (Core, TaskId, PathBuf) {
        let work = data.join("work");
        fs::create_dir(&work).unwrap();
        fs::write(work.join("資料.txt"), "x").unwrap();
        let core = Core::open(data, "/no/such/program".into(), "".into());
        let project = core.add_project(work.to_str().unwrap()).unwrap();
        let task = core.add_task(project.id, "a", None).unwrap().task.id;
        (core, task, work)
    }

    #[test]
    fn context_goes_to_the_chat_in_use_and_opens_one_if_there_is_none() {
        let data = tempfile::tempdir().unwrap();
        let (core, task, work) = room(data.path());
        let attach = |args: Value| core.run("chat.attach", args);
        let key = |args: Value| attach(args).unwrap_err().key;
        let context =
            json!({ "task": task, "source": "file", "at": "src/a.rs:3-4", "text": "let a;", "note": "消して" });
        assert_eq!(key(context.clone()), "error-chat-no-agent");
        plugin(&core, data.path(), "x");
        let first = attach(context).unwrap();
        let chat_of = |tab: &Value| core.chat_named(tab.as_str().unwrap()).unwrap();
        let draft = chat_of(&first).notes.draft;
        let Attached::Excerpt { source: Source::File, uri, note, .. } = &draft.attachments[0].kind else { panic!() };
        assert_eq!((draft.attachments[0].name.as_str(), note.as_str()), ("a.rs:3-4", "消して"));
        assert_eq!(*uri, format!("file://{}/src/a.rs#L3-4", work.display()));
        assert_eq!(core.attached_text(chat_of(&first).id, draft.attachments[0].id), Ok(Some("let a;".into())));

        // 開いてある会話のうち、使っているほうに付く。決めれば、そこに付く
        let open = || core.run("tab.open", json!({ "task": task, "kind": "chat" })).unwrap();
        let second = open();
        core.run("tab.focus", json!({ "tab": second })).unwrap();
        assert_eq!(attach(json!({ "task": task, "text": "x" })), Ok(second.clone()));
        assert_eq!(attach(json!({ "to": first, "text": "x", "name": "a" })), Ok(first.clone()));
        assert_eq!([&first, &second].map(|tab| chat_of(tab).notes.draft.attachments.len()), [2, 1]);

        assert_eq!(key(json!({ "task": task, "text": " " })), "error-chat-blank");
        assert_eq!(key(json!({ "text": "x" })), "error-chat-unknown");
        assert_eq!(key(json!({ "task": task, "text": "x", "image": "!" })), "error-chat-image");
        assert_eq!(key(json!({ "task": task, "text": "a".repeat(chat::LONG + 1) })), "error-chat-too-long");
    }

    #[test]
    fn a_draft_stays_when_its_tab_is_closed_and_follows_when_the_agent_is_changed() {
        let data = tempfile::tempdir().unwrap();
        let (core, task, work) = room(data.path());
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
        core.send_chat_draft(id, "書き足した", Way::Queue).unwrap();
        assert_eq!((&list()[0]["title"], list()[0]["updated"].as_i64()), (&json!("書き足した"), Some(0)));
        let draft = core.find_chat(id).unwrap().notes.draft;
        let Attached::File { path, folder: false } = &draft.attachments[0].kind else { panic!() };
        assert_eq!(path, file.to_str().unwrap());
        core.detach(id, draft.attachments[0].id).unwrap();
        core.keep_chat_draft(id, "").unwrap();
        let open = || run("tab.open", json!({ "task": task, "kind": "chat", "data": { "chat": id } })).unwrap();
        // 取っておいたものだけでも、残る
        core.shelve_draft(id, "後で").unwrap();
        run("tab.close", json!({ "tab": open() })).unwrap();
        assert_eq!((&list()[0]["title"], &list()[0]["draft"]), (&json!("後で"), &json!(true)));
        assert_eq!(core.unshelve_draft(id, 0, "").as_deref(), Ok("後で"));
        core.keep_chat_draft(id, "").unwrap();
        run("tab.close", json!({ "tab": open() })).unwrap();
        assert_eq!(list(), json!([]));
    }
}
