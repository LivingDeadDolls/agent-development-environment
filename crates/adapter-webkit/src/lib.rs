//! ページを、macOS の WebKit で動かす。Tauri の子の webview は使わない: ページの側にも、アプリを操作する口が入る。

mod apart;
mod asker;
mod downloads;
mod ear;
mod gesture;
mod private;
mod settings;
mod stage;
mod tools;
mod view;
mod watcher;

use std::{
    ffi::c_void,
    sync::{Arc, OnceLock, mpsc::Sender},
};

use browser::{Act, Engine, Gesture, Hole, Look, Miss, News, PageId, Rect, Shot, Store};
use objc2::{MainThreadMarker, rc::Retained};
use objc2_web_kit::WKWebView;
use serde_json::Value;

/// 画面（`attach`）をもらうまでは、頼まれても何もしない。
#[derive(Clone)]
pub struct WebKit {
    news: Sender<News>,
    /// 画面をもらった。まだなら、返事を待っても届かない
    attached: Arc<OnceLock<()>>,
}

impl WebKit {
    pub fn new(news: Sender<News>) -> Self {
        Self { news, attached: Arc::default() }
    }

    fn ready(&self) -> Result<(), Miss> {
        self.attached.get().copied().ok_or(Miss::Silent)
    }

    /// 画面の下に、ページを敷けるようにする。画面のスレッドで、1 回だけ呼ぶ。
    ///
    /// # Safety
    /// `screen` は、窓に入っている WKWebView。
    pub unsafe fn attach(&self, screen: *mut c_void) {
        // SAFETY: 呼ぶ側が約束している
        let screen: Option<Retained<WKWebView>> = unsafe { Retained::retain(screen.cast()) };
        if let (Some(screen), Some(main)) = (screen, MainThreadMarker::new()) {
            stage::attach(screen, self.news.clone(), main);
            let _ = self.attached.set(());
        }
    }
}

impl Engine for WebKit {
    fn load(&self, page: PageId, url: &str, store: Store, look: Look) {
        let url = url.to_owned();
        stage::later(move |stage| stage.load(page, &url, &store, look));
    }

    fn clear(&self, store: &Store, whole: bool) {
        let store = store.clone();
        stage::later(move |stage| settings::clear(&store, whole, stage.main));
    }

    fn act(&self, page: PageId, act: Act) {
        stage::later(move |stage| stage.act(page, act));
    }

    fn look(&self, page: PageId, look: Look) {
        stage::later(move |stage| stage.look(page, look));
    }

    fn place(&self, holes: &[Hole], over: &[Rect], covered: bool) {
        let (holes, over) = (holes.to_vec(), over.to_vec());
        stage::later(move |stage| stage.place(&holes, &over, covered));
    }

    fn focus(&self, page: Option<PageId>) {
        stage::later(move |stage| stage.focus(page));
    }

    fn stop_saving(&self, id: u32) {
        stage::later(move |stage| stage.downloads.stop(id));
    }

    fn trust(&self, page: PageId) {
        stage::later(move |stage| stage.trust(page));
    }

    fn answer(&self, page: PageId, turn: u32, yes: bool, text: Option<String>) {
        stage::later(move |stage| stage.answer(page, turn, yes, text));
    }

    fn close(&self, page: PageId) {
        stage::later(move |stage| stage.close(page));
    }

    fn adopt(&self, made: u32, page: Option<PageId>) {
        stage::later(move |stage| stage.adopt(made, page));
    }

    fn ask(&self, page: PageId, tool: &str, args: Value) -> Result<Value, Miss> {
        self.ready()?;
        tools::ask(page, tool, &args)
    }

    fn run(&self, page: PageId, script: &str) -> Result<Value, Miss> {
        self.ready()?;
        tools::run(page, script)
    }

    fn record(&self, page: PageId) -> Result<(), Miss> {
        self.ready()?;
        tools::record(page)
    }

    fn shoot(&self, page: PageId, shot: Shot) -> Result<Vec<u8>, Miss> {
        self.ready()?;
        tools::shoot(page, shot)
    }

    fn gesture(&self, page: PageId, gesture: Gesture) -> Result<(), Miss> {
        self.ready()?;
        gesture::gesture(page, gesture)
    }
}
