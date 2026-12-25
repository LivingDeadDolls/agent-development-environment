//! 右のサイドパネル。

use kernel::{Arg, Message};
use layout::Panel;
use serde::Deserialize;
use serde_json::Value;

use super::{Ask, Change, DONE, Nothing};
use crate::{Core, phrases};

/// 標準の中身。足すときは、画面の表（ui/src/App.svelte の views）にも、同じ名前で足す。
/// 「.」の入ったものは、プラグインのページ（`<プラグイン>.<ページ>`）。
const VIEWS: &[&str] = &["files", "search", "changes", "outline", "ports"];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Open {
    /// 中身の名前（`VIEWS`）
    view: String,
}

impl Core {
    /// 有効なプラグインの、サイドパネルに出すページか。
    fn has_panel_page(&self, view: &str) -> bool {
        let Some((plugin, id)) = view.split_once('.') else { return false };
        let shown = |page: &plugin::Page| page.id == id && page.menu == Some(plugin::Menu::Panel);
        self.enabled(plugin).is_some_and(|(_, manifest)| manifest.pages.iter().any(shown))
    }

    pub(super) fn panel_command(&self, action: &str, ask: Ask) -> Result<Value, Message> {
        let panel = match action {
            "open" => {
                let Open { view } = ask.read()?;
                if !VIEWS.contains(&view.as_str()) && !self.has_panel_page(&view) {
                    return Err(phrases::error_panel_unknown(Arg::Text(VIEWS.join(", ")), Arg::Text(view)));
                }
                Panel { open: true, view, ..self.panel()? }
            }
            "close" => {
                let Nothing {} = ask.read()?;
                Panel { open: false, ..self.panel()? }
            }
            _ => return ask.unknown(),
        };
        self.set_panel(&panel)?;
        self.tell(Change::Panel);
        DONE
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn the_panel_is_opened_and_closed_by_name_and_keeps_its_width() {
        let data = tempfile::tempdir().unwrap();
        let core = Core::open(data.path(), "/no/such/program".into(), "".into());
        assert!(!core.panel().unwrap().open, "初めは、しまってある");
        core.set_panel(&Panel { width: 444, ..Panel::default() }).unwrap();
        core.run("panel.open", json!({ "view": "files" })).unwrap();
        assert_eq!(core.panel(), Ok(Panel { open: true, width: 444, view: "files".into(), ..Panel::default() }));
        core.run("panel.close", Value::Null).unwrap();
        assert_eq!(core.panel(), Ok(Panel { width: 444, view: "files".into(), ..Panel::default() }));
        assert_eq!(core.run("panel.open", json!({ "view": "typo" })).unwrap_err().key, "error-panel-unknown");
    }
}
