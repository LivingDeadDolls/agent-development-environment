//! 設定。標準の項目は `<分類>.<項目>`、プラグインのものは `plugins.<プラグイン>.<項目>`。

use std::{path::Path, sync::PoisonError};

use config::{Config, CustomTheme};
use kernel::{Arg, Base, Message};
use plugin::Setting;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use task::ProjectId;

use super::{Ask, Change, DONE, Nothing, plugins::broken};
use crate::{
    Core, Shortcut,
    core::background,
    errors::shortcut_error,
    phrases,
    plugins::{Secret, own, put, shared},
    shortcuts::usual,
};

/// 標準の分類。`Config` のほかの項目は、決まった名前の無い入れ物。
const SECTIONS: &[&str] = &[
    "general",
    "appearance",
    "terminal",
    "tasks",
    "editor",
    "files",
    "browser",
    "chat",
    "notifications",
    "worktree",
    "changes",
    "themes",
];
/// そのうち、プロジェクトごとにも決められるもの。
const WORKTREE: &str = "worktree.";

/// プロジェクトごとに決める、標準の項目。無ければ None
fn own_item<'a>(project: &'a mut config::Project, key: &str) -> Option<&'a mut String> {
    match key {
        "changes.base" => Some(&mut project.base),
        NOTE => Some(&mut project.message_note),
        "editor.format" => Some(&mut project.format),
        _ => None,
    }
}
const OWN: &[&str] = &["changes.base", NOTE, "editor.format"];
/// 全体の値もあるもの。プロジェクトで決めていなければ、そちらを使う
const NOTE: &str = "changes.message_note";
/// 同じく、全体の値もある、ブラウザーのもの
const PROFILE: &str = "browser.profile";
const AUTOMATION: &str = "browser.automation";

