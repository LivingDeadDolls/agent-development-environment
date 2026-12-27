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
    /// 新しいタスクの画面のボタンで、ワークツリー名とブランチ名を付けるもの
    pub names: Option<Names>,
    /// 新しいタスクの画面のボタンで、ほかのサービスのもの（Issue など）を取り込むもの
    pub import: Option<Import>,
    /// ターミナルに出たファイルを開くファイル（プラグインのフォルダから見たパス）
    pub open_run: Option<String>,
    /// このエージェントがスキルを読むフォルダ（`~/` で始まる）。共通の場所（`~/.agents/skills`）を読まないものだけが書く
    pub skill_folder: Option<String>,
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
    pub setting_groups: Vec<SettingGroup>,
    #[serde(default)]
    pub setting_pages: Vec<SettingPage>,
    #[serde(default)]
    pub themes: Vec<Theme>,
    #[serde(default)]
    pub pages: Vec<Page>,
}

impl Manifest {
    /// 配色だけなら、有効にする操作は要らない。
    pub fn themes_only(&self) -> bool {
        !self.themes.is_empty()
            && self.programs.is_empty()
            && self.names.is_none()
            && self.import.is_none()
            && self.open_run.is_none()
            && self.skill_folder.is_none()
            && self.env.is_empty()
            && self.commands.is_empty()
            && self.events.is_empty()
            && self.settings.is_empty()
            && self.setting_groups.is_empty()
            && self.setting_pages.is_empty()
            && self.pages.is_empty()
    }
}

/// 新しいタスクの元にするものを探し、できたタスクに紐付けるもの。
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Import {
    /// ボタンの名前
    pub title: Text,
    /// `list <言葉>` で探し、`link <値> <題>` で、`TASK_ID` のタスクに紐付けるファイル（プラグインのフォルダから見たパス）
    pub run: String,
}

/// 取り込めるもの 1 つ。
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Importable {
    pub value: String,
    /// タスクの名前になる
    pub title: String,
    /// 見分けるための、短い文字（`#7` など）
    pub label: String,
}

/// 1 行に 1 つの「値<タブ>題<タブ>短い文字」。題の無い行は捨てる。
pub fn importables(said: &str) -> Vec<Importable> {
    let one = |line: &str| {
        let mut parts = line.split('\t').map(|part| part.trim().to_owned());
        let (value, title) = (parts.next()?, parts.next().filter(|title| !title.is_empty())?);
        (!value.is_empty()).then(|| Importable { value, title, label: parts.next().unwrap_or_default() })
    };
    said.lines().filter_map(one).collect()
}

