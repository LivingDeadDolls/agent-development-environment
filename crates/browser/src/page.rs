use std::path::PathBuf;

use kernel::TaskId;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// ページ 1 つ。ペインの番号で分かる。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PageId {
    pub task: TaskId,
    pub pane: u32,
}

/// ページの今。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct State {
    /// 見せている URL。開けなければ、開こうとしたもの。まだ何も開いていなければ空
    pub url: String,
    pub title: String,
    pub loading: bool,
    /// 読み込みの進み（%）
    pub progress: u8,
    /// 戻れるか、進めるか
    pub back: bool,
    pub forward: bool,
    pub problem: Option<Problem>,
    /// 答えるまで、ページのスクリプトは止まっている
    pub asking: Option<Asking>,
    /// 音を出しているか、消しているか
    pub sound: bool,
    pub muted: bool,
    /// 別の窓に出している
    pub apart: bool,
}

/// Cookie などの置き場所。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Store {
    /// 標準のもの
    #[default]
    Usual,
    /// 分けたもの（`new_store` で作った ID）
    Own(String),
    /// どこにも残さない。タブを閉じると消える
    Private,
}

/// ページの見え方。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    /// 画面の幅と高さ（ページの px）。無ければ、タブの大きさ
    pub size: Option<(u32, u32)>,
    /// スマートフォンとして名乗る。スマートフォン向けの画面を出すサイトがある
    pub mobile: bool,
    /// 拡大率（%）。`size` を決めている間は、使わない（タブに収まるように縮める）
    pub zoom: u32,
    pub scheme: Scheme,
}

impl Default for Look {
    fn default() -> Self {
        Self { size: None, mobile: false, zoom: 100, scheme: Scheme::System }
    }
}

/// ページに伝える、明るいか暗いか。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Scheme {
    /// アプリに合わせる
    #[default]
    System,
    Light,
    Dark,
}

/// ページが、利用者に聞いていること（alert・confirm・prompt）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Asking {
    /// 何番目に聞いたことか。答えるときに合わせる（答える間に、別のことを聞いてくることがある）
    pub turn: u32,
    pub question: Question,
    /// 聞いているサイト（ホストの名前と、決まったものでないポート）
    pub site: String,
    /// 許したことを覚えるときの、サイトの名前（`https://a.example`）
    pub origin: String,
    pub text: String,
    /// 入力の欄に、初めから入れておくもの
    pub usual: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Question {
    /// 読んでもらうだけ
    Alert,
    /// はいか、いいえ
    Confirm,
    /// 文字を入れてもらう
    Prompt,
    /// ユーザー名とパスワード（答えは、改行でつないだもの）
    Login,
    /// 別のアプリ（`text`）で、リンク（`usual`）を開いてよいか
    App,
    Camera,
    Microphone,
    /// カメラとマイク
    Both,
}

/// ダウンロード 1 つの今。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Saving {
    pub id: u32,
    /// 置く所。まだ決まっていなければ空
    pub file: PathBuf,
    /// 進み（%）。大きさが分からなければ None
    pub percent: Option<u8>,
    pub now: Progress,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Progress {
    Going,
    Done,
    Failed,
    /// 利用者が止めた
    Stopped,
}

/// 開けない理由。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// 開かない種類の URL
    Address,
    /// その名前のサイトが無い
    Unknown,
    /// サーバーが動いていない
    Refused,
    Offline,
    Timeout,
    /// 証明書を確かめられない
    Certificate,
    /// ページを動かすプロセスが落ちた
    Crashed,
    /// ほかの理由（開発者向けの説明）
    Failed(String),
}

/// 動いているページにさせること。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    Back,
    Forward,
    Reload,
    /// 貯めたもの（キャッシュ）を使わずに読み直す
    Refresh,
    Stop,
    Mute,
    Unmute,
    /// 開発者ツールを開く
    Inspect,
    /// 印刷の画面を出す
    Print,
    /// 別の窓に出す・タブに戻す
    Apart,
    Together,
}

/// 四角。左上から、画面かページ（CSS）の px で。
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// 画面に開けた、ページを見せる穴。`url` は、まだ動いていないページが読み込むもの。
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Hole {
    pub task: TaskId,
    pub pane: u32,
    pub url: String,
    pub at: Rect,
}

impl Hole {
    pub fn page(&self) -> PageId {
        PageId { task: self.task, pane: self.pane }
    }
}

/// ページにさせられなかった理由。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Miss {
    /// ページが聞いていることに答えるまで、止まっている
    Asking(Asking),
    /// 番号で指した要素が、もう無い（ページが変わった）
    Gone,
    /// 当てはまる要素が無い
    Nothing,
    /// セレクターの書き方が違う
    Selector,
    Hidden,
    Disabled,
    /// 文字を打って入れるものではない
    Untypable,
    /// 押しても、ファイルを選ぶ画面が出ない
    Fileless,
    /// 押すと、ファイルを選ぶ画面が出る
    Filing,
    /// 押すと、一覧や、日付や色を選ぶ macOS の画面が、利用者の画面に出る
    Native,
    /// つかむ所と運ぶ先が、いっしょに見えない
    Far,
    /// 選べるものに無い
    Choice,
    /// ほかのもの（その呼び方）が、上に重なっている
    Covered(String),
    /// 知らないキー
    Key,
    /// 返事が無い（重い処理をしている）
    Silent,
    /// ページで動かしたスクリプトの失敗
    Script(String),
}

