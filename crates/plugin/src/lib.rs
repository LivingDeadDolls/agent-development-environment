//! プラグインの宣言（`plugin.toml`）。

use std::collections::BTreeMap;

use kernel::{Base, Colors};
use serde::{Deserialize, Serialize};
pub use toml::Value;

/// 画面に出す文。文字で書くと、どの言語でも同じ。`{ ja = "…", en = "…" }` と書くと、言語ごと。
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged, expecting = "expected text, or text for each language like { ja = \"…\", en = \"…\" }")]
pub enum Text {
    Same(String),
    Each(BTreeMap<String, String>),
}

impl Text {
    /// `language` の文。無ければ英語、それも無ければ、書いてあるうちの 1 つ。
    pub fn of(&self, language: &str) -> &str {
        match self {
            Self::Same(text) => text,
            Self::Each(all) => {
                let found = all.get(language).or_else(|| all.get("en")).or_else(|| all.values().next());
                found.map_or("", String::as_str)
            }
        }
    }

    /// 文の中の `{name}` を、`name` にする。
    fn named(self, name: &str) -> Self {
        let put = |text: String| text.replace("{name}", name);
        match self {
            Self::Same(text) => Self::Same(put(text)),
            Self::Each(all) => Self::Each(all.into_iter().map(|(language, text)| (language, put(text))).collect()),
        }
    }
}

impl Default for Text {
    fn default() -> Self {
        Self::Same(String::new())
    }
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    /// フォルダの名前と同じ。CLI では、コマンドの 1 つ目の語になる
    pub id: String,
    /// 画面に出す名前。無ければ `id`
    #[serde(default)]
    pub name: Text,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub detail: Text,
    /// このコマンドが動いているタブに、プラグインのアイコンを出す
    #[serde(default)]
    pub programs: Vec<String>,
    /// worktree を作るとき、タスクの名前からブランチの名前を付けるファイル（プラグインのフォルダから見たパス）
    pub branch_run: Option<String>,
    /// 頼まれた文（コミットメッセージなど）を書くファイル。1 つ目の引数が書き方で、材料は標準入力に届く（プラグインのフォルダから見たパス）
    pub text_run: Option<String>,
    /// ターミナルに出たファイルを開くファイル（プラグインのフォルダから見たパス）
    pub open_run: Option<String>,
    /// 打った言葉で探し、見つけたもの（`hits`）を出すファイル（プラグインのフォルダから見たパス）
    pub search_run: Option<String>,
    /// 会話の相手をするファイル。標準入出力で、ACP（Agent Client Protocol）を話す（プラグインのフォルダから見たパス）
    pub agent_run: Option<String>,
    /// `agent_run` に足りないものを入れるファイル。利用者が押したときだけ動かす
    pub agent_setup: Option<String>,
    /// 新しいタブの環境変数に足すもの。「./」で始まる値は、プラグインのフォルダからのパス
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    #[serde(default)]
    pub commands: Vec<Command>,
    #[serde(default)]
    pub events: Vec<Hook>,
    #[serde(default)]
    pub settings: Vec<Setting>,
    #[serde(default)]
    pub themes: Vec<Theme>,
    #[serde(default)]
    pub pages: Vec<Page>,
    pub sidebar: Option<Sidebar>,
    /// サイドバーのタスクのカードに、短い文字を足す
    pub cards: Option<Sidebar>,
    /// アプリに組み込みのものなら、無効にするまで有効
    #[serde(default)]
    pub auto: bool,
    /// 1 つのプラグインで扱う、いくつものエージェント（`spread`）
    #[serde(default)]
    pub agents: Vec<Agent>,
    /// `agents` の 1 つずつに付くもの
    #[serde(default)]
    pub each: Each,
    /// `spread` で分けたものなら、`Agent::with`。宣言には書けない
    #[serde(skip)]
    pub with: BTreeMap<String, String>,
}

