//! アプリの中のブラウザーを、ペインの並び・画面・CLI につなぐ。

use std::{
    ffi::c_void,
    path::Path,
    sync::{
        PoisonError,
        mpsc::{Receiver, RecvTimeoutError},
    },
    time::{Duration, Instant, SystemTime},
};

use browser::{Act, Asking, Hole, News, PageId, Progress, Question, Rect, Refused, Saving, Shot, State, Store};
use kernel::{Arg, Message, TaskId};
use layout::Content;
use serde::Serialize;
use serde_json::{Value, json};

use crate::{
    Change, Core, commands,
    errors::{page_error, page_miss, store_error},
    events::By,
    panes::{BROWSER, check_size},
    phrases,
};

/// どこにも残さないタブの、ペインの data の `profile`。
pub(crate) const PRIVATE: &str = "private";

/// 撮ったものを残しておく時間。
const KEPT: Duration = Duration::from_secs(7 * 24 * 60 * 60);
/// これだけ見ていないページは、休ませる。
const IDLE: Duration = Duration::from_secs(4 * 60 * 60);
/// 休ませるものを探す間隔。
const EVERY: Duration = Duration::from_secs(60);

/// ページの今。画面と CLI に、この形で出す。
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Page {
    /// タブの名前（`<タスク>.<ペイン>`）
    pub tab: String,
    pub url: String,
    pub title: String,
    pub loading: bool,
    /// 読み込みの進み（%）
    pub progress: u8,
    pub back: bool,
    pub forward: bool,
    /// 開けない理由
    pub problem: Option<Message>,
    /// ページが聞いていること（確認など）。答えるまで、ページは止まっている
    pub asking: Option<Asking>,
    /// 音を出しているか、消しているか
    pub sound: bool,
    pub muted: bool,
    /// 拡大率（%）
    pub zoom: u32,
    /// 別の窓に出している
    pub apart: bool,
    /// どこにも残さないタブ
    pub private: bool,
}

/// 撮った画像。`url` は、画面に出すもの。
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Picture {
    pub file: String,
    pub url: String,
}

/// リンクの先のページの、題と説明と画像（画面に出せる URL）。
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LinkPreview {
    pub title: String,
    pub detail: String,
    pub image: Option<String>,
}

/// ページで起きたこと。画面が受け取る。
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum PageNews {
    State(Page),
    /// キーボードを受け取るページが替わった。null なら、画面
    Focus {
        tab: Option<String>,
    },
    /// CLI が、ページを操作した。場所は、見えている所の左上から、ページの px（キーと文字には無い）
    Acted {
        tab: String,
        at: Option<(f64, f64)>,
    },
    /// マウスを乗せたリンクの行き先。離れたら null
    Hover {
        tab: String,
        link: Option<String>,
    },
    /// ダウンロードが進んだか、終わった
    Saving(Saving),
    /// 閉じたか、休ませた
    Gone {
        tab: String,
    },
}

pub(crate) fn name(PageId { task, pane }: PageId) -> String {
    commands::name(terminal::TerminalId { task, number: pane })
}

/// ペインの data に残してある文字。
fn kept(data: &Value, key: &str) -> String {
    data[key].as_str().unwrap_or_default().into()
}

/// アプリを開き直しても、また開けるもの。ページが作ったもの（`blob:`）と空の窓は、そのタブと一緒に無くなる。
pub(crate) fn lasts(url: &str) -> bool {
    url.starts_with("http://") || url.starts_with("https://")
}

impl Core {
    /// ページを、画面（Tauri の webview）の下に敷けるようにする。画面のスレッドで、起動のときに 1 回だけ呼ぶ。
    ///
    /// # Safety
    /// `screen` は、窓に入っている WKWebView。
    pub unsafe fn attach_browser(&self, screen: *mut c_void) {
        // SAFETY: 呼ぶ側が約束している
        unsafe { self.webkit.attach(screen) }
    }

