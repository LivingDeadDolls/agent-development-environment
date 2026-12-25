//! ペインの中身の種類。

use kernel::{Arg, Message, TaskId};
use layout::{Content, Layout};
use serde_json::Value;

use crate::{Core, chats::chat_in, phrases};

/// 標準の種類。足すときは、画面の表（ui/src/App.svelte）にも、同じ名前で足す。
/// 「.」の入ったものは、プラグインのページ（`<プラグイン>.<ページ>`）。
pub const KINDS: &[&str] = &["terminal", "chat", "file", "diff", "browser", "history"];
/// ターミナル。中のターミナルの番号には、ペインの番号を使う。
pub const TERMINAL: &str = KINDS[0];
/// エージェントとの会話。data は、どの会話か（`{ chat, agent }`。chats.rs）。
pub const CHAT: &str = KINDS[1];
/// ファイル。何を見せているかは `documents.rs` の `FileData`。
pub const FILE: &str = KINDS[2];
/// 差分。何を見せているかは `changes.rs` の `DiffData`。
pub const DIFF: &str = KINDS[3];
/// アプリの中のブラウザー。data は、開いている URL と題（`{ url, title }`。web.rs）。
pub const BROWSER: &str = KINDS[4];
/// コミットの履歴。data は、どのブランチも見せるか（`{ all }`）。
pub const HISTORY: &str = KINDS[5];

/// ペインが覚えておけるもの（`Pane::data`）の大きさの上限（バイト）。並びを変えるたびに、まとめて書くため。
const DATA: usize = 64 * 1024;

pub(crate) fn check_size(data: &Value) -> Result<(), Message> {
    if data.to_string().len() > DATA { Err(phrases::error_tab_data()) } else { Ok(()) }
}

impl Core {
    /// `task` で開ける種類か確かめる。無ければ、ターミナル。
    pub fn content(&self, task: TaskId, content: Option<Content>) -> Result<Content, Message> {
        let content = content.unwrap_or_else(|| TERMINAL.into());
        check_size(&content.data)?;
        if content.kind == CHAT {
            return Ok(Content { data: self.chat_content(task, content.data)?, ..content });
        }
        if content.kind == BROWSER {
            return self.web_content(task, content.data);
        }
        if KINDS.contains(&content.kind.as_str()) || self.has_page(&content.kind) {
            return Ok(content);
        }
        Err(phrases::error_tab_kind(Arg::Text(content.kind)))
    }

    /// ペインが何を見せているかを変える。
    pub fn set_pane_data(&self, task: TaskId, pane: u32, data: Value) -> Result<Layout, Message> {
        check_size(&data)?;
        let before = self.layout(task)?.panes().into_iter().find(|one| one.id == pane).cloned();
        let chat = before.as_ref().and_then(chat_in);
        let talks = before.is_some_and(|before| before.kind == CHAT);
        let new = data["chat"].is_null();
        let data = if talks { self.chat_content(task, data)? } else { data };
        let layout = self.arrange(task, |l| l.set_data(pane, data))?;
        if let Some(chat) = chat {
            let next = layout.panes().into_iter().find(|one| one.id == pane).and_then(chat_in);
            if let Some(next) = next.filter(|_| new) {
                self.move_draft(chat, next);
            }
            self.release_chat(task, chat, &layout);
        }
        Ok(layout)
    }

    /// 有効なプラグインのページか。
    fn has_page(&self, kind: &str) -> bool {
        let Some((plugin, id)) = kind.split_once('.') else { return false };
        self.enabled(plugin).is_some_and(|(_, manifest)| manifest.pages.iter().any(|page| page.id == id))
    }

    /// プラグインのページが使うファイルの中身。ページのある、有効なプラグインの、フォルダの中のものだけ。
    pub fn page_file(&self, plugin: &str, path: &str) -> Option<Vec<u8>> {
        let (folder, _) = self.enabled(plugin).filter(|(_, manifest)| !manifest.pages.is_empty())?;
        adapter_plugin_folder::file(&folder, path)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_page_of_a_plugin_is_a_tab_that_needs_no_shell() {
        let data = tempfile::tempdir().unwrap();
        let core = Core::open(data.path(), "/no/such/program".into(), "".into());
        let project = core.add_project(data.path().to_str().unwrap()).unwrap();
        let task = core.add_task(project.id, "a", None).unwrap().task.id;
        let run = |id: &str, args: Value| core.run(id, args);
        let key = |id: &str, args: Value| core.run(id, args).unwrap_err().key;
        let folder = data.path().join("plugins/hi");
        std::fs::create_dir_all(&folder).unwrap();
        let manifest = "id = 'hi'\n[[pages]]\nid = 'main'\ntitle = 'Main'\nfile = './a.html'\nmenu = 'tab-new'\n";
        std::fs::write(folder.join("plugin.toml"), manifest).unwrap();
        std::fs::write(folder.join("a.html"), "hello").unwrap();
        let page = json!({ "task": task, "kind": "hi.main", "data": { "a": 1 } });
        assert_eq!(key("tab.open", page.clone()), "error-tab-kind", "有効にしていない");
        assert_eq!(core.page_file("hi", "/a.html"), None);
        run("plugin.enable", json!({ "plugin": "hi" })).unwrap();
        assert_eq!(core.page_file("hi", "/a.html").as_deref(), Some(&b"hello"[..]));
        let listed = json!([{ "id": "main", "title": "Main", "file": "./a.html", "menu": "tab-new" }]);
        assert_eq!(run("plugin.list", Value::Null).unwrap()[0]["pages"], listed);
        for kind in ["hi.other", "hi", "other.main", ".", ""] {
            assert_eq!(key("tab.open", json!({ "task": task, "kind": kind })), "error-tab-kind", "{kind}");
        }

        let large = json!("a".repeat(DATA));
        assert_eq!(key("tab.open", json!({ "task": task, "kind": "hi.main", "data": large })), "error-tab-data");
        assert_eq!(core.set_pane_data(task, 1, large).unwrap_err().key, "error-tab-data");

        // 端末ホストと話せなくても、開けて、閉じられる
        std::fs::create_dir_all(data.path().join("terminals")).unwrap();
        std::fs::write(data.path().join("terminals/socket"), "").unwrap();
        assert_eq!(key("tab.open", json!({ "task": task })), "error-terminal-lost");
        let tab = run("tab.open", page).unwrap();
        let beside = run("tab.split", json!({ "tab": tab, "side": "down", "kind": "hi.main" })).unwrap();
        let tabs = run("tab.list", Value::Null).unwrap();
        let found = tabs.as_array().unwrap().iter().find(|one| one["tab"] == tab).unwrap();
        assert_eq!(
            [&found["kind"], &found["data"], &found["front"]],
            [&json!("hi.main"), &json!({ "a": 1 }), &json!(false)]
        );
        for (id, args) in [("tab.send", json!({ "tab": tab, "text": "x" })), ("tab.read", json!({ "tab": tab }))] {
            assert_eq!(key(id, args), "error-tab-not-terminal");
        }
        run("tab.close", json!({ "tab": beside })).unwrap();

        // 無効にしても、タブは残り、閉じられる
        run("plugin.disable", json!({ "plugin": "hi" })).unwrap();
        assert_eq!(run("tab.list", Value::Null).unwrap().as_array().unwrap().len(), 2);
        assert_eq!(core.page_file("hi", "/a.html"), None);
        run("tab.close", json!({ "tab": tab })).unwrap();
        assert_eq!(run("tab.list", Value::Null).unwrap().as_array().unwrap().len(), 1);
    }
}