/// エージェント 1 つ。`each` の宣言を持つ、別のプラグインのように扱う。
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Agent {
    pub id: String,
    pub name: String,
    /// このうちのどれかが、この Mac に入っていれば使える
    pub programs: Vec<String>,
    /// スクリプトに渡す値。`prompt` が無ければ、初めの指示は渡せない
    #[serde(default)]
    pub with: BTreeMap<String, String>,
}

/// エージェントの 1 つずつに付くもの。文の中の `{name}` は、そのエージェントの名前になる。
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Each {
    pub commands: Vec<Command>,
    pub settings: Vec<Setting>,
}

impl Manifest {
    /// `agents` の 1 つずつを、別のプラグインの宣言にする。
    pub fn spread(&self) -> Vec<Self> {
        let one = |Agent { id, name, programs, with }: &Agent| {
            let command = |command: &Command| Command {
                title: command.title.clone().named(name),
                prompt: command.prompt && with.contains_key("prompt"),
                ..command.clone()
            };
            let setting = |setting: &Setting| Setting { detail: setting.detail.clone().named(name), ..setting.clone() };
            Self {
                id: id.clone(),
                name: Text::Same(name.clone()),
                programs: programs.clone(),
                commands: self.each.commands.iter().map(command).collect(),
                settings: self.each.settings.iter().map(setting).collect(),
                with: with.clone(),
                ..Self::default()
            }
        };
        self.agents.iter().map(one).collect()
    }
}

/// タブとして開く HTML のページ 1 つ。ペインの中身の種類としては、`<プラグイン>.<id>` と呼ぶ。
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Page {
    pub id: String,
    pub title: Text,
    /// HTML のファイル（プラグインのフォルダから見たパス）
    pub file: String,
    /// 画面で並べる所（`TabNew` か `Panel`）。無ければ、CLI とスクリプトからだけ開ける
    pub menu: Option<Menu>,
}

/// サイドバーに出すもの。渡すのはデータだけで（下の行は `rows`、カードは `cards`）、描くのは標準の部品。
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sidebar {
    /// データを出すファイル（プラグインのフォルダから見たパス）
    pub run: String,
    /// 何秒ごとに動かすか
    pub every: u64,
}

/// サイドバーの行 1 つ。
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Row {
    pub title: String,
    pub value: String,
    /// 棒の長さ（0〜100）。無ければ、棒を出さない
    pub ratio: Option<f64>,
    /// 乗せたときに出す説明
    pub detail: String,
    pub tone: Option<Tone>,
    /// 棒に付ける目印の場所（0〜100）
    pub mark: Option<f64>,
    /// 押したときにすること。1 つなら、それが動く。いくつもあれば、メニューで選ぶ
    pub items: Vec<Item>,
}

/// 行を押したときにすること 1 つ。
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Item {
    pub title: String,
    /// 今選んでいるもの
    pub selected: bool,
    /// 動かす、このプラグインのコマンド（`Command::id`）
    pub command: String,
    pub args: Vec<String>,
}

/// プラグインが探して見つけたもの 1 つ。選ぶと、`command` が動く。
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Hit {
    pub title: String,
    pub detail: String,
    /// 動かす、このプラグインのコマンド（`Command::id`）
    pub command: String,
    pub args: Vec<String>,
}

/// 見つけたものの上限。
const HITS: usize = 20;

/// 探した結果を読む。1 行に 1 つ「題<タブ>補足<タブ>操作<タブ>引数…」。題か操作の無い行は、選べないので飛ばす。
pub fn hits(text: &str) -> Vec<Hit> {
    let one = |line: &str| {
        let mut parts = line.split('\t').map(str::trim);
        let [title, detail, command] = std::array::from_fn(|_| parts.next().unwrap_or_default().to_owned());
        let args = parts.map(str::to_owned).collect();
        (!title.is_empty() && !command.is_empty()).then_some(Hit { title, detail, command, args })
    };
    text.lines().filter_map(one).take(HITS).collect()
}

/// 行とカードの目立たせ方。
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Tone {
    Done,
    Warning,
    Error,
}

impl Tone {
    fn of(name: &str) -> Option<Self> {
        match name {
            "done" => Some(Self::Done),
            "warning" => Some(Self::Warning),
            "error" => Some(Self::Error),
            _ => None,
        }
    }
}