    /// ページで起きたことを受け取り、保存して、画面に知らせる。アプリが終わるまで戻らない。
    pub fn serve_pages(&self, tell: impl Fn(PageNews)) {
        self.forget_shots();
        let news: Option<Receiver<News>> = self.page_news.lock().unwrap_or_else(PoisonError::into_inner).take();
        let Some(news) = news else { return };
        let mut looked = Instant::now();
        loop {
            // 知らせを出し続けるページがあっても、ほかのページを休ませる
            if looked.elapsed() >= EVERY {
                self.rest_pages();
                looked = Instant::now();
            }
            let one = match news.recv_timeout(EVERY) {
                Ok(one) => one,
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => return,
            };
            match one {
                News::State(page, state) => {
                    let before = self.browser.state(page).unwrap_or_default();
                    let Some(changed) = self.browser.heard(page, &state) else { continue };
                    if browser::origin(&before.url) != browser::origin(&state.url) {
                        self.wear(page);
                    }
                    if changed {
                        self.keep_page(page, &state);
                    }
                    // 前に決めたことは、聞かずに答える
                    if let Some(asking) = &state.asking
                        && let Some(yes) = self.remembered(page, asking)
                    {
                        self.browser.answer(page, asking.turn, yes, None);
                        continue;
                    }
                    // 答える札は、アプリの画面に出る
                    if state.apart && state.asking.is_some() {
                        self.browser.act(page, Act::Together);
                    }
                    tell(PageNews::State(self.page(page, state)));
                }
                News::Focus(page) => tell(PageNews::Focus { tab: page.map(name) }),
                News::Open { from, url, behind, made } => self.open_from(from, &url, behind, made),
                News::Acted { page, at } => tell(PageNews::Acted { tab: name(page), at }),
                News::Closed { page, opener } => self.close_from(page, opener),
                News::Hover { page, link } => tell(PageNews::Hover { tab: name(page), link }),
                News::Gone(page) => tell(PageNews::Gone { tab: name(page) }),
                News::Saving { page, saving } => {
                    let done = match saving.now {
                        Progress::Done => Some(true),
                        Progress::Failed => Some(false),
                        Progress::Going | Progress::Stopped => None,
                    };
                    if let (Some(page), Some(done)) = (page, done) {
                        self.tell_download(page, &saving.file, done);
                    }
                    let mut all = self.savings();
                    match all.iter_mut().find(|one| one.id == saving.id) {
                        Some(one) => *one = saving.clone(),
                        None => all.push(saving.clone()),
                    }
                    drop(all);
                    tell(PageNews::Saving(saving));
                }
            }
        }
    }

    /// しばらく見ていないページを止めて、メモリを空ける。次に見せたときに、読み込み直す。
    /// 音を出しているもの、打ちかけの欄があるもの、サインインが消えるものは、そのままにする。
    fn rest_pages(&self) {
        for page in self.browser.idle(IDLE) {
            // 調べるだけでも、ページは起きる。残すものは、次に調べるまで、また同じだけ待つ
            self.browser.touch(page);
            let State { sound, asking, .. } = self.browser.state(page).unwrap_or_default();
            let busy = sound || asking.is_some() || self.store_of(page) == Store::Private;
            if !busy && self.browser.engine().ask(page, "unsaved", json!([])) == Ok(json!(false)) {
                self.browser.close(page);
            }
        }
    }

    /// 覚えられる頼みごとの名前。毎回聞くもの（confirm など）なら、空。
    fn wishes(Asking { question, text, .. }: &Asking) -> Vec<String> {
        match question {
            Question::Camera => vec!["camera".into()],
            Question::Microphone => vec!["microphone".into()],
            Question::Both => vec!["camera".into(), "microphone".into()],
            Question::App => vec![text.clone()],
            Question::Alert | Question::Confirm | Question::Prompt | Question::Login => vec![],
        }
    }

    /// 許してよいかを聞いているか。
    pub(crate) fn is_wish(asking: &Asking) -> bool {
        !Self::wishes(asking).is_empty()
    }

    /// 答えを覚えてよいか。
    fn can_remember(&self, page: PageId, asking: &Asking) -> bool {
        Self::is_wish(asking) && !asking.origin.is_empty() && self.store_of(page) != Store::Private
    }

    /// 前に決めたこと。頼みごとの全部を決めてあるときだけ。
    fn remembered(&self, page: PageId, asking: &Asking) -> Option<bool> {
        let wishes = Self::wishes(asking);
        if !self.can_remember(page, asking) {
            return None;
        }
        let site = self.records().ok()?.site(&asking.origin).ok()?;
        let all: Option<Vec<_>> = wishes.iter().map(|wish| site.allows.get(wish).copied()).collect();
        all.map(|all| all.into_iter().all(|yes| yes))
    }

