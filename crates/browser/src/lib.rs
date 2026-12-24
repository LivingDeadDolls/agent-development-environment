//! アプリの中のブラウザー。ペイン 1 つが、ページ 1 つを持つ。ページを読み込んで描くのは `Engine`。

mod address;
mod page;
mod records;

pub use address::{QUERY, Refused, address};
pub use page::{
    Act, Asking, Engine, Gesture, Hole, Look, Miss, News, PageId, Problem, Progress, Question, Rect, Saving, Scheme,
    Shot, State, Store,
};
pub use records::{Records, Site, Visit, new_store, origin};

use std::{
    collections::BTreeMap,
    sync::{Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use kernel::TaskId;

pub struct Browser {
    engine: Box<dyn Engine>,
    /// 動いているページの今。まだ見せていないペインのものは無い
    pages: Mutex<BTreeMap<PageId, State>>,
    /// 最後に見せたか、使ったとき
    used: Mutex<BTreeMap<PageId, Instant>>,
}

impl Browser {
    pub fn new(engine: Box<dyn Engine>) -> Self {
        Self { engine, pages: Mutex::default(), used: Mutex::default() }
    }

    fn pages(&self) -> MutexGuard<'_, BTreeMap<PageId, State>> {
        self.pages.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn state(&self, page: PageId) -> Option<State> {
        self.pages().get(&page).cloned()
    }

    /// 今、使った。
    pub fn touch(&self, page: PageId) {
        self.used.lock().unwrap_or_else(PoisonError::into_inner).insert(page, Instant::now());
    }

    /// `long` の間、見せても使ってもいないページ。
    pub fn idle(&self, long: Duration) -> Vec<PageId> {
        let used = self.used.lock().unwrap_or_else(PoisonError::into_inner);
        let old = |page: &PageId| used.get(page).is_none_or(|last| last.elapsed() >= long);
        self.running().into_iter().filter(old).collect()
    }

    /// 動いているページの全部。
    pub fn running(&self) -> Vec<PageId> {
        self.pages().keys().copied().collect()
    }

    /// `url` を読み込む。ページがまだ動いていなければ、動かす。`url` は、`address` を通したもの。
    pub fn load(&self, page: PageId, url: &str, store: Store) {
        // 読み込み始めたことは、後から届く。それまでの間に聞かれても、読み終えたと答えないように
        let state = State { url: url.into(), loading: true, ..State::default() };
        self.pages().insert(page, state);
        self.touch(page);
        self.engine.load(page, url, store);
    }

    /// 動いているページに、戻る・読み直すなどをさせる。
    pub fn act(&self, page: PageId, act: Act) {
        if self.state(page).is_some() {
            self.engine.act(page, act);
        }
    }

    /// 画面に開けた穴の下に、ページを置く。穴の無いページは隠す。まだ動いていないページは、動かす。
    /// `over` は、穴の上に出している画面の部品（そこを押しても、ページには渡さない）。`covered` は、ダイアログなどを出している間。
    /// `store` は、動かすページの、Cookie などの置き場所。
    pub fn place(&self, holes: &[Hole], over: &[Rect], covered: bool, store: impl Fn(PageId) -> Store) {
        for hole in holes.iter().filter(|hole| self.state(hole.page()).is_none()) {
            match address(&hole.url, "") {
                Ok(url) => self.load(hole.page(), &url, store(hole.page())),
                // CLI から渡されたか、手で書き換えられた、開かない種類の URL
                Err(Refused) => {
                    let state = State { url: hole.url.clone(), problem: Some(Problem::Address), ..State::default() };
                    self.pages().insert(hole.page(), state);
                }
            }
        }
        holes.iter().for_each(|hole| self.touch(hole.page()));
        self.engine.place(holes, over, covered);
    }

    /// キーボードを、ページに渡す。None なら、画面に戻す。
    pub fn focus(&self, page: Option<PageId>) {
        self.engine.focus(page);
    }

    /// ページの中を調べる・操作する口。動いているページにだけ使える。
    pub fn engine(&self) -> &dyn Engine {
        &*self.engine
    }

    /// ページが聞いていることに答える。聞いていなければ、何もしない。
    pub fn answer(&self, page: PageId, yes: bool, text: Option<String>) {
        self.engine.answer(page, yes, text);
    }

    /// ページを止める。動いていなければ、何もしない。
    pub fn close(&self, page: PageId) {
        if self.pages().remove(&page).is_some() {
            self.engine.close(page);
        }
    }

    pub fn close_tasks(&self, tasks: &[TaskId]) {
        let open: Vec<_> = self.pages().keys().copied().filter(|page| tasks.contains(&page.task)).collect();
        open.into_iter().for_each(|page| self.close(page));
    }

    /// 届いた、ページの今を覚える。開き直しても残すもの（URL と題）が変わったら、`Some(true)`。もう閉じたページなら None。
    pub fn heard(&self, page: PageId, state: &State) -> Option<bool> {
        let mut pages = self.pages();
        let before = pages.get_mut(&page)?;
        // 題は、読み終えたときと、初めて届いたときのものだけを残す（未読の数などで、変わり続けるページがある）
        let named = before.title.is_empty() && !state.title.is_empty();
        let kept = state.url != before.url || (before.loading && !state.loading) || named;
        *before = state.clone();
        Some(kept)
    }

    /// ページが自分で開いたページ（`News::Open` の `made`）を、ペインに入れる。
    pub fn adopt(&self, made: u32, page: PageId, url: &str) {
        self.pages().insert(page, State { url: url.into(), loading: true, ..State::default() });
        self.touch(page);
        self.engine.adopt(made, Some(page));
    }

    /// ページが自分で開いたページを、使わずに捨てる。
    pub fn refuse(&self, made: u32) {
        self.engine.adopt(made, None);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use serde_json::Value;

    use super::*;

    /// 頼まれたことを覚えるだけのもの。
    #[derive(Clone, Default)]
    struct Fake(Arc<Mutex<Vec<String>>>);

    impl Fake {
        fn did(&self, what: String) {
            self.0.lock().unwrap().push(what);
        }
        fn take(&self) -> Vec<String> {
            std::mem::take(&mut self.0.lock().unwrap())
        }
    }

    impl Engine for Fake {
        fn load(&self, page: PageId, url: &str, _: Store) {
            self.did(format!("load {} {url}", page.pane));
        }
        fn clear(&self, store: &Store, whole: bool) {
            self.did(format!("clear {store:?} {whole}"));
        }
        fn act(&self, page: PageId, act: Act) {
            self.did(format!("{act:?} {}", page.pane));
        }
        fn look(&self, page: PageId, look: Look) {
            self.did(format!("look {} {look:?}", page.pane));
        }
        fn place(&self, holes: &[Hole], _: &[Rect], _: bool) {
            self.did(format!("place {:?}", holes.iter().map(|hole| hole.pane).collect::<Vec<_>>()));
        }
        fn focus(&self, page: Option<PageId>) {
            self.did(format!("focus {:?}", page.map(|page| page.pane)));
        }
        fn stop_saving(&self, id: u32) {
            self.did(format!("stop {id}"));
        }
        fn trust(&self, page: PageId) {
            self.did(format!("trust {}", page.pane));
        }
        fn answer(&self, page: PageId, yes: bool, text: Option<String>) {
            self.did(format!("answer {} {yes} {text:?}", page.pane));
        }
        fn close(&self, page: PageId) {
            self.did(format!("close {}", page.pane));
        }
        fn adopt(&self, made: u32, page: Option<PageId>) {
            self.did(format!("adopt {made} {:?}", page.map(|page| page.pane)));
        }
        fn ask(&self, _: PageId, tool: &str, args: Value) -> Result<Value, Miss> {
            self.did(format!("{tool} {args}"));
            Ok(Value::Null)
        }
        fn run(&self, _: PageId, script: &str) -> Result<Value, Miss> {
            self.did(script.into());
            Ok(Value::Null)
        }
        fn record(&self, page: PageId) -> Result<(), Miss> {
            self.did(format!("record {}", page.pane));
            Ok(())
        }
        fn shoot(&self, _: PageId, shot: Shot) -> Result<Vec<u8>, Miss> {
            self.did(format!("{shot:?}"));
            Ok(vec![])
        }
        fn gesture(&self, _: PageId, gesture: Gesture) -> Result<(), Miss> {
            self.did(format!("{gesture:?}"));
            Ok(())
        }
    }

    const fn page(pane: u32) -> PageId {
        PageId { task: TaskId(1), pane }
    }

    fn usual(_: PageId) -> Store {
        Store::Usual
    }

    fn hole(pane: u32, url: &str) -> Hole {
        Hole { task: TaskId(1), pane, url: url.into(), at: Rect { x: 0.0, y: 0.0, width: 9.0, height: 9.0 } }
    }

    #[test]
    fn a_page_is_loaded_when_it_is_first_shown_and_kept_until_it_is_closed() {
        let engine = Fake::default();
        let browser = Browser::new(Box::new(engine.clone()));
        browser.act(page(1), Act::Reload);
        assert_eq!(engine.take(), Vec::<String>::new(), "まだ動いていない");
        browser.place(&[hole(1, "http://a.example/")], &[], false, usual);
        assert_eq!(engine.take(), ["load 1 http://a.example/", "place [1]"]);
        assert!(browser.state(page(1)).unwrap().loading);
        // ほかのタブへ移っても、戻ったときに読み込み直さない
        browser.place(&[], &[], false, usual);
        browser.place(&[hole(1, "http://a.example/")], &[], false, usual);
        assert_eq!(engine.take(), ["place []", "place [1]"]);
        browser.close(page(1));
        browser.close(page(1));
        assert_eq!(engine.take(), ["close 1"]);
        assert_eq!(browser.heard(page(1), &State::default()), None, "閉じた後に届いたもの");
        browser.load(page(2), "http://b.example/", Store::Usual);
        browser.close_tasks(&[TaskId(2)]);
        browser.close_tasks(&[TaskId(1)]);
        assert_eq!(engine.take(), ["load 2 http://b.example/", "close 2"]);
    }

    #[test]
    fn a_page_that_has_not_been_used_for_long_is_found() {
        let browser = Browser::new(Box::new(Fake::default()));
        for pane in [1, 2] {
            browser.load(page(pane), "http://a.example/", Store::Usual);
        }
        assert_eq!(browser.idle(Duration::from_secs(60)), []);
        std::thread::sleep(Duration::from_millis(20));
        browser.place(&[hole(2, "http://a.example/")], &[], false, usual);
        assert_eq!(browser.idle(Duration::from_millis(15)), [page(1)]);
        browser.close(page(1));
        assert_eq!(browser.idle(Duration::ZERO), [page(2)], "閉じたものは、数えない");
    }

    #[test]
    fn what_is_not_a_site_is_never_given_to_the_engine() {
        let engine = Fake::default();
        let browser = Browser::new(Box::new(engine.clone()));
        browser.place(&[hole(1, "file:///etc/passwd"), hole(2, "")], &[], false, usual);
        assert_eq!(engine.take(), ["place [1, 2]"]);
        assert_eq!(browser.state(page(1)).unwrap().problem, Some(Problem::Address));
    }

    #[test]
    fn only_the_address_and_the_title_after_loading_are_kept() {
        let browser = Browser::new(Box::new(Fake::default()));
        browser.load(page(1), "http://a.example/", Store::Usual);
        let mut state = State { url: "http://a.example/".into(), loading: true, ..State::default() };
        let mut heard = |change: fn(&mut State)| {
            change(&mut state);
            browser.heard(page(1), &state)
        };
        assert_eq!(heard(|_| {}), Some(false));
        assert_eq!(heard(|state| state.loading = false), Some(true), "読み終えた");
        assert_eq!(heard(|state| state.title = "A".into()), Some(true), "題は、後から届くことがある");
        assert_eq!(heard(|state| state.title = "(1) A".into()), Some(false));
        assert_eq!(heard(|state| state.url += "next"), Some(true), "読み込まずに、URL だけを変えるページ");
    }
}
