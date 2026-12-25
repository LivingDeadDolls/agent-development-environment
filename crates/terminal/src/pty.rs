use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// 端末の大きさ（文字の数）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Size {
    pub cols: u16,
    pub rows: u16,
    /// 全体の大きさ（画面の px）。画像を出すプログラムが、1 ますの大きさを知るために使う。分からなければ 0
    #[serde(default)]
    pub width: u16,
    #[serde(default)]
    pub height: u16,
}

impl Size {
    pub const fn new(cols: u16, rows: u16) -> Self {
        Self { cols, rows, width: 0, height: 0 }
    }
}

/// シェルの起動に要るもの。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Start {
    pub folder: String,
    /// シェルの絶対パス。空なら、利用者のログインシェル
    pub shell: String,
    /// シェルに渡す引数。空なら、ログインシェルとして起動する
    pub args: Vec<String>,
    /// 足す環境変数
    pub env: BTreeMap<String, String>,
    /// シェルより先に、画面に出しておくもの
    pub before: String,
}

pub type OnOutput = Box<dyn Fn(&[u8]) + Send>;
pub type OnExit = Box<dyn FnOnce() + Send>;

/// 利用者のシェルを PTY で起動する口。
pub trait Pty: Send + Sync {
    /// `on_output` と `on_exit` は別のスレッドから呼ばれる。`on_exit` は最後の出力の後に 1 回だけ。
    fn spawn(
        &self,
        start: &Start,
        size: Size,
        on_output: OnOutput,
        on_exit: OnExit,
    ) -> Result<Box<dyn PtyProcess>, PtyError>;

    /// 手放したシェルが全部終わるまで待つ。
    fn settle(&self) {}
}

/// 動いているシェル。どれも待たずに戻る。終わった後に呼んだときは何もしない。手放すと、端末を閉じる。
pub trait PtyProcess: Send {
    fn write(&self, data: &[u8]);
    fn resize(&self, size: Size);
    /// 前面でコマンドが動いている（プロンプトで待っていない）。
    fn busy(&self) -> bool;
    /// 途中で止めてある（Ctrl-Z）コマンドがある。
    fn stopped(&self) -> bool {
        false
    }
    /// 前面のコマンドの名前。動いていないか、分からなければ None。
    fn command(&self) -> Option<String>;
    /// 前面のコマンドの番号（プロセスグループ）。止めて（Ctrl-Z）戻っても変わらない。動いていなければ None。
    fn group(&self) -> Option<i32> {
        None
    }
    /// 前面のコマンド（動いていなければ、シェル）の番号（プロセスグループ）。分からなければ None。
    fn foreground(&self) -> Option<i32> {
        None
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PtyError {
    /// 作業フォルダが無い
    FolderMissing(String),
    /// OS が返した、開発者向けの説明
    Failed(String),
}
