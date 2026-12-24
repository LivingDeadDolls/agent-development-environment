//! プラグインの宣言（`plugin.toml`）。

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
pub use toml::Value;

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    /// フォルダの名前と同じ。CLI では、コマンドの 1 つ目の語になる
    pub id: String,
    /// 画面に出す名前。無ければ `id`
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub detail: String,
    /// このコマンドが動いているタブに、プラグインのアイコンを出す
    #[serde(default)]
    pub programs: Vec<String>,
    /// 新しいタブの環境変数に足すもの。「./」で始まる値は、プラグインのフォルダからのパス
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    #[serde(default)]
    pub commands: Vec<Command>,
    #[serde(default)]
    pub settings: Vec<Setting>,
    #[serde(default)]
    pub themes: Vec<Theme>,
}

/// 配色 1 つ。設定では `<プラグイン>.<id>` で選ぶ。色を変えるだけで何も動かさないので、有効にしなくても選べる。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Theme {
    pub id: String,
    pub title: String,
    pub base: Base,
    /// 名前（`COLORS`）→ `#rrggbb`。書いていない色は、標準のまま
    pub colors: BTreeMap<String, String>,
}

/// ライトとダークの、どちらのときに使うものか。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Base {
    Light,
    Dark,
}

/// 変えられる色。画面の変数との対応は ui/src/domain/theme.ts。
#[rustfmt::skip]
const COLORS: &[&str] = &[
    "background", "panel", "raised", "text", "muted", "line", "accent", "on_accent", "focus", "error", "blocked", "done", "match", "match_current",
    // ターミナルの 16 色
    "black", "red", "green", "yellow", "blue", "magenta", "cyan", "white",
    "bright_black", "bright_red", "bright_green", "bright_yellow", "bright_blue", "bright_magenta", "bright_cyan", "bright_white",
];

/// できること 1 つ。画面からも CLI からも、同じ名前（`<プラグイン>.<id>`）で呼ぶ。
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Command {
    pub id: String,
    pub title: String,
    /// 動かすファイル（プラグインのフォルダから見たパス）
    pub run: String,
    /// 画面で並べる所。無ければ、CLI とほかのプラグインからだけ呼べる
    pub menu: Option<Menu>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Menu {
    /// タブ列の「+」の隣
    TabNew,
    /// `programs` のコマンドが動いているタブの、右クリックのメニュー。1 つ目の引数に、そのタブの名前が渡る
    Tab,
}

/// 設定の項目 1 つ。値の種類（文字・整数・オンとオフ）は、`default` で決まる。
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Setting {
    pub key: String,
    pub title: String,
    #[serde(default)]
    pub detail: String,
    pub default: Value,
    /// 文字の項目で、この中から選ぶ。空の文字は「指定なし」
    #[serde(default)]
    pub choices: Vec<String>,
    /// 選択肢を調べて出すファイル（プラグインのフォルダから見たパス）。調べられなければ `choices` を使う
    pub choices_run: Option<String>,
    /// プロジェクトごとに変えられる
    #[serde(default)]
    pub project: bool,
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
    let word = |text: &str| {
        text.starts_with(|c: char| c.is_ascii_lowercase())
            && text.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    };
    let Manifest { id, name, env, commands, settings, themes, .. } = &mut manifest;
    if !word(id) || reserved.contains(&id.as_str()) {
        return Err(format!("id {id:?} cannot be used"));
    }
    if id != folder {
        return Err(format!("id {id:?} must be the name of the folder ({folder:?})"));
    }
    if name.is_empty() {
        name.clone_from(id);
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
                "default of setting {key:?} must be text, an integer or a boolean, and one of its choices"
            ));
        }
    }
    for (i, theme) in themes.iter().enumerate() {
        if !word(&theme.id) || themes[..i].iter().any(|other| other.id == theme.id) {
            return Err(format!("theme id {:?} cannot be used", theme.id));
        }
        for (name, color) in &theme.colors {
            if !COLORS.contains(&name.as_str()) {
                return Err(format!("color {name:?} of theme {:?} is not one of {}", theme.id, COLORS.join(", ")));
            }
            // 画面では、そのまま CSS に入れる
            let hex =
                color.strip_prefix('#').filter(|hex| hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()));
            if hex.is_none() {
                return Err(format!(
                    "color {name:?} of theme {:?} must be written as #rrggbb, not {color:?}",
                    theme.id
                ));
            }
        }
    }
    Ok(manifest)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FULL: &str = r##"
        id = "x-1"
        env = { X_1 = "./a" }
        [[commands]]
        id = "start"
        title = "Start"
        run = "./start.sh"
        menu = "tab-new"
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
    "##;

    #[test]
    fn a_manifest_is_read_with_its_defaults() {
        let manifest = read(FULL, "x-1", &[]).unwrap();
        assert_eq!((manifest.name.as_str(), manifest.commands[0].menu), ("x-1", Some(Menu::TabNew)));
        let model = &manifest.settings[0];
        let accepted = ["a".into(), "c".into(), Value::Integer(1)].map(|value: Value| model.accepts(&value));
        assert_eq!(accepted, [true, false, false]);
        assert_eq!((manifest.themes[0].base, manifest.themes[0].colors["panel"].as_str()), (Base::Dark, "#0A1b2c"));
        let found = read(&FULL.replace("project = true", "choices_run = \"./c.sh\""), "x-1", &[]).unwrap();
        assert!(found.settings[0].accepts(&"c".into()) && !found.settings[0].accepts(&Value::Integer(1)));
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
        assert!(refused("model_name", "model-name").contains("setting key"));
        assert!(refused("\"a\"\n", "\"z\"\n").contains("default"));
        assert!(refused("\"a\"\n", "1.5\n").contains("default"));
        assert!(refused("choices = [\"a\", \"b\"]", "choices_run = \"./c.sh\"").contains("also needs choices"));
        assert!(refused("\"night\"", "\"a.b\"").contains("theme id"));
        assert!(refused("\"dark\"", "\"dim\"").contains("dim"));
        assert!(refused("bright_red", "pink").contains("bright_white"));
        for color in ["red", "#fff", "#12345g", "#ff0000;}"] {
            assert!(refused("#ff0000", color).contains("#rrggbb"), "{color}");
        }
    }
}