    /// 次から聞かずに、同じ答えにする。
    pub(crate) fn remember(&self, page: PageId, asking: &Asking, yes: bool) -> Result<(), Message> {
        let wishes = Self::wishes(asking);
        if !self.can_remember(page, asking) {
            return Ok(());
        }
        let records = self.records()?;
        let mut site = records.site(&asking.origin).map_err(store_error)?;
        site.allows.extend(wishes.into_iter().map(|wish| (wish, yes)));
        records.save_site(&asking.origin, &site).map_err(store_error)
    }

    /// 撮ったものは、エージェントに渡すためのもの。古いものを消す。
    fn forget_shots(&self) {
        let old = |file: &std::fs::DirEntry| {
            let made = file.metadata().and_then(|meta| meta.modified()).ok();
            made.and_then(|made| made.elapsed().ok()).is_some_and(|age| age > KEPT)
        };
        for file in std::fs::read_dir(&self.shots).into_iter().flatten().flatten().filter(old) {
            let _ = std::fs::remove_file(file.path());
        }
    }

    fn page(&self, page: PageId, state: State) -> Page {
        let State { url, title, loading, progress, back, forward, problem, mut asking, sound, muted, apart } = state;
        let (problem, zoom) = (problem.map(page_error), self.look_of(page, &url).zoom);
        let private = self.store_of(page) == Store::Private;
        // 覚えられないものは、画面が、覚えるかを聞かない
        if let Some(asking) = asking.as_mut()
            && !self.can_remember(page, asking)
        {
            asking.origin.clear();
        }
        Page {
            tab: name(page),
            url,
            title,
            loading,
            progress,
            back,
            forward,
            problem,
            asking,
            sound,
            muted,
            zoom,
            apart,
            private,
        }
    }

    /// ペインの data。無ければ null。
    pub(crate) fn kept_data(&self, PageId { task, pane }: PageId) -> Value {
        let layout = self.layout(task).unwrap_or_default();
        layout.panes().iter().find(|one| one.id == pane).map(|one| one.data.clone()).unwrap_or_default()
    }

    /// ペインの data を変える。大きすぎれば、変えずに断る。
    pub(crate) fn change_data(
        &self,
        PageId { task, pane }: PageId,
        change: impl FnOnce(&mut Value),
    ) -> Result<(), Message> {
        let mut kept = Ok(());
        self.arrange(task, |layout| {
            let data = layout.panes().iter().find(|one| one.id == pane).map(|one| one.data.clone());
            let mut data = data.filter(Value::is_object).unwrap_or_else(|| json!({}));
            change(&mut data);
            kept = check_size(&data);
            if kept.is_ok() {
                layout.set_data(pane, data);
            }
        })?;
        kept
    }

    /// 開き直しても残るように、ペインに書いておく。書けなくても、次に開いたときに前の URL に戻るだけなので、知らせない。
    fn keep_page(&self, page: PageId, State { url, title, loading, problem, .. }: &State) {
        if !lasts(url) || self.store_of(page) == Store::Private {
            return;
        }
        let write = |data: &mut Value| {
            data["url"] = url.as_str().into();
            data["title"] = title.as_str().into();
        };
        if let Err(e) = self.change_data(page, write) {
            log::error!("could not keep an address: {}", e.key);
        }
        if *loading || problem.is_some() {
            return;
        }
        let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_secs();
        if let Err(e) = self.records().and_then(|all| all.visit(url, title, now as i64).map_err(store_error)) {
            log::error!("could not keep a visit: {}", e.key);
        }
    }

    /// 読み込む。動いていなければ、残してある見え方で動かす。
    pub(crate) fn load_page(&self, page: PageId, url: &str) {
        self.browser.load(page, url, self.store_of(page), self.look_of(page, url));
    }

    /// 打たれたものを、開く URL にする。
    pub(crate) fn address(&self, typed: &str) -> Result<String, Message> {
        let search = self.load_config().config.browser.search;
        browser::address(typed, &search).map_err(|Refused| phrases::error_browser_address(Arg::Text(typed.into())))
    }

    /// ペインに入れる、ブラウザーの中身。URL が無ければ、設定した初めのページか、何も開いていないもの。
    pub(crate) fn web_content(&self, task: TaskId, data: Value) -> Result<Content, Message> {
        let mut data = if data.is_object() { data } else { json!({}) };
        let url = match kept(&data, "url") {
            url if url.is_empty() => self.load_config().config.browser.home,
            url => url,
        };
        if data["profile"].is_null() {
            let profile = self.usual_profile(task);
            if !profile.is_empty() {
                data["profile"] = profile.into();
            }
        }
        self.usable_profile(&kept(&data, "profile"))?;
        if !url.is_empty() {
            data["url"] = self.address(&url)?.into();
        }
        Ok(Content { kind: BROWSER.into(), data })
    }

