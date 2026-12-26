//! アプリの中のブラウザー。

use browser::{Act, PageId};
use kernel::{Arg, Message, TaskId};
use layout::{Content, Group, Layout, Side};
use serde::Deserialize;
use serde_json::{Value, json};
use terminal::TerminalId;

use super::{Ask, DONE};
use crate::{
    Core,
    errors::{store_error, task_error},
    events::By,
    panes::BROWSER,
    phrases,
    web::{PRIVATE, Page, lasts},
};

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
    /// このタブの横に分けて開く。もう横にブラウザーがあれば、そこで開く
    beside: Option<String>,
    /// プロファイルの ID か、`private`。無ければ、設定したもの
    profile: Option<String>,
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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Answer {
    tab: String,
    answer: YesNo,
    /// 入力の欄（prompt）に入れるもの
    text: Option<String>,
    /// カメラや別のアプリなら、次から聞かずに、同じ答えにする
    #[serde(default)]
    always: bool,
    /// 何番目に聞いたことへの答えか。無ければ、今聞いていること
    turn: Option<u32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct History {
    /// 新しいものから、いくつ
    count: Option<u32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Forget {
    /// これだけ。無ければ、全部
    url: Option<String>,
    /// これから後に見たもの（UNIX 時間の秒）
    since: Option<i64>,
}

#[derive(Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum YesNo {
    Yes,
    No,
}

/// 新しいタブの、ペインの data。`url` は、開き直せるものだけを残す。どこにも残さないタブのものは、書かない。
fn page_data(url: &str, profile: &str) -> Value {
    json!({ "url": if lasts(url) && profile != PRIVATE { url } else { "" }, "profile": profile })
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
                let by = ask.by;
                let Open { task, url, beside, profile } = ask.read()?;
                self.tasks()?.folder(task).map_err(task_error)?;
                let url = self.address(&url)?;
                let profile = profile.unwrap_or_else(|| self.usual_profile(task));
                self.usable_profile(&profile)?;
                if let Some(beside) = beside {
                    return self.open_beside(&beside, &url, &profile, by);
                }
                // 見せる前から読み込む。続けて、中を読めるように
                let page = self.open_page(task, &url, &profile, by, |page| self.load_page(page, &url))?;
                Ok(crate::web::name(page).into())
            }
            "go" => {
                let Go { tab, url } = ask.read()?;
                let page = self.page_tab(&tab)?;
                self.load_page(page, &self.address(&url)?);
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
                    None => self.load_page(page, &url),
                }
                DONE
            }
            "answer" => {
                let Answer { tab, answer, text, always, turn } = ask.read()?;
                let (page, yes) = (self.page_tab(&tab)?, answer == YesNo::Yes);
                let asking = self.browser.state(page).and_then(|state| state.asking);
                if let Some(asking) = asking.filter(|asking| turn.is_none_or(|turn| turn == asking.turn)) {
                    if always {
                        self.remember(page, &asking, yes)?;
                    }
                    self.browser.answer(page, asking.turn, yes, text);
                }
                DONE
            }
            "history" => {
                let History { count } = ask.read()?;
                Ok(json!(self.records()?.visits(count.unwrap_or(100)).map_err(store_error)?))
            }
            "forget" => {
                let Forget { url, since } = ask.read()?;
                self.records()?.forget_visits(since.unwrap_or_default(), url.as_deref()).map_err(store_error)?;
                DONE
            }
            _ => self.download_command(action, ask),
        }
    }

    pub(super) fn turn_page(&self, ask: Ask, act: Act) -> Result<Value, Message> {
        let page = self.page_tab(&ask.read::<OfPage>()?.tab)?;
        self.browser.act(page, act);
        DONE
    }

    fn pages_in(&self, task: TaskId, layout: &Layout) -> Vec<Page> {
        let panes = layout.panes().into_iter().filter(|pane| pane.kind == BROWSER);
        panes.map(|pane| self.page_of(PageId { task, pane: pane.id }, &pane.data)).collect()
    }

    pub(super) fn page_now(&self, page: PageId) -> Result<Page, Message> {
        let layout = self.layout(page.task)?;
        let data = layout.panes().iter().find(|pane| pane.id == page.pane).map(|pane| pane.data.clone());
        Ok(self.page_of(page, &data.unwrap_or_default()))
    }

    /// 名前の指す、ブラウザーのタブ。
    pub(super) fn page_tab(&self, name: &str) -> Result<PageId, Message> {
        let found = self.tab(name)?;
        let page = PageId { task: found.task, pane: found.number };
        self.is_page(page).then_some(page).ok_or_else(|| phrases::error_tab_not_browser(Arg::Text(name.into())))
    }

    /// `beside` のタブの横に開く。同じグループにブラウザーがあれば、そこで開く（リンクを押すたびに、分けていかないように）。
    fn open_beside(&self, beside: &str, url: &str, profile: &str, by: &By) -> Result<Value, Message> {
        let TerminalId { task, number } = self.tab(beside)?;
        let layout = self.layout(task)?;
        let group = layout.groups.iter().map(Group::panes).find(|panes| panes.iter().any(|pane| pane.id == number));
        let same = |data: &Value| data["profile"].as_str().unwrap_or_default() == profile;
        let mut others = group.into_iter().flatten().filter(|pane| pane.kind == BROWSER && pane.id != number);
        let there = others.find(|pane| same(&pane.data));
        let page = match there {
            Some(pane) => PageId { task, pane: pane.id },
            None => {
                let content = Content { kind: BROWSER.into(), data: page_data(url, profile) };
                let split = |layout: &mut Layout, new| layout.split(number, Side::Right, new);
                let name = self.open_behind(task, beside, Some(content), by, split)?;
                self.page_tab(name.as_str().unwrap_or_default())?
            }
        };
        self.load_page(page, url);
        Ok(crate::web::name(page).into())
    }

    /// 後ろに新しいタブを開き、`start` でページを動かす。`url` は、`address` を通したものか、ページが開いたもの。
    pub(crate) fn open_page(
        &self,
        task: TaskId,
        url: &str,
        profile: &str,
        by: &By,
        start: impl FnOnce(PageId),
    ) -> Result<PageId, Message> {
        let content = Content { kind: BROWSER.into(), data: page_data(url, profile) };
        let name = self.open_behind(task, "", Some(content), by, Layout::add)?;
        let opened = self.tab(name.as_str().unwrap_or_default())?;
        let page = PageId { task, pane: opened.number };
        start(page);
        Ok(page)
    }
}