/// カードに足す短い文字 1 つ。
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Card {
    /// タスクの番号
    pub task: i64,
    pub text: String,
    /// 乗せたときに出す説明
    pub detail: String,
    pub tone: Option<Tone>,
    /// 押すと開くページ
    pub url: Option<String>,
}

/// 出す行の上限。
const ROWS: usize = 12;
/// カードに足すものの、全部のタスクを合わせた上限。
const CARDS: usize = 1000;
/// 1 つの行を押したときに出す項目の上限。
const ITEMS: usize = 20;
/// サイドバーのスクリプトを動かす間隔の下限（秒）。
const OFTEN: u64 = 10;

/// 行のスクリプトの出力を読む。1 行に 1 つ「見出し<タブ>値<タブ>割合<タブ>説明<タブ>色<タブ>目印」で、見出しのほかは、無くてもよい。
/// タブで始まる行「<タブ>項目<タブ>印<タブ>操作<タブ>引数…」は、すぐ上の行を押したときにすること。
pub fn rows(text: &str) -> Vec<Row> {
    let part = |text: &str| text.parse().ok().filter(|part: &f64| part.is_finite()).map(|part| part.clamp(0.0, 100.0));
    let mut rows: Vec<Row> = Vec::new();
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        let mut parts = line.split('\t').map(str::trim);
        if line.starts_with('\t') {
            let [_, title, chosen, command] = std::array::from_fn(|_| parts.next().unwrap_or_default());
            if let Some(row) = rows.last_mut().filter(|row| row.items.len() < ITEMS && !command.is_empty()) {
                let args = parts.map(str::to_owned).collect();
                row.items.push(Item {
                    title: title.into(),
                    selected: chosen == "selected",
                    command: command.into(),
                    args,
                });
            }
            continue;
        }
        // 上限の後の項目が、残した最後の行のものにならないように、ここで終える
        if rows.len() == ROWS {
            break;
        }
        let [title, value, ratio, detail, tone, mark] = std::array::from_fn(|_| parts.next().unwrap_or_default());
        rows.push(Row {
            title: title.into(),
            value: value.into(),
            ratio: part(ratio),
            detail: detail.into(),
            tone: Tone::of(tone),
            mark: part(mark),
            items: Vec::new(),
        });
    }
    rows
}

/// カードのスクリプトの出力を読む。1 行に 1 つ「タスクの番号<タブ>文字<タブ>説明<タブ>色<タブ>URL」で、文字の後ろは、無くてもよい。
/// 番号か文字の無い行は飛ばす。開くのは、Web のページだけ。
pub fn cards(text: &str) -> Vec<Card> {
    let card = |line: &str| {
        let mut parts = line.split('\t').map(str::trim);
        let [task, text, detail, tone, url] = std::array::from_fn(|_| parts.next().unwrap_or_default());
        let web = url.starts_with("https://") || url.starts_with("http://");
        Some(Card {
            task: task.parse().ok()?,
            text: Some(text).filter(|text| !text.is_empty())?.into(),
            detail: detail.into(),
            tone: Tone::of(tone),
            url: web.then(|| url.into()),
        })
    };
    text.lines().filter_map(card).take(CARDS).collect()
}

/// 配色 1 つ。設定では `<プラグイン>.<id>` で選ぶ。色を変えるだけで何も動かさないので、有効にしなくても選べる。
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Theme {
    pub id: String,
    pub title: Text,
    pub base: Base,
    pub colors: Colors,
}