    /// ページが頼んだタブを、隣に開く。
    fn open_from(&self, from: PageId, url: &str, behind: bool, made: Option<u32>) {
        // 開いた元と同じ、Cookie などを使う。元のプロファイルを消してあれば、元と同じに、残さないものにする
        let profile = match self.store_of(from) {
            Store::Private => PRIVATE.into(),
            _ => kept(&self.kept_data(from), "profile"),
        };
        let opened = self.open_page(from.task, url, &profile, &By::default(), |page| match made {
            Some(made) => {
                self.browser.adopt(made, page, url);
                self.wear(page);
            }
            None => self.load_page(page, url),
        });
        match opened {
            // 見ていないページ（CLI が操作しているなど）が開いたものは、前に出さない
            Ok(page) if !behind && self.in_front(from) => {
                if self.focus_pane(page.task, page.pane).is_ok() {
                    self.tell(Change::Layout { task: page.task });
                }
            }
            Ok(_) => {}
            Err(e) => {
                log::error!("could not open a tab for a page: {}", e.key);
                made.into_iter().for_each(|made| self.browser.refuse(made));
            }
        }
    }

    /// 前に出ているグループの中にあるか。
    fn in_front(&self, PageId { task, pane }: PageId) -> bool {
        let layout = self.layout(task).unwrap_or_default();
        let front = layout.groups.iter().find(|group| Some(group.id) == layout.active);
        front.is_some_and(|group| group.panes().iter().any(|one| one.id == pane))
    }

    /// ページが開いたタブが、自分を閉じた。使っていたなら、開いた元のタブに戻る。
    fn close_from(&self, page: PageId, opener: PageId) {
        // 元のタブが無ければ、閉じない。隣のタブが前に出て、打っている続きが、そこに入る
        if !self.is_page(page) || !self.is_page(opener) {
            return;
        }
        let layout = self.layout(page.task).unwrap_or_default();
        let front = layout.groups.iter().find(|group| Some(group.id) == layout.active);
        if front.is_some_and(|group| group.focused == page.pane) {
            let _ = self.focus_pane(opener.task, opener.pane);
        }
        if self.close_pane(page.task, page.pane).is_ok() {
            self.tell(Change::Layout { task: page.task });
        }
    }

    /// ダウンロードが終わったことを、知らせの設定に沿って出す。
    fn tell_download(&self, page: PageId, file: &Path, done: bool) {
        let title = if done { phrases::browser_downloaded() } else { phrases::browser_download_failed() };
        let detail = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
        if let Err(e) = self.show_notice(page.task, &name(page), self.text(&title), detail) {
            log::error!("could not tell about a download: {}", e.key);
        }
    }

    /// そのブラウザーのタブが、並びにあるか。
    pub(crate) fn is_page(&self, PageId { task, pane }: PageId) -> bool {
        let layout = self.layout(task).unwrap_or_default();
        layout.panes().iter().any(|one| one.id == pane && one.kind == BROWSER)
    }

    /// ページの今。まだ見せていないものは、残してある URL と題。
    pub(crate) fn page_of(&self, page: PageId, data: &Value) -> Page {
        let saved = || State { url: kept(data, "url"), title: kept(data, "title"), ..State::default() };
        let state = self.browser.state(page).unwrap_or_else(saved);
        self.page(page, state)
    }

    /// 画面に開けた穴に、ページを置く。`over` は、穴の上に出している画面の部品。`covered` は、ダイアログなどを出している間。
    pub fn place_pages(&self, holes: &[Hole], over: &[Rect], covered: bool) {
        // 閉じたばかりのタブの穴が、遅れて届くことがある。動かし直さない
        let here = |hole: &&Hole| self.browser.state(hole.page()).is_some() || self.is_page(hole.page());
        let mut holes: Vec<_> = holes.iter().filter(here).cloned().collect();
        // 休ませた後に見せたとき、画面は、並びを読み直すまで、前の URL を持っている
        for hole in holes.iter_mut().filter(|hole| self.browser.state(hole.page()).is_none()) {
            let url = kept(&self.kept_data(hole.page()), "url");
            if !url.is_empty() {
                hole.url = url;
            }
        }
        self.browser.place(&holes, over, covered, |page, url| (self.store_of(page), self.look_of(page, url)));
    }

