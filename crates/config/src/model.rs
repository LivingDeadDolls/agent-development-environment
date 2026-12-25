use std::collections::BTreeMap;

use kernel::{Base, Colors};
use serde::{Deserialize, Serialize};
use toml::Value;

use crate::quick::{Allowed, Quicks};

/// 設定の全部。書いていない項目は、既定の値になる。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub appearance: Appearance,
    pub terminal: Terminal,
    pub tasks: Tasks,
    pub editor: Editor,
    pub files: Files,
    pub notifications: Notifications,
    pub browser: Browser,
    pub chat: Chat,
    pub worktree: Worktree,
    pub changes: Changes,
    /// 利用者が作った配色（`light_theme` か `dark_theme` に書く名前 → 中身）
    pub themes: BTreeMap<String, CustomTheme>,
    /// よく使うコマンド。どのプロジェクトでも使うもの
    pub commands: Quicks,
    /// 標準から変えたショートカット（操作 → `cmd+shift+t` のような文字。プラグインのコマンドは、プラグイン → コマンド → 文字）。
    /// 書き方が違うものがあっても、ほかの設定は読めるように、どの値でも受け取る
    pub shortcuts: BTreeMap<String, Value>,
    pub plugins: Plugins,
    pub agents: Agents,
    /// プロジェクトごとの設定（フォルダの絶対パス → 値）
    pub projects: BTreeMap<String, Project>,
}

/// プラグインの設定の値（プラグイン → 項目 → 値）。使える値かは、宣言を知っている側が確かめる。
pub type PluginSettings = BTreeMap<String, BTreeMap<String, Value>>;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Plugins {
    /// オンにしたもの
    pub enabled: Vec<String>,
    #[serde(flatten)]
    pub settings: PluginSettings,
}

/// 書かなくても有効なプラグイン（見つけたエージェントなど）。`Plugins` に項目を足すと、前の版が、設定の全体を読めなくなる。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Agents {
    /// オフにしたもの
    pub disabled: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Project {
    pub plugins: PluginSettings,
    /// よく使うコマンド。このプロジェクトだけのもの
    pub commands: Quicks,
    /// リポジトリに書いてある、よく使うコマンドのうち、利用者が中身を見て、動かしてよいとしたもの
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub allowed: Vec<Allowed>,
    /// 変更を比べる、起点のブランチ。空なら、リモートの既定のブランチ
    #[serde(skip_serializing_if = "String::is_empty")]
    pub base: String,
    /// 書いてもらうコミットメッセージへの指示。空なら、全体の `changes.message_note`
    #[serde(skip_serializing_if = "String::is_empty")]
    pub message_note: String,
    /// 保存したときに整える道具。1 行に 1 つの「対象: コマンド」（`*.ts, *.tsx: prettier --write`）
    #[serde(skip_serializing_if = "String::is_empty")]
    pub format: String,
    pub browser: ProjectBrowser,
    pub worktree: OwnWorktree,
    /// 中で動かすものに渡す環境変数（名前 → 値）
    pub env: BTreeMap<String, EnvValue>,
}

/// 環境変数の値。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum EnvValue {
    Text(String),
    /// 値を出すコマンド。鍵を、このファイルに書かずに済むように
    Run {
        run: String,
    },
}

/// 新しいタスクの worktree の作り方。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Worktree {
    /// 新しいタスクの画面で、初めから worktree を選んでおく
    pub create: bool,
    /// 起点にするブランチ。空なら、origin の既定のブランチ
    pub base: String,
    /// 置くフォルダ。空なら、リポジトリの隣
    pub place: String,
    /// 自動で付けるブランチの名前の、先頭に付ける文字。`{user}` は、Git の利用者名になる
    pub prefix: String,
    /// 取り込み済みで、変更が無く、この日数使っていないものを、自動で消す。0 なら、消さない
    pub tidy_days: i64,
}

/// `Worktree` のうち、このプロジェクトだけの値。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OwnWorktree {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub create: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub place: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prefix: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tidy_days: Option<i64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProjectBrowser {
    /// どちらも、無ければ全体と同じ
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub automation: Option<bool>,
}