/// できること 1 つ。画面からも CLI からも、同じ名前（`<プラグイン>.<id>`）で呼ぶ。
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Command {
    pub id: String,
    pub title: Text,
    /// 動かすファイル（プラグインのフォルダから見たパス）
    pub run: String,
    /// 画面で並べる所。無ければ、CLI とほかのプラグインからだけ呼べる
    pub menu: Option<Menu>,
    /// メニューでは、この設定の選択肢を横に並べて、選んでもらう。選んだ値は、最後の引数で渡る
    pub choices: Option<String>,
    /// このプラグインのページからだけ動かせる。外のサービスに書き込むものなどを、エージェントやほかのプラグインが、
    /// 利用者の知らないうちに動かせないように
    #[serde(default)]
    pub page_only: bool,
    /// エージェントを始めるもの。新しいタスクで一緒に始めるものとして選べ、`programs` は、指示を打ち込める相手になる
    #[serde(default)]
    pub starts: bool,
    /// エージェントを始めるもので、1 つ目の引数に、初めの指示を渡せる（`starts` も付く）
    #[serde(default)]
    pub prompt: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Menu {
    /// タブ列の「+」の隣
    TabNew,
    /// `programs` のコマンドが動いているタブの、右クリックのメニュー。1 つ目の引数に、そのタブの名前が渡る
    Tab,
    /// サイドバーのタスクの、右クリックのメニュー。開いているタスクのために、`TabNew` と同じ所にも並べる
    Task,
    /// 右のサイドパネル。HTML のページだけ
    Panel,
    /// 「ソース管理」のメニューと、「コミットしてプッシュ」の後の続き。コマンドだけ
    Changes,
}

/// 出来事が起きたときに、自動で動かすもの 1 つ。
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hook {
    pub on: On,
    /// 動かすファイル（プラグインのフォルダから見たパス）
    pub run: String,
}

/// 出来事。スクリプトにも、環境変数で同じ名前が渡る。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum On {
    /// タスクを作った。worktree を作るなら、できた後
    TaskAdded,
    /// これからタスクを消す。worktree もターミナルも、まだある
    TaskRemoving,
    /// タブの中のプログラムが、利用者の答えを待っている
    TabBlocked,
    /// タブの中のプログラムの作業が終わった
    TabDone,
    /// タブの中のプログラムの作業が失敗した
    TabError,
}

/// 設定の項目 1 つ。値の種類（文字・整数・オンとオフ）は、`default` で決まる。
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Setting {
    pub key: String,
    pub title: Text,
    #[serde(default)]
    pub detail: Text,
    pub default: Value,
    /// 文字の項目で、この中から選ぶ。空の文字は「指定なし」
    #[serde(default)]
    pub choices: Vec<String>,
    /// 選択肢を調べて出すファイル（プラグインのフォルダから見たパス）。調べられなければ `choices` を使う
    pub choices_run: Option<String>,
    /// プロジェクトごとに変えられる
    #[serde(default)]
    pub project: bool,
    /// 鍵やパスワード。設定ファイルには書かずに、キーチェーンに置く
    #[serde(default)]
    pub secret: bool,
    /// `secret` のものを、これらの項目（接続先など）の値ごとに分ける。値を変えても、前の値のときの鍵は渡さない
    #[serde(default)]
    pub secret_for: Vec<String>,
    /// ほかの項目が、この値のときにだけ使う（`{ service = "other" }`）。使わない間は、画面に出さない
    #[serde(default)]
    pub when: BTreeMap<String, String>,
}

impl Setting {
    /// 使える値か。選択肢を調べるものは、いつ何が選べるか分からないので、どの文字でもよい。
    pub fn accepts(&self, value: &Value) -> bool {
        let open = self.choices.is_empty() || self.choices_run.is_some();
        let chosen = |text: &str| open || self.choices.iter().any(|choice| choice == text);
        self.default.same_type(value) && value.as_str().is_none_or(chosen)
    }
}

/// 宣言を読む。`folder` は、置いてあるフォルダの名前。`reserved` は、プラグインに使わせない名前。
pub fn read(text: &str, folder: &str, reserved: &[&str]) -> Result<Manifest, String> {
    let mut manifest: Manifest = toml::from_str(text).map_err(|e| e.to_string())?;
    let Manifest { id, name, commands, each, .. } = &mut manifest;
    if *name == Text::default() {
        *name = Text::Same(id.clone());
    }
    commands.iter_mut().chain(&mut each.commands).for_each(|command| command.starts |= command.prompt);
    check(&manifest, reserved)?;
    if manifest.id != folder {
        return Err(format!("id {:?} must be the name of the folder ({folder:?})", manifest.id));
    }
    let mut seen = vec![manifest.id.clone()];
    for agent in manifest.spread() {
        check(&agent, reserved)?;
        if agent.programs.is_empty() || seen.contains(&agent.id) {
            return Err(format!("agent {:?} needs programs, and an id of its own", agent.id));
        }
        seen.push(agent.id);
    }
    Ok(manifest)
}

