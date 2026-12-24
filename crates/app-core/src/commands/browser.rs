//! アプリの中のブラウザー。

use browser::{Act, PageId};
use kernel::{Arg, Message, TaskId};
use layout::Layout;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Ask, DONE};
use crate::{Core, errors::task_error, panes::BROWSER, phrases, web::Page};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct List {
    task: Option<TaskId>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Open {
    task: TaskId,
    url: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Go {
    tab: String,
    url: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OfPage {
    tab: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reload {
    tab: String,
    /// 貯めたもの（キャッシュ）を使わない
    #[serde(default)]
    fresh: bool,
}

impl Core {
    pub(super) fn browser_command(&self, action: &str, ask: Ask) -> Result<Value, Message> {
        match action {
            "list" => {
                let List { task } = ask.read()?;
                let tasks = self.board()?.tasks.into_iter().map(|t| t.id).filter(|id| task.is_none_or(|t| t == *id));
                // 読めないタスクは、飛ばす
                let layouts = tasks.filter_map(|task| Some((task, self.layout(task).ok()?)));
                Ok(layouts.flat_map(|(task, layout)| self.pages_in(task, &layout)).map(|page| json!(page)).collect())
            }
            "open" => {
                let Open { task, url } = ask.read()?;
                self.tasks()?.folder(task).map_err(task_error)?;
                let url = self.address(&url)?;
                // 見せる前から読み込む。続けて、中を読めるように
                let page = self.open_page(task, &url, |page| self.browser.load(page, &url))?;
                Ok(crate::web::name(page).into())
            }
            "go" => {
                let Go { tab, url } = ask.read()?;
                let page = self.page_tab(&tab)?;
                self.browser.load(page, &self.address(&url)?);
                DONE
            }
            "back" => self.turn_page(ask, Act::Back),
            "forward" => self.turn_page(ask, Act::Forward),
            "stop" => self.turn_page(ask, Act::Stop),
            "reload" => {
                let Reload { tab, fresh } = ask.read()?;
                let page = self.page_tab(&tab)?;
                let Page { url, .. } = self.page_now(page)?;
                match self.browser.state(page) {
                    Some(_) => self.browser.act(page, if fresh { Act::Refresh } else { Act::Reload }),
                    None if url.is_empty() => {}
                    None => self.browser.load(page, &url),
                }
                DONE
            }
            _ => ask.unknown(),
        }
    }

    fn turn_page(&self, ask: Ask, act: Act) -> Result<Value, Message> {
        let page = self.page_tab(&ask.read::<OfPage>()?.tab)?;
        self.browser.act(page, act);
        DONE
    }

    fn pages_in(&self, task: TaskId, layout: &Layout) -> Vec<Page> {
        let panes = layout.panes().into_iter().filter(|pane| pane.kind == BROWSER);
        panes.map(|pane| self.page_of(PageId { task, pane: pane.id }, &pane.data)).collect()
    }

    fn page_now(&self, page: PageId) -> Result<Page, Message> {
        let layout = self.layout(page.task)?;
        let data = layout.panes().iter().find(|pane| pane.id == page.pane).map(|pane| pane.data.clone());
        Ok(self.page_of(page, &data.unwrap_or_default()))
    }

    /// 名前の指す、ブラウザーのタブ。
    fn page_tab(&self, name: &str) -> Result<PageId, Message> {
        let found = self.tab(name)?;
        let layout = self.layout(found.task)?;
        let here = layout.panes().iter().any(|pane| pane.id == found.number && pane.kind == BROWSER);
        let page = PageId { task: found.task, pane: found.number };
        here.then_some(page).ok_or_else(|| phrases::error_tab_not_browser(Arg::Text(name.into())))
    }

    /// 後ろに新しいタブを開き、`start` でページを動かす。`url` は、`address` を通したもの。
    pub(crate) fn open_page(&self, task: TaskId, url: &str, start: impl FnOnce(PageId)) -> Result<PageId, Message> {
        let content = self.web_content(json!({ "url": url }))?;
        let name = self.open_behind(task, "", Some(content), Layout::add)?;
        let opened = self.tab(name.as_str().unwrap_or_default())?;
        let page = PageId { task, pane: opened.number };
        start(page);
        Ok(page)
    }
}