/// アプリの中のブラウザー。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Browser {
    /// アドレスの欄に打った言葉を探すサービスの URL。`%s` に、言葉が入る
    pub search: String,
    /// 新しいタブで開くページ。空なら、よく見るページの一覧
    pub home: String,
    /// ターミナルと会話の、Web のリンクを開く所
    pub links: LinkPlace,
    /// ターミナルのリンクをクリックしたら、開き方を選ぶメニューを出す（⌘ を押しながらなら、すぐに開く）
    pub link_menu: bool,
    /// リンクにマウスを乗せたら、先のページの題と画像を出す。相手のサイトに、アクセスが届く
    pub link_preview: bool,
    /// CLI から、ページを読み・操作するのを許す
    pub automation: bool,
    /// 拡大率を変えていないサイトの、拡大率（%）
    pub zoom: i64,
    /// 新しいタブで使うプロファイル（`profiles` の ID）。空なら、標準のもの
    pub profile: String,
    /// プロファイル（ID → 名前）。Cookie などの置き場所が、分かれる
    pub profiles: BTreeMap<String, String>,
}

/// リンクを開く所。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LinkPlace {
    /// 既定のブラウザー
    Outside,
    /// アプリの中の、新しいタブ
    Tab,
    /// アプリの中の、横に分けた所
    Split,
}

impl Default for Browser {
    fn default() -> Self {
        Self {
            search: "https://www.google.com/search?q=%s".into(),
            home: String::new(),
            links: LinkPlace::Outside,
            link_menu: true,
            link_preview: false,
            automation: true,
            zoom: 100,
            profile: String::new(),
            profiles: BTreeMap::new(),
        }
    }
}

/// 変更の一覧と、差分の見せ方（画面のメニューで変える）と、文を書いてもらうこと。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Changes {
    /// 一覧を、フォルダの木にする
    pub tree: bool,
    /// 差分を、左右に並べる
    pub split: bool,
    /// 長い行を折り返す（左右に並べるときは、いつも折り返す）
    pub wrap: bool,
    /// 空白だけの違いも見せる
    pub spaces: bool,
    /// テストのファイルも見せる
    pub tests: bool,
    /// 差分の横に、変わったファイルの木を出す
    pub files: bool,
    /// 足した行と、消した行の色
    pub colors: DiffColors,
    /// ソース管理を見ている間、リモートの新しいものを、ときどき取ってくる
    pub fetch: bool,
    /// コミットメッセージやブランチの名前を書くプラグイン。空か、有効でなければ、先に有効にしたもの
    pub writer: String,
    /// 書いてもらうコミットメッセージの形
    pub message_style: MessageStyle,
    /// 書いてもらうコミットメッセージへの、利用者の指示
    pub message_note: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DiffColors {
    /// 足した行が緑、消した行が赤
    GreenRed,
    /// 足した行が青、消した行がオレンジ。赤と緑を見分けにくい人のため
    BlueOrange,
}

/// コミットメッセージの形。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MessageStyle {
    /// 最近のコミットに合わせる
    Recent,
    /// Conventional Commits
    Conventional,
    /// 短い 1 文
    Plain,
}

impl Default for Changes {
    fn default() -> Self {
        Self {
            tree: false,
            split: false,
            wrap: true,
            spaces: true,
            tests: true,
            files: false,
            colors: DiffColors::GreenRed,
            fetch: false,
            writer: String::new(),
            message_style: MessageStyle::Recent,
            message_note: String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    pub language: Language,
    /// コマンドが動いているタブを閉じる前に、確かめる
    pub confirm_close: bool,
    /// アプリを開いたときに、新しい版があるか確かめる
    pub check_updates: bool,
    /// ⌘Q は、続けて 2 回で終わる
    pub quit_twice: bool,
    /// 初めての案内を、まだ出していない（プロジェクトが 1 つも無いときに、1 回だけ出す）
    pub welcome: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tasks {
    /// タスクに付ける状態の名前。空なら、標準のもの
    pub states: Vec<String>,
    /// この日数だけ動きが無ければ、片付ける。0 なら、しない
    pub archive_after: i64,
}

/// 画面・メニュー・通知・CLI の言語。足すときは、文言の表の一覧（app-core の language.rs）にも足す。
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    /// macOS に合わせる
    #[default]
    System,
    Ja,
    En,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    /// macOS の外観に合わせる
    System,
    Light,
    Dark,
}

/// 利用者が作った配色。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CustomTheme {
    /// 選ぶときに出す名前
    pub title: String,
    pub base: Base,
    /// まだ何も変えていなければ、ファイルには書かれない
    #[serde(default)]
    pub colors: Colors,
}

/// 名前は xterm.js と同じ。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Cursor {
    Block,
    Bar,
    Underline,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Appearance {
    pub theme: Theme,
    /// ライトとダークのときの配色（`themes` の名前か、`<プラグイン>.<配色>`）。空か、見つからなければ、標準のもの
    pub light_theme: String,
    pub dark_theme: String,
    /// 窓の背景にする画像の、絶対パス。空なら、無し
    pub background_image: String,
    /// 背景の画像の濃さ（%）。濃いほど、文字は読みにくい
    pub background_strength: i64,
    /// 窓の後ろを透かす度合い（%）。0 なら、透けない
    pub transparency: i64,
    /// 画面全体の拡大率（%）
    pub zoom: i64,
    /// ボタンの色などを、なめらかに変える
    pub animation: bool,
    /// 分割しているとき、使っていないペインを暗くする
    pub dim_unused: bool,
    /// タブに名前を出す。出さなければ、アイコンだけ
    pub tab_names: bool,
    /// 作業の状態の印
    pub status_marks: Marks,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Marks {
    /// 色だけで見分ける
    Dot,
    /// 形でも見分ける
    Symbol,
}

/// アプリを使っているときの、知らせの出し方。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Active {
    /// アプリの中
    App,
    /// macOS の通知
    System,
    Both,
    Off,
}

/// ほかのアプリを使っているときの、知らせの出し方。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Inactive {
    System,
    Off,
}