    /// ページの中の道具を呼ぶ（画面が、要素を選ぶときに使う）。
    pub fn page_tool(&self, page: PageId, tool: &str, args: Value) -> Result<Value, Message> {
        self.browser.engine().ask(page, tool, args).map_err(page_miss)
    }

    /// 見えている所か、その中の `area`（ページの px）を撮る。
    pub fn shoot_page(&self, page: PageId, area: Option<Rect>) -> Result<Picture, Message> {
        let shot = area.map_or(Shot::View, Shot::Part);
        self.keep_picture(&self.browser.engine().shoot(page, shot).map_err(page_miss)?)
    }

    /// リンクの先のページ。相手のサイトにアクセスが届くので、設定でオンにしたときだけ、画面が呼ぶ。
    pub fn link_preview(&self, url: &str) -> Option<LinkPreview> {
        if !self.load_config().config.browser.link_preview {
            return None;
        }
        let adapter_macos::Preview { title, detail, image } = adapter_macos::link_preview(url)?;
        let image = image.map(|(kind, bytes)| adapter_image::url(&kind, &bytes));
        Some(LinkPreview { title, detail, image })
    }

    /// 動画の 1 コマ（JPEG の URL）。
    pub fn page_frame(&self, page: PageId) -> Result<String, Message> {
        let frame = self.browser.engine().shoot(page, Shot::Frame).map_err(page_miss)?;
        Ok(adapter_image::url("image/jpeg", &frame))
    }

    /// 録ったもの（MP4）を、ダウンロードと同じ所に置く。返すのは、その場所。
    pub fn keep_recording(&self, movie: &[u8]) -> Result<String, Message> {
        let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_secs();
        let file = std::env::home_dir().unwrap_or_default().join(format!("Downloads/recording-{now}.mp4"));
        Ok(self.keep_shot(movie, Some(file), "mp4")?.as_str().unwrap_or_default().into())
    }

    /// 撮ったか、書き込んだ画像（PNG）を、エージェントに渡せるように、ファイルにする。
    pub fn keep_picture(&self, png: &[u8]) -> Result<Picture, Message> {
        let file = self.keep_shot(png, None, "png")?;
        Ok(Picture { file: file.as_str().unwrap_or_default().into(), url: adapter_image::url("image/png", png) })
    }

