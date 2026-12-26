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
    collections::{BTreeMap, BTreeSet},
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
    /// 今、見せているもの
    shown: Mutex<BTreeSet<PageId>>,
}

impl Browser {
    pub fn new(engine: Box<dyn Engine>) -> Self {
        Self { engine, pages: Mutex::default(), used: Mutex::default(), shown: Mutex::default() }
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

    /// `long` の間、見せても使ってもいないページ。見せたままのものと、別の窓に出しているものは、使っている。
    pub fn idle(&self, long: Duration) -> Vec<PageId> {
        let used = self.used.lock().unwrap_or_else(PoisonError::into_inner);
        let shown = self.shown.lock().unwrap_or_else(PoisonError::into_inner);
        let old = |page: &PageId| used.get(page).is_none_or(|last| last.elapsed() >= long) && !shown.contains(page);
        self.pages().iter().filter(|(page, state)| old(page) && !state.apart).map(|(page, _)| *page).collect()
    }

    /// 動いているページの全部。
    pub fn running(&self) -> Vec<PageId> {
        self.pages().keys().copied().collect()
    }

    /// `url` を読み込む。ページがまだ動いていなければ、動かす。`url` は、`address` を通したもの。`store` と `look` は、動かすときに使う。
    pub fn load(&self, page: PageId, url: &str, store: Store, look: Look) {
        // 読み込み始めたことは、後から届く。それまでの間に聞かれても、読み終えたと答えないように
        let state = State { url: url.into(), loading: true, ..State::default() };
        self.pages().insert(page, state);
        self.touch(page);
        self.engine.load(page, url, store, look);
    }

    /// 動いているページに、戻る・読み直すなどをさせる。
    pub fn act(&self, page: PageId, act: Act) {
        let Some(state) = self.state(page) else { return };
        let moves = match act {
            Act::Back => state.back,
            Act::Forward => state.forward,
            Act::Reload | Act::Refresh => true,
            _ => false,
        };
        if moves {
            self.expect(page);
        }
        self.engine.act(page, act);
    }

    /// `load` と同じく、読み込み始めたことが届くまでの間に聞かれても、読み終えたと答えないようにする。
    fn expect(&self, page: PageId) {
        // 開かない種類の URL のものは、動いていないので、何も届かない
        if let Some(state) = self.pages().get_mut(&page).filter(|state| state.problem != Some(Problem::Address)) {
            state.loading = true;
        }
    }

    /// 証明書を確かめられなかったサイトを、そのまま開く。
    pub fn trust(&self, page: PageId) {
        self.expect(page);
        self.engine.trust(page);
    }

    /// 画面に開けた穴の下に、ページを置く。穴の無いページは隠す。まだ動いていないページは、動かす。
    /// `over` は、穴の上に出している画面の部品（そこを押しても、ページには渡さない）。`covered` は、ダイアログなどを出している間。
    /// `dress` は、動かすページの、Cookie などの置き場所と見え方。
    pub fn place(&self, holes: &[Hole], over: &[Rect], covered: bool, dress: impl Fn(PageId, &str) -> (Store, Look)) {
        for hole in holes.iter().filter(|hole| self.state(hole.page()).is_none()) {
            match address(&hole.url, "") {
                Ok(url) => {
                    let (store, look) = dress(hole.page(), &url);
                    self.load(hole.page(), &url, store, look);
                }
                // CLI から渡されたか、手で書き換えられた、開かない種類の URL
                Err(Refused) => {
                    let state = State { url: hole.url.clone(), problem: Some(Problem::Address), ..State::default() };
                    self.pages().insert(hole.page(), state);
                }
            }
        }
        let now: BTreeSet<_> = holes.iter().map(Hole::page).collect();
        let before = std::mem::replace(&mut *self.shown.lock().unwrap_or_else(PoisonError::into_inner), now.clone());
        // 隠したものは、隠したときから数える
        before.union(&now).for_each(|page| self.touch(*page));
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

    /// ページが `turn` 番目に聞いたことに答える。もう聞いていなければ、何もしない。
    pub fn answer(&self, page: PageId, turn: u32, yes: bool, text: Option<String>) {
        self.engine.answer(page, turn, yes, text);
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
        fn load(&self, page: PageId, url: &str, _: Store, _: Look) {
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
        fn answer(&self, page: PageId, turn: u32, yes: bool, text: Option<String>) {
            self.did(format!("answer {} {turn} {yes} {text:?}", page.pane));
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

    fn usual(_: PageId, _: &str) -> (Store, Look) {
        (Store::Usual, Look::default())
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
        for (act, back, loading) in [(Act::Mute, true, false), (Act::Back, false, false), (Act::Back, true, true)] {
            browser.heard(page(1), &State { back, ..State::default() });
            browser.act(page(1), act);
            assert_eq!(browser.state(page(1)).unwrap().loading, loading, "移り始める前に、前のページを読ませない");
        }
        assert_eq!(engine.take(), ["Mute 1", "Back 1", "Back 1"]);
        browser.close(page(1));
        browser.close(page(1));
        assert_eq!(engine.take(), ["close 1"]);
        assert_eq!(browser.heard(page(1), &State::default()), None, "閉じた後に届いたもの");
        browser.load(page(2), "http://b.example/", Store::Usual, Look::default());
        browser.close_tasks(&[TaskId(2)]);
        browser.close_tasks(&[TaskId(1)]);
        assert_eq!(engine.take(), ["load 2 http://b.example/", "close 2"]);
    }

    #[test]
    fn a_page_that_has_not_been_used_for_long_is_found() {
        let browser = Browser::new(Box::new(Fake::default()));
        for pane in [1, 2] {
            browser.load(page(pane), "http://a.example/", Store::Usual, Look::default());
        }
        assert_eq!(browser.idle(Duration::from_secs(60)), []);
        browser.place(&[hole(2, "http://a.example/")], &[], false, usual);
        std::thread::sleep(Duration::from_millis(20));
        assert_eq!(browser.idle(Duration::from_millis(15)), [page(1)], "見せたままのものは、使っている");
        browser.place(&[], &[], false, usual);
        assert_eq!(browser.idle(Duration::from_millis(15)), [page(1)], "隠したときから数える");
        browser.heard(page(1), &State { apart: true, ..State::default() });
        assert_eq!(browser.idle(Duration::ZERO), [page(2)], "別の窓に出しているもの");
        browser.close(page(2));
        assert_eq!(browser.idle(Duration::ZERO), [], "閉じたものは、数えない");
    }

    #[test]
    fn what_is_not_a_site_is_never_given_to_the_engine() {
        let engine = Fake::default();
        let browser = Browser::new(Box::new(engine.clone()));
        browser.place(&[hole(1, "file:///etc/passwd"), hole(2, "")], &[], false, usual);
        assert_eq!(engine.take(), ["place [1, 2]"]);
        assert_eq!(browser.state(page(1)).unwrap().problem, Some(Problem::Address));
        browser.act(page(1), Act::Reload);
        assert!(!browser.state(page(1)).unwrap().loading, "動いていないので、読み終えない");
    }

    #[test]
    fn only_the_address_and_the_title_after_loading_are_kept() {
        let browser = Browser::new(Box::new(Fake::default()));
        browser.load(page(1), "http://a.example/", Store::Usual, Look::default());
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