/// 中のプログラムの状態の知らせ。見ているタブのことは、いつも知らせない。初めの 3 つと `badge` のほかは、CLI の `notice show` にも使う。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Notifications {
    pub blocked: bool,
    pub done: bool,
    pub error: bool,
    pub active: Active,
    pub inactive: Inactive,
    pub sound: bool,
    /// プログラムが付けた説明を出す
    pub content: bool,
    /// 利用者を待っているものと、結果の出たものの数を、Dock のアイコンに出す
    pub badge: bool,
}

/// エージェントとの会話。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Chat {
    /// 作業の途中で送った指示の扱い。⌘ を押しながら送ると、もう一方になる
    pub follow_up: FollowUp,
    /// 契約の枠を使い切ったら、戻ってから自動で続ける
    pub continue_after_limit: bool,
    /// アプリを終えて途中で止まった作業を、開き直したときに自動で続ける
    pub continue_after_restart: bool,
    /// 作業が終わると、次の指示の候補を出す（エージェントに考えてもらうので、契約の枠を少し使う）
    pub suggest: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FollowUp {
    /// 終わるまで、順番を待つ
    Queue,
    /// 作業の途中でも、すぐに渡す（受け取れる相手だけ）
    Steer,
}

impl Default for Chat {
    fn default() -> Self {
        Self { follow_up: FollowUp::Queue, continue_after_limit: false, continue_after_restart: false, suggest: false }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Terminal {
    /// 新しく開くターミナルのシェルの、絶対パス。空なら、ログインシェル
    pub shell: String,
    /// シェルに渡す引数。空なら、ログインシェルとして起動する
    pub shell_args: Vec<String>,
    /// Mac を再起動した後などに、前の出力を、新しいシェルの上に出す
    pub restore_screen: bool,
    /// フォントの名前。空なら、アプリの既定のもの
    pub font: String,
    /// 文字の大きさ（px）
    pub font_size: i64,
    /// 文字の太さ（100〜900）
    pub font_weight: i64,
    /// 太字の太さ
    pub bold_weight: i64,
    /// `=>` などを、1 つの記号のようにつなげて描く。そう作られた書体のときだけ効く
    pub ligatures: bool,
    /// 行の高さ（文字の高さの何倍か）
    pub line_height: f64,
    /// 文字と枠の間（px）
    pub padding: i64,
    pub cursor: Cursor,
    pub cursor_blink: bool,
    /// 文字と背景の、色の差の下限（コントラスト比。1〜21）。0 なら自動、1 なら変えない
    pub contrast: f64,
    /// 太字を、明るいほうの色で描く
    pub bright_bold: bool,
    /// さかのぼれる行数
    pub scrollback: i64,
    /// スクロールの速さ（倍）。Option を押している間は `scroll_fast` 倍、全画面のプログラムの中では `scroll_programs` 倍
    pub scroll_speed: f64,
    pub scroll_fast: f64,
    pub scroll_programs: f64,
    /// 打つと、一番下に戻る
    pub scroll_on_input: bool,
    /// Shift+Enter で、送信せずに改行を送る
    pub shift_enter_newline: bool,
    pub option_as_alt: bool,
    /// ¥ のキーで `\` を送る
    pub yen_as_backslash: bool,
    /// ダブルクリックで選ぶ範囲を区切る文字。空白は、書かなくても区切る
    pub word_separators: String,
    /// 打っている間、マウスのポインタを隠す
    pub hide_pointer: bool,
    pub copy_on_select: bool,
    pub paste_on_right_click: bool,
    pub paste_on_middle_click: bool,
    /// コピーするとき、選んだ行にそろって付いている行頭の空白を除く
    pub trim_indent_on_copy: bool,
    /// 中のプログラムが、クリップボードに書くのを許す（OSC 52）
    pub program_can_copy: bool,
    /// 中のプログラムが送った画像（kitty・Sixel・iTerm2 の形）を表示する
    pub images: bool,
}

impl Default for General {
    fn default() -> Self {
        Self { language: Language::System, confirm_close: true, check_updates: true, quit_twice: false, welcome: true }
    }
}

impl Default for Worktree {
    fn default() -> Self {
        Self { create: true, base: String::new(), place: String::new(), prefix: String::new(), tidy_days: 0 }
    }
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            theme: Theme::System,
            light_theme: String::new(),
            dark_theme: String::new(),
            background_image: String::new(),
            background_strength: 30,
            transparency: 0,
            zoom: 100,
            animation: false,
            dim_unused: true,
            tab_names: true,
            status_marks: Marks::Dot,
        }
    }
}