/// タスクの名前（引数）から、ワークツリー名とブランチ名を付けるもの。
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Names {
    /// 名前を 1 行ずつ出すファイル（プラグインのフォルダから見たパス）
    pub run: String,
    /// 使うかを決める、オン・オフの設定
    pub setting: String,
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

/// 棒の目立たせ方。
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Tone {
    Warning,
    Error,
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
    /// エージェントを始めるもので、1 つ目の引数に、初めの指示を渡せる。新しいタスクで一緒に始めるものとして選べ、
    /// `programs` は、指示を打ち込める相手になる
    #[serde(default)]
    pub prompt: bool,
    /// 新しいタスクの画面で、このエージェントと一緒に選べる設定（`choices` のあるもの）。選んだ値は、その起動だけで使う
    #[serde(default)]
    pub options: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Menu {
    /// タブ列の「+」の隣
    TabNew,
    /// `programs` のコマンドが動いているタブの、右クリックのメニュー。1 つ目の引数に、そのタブの名前が渡る
    Tab,
    /// 右のサイドパネル。HTML のページだけ
    Panel,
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
    /// タブの中のプログラムが、動き始めてから最初の作業を始めた
    TabStarted,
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
    /// 全体の値は、この子ページ（`SettingPage` の `id`）で変える。設定の画面には、欄を並べない
    pub page: Option<String>,
    /// プロジェクトごとに変えられる
    #[serde(default)]
    pub project: bool,
    /// シェルで動かす文字（コマンドや引数）を打つもの。画面では、コードの欄にする
    #[serde(default)]
    pub code: bool,
}

/// いくつかの設定を、決まった組み合わせ（`sets`）から 1 つ選んで、まとめて変えるもの。設定の画面では 1 行にし、個別の項目は折りたたんでおく。
/// 覚えるのは個別の値だけで、どの組み合わせかは、値から分かる（どれとも違えば「カスタム」と出る）。
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SettingGroup {
    pub id: String,
    pub title: Text,
    #[serde(default)]
    pub detail: Text,
    /// まとめる設定（`Setting` の `key`）
    pub keys: Vec<String>,
    pub sets: Vec<SettingSet>,
}

/// 組み合わせ 1 つ。
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SettingSet {
    pub title: Text,
    #[serde(default)]
    pub detail: Text,
    /// `keys` の全部の値
    pub values: BTreeMap<String, Value>,
}

/// 設定の画面で、プラグインの中に開く子ページ 1 つ。渡すのは行のデータだけで（`page_rows`）、描くのは標準の部品。
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SettingPage {
    pub id: String,
    pub title: Text,
    /// 行の並びの見出し
    #[serde(default)]
    pub heading: Text,
    /// 絵の名前（画面の表にあるもの）。書くと、ページを開く行に、この絵と行の数を出す
    pub icon: Option<String>,
    /// 行を出すファイル（プラグインのフォルダから見たパス）。引数があれば、`actions` の操作をする
    pub run: String,
    #[serde(default)]
    pub actions: Vec<PageAction>,
}

/// 子ページでできること 1 つ。`run` のファイルに、`id`・行の値・打った文字を、引数で渡す。
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PageAction {
    pub id: String,
    pub title: Text,
    pub place: Place,
    /// `Heading` に出すボタンの絵の名前（画面の表にあるもの）
    pub icon: Option<String>,
    /// 動かす前に打ってもらう文字の、見出し。欄には、行の `label` を入れておく
    pub input: Option<Text>,
    /// 終わるまで長く待つものの、待っている間に出す文。一緒に出す「キャンセル」を押すと、`cancel` を引数にして、もう 1 つ動かす
    pub waiting: Option<Text>,
}

/// 待っている操作を、途中でやめるときの引数。
pub const CANCEL: &str = "cancel";

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Place {
    /// 見出しの右の、絵だけのボタン。行の値は渡らない
    Heading,
    /// 行の右のボタン
    Row,
    /// 行の右の「⋯」のメニュー
    More,
    /// 行をドラッグで並べ替えたとき。打った文字の代わりに、動かした後の順番（1 から）が渡る。行の `actions` に書かなくてよい
    Drag,
}

/// 子ページの行 1 つ。
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PageRow {
    pub value: String,
    pub title: String,
    /// 短い文字。無ければ空
    pub label: String,
    pub detail: String,
    /// 今使っているもの
    pub current: bool,
    /// この行でできること（`PageAction` の `id`）
    pub actions: Vec<String>,
    /// 下の段に並べる棒
    pub meters: Vec<Meter>,
}

/// 割合の棒 1 つ。
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Meter {
    pub title: String,
    /// 棒の長さ（0〜100）
    pub ratio: f64,
    /// 棒の隣に出す文
    pub text: String,
    pub tone: Option<Tone>,
}

/// 「見出し=割合=文=色」。割合が読めないものは出さない。
pub fn meter(text: &str) -> Option<Meter> {
    let mut parts = text.split('=');
    let [title, ratio, text, tone] = std::array::from_fn(|_| parts.next().unwrap_or_default());
    let ratio = ratio.trim().parse().ok().filter(|ratio: &f64| ratio.is_finite())?.clamp(0.0, 100.0);
    let tone = match tone {
        "warning" => Some(Tone::Warning),
        "error" => Some(Tone::Error),
        _ => None,
    };
    Some(Meter { title: title.into(), ratio, text: text.into(), tone })
}

/// 子ページのスクリプトの出力を読む。1 行に 1 つ「値<タブ>見出し<タブ>短い文字<タブ>説明<タブ>今のものなら current<タブ>できること（空白区切り）」。
/// その後ろに、棒を「<タブ>見出し=割合=文=色」で、いくつでも足せる。
pub fn page_rows(text: &str) -> Vec<PageRow> {
    let row = |line: &str| {
        let mut parts = line.split('\t');
        let [value, title, label, detail, current, actions] = std::array::from_fn(|_| parts.next().unwrap_or_default());
        PageRow {
            value: value.into(),
            title: title.into(),
            label: label.into(),
            detail: detail.into(),
            current: current == "current",
            actions: actions.split_whitespace().map(str::to_owned).collect(),
            meters: parts.filter_map(meter).collect(),
        }
    };
    let mut rows: Vec<PageRow> = vec![];
    for row in text.lines().filter(|line| !line.trim().is_empty()).map(row) {
        // 値で見分けるので、同じものは 1 つ目だけ
        if rows.iter().all(|other| other.value != row.value) {
            rows.push(row);
        }
    }
    rows
}

impl Setting {
    /// 使える値か。選択肢を調べるものは、いつ何が選べるか分からないので、どの文字でもよい。
    pub fn accepts(&self, value: &Value) -> bool {
        let chosen = |text: &str| self.choices_run.is_some() || self.choices.iter().any(|choice| choice == text);
        self.default.same_type(value) && (self.choices.is_empty() || value.as_str().is_some_and(chosen))
    }
}

/// 宣言を読む。`folder` は、置いてあるフォルダの名前。`reserved` は、プラグインに使わせない名前。
pub fn read(text: &str, folder: &str, reserved: &[&str]) -> Result<Manifest, String> {
    let mut manifest: Manifest = toml::from_str(text).map_err(|e| e.to_string())?;
    let word = |text: &str| {
        text.starts_with(|c: char| c.is_ascii_lowercase())
            && text.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    };
    let Manifest {
        id,
        name,
        names,
        skill_folder,
        env,
        commands,
        settings,
        setting_groups,
        setting_pages,
        themes,
        pages,
        ..
    } = &mut manifest;
    if !word(id) || reserved.contains(&id.as_str()) {
        return Err(format!("id {id:?} cannot be used"));
    }
    if id != folder {
        return Err(format!("id {id:?} must be the name of the folder ({folder:?})"));
    }
    if *name == Text::default() {
        *name = Text::Same(id.clone());
    }
    // ~/ を除いた所が / で始まると、ホームに連結したとき絶対パスになる
    let outside = |path: &str| path.starts_with('/') || path.split('/').any(|part| part == "..");
    if skill_folder.as_ref().is_some_and(|at| at.strip_prefix("~/").is_none_or(outside)) {
        return Err("skill_folder must be a folder in the home folder, like \"~/.x/skills\"".into());
    }
    let chosen = |key: &String| settings.iter().any(|setting| setting.key == *key && !setting.choices.is_empty());
    if let Some(command) = commands.iter().find(|one| !one.options.iter().all(chosen)) {
        return Err(format!("options of command {:?} must be keys of settings that have choices", command.id));
    }
    let switches = |key: &str| settings.iter().any(|setting| setting.key == key && setting.default.is_bool());
    if names.as_ref().is_some_and(|names| !switches(&names.setting)) {
        return Err("setting of names must be the key of a setting that is true or false".into());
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
    for (i, command) in commands.iter().enumerate() {
        if !word(&command.id) || commands[..i].iter().any(|other| other.id == command.id) {
            return Err(format!("command id {:?} cannot be used", command.id));
        }
        if command.menu == Some(Menu::Panel) {
            return Err(format!("menu of command {:?} must be \"tab-new\" or \"tab\"", command.id));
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
        // 画面は、choices のあるものを、選ぶ欄で出す
        if setting.choices_run.is_some() && setting.choices.is_empty() {
            return Err(format!("setting {key:?} has choices_run, so it also needs choices to use when asking fails"));
        }
        if !(setting.default.is_str() || setting.default.is_integer() || setting.default.is_bool())
            || !setting.accepts(&setting.default)
        {
            return Err(format!(
                "default of setting {key:?} must be text, an integer or a boolean. With choices, use text from the list"
            ));
        }
    }
    let listed = |key: &String| settings.iter().any(|setting| setting.key == *key && !setting.choices.is_empty());
    if let Some(command) = commands.iter().find(|c| c.choices.as_ref().is_some_and(|key| !listed(key))) {
        return Err(format!("choices of command {:?} must be the key of a setting that has choices", command.id));
    }
    for (i, group) in setting_groups.iter().enumerate() {
        let SettingGroup { id, keys, sets, .. } = group;
        if !word(id) || setting_groups[..i].iter().any(|other| other.id == *id) {
            return Err(format!("setting group id {id:?} cannot be used"));
        }
        let parts: Vec<_> = settings.iter().filter(|setting| keys.contains(&setting.key)).collect();
        let taken = setting_groups[..i].iter().any(|other| other.keys.iter().any(|key| keys.contains(key)));
        if parts.len() != keys.len() || parts.len() < 2 || taken {
            return Err(format!("keys of setting group {id:?} must be two or more settings, each in only one group"));
        }
        // 片方だけをプロジェクトで変えられると、画面でまとめて選べない
        if parts.iter().any(|setting| setting.project != parts[0].project || setting.page.is_some()) {
            return Err(format!("settings of group {id:?} must have the same `project` and no `page`"));
        }
        let whole = |set: &SettingSet| {
            set.values.len() == parts.len()
                && parts.iter().all(|part| set.values.get(&part.key).is_some_and(|value| part.accepts(value)))
        };
        if sets.is_empty() || !sets.iter().all(whole) {
            return Err(format!("each set of group {id:?} must have a usable value for every key"));
        }
    }
    for (i, page) in setting_pages.iter().enumerate() {
        if !word(&page.id) || setting_pages[..i].iter().any(|other| other.id == page.id) {
            return Err(format!("setting page id {:?} cannot be used", page.id));
        }
        for (i, action) in page.actions.iter().enumerate() {
            let taken = action.id == CANCEL || page.actions[..i].iter().any(|other| other.id == action.id);
            if !word(&action.id) || taken {
                return Err(format!("action id {:?} cannot be used", action.id));
            }
            if (action.place == Place::Heading) != action.icon.is_some() {
                return Err(format!("action {:?} needs an icon if its place is \"heading\", and only then", action.id));
            }
        }
    }
    let paged = |id: &String| setting_pages.iter().any(|page| page.id == *id);
    if let Some(setting) = settings.iter().find(|s| s.page.as_ref().is_some_and(|id| !paged(id))) {
        return Err(format!("page of setting {:?} must be the id of a setting page", setting.key));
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
        // タブの右クリックのメニューは、そのタブの番号を渡して、コマンドを動かすもの
        if page.menu == Some(Menu::Tab) {
            return Err(format!("menu of page {:?} must be \"tab-new\" or \"panel\"", page.id));
        }
    }
    Ok(manifest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_example_in_the_plugin_guide_loads_as_written() {
        let guide = include_str!("../../../plugins/README.md");
        let (_, example) = guide.split_once("```toml\n").unwrap();
        let (text, _) = example.split_once("\n```").unwrap();
        let manifest = read(text, "hello", &[]).unwrap();
        assert_eq!(manifest.pages[0].menu, Some(Menu::TabNew));
    }

    const FULL: &str = r##"
        id = "x-1"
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
        [[settings]]
        key = "list"
        title = "List"
        default = ""
        page = "people"
        [[setting_pages]]
        id = "people"
        title = "People"
        run = "./people.sh"
        [[setting_pages.actions]]
        id = "add"
        title = "Add"
        place = "heading"
        icon = "plus"
        [[setting_pages.actions]]
        id = "use"
        title = "Use"
        place = "row"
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
    fn only_text_settings_can_have_choices() {
        for default in ["1", "true"] {
            let setting = format!("id = 'x'\n[[settings]]\nkey = 'k'\ntitle = 'K'\ndefault = {default}\n");
            assert!(read(&setting, "x", &[]).is_ok());
            for run in ["", "choices_run = 'ask.sh'"] {
                let text = format!("{setting}choices = ['{default}', 'other']\n{run}");
                assert!(read(&text, "x", &[]).unwrap_err().contains("choices"), "{text}");
            }
        }
    }

    #[test]
    fn a_group_of_settings_needs_a_value_for_every_key() {
        let read = |from: &str, to: &str| {
            let text = r#"
                id = "x"
                settings = [
                    { key = "a", title = "A", default = "", choices = ["", "1"], project = true },
                    { key = "b", title = "B", default = false, project = true },
                    { key = "c", title = "C", default = "" },
                ]
                [[setting_groups]]
                id = "both"
                title = "Both"
                keys = ["a", "b"]
                sets = [{ title = "On", values = { a = "1", b = true } }]
            "#;
            assert!(text.contains(from), "{from}");
            read(&text.replace(from, to), "x", &[])
        };
        assert_eq!(read("both", "both").unwrap().setting_groups[0].sets[0].values["b"], Value::Boolean(true));
        for (from, to, reason) in [
            ("\"a\", \"b\"]", "\"a\", \"z\"]", "two or more settings"),
            ("\"a\", \"b\"]", "\"a\"]", "two or more settings"),
            ("\"a\", \"b\"]", "\"a\", \"c\"]", "same `project`"),
            (", b = true", "", "every key"),
            ("a = \"1\"", "a = \"9\"", "every key"),
            ("\"both\"", "\"a.b\"", "group id"),
        ] {
            let e = read(from, to).unwrap_err();
            assert!(e.contains(reason), "{to}: {e}");
        }
    }

    #[test]
    fn rows_of_a_page_are_read_even_if_the_end_is_missing() {
        let row = |value: &str, title: &str, label: &str, detail: &str, current, actions: &[&str]| PageRow {
            value: value.into(),
            title: title.into(),
            label: label.into(),
            detail: detail.into(),
            current,
            actions: actions.iter().map(|&id| id.to_owned()).collect(),
            meters: vec![],
        };
        // 値が空の行もある
        let text = "\tme\t\tPro\tcurrent\trename\n\n~/a b\tyou\twork\t\t\tuse  rename\nalone\n~/a b\tagain\n";
        let expected = [
            row("", "me", "", "Pro", true, &["rename"]),
            row("~/a b", "you", "work", "", false, &["use", "rename"]),
            row("alone", "", "", "", false, &[]),
        ];
        assert_eq!(page_rows(text), expected);
        let meters = |text: &str| page_rows(&format!("a\t\t\t\t\t{text}")).remove(0).meters;
        let one = |title: &str, ratio, text: &str, tone| Meter { title: title.into(), ratio, text: text.into(), tone };
        assert_eq!(
            meters("\tw=26=26% used=\th=900=x=error\tz=NaN=\t=\tk=5"),
            [one("w", 26.0, "26% used", None), one("h", 100.0, "x", Some(Tone::Error)), one("k", 5.0, "", None)]
        );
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
    fn what_would_not_work_is_refused_with_a_reason() {
        let refused = |from: &str, to: &str| {
            assert!(FULL.contains(from), "{from}");
            read(&FULL.replace(from, to), "x-1", &["tab"]).unwrap_err()
        };
        assert!(refused("x-1", "tab").contains("cannot be used"));
        assert!(refused("x-1", "y").contains("name of the folder"));
        assert!(refused("menu = \"tab-new\"", "menue = \"tab-new\"").contains("menue"));
        assert!(refused("menu = 'tab-new'", "menue = 'tab-new'").contains("menue"));
        for at in ["/a/skills", "~/../a", "~//a/skills", "~///a/skills"] {
            assert!(refused("env =", &format!("skill_folder = {at:?}\nenv =")).contains("home folder"), "{at}");
        }
        for name in ["'X=1'", "1X", "''"] {
            assert!(refused("X_1", name).contains("name of a variable"), "{name}");
        }
        assert!(refused("\"start\"", "\"a b\"").contains("command id"));
        assert!(refused("\"task-added\"", "\"task-made\"").contains("`tab-blocked`"), "使える名前を並べる");
        assert!(refused("choices = \"model_name\"", "choices = \"other\"").contains("choices of command"));
        assert!(refused("model_name", "model-name").contains("setting key"));
        assert!(refused("\"a\"\n", "\"z\"\n").contains("default"));
        assert!(refused("\"a\"\n", "1.5\n").contains("default"));
        assert!(refused("choices = [\"a\", \"b\"]", "choices_run = \"./c.sh\"").contains("also needs choices"));
        assert!(refused("id = \"people\"", "id = \"a.b\"").contains("setting page id"));
        assert!(refused("page = \"people\"", "page = \"other\"").contains("id of a setting page"));
        for id in ["cancel", "add"] {
            assert!(refused("\"use\"", &format!("{id:?}")).contains("action id"), "{id}");
        }
        assert!(refused("icon = \"plus\"", "").contains("needs an icon"));
        assert!(refused("\"night\"", "\"a.b\"").contains("theme id"));
        assert!(refused("\"main\"", "\"a.b\"").contains("page id"));
        assert!(refused("'tab-new'", "'tab'").contains("tab-new"));
        assert!(refused("menu = \"tab-new\"", "menu = \"panel\"").contains("menu of command"));
        assert!(refused("menu = \"tab-new\"", "menu = \"tab-new\"\npage_only = true").contains("page_only"));
        let alone = "id = 'x'\n[[commands]]\nid = 'a'\ntitle = 'A'\nrun = 'a'\npage_only = true";
        assert!(read(alone, "x", &[]).unwrap_err().contains("needs a page"));
        assert!(refused("\"dark\"", "\"dim\"").contains("dim"));
        assert!(refused("bright_red", "pink").contains("bright_white"));
        for color in ["red", "#fff", "#12345g", "#ff0000;}"] {
            assert!(refused("#ff0000", color).contains("#rrggbb"), "{color}");
        }
    }
}