/// プロジェクトの値を変えるのか。
fn is_own(key: &str, project: Option<ProjectId>) -> bool {
    match key {
        NOTE | PROFILE | AUTOMATION => project.is_some(),
        key => OWN.contains(&key),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct List {
    /// このプロジェクトで変えられるものと、その値
    project: Option<ProjectId>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Set {
    key: String,
    /// 文字で渡すと、項目に合わせて数やオン・オフとして読む
    value: Value,
    /// このプロジェクトだけの値にする
    project: Option<ProjectId>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reset {
    key: String,
    project: Option<ProjectId>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Import {
    app: String,
}

/// ほかのターミナル `app` の設定を取り込むときの、`change_config` に渡す形。取り込めるものが無ければ None。
fn importable(app: &str) -> Option<Value> {
    let read = |path: &Path| std::fs::read_to_string(path).ok();
    let import::Imported { terminal, themes } = import::read(app, &std::env::home_dir()?, &read)?;
    let (mut made, mut chosen) = (Map::new(), Map::new());
    let one = themes.len() == 1;
    for import::Theme { title, dark, colors } in themes {
        let base = if dark { "dark" } else { "light" };
        // 元のアプリでも、1 つだけなら、macOS が明るくても暗くても同じ色になる
        chosen.insert("theme".into(), json!(if one { base } else { "system" }));
        let id = format!("{app}-{base}");
        chosen.insert(format!("{base}_theme"), json!(id));
        made.insert(id, json!({ "title": title, "base": base, "colors": colors }));
    }
    Some(json!({ "terminal": terminal, "themes": made, "appearance": chosen }))
}

impl Core {
    /// 標準の項目を、`{ 分類: { 項目: 値 } }` で変える。null は、項目を消す（作った配色を削除する）。全部を受け取って保存すると、同時に外から変えたものを戻してしまう。
    pub fn change_config(&self, change: Value) -> Result<Config, Message> {
        let _turn = self.changing.lock().unwrap_or_else(PoisonError::into_inner);
        let mut all = json!(self.config_now()?);
        for (section, items) in change.as_object().into_iter().flatten() {
            for (item, value) in items.as_object().into_iter().flatten() {
                if value.is_null() {
                    all[section].as_object_mut().and_then(|items| items.remove(item));
                } else {
                    all[section][item] = value.clone();
                }
            }
        }
        let config = serde_json::from_value(all).map_err(|e| {
            log::error!("bad change of settings: {e}");
            phrases::error_unexpected()
        })?;
        self.save_config(config)
    }

    pub(super) fn config_command(&self, action: &str, ask: Ask) -> Result<Value, Message> {
        match action {
            "list" => {
                let List { project } = ask.read()?;
                let config = self.config_now()?;
                let project = project.map(|project| self.project_path(project)).transpose()?;
                let mut all = vec![];
                if let Some(path) = &project {
                    let values = json!(config.worktree_in(path));
                    let items = values.as_object().into_iter().flatten();
                    all.extend(items.map(|(item, v)| json!({ "key": format!("{WORKTREE}{item}"), "value": v })));
                    let mut own = config.projects.get(path).cloned().unwrap_or_default();
                    all.extend(OWN.iter().map(|key| {
                        let value = own_item(&mut own, key).cloned().filter(|value| *key != NOTE || !value.is_empty());
                        json!({ "key": key, "value": value.unwrap_or_else(|| config.changes.message_note.clone()) })
                    }));
                    let profile = own.browser.profile.as_ref().unwrap_or(&config.browser.profile);
                    let automation = own.browser.automation.unwrap_or(config.browser.automation);
                    all.push(json!({ "key": PROFILE, "value": profile }));
                    all.push(json!({ "key": AUTOMATION, "value": automation }));
                } else {
                    let values = json!(config);
                    for section in SECTIONS {
                        let items = values[section].as_object().into_iter().flatten();
                        all.extend(items.map(|(item, v)| json!({ "key": format!("{section}.{item}"), "value": v })));
                    }
                    all.extend(self.shortcuts(&config).into_iter().map(|Shortcut { id, keys, .. }| {
                        let keys = keys.map(|keys| keys.to_string()).unwrap_or_default();
                        json!({ "key": format!("shortcuts.{id}"), "value": keys })
                    }));
                }
                for plugin in self.installed() {
                    let settings = plugin.manifest.map(|manifest| manifest.settings).unwrap_or_default();
                    for setting in settings.iter().filter(|setting| project.is_none() || setting.project) {
                        let own = project.as_ref().and_then(|path| own(&config, path, &plugin.id, setting));
                        let value = own.unwrap_or_else(|| shared(&config, &plugin.id, setting));
                        all.push(json!({ "key": format!("plugins.{}.{}", plugin.id, setting.key), "value": value }));
                    }
                }
                Ok(all.into())
            }
            "set" => {
                let _turn = self.changing.lock().unwrap_or_else(PoisonError::into_inner);
                let Set { key, value, project } = ask.read()?;
                match (key.strip_prefix("plugins."), project) {
                    (Some(name), _) => self.set_plugin(&key, name, value, project),
                    (None, _) if is_own(&key, project) => self.set_own(&key, Some(value), project),
                    (None, Some(project)) => self.set_worktree(&key, project, Some(&value)),
                    (None, None) => self.set_standard(&key, value),
                }
            }
            "reset" => {
                let _turn = self.changing.lock().unwrap_or_else(PoisonError::into_inner);
                let Reset { key, project } = ask.read()?;
                if is_own(&key, project) {
                    return self.set_own(&key, None, project).and(DONE);
                }
                let mut config = self.config_now()?;
                if let Some(name) = key.strip_prefix("plugins.") {
                    let (plugin, setting) = self.plugin_setting(&key, name)?;
                    let project = self.changeable(&key, &setting, project)?;
                    let kept = if setting.secret { self.keep_secret(&config, &plugin, &setting, "")? } else { None };
                    put(&mut config, project.as_deref(), &plugin, &setting.key, kept);
                } else if let Some(project) = project {
                    return self.set_worktree(&key, project, None).and(DONE);
                } else {
                    let usual = json!(Config::default()).pointer(&pointer(&key)).cloned();
                    return self.set_standard(&key, usual.unwrap_or_default()).map(drop).and(DONE);
                }
                self.save_config(config)?;
                self.tell(Change::Config);
                DONE
            }
            "importable" => {
                let Nothing {} = ask.read()?;
                let mut all = vec![];
                for (app, title) in import::APPS {
                    let Some(change) = importable(app) else { continue };
                    for section in ["terminal", "themes"] {
                        let items = change[section].as_object().into_iter().flatten();
                        let row = |(item, value): (&String, &Value)| json!({ "app": app, "title": title, "key": format!("{section}.{item}"), "value": value });
                        all.extend(items.map(row));
                    }
                }
                Ok(all.into())
            }
            "import" => {
                let Import { app } = ask.read()?;
                let change = importable(&app).ok_or_else(|| phrases::error_import(Arg::Text(app)))?;
                self.change_config(change)?;
                self.tell(Change::Config);
                DONE
            }
            _ => ask.unknown(),
        }
    }

    /// プロジェクトだけの値にし、保存した値を返す。None なら、決めていないことにする。
    fn set_own(&self, key: &str, value: Option<Value>, project: Option<ProjectId>) -> Result<Value, Message> {
        let project = project.ok_or_else(|| phrases::error_config_project(Arg::Text(key.into())))?;
        let path = self.project_path(project)?;
        let mut config = self.config_now()?;
        let own = config.projects.entry(path).or_default();
        let value = value.map(|value| typed(&value, key != AUTOMATION).ok_or_else(|| wrong(key, &value, true, &[])));
        let value = value.transpose()?;
        let text = value.as_ref().and_then(Value::as_str);
        if let Some(item) = own_item(own, key) {
            *item = text.unwrap_or_default().into();
        } else if key == PROFILE {
            text.filter(|id| !id.is_empty()).map_or(Ok(()), |id| self.known_profile(id))?;
            own.browser.profile = text.map(str::to_owned);
        } else {
            let switch = |value: &Value| value.as_bool().ok_or_else(|| wrong(key, value, true, &[]));
            own.browser.automation = value.as_ref().map(switch).transpose()?;
        }
        config.projects.retain(|_, project| *project != config::Project::default());
        self.save_config(config)?;
        self.tell(Change::Config);
        Ok(value.unwrap_or_default())
    }

    fn set_standard(&self, key: &str, value: Value) -> Result<Value, Message> {
        if let Some(id) = key.strip_prefix("themes.") {
            return self.set_theme(key, id, &value);
        }
        if let Some(id) = key.strip_prefix("shortcuts.") {
            return self.set_shortcut(key, id, &value);
        }
        let mut all = json!(self.config_now()?);
        let known = key.split_once('.').is_some_and(|(section, _)| SECTIONS.contains(&section));
        let item = all.pointer_mut(&pointer(key)).filter(|item| known && !item.is_object());
        let item = item.ok_or_else(|| unknown(key))?;
        let [is_text, switch] = [item.is_string(), item.is_boolean()];
        *item = typed(&value, is_text).ok_or_else(|| wrong(key, &value, switch, &[]))?;
        let changed: Config =
            serde_json::from_value(all).map_err(|e| wrong(key, &value, switch, &choices(&e.to_string())))?;
        let base = match key {
            "appearance.light_theme" => Some(Base::Light),
            "appearance.dark_theme" => Some(Base::Dark),
            _ => None,
        };
        let missing = |id: &str| !id.is_empty() && base.is_some_and(|base| !self.has_theme(&changed, id, base));
        if value.as_str().is_some_and(missing) {
            return Err(wrong(key, &value, false, &[]));
        }
        if let Some(path) = value.as_str().filter(|path| key == "appearance.background_image" && !path.is_empty()) {
            background(path)?;
        }
        let saved = json!(self.save_config(changed)?);
        self.tell(Change::Config);
        // 範囲の外の値は、直されている
        Ok(saved.pointer(&pointer(key)).cloned().unwrap_or_default())
    }

    /// 標準の項目を、このプロジェクトだけの値にする。None なら、全体の設定に戻す。使う値を返す。
    fn set_worktree(&self, key: &str, project: ProjectId, value: Option<&Value>) -> Result<Value, Message> {
        let item = key.strip_prefix(WORKTREE).ok_or_else(|| phrases::error_config_shared(Arg::Text(key.into())))?;
        let path = self.project_path(project)?;
        let mut config = self.config_now()?;
        let usual = json!(config.worktree).get(item).cloned().ok_or_else(|| unknown(key))?;
        let given = value.unwrap_or(&Value::Null);
        let wrong = || wrong(key, given, usual.is_boolean(), &[]);
        let own = config.projects.entry(path.clone()).or_default();
        let mut all = json!(own.worktree);
        all[item] = typed(given, usual.is_string()).ok_or_else(wrong)?;
        own.worktree = serde_json::from_value(all).map_err(|_| wrong())?;
        config.projects.retain(|_, project| *project != config::Project::default());
        let saved = json!(self.save_config(config)?.worktree_in(&path));
        self.tell(Change::Config);
        Ok(saved[item].clone())
    }

    /// 利用者が作った配色を、まるごと置き換える。無ければ足し、null なら消す。
    fn set_theme(&self, key: &str, id: &str, value: &Value) -> Result<Value, Message> {
        // `.` は、プラグインの配色の名前と見分けるために使わない
        if id.is_empty() || id.contains('.') {
            return Err(unknown(key));
        }
        let mut config = self.config_now()?;
        let given = typed(value, false).ok_or_else(|| wrong(key, value, false, &[]))?;
        // 色がたくさんあるので、値ではなく、どこが違うかを出す
        let theme: Option<CustomTheme> = serde_json::from_value(given.clone())
            .map_err(|e| phrases::error_config_value(Arg::Text(key.into()), Arg::Text(e.to_string())))?;
        if let Some(theme) = theme {
            config.themes.insert(id.into(), theme);
        } else if config.themes.remove(id).is_none() {
            return Err(unknown(key));
        }
        self.save_config(config)?;
        self.tell(Change::Config);
        Ok(given)
    }

    /// 操作のキーを変える。空なら外し、null なら標準に戻す。ほかの操作のキーなら断る。付けたキーを返す。
    fn set_shortcut(&self, key: &str, id: &str, value: &Value) -> Result<Value, Message> {
        let mut config = self.config_now()?;
        let all = self.shortcuts(&config);
        if all.iter().all(|one| one.id != id) {
            return Err(unknown(key));
        }
        let text = if value.is_null() { Some(usual(id)) } else { value.as_str() };
        let text = text.ok_or_else(|| wrong(key, value, false, &[]))?;
        let others = all.iter().filter(|one| one.id != id);
        let others = others.filter_map(|one| Some((one.id.as_str(), one.keys.as_ref()?)));
        let keys = shortcut::check(others, text).map_err(shortcut_error)?;
        let keys = keys.map(|keys| keys.to_string()).unwrap_or_default();
        config.set_shortcut(id, Some(keys.clone()).filter(|keys| keys != usual(id)));
        self.save_config(config)?;
        self.tell(Change::Config);
        Ok(keys.into())
    }

    fn set_plugin(&self, key: &str, name: &str, value: Value, project: Option<ProjectId>) -> Result<Value, Message> {
        let mut config = self.config_now()?;
        let (plugin, setting) = self.plugin_setting(key, name)?;
        let project = self.changeable(key, &setting, project)?;
        let read = typed(&value, setting.default.is_str()).and_then(|value| serde_json::from_value(value).ok());
        let read: config::Value = read
            .filter(|v| setting.accepts(v))
            .ok_or_else(|| wrong(key, &value, setting.default.is_bool(), &setting.choices))?;
        if setting.secret {
            let kept = self.keep_secret(&config, &plugin, &setting, read.as_str().unwrap_or_default())?;
            put(&mut config, None, &plugin, &setting.key, kept);
            self.save_config(config)?;
            self.tell(Change::Config);
            return DONE;
        }
        // 全体の設定では、既定の値は書かない。プロジェクトでは、全体の設定と違うかもしれないので書く
        let kept = Some(read.clone()).filter(|v| project.is_some() || *v != setting.default);
        put(&mut config, project.as_deref(), &plugin, &setting.key, kept);
        self.save_config(config)?;
        self.tell(Change::Config);
        Ok(json!(read))
    }

    /// 鍵やパスワードを、キーチェーンに置く。空なら消す。返すのは、設定ファイルに書く値。
    fn keep_secret(
        &self,
        config: &Config,
        plugin: &str,
        setting: &Setting,
        secret: &str,
    ) -> Result<Option<config::Value>, Message> {
        let settings = self.plugin(plugin).and_then(|plugin| plugin.manifest.ok()).map(|manifest| manifest.settings);
        let one = Secret::new(config, plugin, &settings.unwrap_or_default(), setting);
        if secret.is_empty() {
            self.keychain.forget(&one.place());
        } else {
            let failed = |problem| phrases::error_secret(Arg::Text(problem));
            self.keychain.keep(&one.place(), secret).map_err(failed)?;
        }
        Ok(Some(one.after(!secret.is_empty())).filter(|kept| !kept.is_empty()).map(Into::into))
    }

    /// `<プラグイン>.<項目>` の指す項目。
    fn plugin_setting(&self, key: &str, name: &str) -> Result<(String, Setting), Message> {
        let (plugin, item) = name.split_once('.').ok_or_else(|| unknown(key))?;
        let manifest = self.plugin(plugin).ok_or_else(|| unknown(key))?.manifest;
        let settings = manifest.map_err(|problem| broken(plugin, problem))?.settings;
        let setting = settings.into_iter().find(|s| s.key == item);
        setting.map(|setting| (plugin.into(), setting)).ok_or_else(|| unknown(key))
    }

    /// 値を持つプロジェクトのパス（全体なら None）。プロジェクトごとに変えられない項目なら失敗。
    fn changeable(&self, key: &str, setting: &Setting, project: Option<ProjectId>) -> Result<Option<String>, Message> {
        match project {
            Some(_) if !setting.project => Err(phrases::error_config_shared(Arg::Text(key.into()))),
            project => project.map(|project| self.project_path(project)).transpose(),
        }
    }

    /// 今の設定。ファイルを読めなければ失敗（既定の値を土台に保存すると、手で書いたものを失う）。
    pub(crate) fn config_now(&self) -> Result<Config, Message> {
        let loaded = self.load_config();
        loaded.error.map_or(Ok(loaded.config), Err)
    }
}

fn pointer(key: &str) -> String {
    format!("/{}", key.replacen('.', "/", 1))
}

/// 文字で渡された値を、項目の種類に合わせる。
pub(super) fn typed(value: &Value, text: bool) -> Option<Value> {
    match value.as_str() {
        Some(value) if !text => serde_json::from_str(value).ok(),
        _ => Some(value.clone()),
    }
}

fn unknown(key: &str) -> Message {
    phrases::error_config_unknown(Arg::Text(key.into()))
}

/// 決まった語から選ぶ項目の、使える語。serde の「expected one of `a`, `b`」から取る。
fn choices(error: &str) -> Vec<String> {
    let listed = error.rsplit_once("expected ").map_or("", |(_, listed)| listed);
    listed.split('`').skip(1).step_by(2).map(str::to_owned).collect()
}

/// `switch` は、オンとオフの項目か。`choices` は使える値で、決まっていなければ空。
pub(super) fn wrong(key: &str, value: &Value, switch: bool, choices: &[String]) -> Message {
    let shown = value.as_str().map_or_else(|| value.to_string(), str::to_owned);
    let [key, shown] = [key.into(), shown].map(Arg::Text);
    // 空の値は、指定なしの意味。見えるように書く
    let listed = choices.iter().map(|c| if c.is_empty() { "\"\"" } else { c });
    let listed: Vec<_> = if switch { vec!["true", "false"] } else { listed.collect() };
    if listed.is_empty() {
        return phrases::error_config_value(key, shown);
    }
    phrases::error_config_choice(Arg::Text(listed.join(", ")), key, shown)
}