impl Default for Notifications {
    fn default() -> Self {
        Self {
            blocked: true,
            done: true,
            error: true,
            active: Active::App,
            inactive: Inactive::System,
            sound: false,
            content: true,
            badge: false,
        }
    }
}

/// ファイルを直す画面。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Editor {
    /// 打ち終えて少し待ったら、自動で保存する
    pub autosave: bool,
    /// 自動で保存するまで待つ長さ（ミリ秒）
    pub autosave_delay: i64,
    /// 長い行を、画面の幅で折り返す
    pub wrap: bool,
    /// 空白とタブを、記号で見せる
    pub whitespace: bool,
    /// フォントの名前。空なら、ターミナルと同じ
    pub font: String,
    /// 文字の大きさ（px）。0 なら、ターミナルと同じ
    pub font_size: i64,
    /// Markdown の、初めの見せ方
    pub markdown: Reading,
    /// 保存するとき、最後が改行でなければ足す
    pub final_newline: bool,
    /// 右の端に、全体の形を小さく出す
    pub minimap: bool,
    /// Vim の操作で直す
    pub vim: bool,
}

/// Markdown の見せ方。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Reading {
    /// 見た目のまま書く
    #[default]
    Rich,
    /// 元の文字
    Source,
    /// 元の文字と見た目を、横に並べる
    Both,
    /// 見た目
    View,
}

impl Default for Editor {
    fn default() -> Self {
        Self {
            autosave: false,
            autosave_delay: 1000,
            wrap: true,
            whitespace: false,
            font: String::new(),
            font_size: 0,
            markdown: Reading::Rich,
            final_newline: false,
            minimap: false,
            vim: false,
        }
    }
}

/// 作業フォルダのファイルの一覧。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Files {
    /// `.` で始まるものも出す
    pub hidden: bool,
    /// git が無視しているものも出す
    pub ignored: bool,
}

impl Default for Files {
    fn default() -> Self {
        Self { hidden: true, ignored: true }
    }
}

impl Default for Terminal {
    fn default() -> Self {
        Self {
            shell: String::new(),
            shell_args: vec![],
            restore_screen: true,
            font: String::new(),
            font_size: 12,
            font_weight: 400,
            bold_weight: 700,
            ligatures: true,
            line_height: 1.0,
            padding: 8,
            cursor: Cursor::Block,
            cursor_blink: false,
            contrast: 0.0,
            bright_bold: true,
            scrollback: 5000,
            scroll_speed: 1.0,
            scroll_fast: 5.0,
            scroll_programs: 1.0,
            scroll_on_input: true,
            shift_enter_newline: true,
            option_as_alt: false,
            yen_as_backslash: true,
            word_separators: "()[]{}',\"`".into(),
            hide_pointer: false,
            copy_on_select: false,
            paste_on_right_click: false,
            paste_on_middle_click: false,
            trim_indent_on_copy: false,
            program_can_copy: false,
            images: true,
        }
    }
}

impl Config {
    /// `project`（フォルダのパス）での worktree の作り方。
    pub fn worktree_in(&self, project: &str) -> Worktree {
        let OwnWorktree { create, base, place, prefix, tidy_days } =
            self.projects.get(project).map(|project| project.worktree.clone()).unwrap_or_default();
        let usual = self.worktree.clone();
        Worktree {
            create: create.unwrap_or(usual.create),
            base: base.unwrap_or(usual.base),
            place: place.unwrap_or(usual.place),
            prefix: prefix.unwrap_or(usual.prefix),
            tidy_days: tidy_days.unwrap_or(usual.tidy_days),
        }
    }