/// 撮る所。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shot {
    /// 見えている所
    View,
    /// ページの全体
    Whole,
    /// 見えている範囲の左上から数えた、その四角（ページの px）。はみ出してもよい
    Part(Rect),
    /// ページの全体を、PDF で
    Pdf,
    /// 見えている所を、小さな JPEG で（動画の 1 コマ）
    Frame,
}

/// マウスとキーボードの代わり。場所は、見えている所の左上から、ページの px で。本物のポインターと、使っている所のキーボードは動かない。
#[derive(Debug, Clone, PartialEq)]
pub enum Gesture {
    Move {
        x: f64,
        y: f64,
    },
    Click {
        x: f64,
        y: f64,
        count: u8,
        right: bool,
    },
    Drag {
        from: (f64, f64),
        to: (f64, f64),
    },
    /// ファイルを選ぶ所を押して、これを選んだことにする
    Upload {
        x: f64,
        y: f64,
        files: Vec<PathBuf>,
    },
    /// 文字を、変換せずに入れる。空なら、選んでいるものを消す
    Text(String),
    /// キーの名前（`Enter`、`cmd+k`）
    Key(String),
}

/// ページで起きたこと。
#[derive(Debug, Clone, PartialEq)]
pub enum News {
    State(PageId, State),
    /// キーボードを受け取るページが替わった。None なら、画面
    Focus(Option<PageId>),
    /// 新しいタブで開くよう、頼まれた。`behind` は、今のページを見たままにする（⌘ を押しながらのクリックなど）。
    /// `made` は、もう作ってあるページの番号（`Engine::adopt` で、ペインに入れる）
    Open {
        from: PageId,
        url: String,
        behind: bool,
        made: Option<u32>,
    },
    /// `Engine::gesture` で操作した。`at` は、その場所（見えている所の左上から、ページの px）
    Acted {
        page: PageId,
        at: Option<(f64, f64)>,
    },
    /// ページが開いたページが、自分を閉じた。`opener` は、開いた元
    Closed {
        page: PageId,
        opener: PageId,
    },
    /// ダウンロードが進んだか、終わった。`page` は、始めたページ
    Saving {
        page: Option<PageId>,
        saving: Saving,
    },
    /// マウスを乗せたリンクの行き先。離れたら None
    Hover {
        page: PageId,
        link: Option<String>,
    },
    /// 閉じたか、休ませた
    Gone(PageId),
}

/// ページを読み込んで描くもの。どのスレッドから頼んでもよく、頼んだ順に行われ、終わるのを待たずに戻る。
/// ページで起きたことは、作るときに渡した口に、`News` で届く。
pub trait Engine: Send + Sync {
    /// ページが無ければ、`store` を使うものを、`look` の見え方で作って、読み込む。
    fn load(&self, page: PageId, url: &str, store: Store, look: Look);
    /// `store` にあるものを、全部消す。`whole` なら、置き場所ごと。
    fn clear(&self, store: &Store, whole: bool);
    fn act(&self, page: PageId, act: Act);
    /// 見え方を変える。
    fn look(&self, page: PageId, look: Look);
    /// 穴の下にページを置き、穴の無いページは隠す。
    fn place(&self, holes: &[Hole], over: &[Rect], covered: bool);
    fn focus(&self, page: Option<PageId>);
    /// ダウンロードを止める。
    fn stop_saving(&self, id: u32);
    /// 開けなかったページのサイトの証明書を、確かめないことにして、開き直す。アプリを終えるまで。
    fn trust(&self, page: PageId);
    /// ページが聞いていること（`State::asking` のうち、`turn` 番目のもの）に答える。
    fn answer(&self, page: PageId, turn: u32, yes: bool, text: Option<String>);
    fn close(&self, page: PageId);
    /// `News::Open` で作ってあるページを、`page` のものにする。None なら捨てる。
    fn adopt(&self, made: u32, page: Option<PageId>);

    // ここから下は、終わるまで待つ。画面のスレッドからは呼ばない（ページの返事が届かなくなる）。見せていないページも、その間は動かす。

    /// ページの中の道具（`adapter-webkit` の kit.js）を呼ぶ。`args` は、引数の並び。
    fn ask(&self, page: PageId, tool: &str, args: Value) -> Result<Value, Miss>;
    /// ページのスクリプトと同じ所で、スクリプトを動かす。返すものは、ページが何にでもできるので、信用しない。
    fn run(&self, page: PageId, script: &str) -> Result<Value, Miss>;
    /// console に出たものも、覚え始める（`ask` の `logs` で読む）。開発者ツールに出る行の場所が変わるので、使うページだけ。
    fn record(&self, page: PageId) -> Result<(), Miss>;
    /// 撮った PNG（`Shot::Pdf` なら PDF）。
    fn shoot(&self, page: PageId, shot: Shot) -> Result<Vec<u8>, Miss>;
    fn gesture(&self, page: PageId, gesture: Gesture) -> Result<(), Miss>;
}
