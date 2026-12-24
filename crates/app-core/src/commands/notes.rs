//! ブラウザーのページに付けるメモと、エージェントへの渡し方。メモは、ペインの data の `notes` に持つので、開き直しても残る。

use std::path::PathBuf;

use browser::PageId;
use kernel::{Arg, Message};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{Ask, Change, DONE, page::quote};
use crate::{
    Core,
    errors::host_error,
    panes::{CHAT, TERMINAL, check_size},
    phrases,
};

/// 要素を作った、元のファイルの場所を探すもの。
const SOURCE: &str = include_str!("source.js");

/// メモ 1 件。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Note {
    pub id: u32,
    pub text: String,
    pub kind: Kind,
    /// 要素を指すもの。ページを読み直しても、これで探し直す
    pub selector: String,
    /// 画面に出す、要素の短い呼び方（`button#go.primary`）
    pub label: String,
}

/// エージェントにしてほしいこと。
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// 直す
    #[default]
    Change,
    /// 答える
    Ask,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Inspect {
    tab: String,
    target: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Add {
    tab: String,
    target: String,
    text: String,
    #[serde(default)]
    kind: Kind,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OfPage {
    tab: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Remove {
    tab: String,
    /// 無ければ、全部
    note: Option<u32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Give {
    tab: String,
    /// エージェントのいるタブ
    to: String,
    /// メモのほかに、添えるもの
    text: Option<String>,
    file: Option<PathBuf>,
}

/// ペインの data にあるメモ。CLI からは何でも渡せるので、読めないものは飛ばす。
fn notes_in(data: &Value) -> Vec<Note> {
    let all = data["notes"].as_array().into_iter().flatten();
    all.filter_map(|note| serde_json::from_value(note.clone()).ok()).collect()
}

impl Core {
    /// メモの操作。
    pub(super) fn note_command(&self, action: &str, ask: Ask) -> Result<Value, Message> {
        match action {
            "inspect" => {
                let Inspect { tab, target } = ask.read()?;
                let page = self.ready_page(&tab)?;
                let seen = self.element(page, &target)?;
                Ok(self.from_page(page, &seen)?.into())
            }
            "note" => {
                let Add { tab, target, text, kind } = ask.read()?;
                let page = self.ready_page(&tab)?;
                let found = self.in_page(page, "describe", json!([target]))?;
                let [selector, label] =
                    ["selector", "label"].map(|key| found[key].as_str().unwrap_or_default().to_owned());
                let mut id = 0;
                self.change_notes(page, |notes| {
                    id = notes.iter().map(|note| note.id).max().unwrap_or_default() + 1;
                    notes.push(Note { id, text: text.trim().into(), kind, selector, label });
                })?;
                Ok(id.into())
            }
            "unnote" => {
                let Remove { tab, note } = ask.read()?;
                self.change_notes(self.page_tab(&tab)?, |notes| {
                    notes.retain(|one| note.is_some_and(|id| one.id != id))
                })?;
                DONE
            }
            "notes" => {
                let page = self.ready_page(&ask.read::<OfPage>()?.tab)?;
                let notes = self.notes(page)?;
                if notes.is_empty() { DONE } else { Ok(self.letter(page, &notes, None, None)?.into()) }
            }
            "give" => {
                let Give { tab, to, text, file } = ask.read()?;
                let page = self.ready_page(&tab)?;
                let notes = self.notes(page)?;
                if notes.is_empty() && text.is_none() && file.is_none() {
                    return Err(phrases::error_page_no_notes());
                }
                self.hand(&to, &self.letter(page, &notes, text, file)?)?;
                // 渡している間に足したものは、残す
                self.change_notes(page, |left| left.retain(|one| !notes.contains(one)))?;
                DONE
            }
            _ => self.page_command(action, ask),
        }
    }

    fn notes(&self, PageId { task, pane }: PageId) -> Result<Vec<Note>, Message> {
        let layout = self.layout(task)?;
        Ok(layout.panes().iter().find(|one| one.id == pane).map(|one| notes_in(&one.data)).unwrap_or_default())
    }

    fn change_notes(&self, PageId { task, pane }: PageId, change: impl FnOnce(&mut Vec<Note>)) -> Result<(), Message> {
        let mut kept = Ok(());
        self.arrange(task, |layout| {
            let data = layout.panes().iter().find(|one| one.id == pane).map(|one| one.data.clone());
            let mut data = data.filter(Value::is_object).unwrap_or_else(|| json!({}));
            let mut notes = notes_in(&data);
            change(&mut notes);
            data["notes"] = json!(notes);
            kept = check_size(&data);
            if kept.is_ok() {
                layout.set_data(pane, data);
            }
        })?;
        kept?;
        self.tell(Change::Layout { task });
        Ok(())
    }

    /// 要素の、エージェントに渡すこと。
    fn element(&self, page: PageId, target: &str) -> Result<String, Message> {
        let found = self.in_page(page, "describe", json!([target]))?;
        let text = |key: &str| found[key].as_str().unwrap_or_default().to_owned();
        let selector = text("selector");
        let script = format!("({SOURCE})({})", json!(selector));
        let source = self.browser.engine().run(page, &script).ok();
        let source = source.as_ref().and_then(Value::as_str).map(|source| source.chars().take(300).collect());
        let styles = found["styles"].as_object().into_iter().flatten();
        let styles: Vec<_> =
            styles.map(|(name, value)| format!("{name}: {}", value.as_str().unwrap_or_default())).collect();
        let all = [
            ("element", text("label")),
            ("role", text("role")),
            ("name", text("name")),
            ("selector", selector),
            ("source", source.unwrap_or_default()),
            ("styles", styles.join("; ")),
            ("html", text("html")),
        ];
        let lines: Vec<_> =
            all.iter().filter(|(_, value)| !value.is_empty()).map(|(key, value)| format!("{key}: {value}")).collect();
        Ok(lines.join("\n"))
    }

    /// エージェントに渡す文。頼みごとは利用者の言葉で、ページにあったものは、囲んで添える。
    fn letter(
        &self,
        page: PageId,
        notes: &[Note],
        text: Option<String>,
        file: Option<PathBuf>,
    ) -> Result<String, Message> {
        let picture = |path: &str| self.text(&phrases::page_picture(Arg::Text(path.into())));
        let mut all: Vec<String> = text.filter(|text| !text.trim().is_empty()).into_iter().collect();
        all.extend(file.map(|file| picture(&file.display().to_string())));
        all.push(self.from_page(page, "")?);
        for (number, Note { text, kind, selector, label, .. }) in (1..).zip(notes) {
            let kind = match kind {
                Kind::Change => phrases::page_note_change(),
                Kind::Ask => phrases::page_note_ask(),
            };
            all.push(format!("{number}. {}: {text}", self.text(&kind)));
            // もう無い要素（ほかのページに移った）は、付けたときの呼び方だけを渡す
            let seen =
                self.element(page, selector).unwrap_or_else(|_| format!("element: {label}\nselector: {selector}"));
            all.push(quote(&seen));
            let shot = self.shoot_element(page, selector).and_then(|png| self.keep_file(&png, None, "png"));
            all.extend(shot.ok().as_ref().and_then(Value::as_str).map(picture));
        }
        Ok(all.join("\n"))
    }

    /// エージェントに渡す。ターミナルは、エージェントが動いているものだけ（シェルに打つと、ページの文字がコマンドになる）。
    fn hand(&self, to: &str, text: &str) -> Result<(), Message> {
        let terminal = self.tab(to)?;
        let nobody = || phrases::error_page_nobody(Arg::Text(to.into()));
        let layout = self.layout(terminal.task)?;
        let kind = layout.panes().iter().find(|pane| pane.id == terminal.number).map(|pane| pane.kind.clone());
        match kind.as_deref() {
            Some(CHAT) => self.run("chat.send", json!({ "chat": to, "text": text })).map(drop),
            Some(TERMINAL) => {
                let front = self.terminals.front(terminal).map_err(host_error)?;
                front.command.filter(|command| self.is_agent(command)).ok_or_else(nobody)?;
                self.paste_into(terminal, to, text)
            }
            _ => Err(nobody()),
        }
    }

    /// 有効なプラグインが、会話の相手として宣言しているプログラムか。
    fn is_agent(&self, command: &str) -> bool {
        let on = self.load_config().config.plugins.enabled;
        let agents = self.installed().into_iter().filter(|plugin| on.contains(&plugin.id));
        let mut agents = agents.filter_map(|plugin| plugin.manifest.ok()).filter(|plugin| plugin.agent_run.is_some());
        agents.any(|plugin| plugin.programs.iter().any(|program| program == command))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_stay_with_the_tab_and_unreadable_ones_are_skipped() {
        let data = tempfile::tempdir().unwrap();
        let core = Core::open(data.path(), "/no/such/program".into(), "".into());
        let project = core.add_project(data.path().to_str().unwrap()).unwrap();
        let task = core.add_task(project.id, "a", None).unwrap().task.id;
        let note = |id: u32, text: &str| Note {
            id,
            text: text.into(),
            kind: Kind::Ask,
            selector: "#a".into(),
            label: "p#a".into(),
        };
        let mut saved = json!([note(1, "一"), note(2, "二")]);
        saved.as_array_mut().unwrap().push(json!({ "id": "x" }));
        let shown = json!({ "task": task, "kind": "browser", "data": { "url": "a.example", "notes": saved } });
        let tab = core.run("tab.open", shown).unwrap();
        let page = core.page_tab(tab.as_str().unwrap()).unwrap();
        assert_eq!(core.notes(page).unwrap(), [note(1, "一"), note(2, "二")]);
        core.run("browser.unnote", json!({ "tab": tab, "note": 1 })).unwrap();
        assert_eq!(core.notes(page).unwrap(), [note(2, "二")]);
        let refused = core.change_notes(page, |notes| notes.push(note(3, &"長".repeat(30_000)))).unwrap_err();
        assert_eq!((refused.key, core.notes(page).unwrap().len()), ("error-tab-data", 1));
        // ターミナルに渡せるのは、エージェントが動いているものだけ
        let shell = format!("{}.1", task.0);
        assert!(core.hand(&shell, "rm -rf /").is_err());
        assert_eq!(core.hand(tab.as_str().unwrap(), "x").unwrap_err().key, "error-page-nobody");
        core.run("browser.unnote", json!({ "tab": tab })).unwrap();
        assert_eq!(core.notes(page).unwrap(), []);
    }
}