    /// キーボードを、ページに渡す。None なら、画面に戻す。
    pub fn focus_page(&self, page: Option<PageId>) {
        self.browser.focus(page);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Cleanup;

    /// WebKit を持たないアプリと、最初のタスク。ページは動かない。
    fn core(data: &tempfile::TempDir) -> (Core, TaskId) {
        let core = Core::open(data.path(), "/no/such/program".into(), "".into());
        let project = core.add_project(data.path().to_str().unwrap()).unwrap();
        let task = core.add_task(project.id, "a", None).unwrap().task.id;
        (core, task)
    }

    fn id(tab: &Value) -> PageId {
        let (task, pane) = tab.as_str().unwrap().split_once('.').unwrap();
        PageId { task: TaskId(task.parse().unwrap()), pane: pane.parse().unwrap() }
    }

    #[test]
    fn a_browser_tab_remembers_the_page_and_opens_only_the_web() {
        let data = tempfile::tempdir().unwrap();
        let (core, task) = core(&data);
        let run = |id: &str, args: Value| core.run(id, args);
        let key = |id: &str, args: Value| core.run(id, args).unwrap_err().key;
        let tab = run("browser.open", json!({ "task": task, "url": "localhost:3000" })).unwrap();
        let shown = |tab: &Value| {
            let all = run("browser.list", Value::Null).unwrap();
            let page = all.as_array().unwrap().iter().find(|page| page["tab"] == *tab).unwrap().clone();
            (page["url"].clone(), page["title"].clone(), page["loading"].clone())
        };
        assert_eq!(shown(&tab), (json!("http://localhost:3000/"), json!(""), json!(true)));
        for (id, args) in [
            ("browser.open", json!({ "task": task, "url": "file:///etc/passwd" })),
            ("browser.go", json!({ "tab": tab, "url": "javascript:alert(1)" })),
            ("tab.open", json!({ "task": task, "kind": "browser", "data": { "url": "file:///etc/passwd" } })),
        ] {
            assert_eq!(key(id, args), "error-browser-address", "{id}");
        }
        let terminal = format!("{}.1", task.0);
        assert_eq!(key("browser.go", json!({ "tab": terminal, "url": "a.example" })), "error-tab-not-browser");

        // 読み終えたものが残り、アプリを開き直しても、そこから始まる。ほかの種類が書いたものは消さない
        core.arrange(task, |l| l.set_data(id(&tab).pane, json!({ "url": "http://localhost:3000/", "more": 1 })))
            .unwrap();
        let page = State { url: "http://localhost:3000/a".into(), title: "A".into(), ..State::default() };
        core.keep_page(id(&tab), &page);
        let kept = core.layout(task).unwrap().panes().iter().find(|pane| pane.kind == BROWSER).unwrap().data.clone();
        assert_eq!(kept, json!({ "url": "http://localhost:3000/a", "title": "A", "more": 1 }));
        core.browser.close(id(&tab));
        assert_eq!(shown(&tab), (json!("http://localhost:3000/a"), json!("A"), json!(false)));
        // 休ませた後。画面が、まだ前の URL を持っていても、最後に見ていた所を開く
        let at = Rect { x: 0.0, y: 0.0, width: 9.0, height: 9.0 };
        let old = Hole { task, pane: id(&tab).pane, url: "http://localhost:3000/".into(), at };
        core.place_pages(&[old], &[], false);
        assert_eq!(core.browser.state(id(&tab)).unwrap().url, "http://localhost:3000/a");
        core.browser.close(id(&tab));
        run("browser.reload", json!({ "tab": tab })).unwrap();
        assert_eq!(shown(&tab).2, true, "まだ動いていなければ、残してあるものを読み込む");
        let blob = State { url: "blob:http://localhost:3000/1".into(), title: "B".into(), ..State::default() };
        core.keep_page(id(&tab), &blob);
        core.browser.close(id(&tab));
        assert_eq!(shown(&tab).1, "A", "開き直せないものは、残さない");
        run("tab.close", json!({ "tab": tab })).unwrap();
        assert_eq!(core.browser.state(id(&tab)), None);
        let PageId { task: of, pane } = id(&tab);
        let at = Rect { x: 0.0, y: 0.0, width: 9.0, height: 9.0 };
        core.place_pages(&[Hole { task: of, pane, url: "http://localhost:3000/a".into(), at }], &[], false);
        assert_eq!(core.browser.state(id(&tab)), None, "閉じた後に届いた穴");
        let empty = run("tab.open", json!({ "task": task, "kind": "browser" })).unwrap();
        assert_eq!(shown(&empty).0, "");
    }

    /// 表（commands.rs の COMMANDS）に書いてある列が、返すものにある。
    fn has_columns(core: &Core, id: &str) {
        let command = commands::COMMANDS.iter().find(|command| command.id == id).unwrap();
        let rows = core.run(id, Value::Null).unwrap();
        for column in command.columns {
            assert!(rows[0].get(column).is_some(), "{id}: {column}");
        }
    }

    #[test]
    fn what_was_seen_and_allowed_is_remembered_unless_the_tab_is_private() {
        let data = tempfile::tempdir().unwrap();
        let (core, task) = core(&data);
        let open = |profile: &str| {
            let tab =
                core.run("browser.open", json!({ "task": task, "url": "a.example", "profile": profile })).unwrap();
            id(&tab)
        };
        let seen = State { url: "https://a.example/x".into(), title: "A".into(), ..State::default() };
        let private = open(PRIVATE);
        assert_eq!(kept(&core.kept_data(private), "url"), "", "並びにも書かない");
        core.keep_page(private, &seen);
        core.browser.heard(private, &seen);
        core.run("browser.zoom", json!({ "tab": name(private), "percent": 200 })).unwrap();
        assert_eq!((core.look_of(private, &seen.url).zoom, core.zoom_of(&seen.url)), (200, 100));
        assert_eq!(core.run("browser.history", Value::Null).unwrap(), json!([]));
        assert_eq!(core.run("browser.sites", Value::Null).unwrap(), json!([]));
        let page = open("");
        core.keep_page(page, &State { loading: true, ..seen.clone() });
        core.keep_page(page, &seen);
        has_columns(&core, "browser.history");
        assert_eq!(core.run("browser.history", Value::Null).unwrap()[0]["url"], "https://a.example/x");
        core.run("browser.forget", Value::Null).unwrap();
        assert_eq!(core.run("browser.history", Value::Null).unwrap(), json!([]));

        // 拡大率は、サイトごと
        core.browser.heard(page, &seen);
        core.run("browser.zoom", json!({ "tab": name(page), "percent": 150 })).unwrap();
        assert_eq!((core.zoom_of("https://a.example/y"), core.zoom_of("https://b.example/")), (150, 100));

        // 許したことは、覚えると答えたときだけ、次から聞かない
        let asking = |question: Question, text: &str| {
            let [site, origin] = ["a.example", "https://a.example"].map(str::to_owned);
            Asking { turn: 1, question, site, origin, text: text.into(), usual: String::new() }
        };
        let camera = asking(Question::Camera, "");
        let nameless = Asking { origin: String::new(), ..camera.clone() };
        assert_eq!(core.remembered(page, &camera), None);
        core.remember(page, &nameless, true).unwrap();
        core.remember(private, &camera, true).unwrap();
        assert_eq!(core.run("browser.sites", Value::Null).unwrap(), json!([]), "覚えたのは、拡大率だけ");
        core.remember(page, &camera, true).unwrap();
        core.remember(page, &asking(Question::App, "Mail"), false).unwrap();
        core.remember(page, &asking(Question::Confirm, "x"), true).unwrap();
        assert_eq!([core.remembered(page, &camera), core.remembered(private, &camera)], [Some(true), None]);
        assert_eq!(core.remembered(page, &asking(Question::Both, "")), None, "マイクは、まだ決めていない");
        assert_eq!(core.remembered(page, &asking(Question::App, "Mail")), Some(false));
        assert_eq!(core.remembered(page, &asking(Question::App, "Zoom")), None);
        assert_eq!(core.remembered(page, &asking(Question::Confirm, "x")), None, "毎回聞くもの");
        has_columns(&core, "browser.sites");
        core.run("browser.site-forget", json!({ "site": "https://a.example" })).unwrap();
        assert_eq!(core.remembered(page, &camera), None);
        assert_eq!(core.zoom_of("https://a.example/"), 150, "拡大率は残る");

        // カメラなどは、CLI からは許せない
        let answer = |yes: &str| {
            core.run_outside("browser.answer", json!({ "tab": name(page), "answer": yes })).map_err(|e| e.key)
        };
        core.browser.heard(page, &State { asking: Some(camera), ..seen.clone() });
        assert_eq!([answer("yes"), answer("no")], [Err("error-page-permission".into()), Ok(Value::Null)]);
        core.browser.heard(page, &State { asking: Some(asking(Question::Confirm, "x")), ..seen });
        assert_eq!(answer("yes"), Ok(Value::Null));
    }

    #[test]
    fn a_profile_is_used_by_new_tabs_and_by_the_tabs_they_open() {
        let data = tempfile::tempdir().unwrap();
        let (core, task) = core(&data);
        let run = |id: &str, args: Value| core.run(id, args).unwrap();
        let work = run("browser.profile-add", json!({ "name": " 仕事 " }));
        has_columns(&core, "browser.profiles");
        assert_eq!(run("browser.profiles", Value::Null), json!([{ "profile": work, "name": "仕事" }]));
        let new = || core.store_of(id(&run("tab.open", json!({ "task": task, "kind": "browser" }))));
        assert_eq!(new(), Store::Usual);
        run("config.set", json!({ "key": "browser.profile", "value": work, "project": 1 }));
        let own = Store::Own(work.as_str().unwrap().into());
        assert_eq!(new(), own, "プロジェクトで決めたもの");
        let page = id(&run("browser.open", json!({ "task": task, "url": "a.example", "profile": "" })));
        assert_eq!(core.store_of(page), Store::Usual, "選んで開いたもの");
        let page = id(&run("browser.open", json!({ "task": task, "url": "a.example" })));
        core.focus_pane(task, page.pane).unwrap();
        core.open_from(page, "http://b.example/", false, None);
        let layout = core.layout(task).unwrap();
        let front = layout.groups.iter().find(|group| Some(group.id) == layout.active).unwrap().focused;
        assert_ne!(front, page.pane);
        assert_eq!(core.store_of(PageId { task, pane: front }), own, "ページが開いたタブ");
        let terminal = format!("{}.1", task.0);
        let beside = |profile: &str| {
            let args = json!({ "task": task, "url": "a.example", "beside": terminal, "profile": profile });
            id(&run("browser.open", args))
        };
        let split = beside("");
        assert_eq!(beside(""), split);
        assert_eq!(core.store_of(beside(PRIVATE)), Store::Private, "別のプロファイルのタブは、使い回さない");
        for (id, args) in [
            ("browser.profile-remove", json!({ "profile": "x" })),
            ("browser.open", json!({ "task": task, "url": "a.example", "profile": "仕事" })),
            ("tab.open", json!({ "task": task, "kind": "browser", "data": { "profile": "x" } })),
        ] {
            assert_eq!(core.run(id, args).unwrap_err().key, "error-page-profile", "{id}");
        }
        run("browser.profile-remove", json!({ "profile": work }));
        assert_eq!(run("browser.profiles", Value::Null), json!([]));
        assert_eq!(new(), Store::Usual, "プロジェクトで決めていたことも、消える");
        assert_eq!(core.store_of(page), Store::Private, "消した置き場所を、また作らない");
        let before = core.layout(task).unwrap().panes().len();
        core.open_from(page, "http://c.example/", true, None);
        assert_eq!(core.layout(task).unwrap().panes().len(), before + 1, "消したプロファイルのタブからも、開ける");
    }

    #[test]
    fn pages_are_not_read_from_outside_when_it_is_turned_off() {
        let data = tempfile::tempdir().unwrap();
        let (core, task) = core(&data);
        let tab = core.run_outside("browser.open", json!({ "task": task, "url": "a.example" })).unwrap();
        core.run("config.set", json!({ "key": "browser.automation", "value": false })).unwrap();
        let read = |id: &str| core.run_outside(id, json!({ "tab": tab })).unwrap_err().key;
        assert_eq!([read("browser.read"), read("browser.shot"), read("browser.log")], ["error-page-automation"; 3]);
        // プロジェクトで決めていれば、それが先
        core.run("config.set", json!({ "key": "browser.automation", "value": "true", "project": 1 })).unwrap();
        assert_ne!(read("browser.read"), "error-page-automation");
        core.run("config.reset", json!({ "key": "browser.automation", "project": 1 })).unwrap();
        assert_eq!(read("browser.read"), "error-page-automation");
        core.run_outside("browser.reload", json!({ "tab": tab })).unwrap();
        core.run_outside("browser.list", Value::Null).unwrap();
    }

    #[test]
    fn a_link_opens_beside_the_terminal_and_the_next_one_in_the_same_place() {
        let data = tempfile::tempdir().unwrap();
        let (core, task) = core(&data);
        let terminal = format!("{}.1", task.0);
        let open =
            |url: &str| core.run("browser.open", json!({ "task": task, "url": url, "beside": terminal })).unwrap();
        let first = open("a.example");
        assert_eq!(open("b.example"), first);
        assert_eq!(core.browser.state(id(&first)).unwrap().url, "https://b.example/");
        let layout = core.layout(task).unwrap();
        assert_eq!((layout.groups.len(), layout.panes().len()), (1, 2));
    }

    #[test]
    fn a_tab_opened_by_a_page_comes_to_the_front_only_when_the_page_is_in_use() {
        let data = tempfile::tempdir().unwrap();
        let (core, task) = core(&data);
        let page = core.open_page(task, "http://a.example/", "", &By::default(), |_| {}).unwrap();
        let front = || {
            core.layout(task)
                .unwrap()
                .groups
                .iter()
                .find(|g| core.layout(task).unwrap().active == Some(g.id))
                .unwrap()
                .focused
        };
        let first = front();
        assert_ne!(first, page.pane, "後ろで開く");
        core.open_from(page, "http://b.example/", false, None);
        assert_eq!(front(), first, "見ていないページが開いた");
        core.focus_pane(task, page.pane).unwrap();
        core.open_from(page, "http://c.example/", true, None);
        assert_eq!(front(), page.pane, "⌘ を押しながらのクリック");
        core.open_from(page, "http://d.example/", false, None);
        assert_ne!(front(), page.pane);
        let made = PageId { task, pane: front() };
        assert_eq!(core.browser.state(made).unwrap().url, "http://d.example/");

        // 自分を閉じたら、開いた元のタブに戻る。元のタブが無ければ、閉じない
        core.close_from(made, page);
        assert_eq!((front(), core.is_page(made)), (page.pane, false));
        core.open_from(page, "blob:http://a.example/1", false, None);
        let made = PageId { task, pane: front() };
        core.close_pane(task, page.pane).unwrap();
        core.close_from(made, page);
        assert!(core.is_page(made));
        core.remove_task(task, true, &Cleanup::default()).unwrap();
        assert_eq!(core.browser.state(made), None);
    }
}