fn check(manifest: &Manifest, reserved: &[&str]) -> Result<(), String> {
    let word = |text: &str| {
        text.starts_with(|c: char| c.is_ascii_lowercase())
            && text.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    };
    let Manifest { id, env, agent_run, agent_setup, commands, settings, themes, pages, sidebar, cards, .. } = manifest;
    if !word(id) || reserved.contains(&id.as_str()) {
        return Err(format!("id {id:?} cannot be used"));
    }
    // 使えない名前を渡すと、シェルが起動しない
    let plain = |name: &str| {
        !name.starts_with(|c: char| c.is_ascii_digit())
            && !name.is_empty()
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    };
    if let Some(name) = env.keys().find(|name| !plain(name)) {
        return Err(format!("env {name:?} cannot be used as the name of a variable"));
    }
    if agent_setup.is_some() && agent_run.is_none() {
        return Err("agent_setup needs agent_run".into());
    }
    for (i, command) in commands.iter().enumerate() {
        if !word(&command.id) || commands[..i].iter().any(|other| other.id == command.id) {
            return Err(format!("command id {:?} cannot be used", command.id));
        }
        if command.menu == Some(Menu::Panel) {
            return Err(format!(
                "menu of command {:?} must be \"tab-new\", \"tab\", \"task\" or \"changes\"",
                command.id
            ));
        }
        if command.page_only && (command.menu.is_some() || pages.is_empty()) {
            return Err(format!("command {:?} is page_only, so it needs a page and cannot have a menu", command.id));
        }
    }
    for (i, setting) in settings.iter().enumerate() {
        let key = &setting.key;
        // 環境変数の名前にもなる
        if !word(&key.replace('_', "-")) || key.contains('-') || settings[..i].iter().any(|other| other.key == *key) {
            return Err(format!("setting key {key:?} cannot be used"));
        }
        if setting.secret && (setting.default != Value::from("") || setting.project || !setting.choices.is_empty()) {
            return Err(format!("setting {key:?} is secret, so default must be \"\", without project or choices"));
        }
        let shared = |key: &String| settings.iter().any(|one| one.key == *key && !one.secret && !one.project);
        if !setting.secret_for.is_empty() && !(setting.secret && setting.secret_for.iter().all(shared)) {
            return Err(format!(
                "secret_for of setting {key:?} must be on a secret, and name settings without project"
            ));
        }
        if !setting.when.keys().all(|one| one != key && shared(one)) {
            return Err(format!("when of setting {key:?} must name other settings without project"));
        }
        // 画面は、choices のあるものを、選ぶ欄で出す
        if setting.choices_run.is_some() && setting.choices.is_empty() {
            return Err(format!("setting {key:?} has choices_run, so it also needs choices to use when asking fails"));
        }
        if !(setting.default.is_str() || setting.default.is_integer() || setting.default.is_bool())
            || !setting.accepts(&setting.default)
        {
            return Err(format!(
                "default of setting {key:?} must be text, an integer or a boolean, and one of its choices"
            ));
        }
    }
    let listed = |key: &String| settings.iter().any(|setting| setting.key == *key && !setting.choices.is_empty());
    if let Some(command) = commands.iter().find(|c| c.choices.as_ref().is_some_and(|key| !listed(key))) {
        return Err(format!("choices of command {:?} must be the key of a setting that has choices", command.id));
    }
    for (i, theme) in themes.iter().enumerate() {
        if !word(&theme.id) || themes[..i].iter().any(|other| other.id == theme.id) {
            return Err(format!("theme id {:?} cannot be used", theme.id));
        }
    }
    for (i, page) in pages.iter().enumerate() {
        if !word(&page.id) || pages[..i].iter().any(|other| other.id == page.id) {
            return Err(format!("page id {:?} cannot be used", page.id));
        }
        // ほかのメニューは、コマンドを動かすもの
        if matches!(page.menu, Some(Menu::Tab | Menu::Task | Menu::Changes)) {
            return Err(format!("menu of page {:?} must be \"tab-new\" or \"panel\"", page.id));
        }
    }
    for (name, shown) in [("sidebar", sidebar), ("cards", cards)] {
        if shown.as_ref().is_some_and(|shown| shown.every < OFTEN) {
            return Err(format!("every of the {name} must be {OFTEN} or more (seconds)"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const FULL: &str = r##"
        id = "x-1"
        agent_run = "./agent.sh"
        agent_setup = "./setup.sh"
        env = { X_1 = "./a" }
        [[commands]]
        id = "start"
        title = "Start"
        run = "./start.sh"
        menu = "tab-new"
        choices = "model_name"
        prompt = true
        [[events]]
        on = "task-added"
        run = "./prepare.sh"
        [[settings]]
        key = "model_name"
        title = "Model"
        default = "a"
        choices = ["a", "b"]
        project = true
        [[themes]]
        id = "night"
        title = "Night"
        base = "dark"
        colors = { panel = "#0A1b2c", bright_red = "#ff0000" }
        [[pages]]
        id = "main"
        title = "Main"
        file = "./main.html"
        menu = 'tab-new'
        [sidebar]
        run = "./rows.sh"
        every = 60
        [cards]
        run = "./cards.sh"
        every = 30
    "##;

    #[test]
    fn a_manifest_is_read_with_its_defaults() {
        let manifest = read(FULL, "x-1", &[]).unwrap();
        assert_eq!((manifest.name.of("ja"), manifest.commands[0].menu), ("x-1", Some(Menu::TabNew)));
        assert_eq!(manifest.events, [Hook { on: On::TaskAdded, run: "./prepare.sh".into() }]);
        assert_eq!((manifest.commands[0].choices.as_deref(), manifest.commands[0].prompt), (Some("model_name"), true));
        let model = &manifest.settings[0];
        let accepted = ["a".into(), "c".into(), Value::Integer(1)].map(|value: Value| model.accepts(&value));
        assert_eq!(accepted, [true, false, false]);
        let colors = [("bright_red", "#ff0000"), ("panel", "#0A1b2c")].map(|(name, color)| (name.into(), color.into()));
        let colors = Colors::try_from(std::collections::BTreeMap::from(colors)).unwrap();
        assert_eq!((manifest.themes[0].base, &manifest.themes[0].colors), (Base::Dark, &colors));
        let found = read(&FULL.replace("project = true", "choices_run = \"./c.sh\""), "x-1", &[]).unwrap();
        assert!(found.settings[0].accepts(&"c".into()) && !found.settings[0].accepts(&Value::Integer(1)));
    }

    #[test]
    fn hits_without_a_title_or_a_command_are_left_out() {
        let hit = |title: &str, detail: &str, command: &str, args: &[&str]| Hit {
            title: title.into(),
            detail: detail.into(),
            command: command.into(),
            args: args.iter().map(|&one| one.into()).collect(),
        };
        let text = "#7 a\tb\topen\t7\tx y\n\n\tb\topen\nc\td\n e \t\tgo\r\n";
        assert_eq!(hits(text), [hit("#7 a", "b", "open", &["7", "x y"]), hit("e", "", "go", &[])]);
        assert_eq!(hits(&"a\t\tb\n".repeat(99)).len(), HITS);
    }

    #[test]
    fn rows_are_read_whatever_is_missing_or_wrong() {
        let row = |title: &str, value: &str, ratio, detail: &str, tone| Row {
            title: title.into(),
            value: value.into(),
            ratio,
            detail: detail.into(),
            tone,
            mark: None,
            items: Vec::new(),
        };
        let text = "週\t42%\t42.5\t戻る\twarning\n\n見出しだけ\n a \t\t-3\t\tpink\textra\tmore\nb\tx\tNaN\t\terror\r\nc\t\t999\n";
        let expected = [
            row("週", "42%", Some(42.5), "戻る", Some(Tone::Warning)),
            row("見出しだけ", "", None, "", None),
            row("a", "", Some(0.0), "", None),
            row("b", "x", None, "", Some(Tone::Error)),
            row("c", "", Some(100.0), "", None),
        ];
        assert_eq!(rows(text), expected);
        assert_eq!(rows(&"a\n".repeat(99)).len(), ROWS);
        assert_eq!(rows(""), []);

        let text = "\t行が無い\t\tx\na\t1\t2\t\t\t50.5\n\t仕事\tselected\tuse\t~/a b\t\n\t詳しく\t\topen\n\t動かすものが無い\nb\n";
        let item = |title: &str, selected, command: &str, args: &[&str]| Item {
            title: title.into(),
            selected,
            command: command.into(),
            args: args.iter().map(|&arg| arg.into()).collect(),
        };
        let mut pressed = row("a", "1", Some(2.0), "", None);
        pressed.mark = Some(50.5);
        pressed.items = vec![item("仕事", true, "use", &["~/a b", ""]), item("詳しく", false, "open", &[])];
        assert_eq!(rows(text), [pressed, row("b", "", None, "", None)]);
        let many = rows(&format!("{}{}", "a\n\tx\t\ty\n".repeat(ROWS + 1), "\tx\t\ty\n".repeat(99)));
        assert_eq!((many.len(), many.last().map(|row| row.items.len())), (ROWS, Some(1)));
        assert_eq!(rows(&format!("a\n{}", "\tx\t\ty\n".repeat(99)))[0].items.len(), ITEMS);
    }

    #[test]
    fn cards_are_read_only_when_the_task_and_the_text_are_there() {
        let card = |task, text: &str, detail: &str, tone, url: Option<&str>| Card {
            task,
            text: text.into(),
            detail: detail.into(),
            tone,
            url: url.map(Into::into),
        };
        let text = "3\t#12\tマージできます\tdone\thttps://example.com/12\n4\t下書き\nx\t#1\n5\t \tなし\n\n6\ta\t\tpink\tfile:///etc/hosts\r\n";
        let expected = [
            card(3, "#12", "マージできます", Some(Tone::Done), Some("https://example.com/12")),
            card(4, "下書き", "", None, None),
            card(6, "a", "", None, None),
        ];
        assert_eq!(cards(text), expected);
        assert_eq!(cards(&"1\ta\n".repeat(CARDS + 1)).len(), CARDS);
    }

    #[test]
    fn a_text_is_written_once_or_for_each_language() {
        let title = |written: &str| {
            let manifest = read(&FULL.replace("title = \"Start\"", &format!("title = {written}")), "x-1", &[]);
            manifest.map(|manifest| ["ja", "en"].map(|language| manifest.commands[0].title.of(language).to_owned()))
        };
        assert_eq!(title("'Start'").unwrap(), ["Start", "Start"]);
        assert_eq!(title("{ ja = '始める', en = 'Start' }").unwrap(), ["始める", "Start"]);
        assert_eq!(title("{ de = 'Starten', en = 'Start' }").unwrap(), ["Start", "Start"], "無い言語は、英語");
        assert_eq!(title("{ ja = '始める' }").unwrap(), ["始める", "始める"]);
        assert!(title("1").unwrap_err().contains("for each language"), "{:?}", title("1"));
    }

    #[test]
    fn many_agents_are_declared_in_one_table() {
        const MANY: &str = r##"
            id = "many"
            version = "2"
            commands = [{ id = "own", title = "Own", run = "own.sh" }]
            [[each.commands]]
            id = "start"
            title = { ja = "{name}を開く", en = "Open {name}" }
            run = "./start.sh"
            prompt = true
            [[each.settings]]
            key = "command"
            title = "Path"
            detail = "Leave blank to use {name}."
            default = ""
            [[agents]]
            id = "one"
            name = "One"
            programs = ["one", "1"]
            with = { prompt = "-i" }
            [[agents]]
            id = "two"
            name = "Two"
            programs = ["two"]
        "##;
        let manifest = read(MANY, "many", &[]).unwrap();
        assert_eq!(manifest.commands.len(), 1, "自分のものは、混ざらない");
        let [one, two] = &manifest.spread()[..] else { panic!() };
        let start = |agent: &Manifest| {
            let [Command { title, starts, prompt, .. }] = &agent.commands[..] else { panic!() };
            (title.of("ja").to_owned(), *starts, *prompt)
        };
        assert_eq!(start(one), ("Oneを開く".into(), true, true));
        assert_eq!(start(two), ("Twoを開く".into(), true, false), "指示を渡せないものは、始めるだけ");
        // プラグインの版は、エージェントの版ではない
        assert_eq!((one.settings[0].detail.of("ja"), one.version.as_str()), ("Leave blank to use One.", ""));

        let refused = |from: &str, to: &str| {
            assert!(MANY.contains(from), "{from}");
            read(&MANY.replace(from, to), "many", &["tab"]).unwrap_err()
        };
        for id in ["one", "many", "tab", "2"] {
            assert!(refused("id = \"two\"", &format!("id = {id:?}")).contains(id), "{id}");
        }
        assert!(refused("[\"two\"]", "[]").contains("programs"));
        assert!(refused("[\"two\"]", "[\"two\"]\ndetail = \"x\"").contains("detail"));
    }

    #[test]
    fn what_would_not_work_is_refused_with_a_reason() {
        let refused = |from: &str, to: &str| {
            assert!(FULL.contains(from), "{from}");
            read(&FULL.replace(from, to), "x-1", &["tab"]).unwrap_err()
        };
        assert!(refused("x-1", "tab").contains("cannot be used"));
        assert!(refused("x-1", "y").contains("name of the folder"));
        assert!(refused("menu =", "menue =").contains("menue"));
        for name in ["'X=1'", "1X", "''"] {
            assert!(refused("X_1", name).contains("name of a variable"), "{name}");
        }
        assert!(refused("\"start\"", "\"a b\"").contains("command id"));
        assert!(refused("\"task-added\"", "\"task-made\"").contains("`tab-blocked`"), "使える名前を並べる");
        assert!(refused("choices = \"model_name\"", "choices = \"other\"").contains("choices of command"));
        assert!(refused("agent_run = \"./agent.sh\"", "").contains("agent_run"));
        assert!(refused("model_name", "model-name").contains("setting key"));
        assert!(refused("\"a\"\n", "\"z\"\n").contains("default"));
        assert!(refused("\"a\"\n", "1.5\n").contains("default"));
        assert!(refused("choices = [\"a\", \"b\"]", "choices_run = \"./c.sh\"").contains("also needs choices"));
        assert!(refused("\"night\"", "\"a.b\"").contains("theme id"));
        assert!(refused("\"main\"", "\"a.b\"").contains("page id"));
        for place in ["'tab'", "'task'"] {
            assert!(refused("'tab-new'", place).contains("tab-new"));
        }
        assert!(refused("menu = \"tab-new\"", "menu = \"panel\"").contains("menu of command"));
        assert!(refused("menu = \"tab-new\"", "menu = \"tab-new\"\npage_only = true").contains("page_only"));
        let alone = "id = 'x'\n[[commands]]\nid = 'a'\ntitle = 'A'\nrun = 'a'\npage_only = true";
        assert!(read(alone, "x", &[]).unwrap_err().contains("needs a page"));
        assert!(refused("every = 60", "every = 9").contains("10 or more"));
        assert!(refused("\"dark\"", "\"dim\"").contains("dim"));
        assert!(refused("bright_red", "pink").contains("bright_white"));
        for color in ["red", "#fff", "#12345g", "#ff0000;}"] {
            assert!(refused("#ff0000", color).contains("#rrggbb"), "{color}");
        }
    }
}