    /// `<操作>` か `<プラグイン>.<コマンド>` に書いてあるキー。文字でない値は、書いてあるとおりに文字にする（読めない理由と一緒に見せる）。
    pub fn shortcut(&self, id: &str) -> Option<String> {
        let value = match id.split_once('.') {
            Some((plugin, command)) => self.shortcuts.get(plugin)?.get(command)?,
            None => self.shortcuts.get(id)?,
        };
        Some(value.as_str().map_or_else(|| value.to_string(), str::to_owned))
    }

    /// None なら消す（標準のキーに戻る）。
    pub fn set_shortcut(&mut self, id: &str, keys: Option<String>) {
        let keys = keys.map(Value::String);
        let (name, value) = match id.split_once('.') {
            None => (id, keys),
            Some((plugin, command)) => {
                let mut commands = match self.shortcuts.remove(plugin) {
                    Some(Value::Table(commands)) => commands,
                    _ => toml::Table::new(),
                };
                commands.remove(command);
                commands.extend(keys.map(|keys| (command.to_owned(), keys)));
                (plugin, (!commands.is_empty()).then_some(Value::Table(commands)))
            }
        };
        self.shortcuts.remove(name);
        self.shortcuts.extend(value.map(|value| (name.to_owned(), value)));
    }

    /// 使える値に直す。
    pub fn checked(mut self) -> Self {
        let appearance = &mut self.appearance;
        appearance.zoom = appearance.zoom.clamp(50, 200);
        appearance.background_strength = appearance.background_strength.clamp(0, 100);
        // 全部は透かさない。窓がどこにあるか、分からなくなる
        appearance.transparency = appearance.transparency.clamp(0, 90);
        let browser = &mut self.browser;
        browser.zoom = browser.zoom.clamp(25, 500);
        browser.home = browser.home.trim().into();
        browser.search = browser.search.trim().into();
        // 言葉の入る所が無いと、何を打っても、同じページが開く
        if !browser.search.starts_with("https://") && !browser.search.starts_with("http://")
            || !browser.search.contains("%s")
        {
            browser.search = Browser::default().search;
        }
        let tasks = &mut self.tasks;
        tasks.archive_after = tasks.archive_after.clamp(0, 365);
        let names = std::mem::take(&mut tasks.states);
        for name in names.iter().map(|name| name.trim()).filter(|name| !name.is_empty()) {
            if !tasks.states.iter().any(|state| state == name) {
                tasks.states.push(name.into());
            }
        }
        let terminal = &mut self.terminal;
        terminal.shell = terminal.shell.trim().into();
        terminal.font_size = terminal.font_size.clamp(8, 32);
        // TOML には nan も書ける
        let within =
            |value: f64, usual: f64, min: f64, max: f64| if value.is_nan() { usual } else { value.clamp(min, max) };
        terminal.line_height = within(terminal.line_height, 1.0, 1.0, 2.0);
        // 0 より大きくて 1 に足りないものは、変えないのと同じ
        terminal.contrast = if terminal.contrast > 0.0 { within(terminal.contrast, 0.0, 1.0, 21.0) } else { 0.0 };
        terminal.scroll_speed = within(terminal.scroll_speed, 1.0, 0.1, 10.0);
        terminal.scroll_fast = within(terminal.scroll_fast, 5.0, 1.0, 20.0);
        terminal.scroll_programs = within(terminal.scroll_programs, 1.0, 0.1, 10.0);
        for weight in [&mut terminal.font_weight, &mut terminal.bold_weight] {
            *weight = (*weight / 100 * 100).clamp(100, 900);
        }
        terminal.padding = terminal.padding.clamp(0, 40);
        terminal.scrollback = terminal.scrollback.clamp(0, 100_000);
        let editor = &mut self.editor;
        editor.autosave_delay = editor.autosave_delay.clamp(200, 60_000);
        editor.font_size = if editor.font_size == 0 { 0 } else { editor.font_size.clamp(8, 32) };
        for font in [&mut self.terminal.font, &mut self.editor.font] {
            // 画面では、引用符で囲んで CSS に入れる
            font.retain(|c| !matches!(c, '"' | '\'' | '\\') && !c.is_control());
            *font = font.trim().into();
        }
        // 登録を消しても、手で書いた知らない項目があると、その表は残る
        let own = self.projects.values_mut().map(|project| &mut project.commands);
        own.chain([&mut self.commands]).for_each(|all| all.retain(|_, quick| !quick.run.trim().is_empty()));
        self
    }
}
