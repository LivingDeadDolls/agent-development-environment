//! 設定。標準の項目は `<分類>.<項目>`、プラグインのものは `plugins.<プラグイン>.<項目>`。

use std::sync::PoisonError;

use config::{Config, CustomTheme, Worktree};
use kernel::{Arg, Base, Message};
use plugin::Setting;
use serde::Deserialize;
use serde_json::{Value, json};
use task::ProjectId;

use super::{Ask, Change, DONE, plugins::broken};
use crate::{
    Core, Shortcut,
    core::background,
    errors::shortcut_error,
    files::DEFAULT_APP,
    phrases,
    plugins::{own, put, shared},
    shortcuts::usual,
};

/// 標準の分類。`Config` のほかの項目は、決まった名前の無い入れ物。
const SECTIONS: &[&str] = &[
    "general",
    "appearance",
    "terminal",
    "editor",
    "files",
    "browser",
    "notifications",
    "changes",
    "worktree",
    "themes",
];
/// プロジェクトごとにだけ決める、標準の項目。変更を比べる、起点のブランチ
const BASE: &str = "changes.base";
/// 全体の値も、プロジェクトだけの値もあるもの
const PROFILE: &str = "browser.profile";
const AUTOMATION: &str = "browser.automation";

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
                if project.is_none() {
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
                if let Some(path) = &project {
                    let own = config.projects.get(path).map(|project| &project.base).filter(|base| !base.is_empty());
                    all.push(json!({ "key": BASE, "value": own.unwrap_or(&config.changes.base) }));
                    let mut own = config.projects.get(path).map(|own| own.worktree.clone()).unwrap_or_default();
                    if own.folder.is_empty() {
                        own.folder.clone_from(&config.worktree.folder);
                    }
                    [own.naming, own.branch_naming] = config.naming(path).map(str::to_owned);
                    let items = worktree_items(&own);
                    let items = items.as_object().into_iter().flatten();
                    all.extend(items.map(|(item, v)| json!({ "key": format!("worktree.{item}"), "value": v })));
                    // プロジェクトで決めていなければ、全体の値
                    let own = config.projects.get(path).map(|own| own.browser.clone()).unwrap_or_default();
                    let profile = own.profile.as_ref().unwrap_or(&config.browser.profile);
                    all.push(json!({ "key": PROFILE, "value": profile }));
                    let automation = own.automation.unwrap_or(config.browser.automation);
                    all.push(json!({ "key": AUTOMATION, "value": automation }));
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
                if let Some(item) = own_worktree(&key, project) {
                    return self.set_worktree(&key, item, Some(value), project);
                }
                if let Some(project) = project.filter(|_| [PROFILE, AUTOMATION].contains(&key.as_str())) {
                    return self.set_browser(&key, Some(value), project);
                }
                match key.strip_prefix("plugins.") {
                    Some(name) => self.set_plugin(&key, name, value, project),
                    None if key == BASE && project.is_some() => {
                        self.set_base(value.as_str().unwrap_or_default(), project)
                    }
                    None if project.is_some() => Err(phrases::error_config_shared(Arg::Text(key))),
                    None => self.set_standard(&key, value),
                }
            }
            "reset" => {
                let _turn = self.changing.lock().unwrap_or_else(PoisonError::into_inner);
                let Reset { key, project } = ask.read()?;
                if let Some(item) = own_worktree(&key, project) {
                    return self.set_worktree(&key, item, None, project).and(DONE);
                }
                if let Some(project) = project.filter(|_| [PROFILE, AUTOMATION].contains(&key.as_str())) {
                    return self.set_browser(&key, None, project).and(DONE);
                }
                if key == BASE && project.is_some() {
                    return self.set_base("", project).and(DONE);
                }
                let mut config = self.config_now()?;
                if let Some(name) = key.strip_prefix("plugins.") {
                    let (plugin, setting) = self.plugin_setting(&key, name)?;
                    let project = self.changeable(&key, &setting, project)?;
                    put(&mut config, project.as_deref(), &plugin, &setting, None);
                } else if project.is_some() {
                    return Err(phrases::error_config_shared(Arg::Text(key)));
                } else {
                    let usual = json!(Config::default()).pointer(&pointer(&key)).cloned();
                    return self.set_standard(&key, usual.unwrap_or_default()).map(drop).and(DONE);
                }
                self.save_config(config)?;
                self.tell(Change::Config);
                DONE
            }
            _ => ask.unknown(),
        }
    }

    /// 空なら、決めていないことにする。
    fn set_base(&self, base: &str, project: Option<ProjectId>) -> Result<Value, Message> {
        let project = project.ok_or_else(|| phrases::error_config_project(Arg::Text(BASE.into())))?;
        let path = self.project_path(project)?;
        let mut config = self.config_now()?;
        config.projects.entry(path).or_default().base = base.into();
        config.projects.retain(|_, project| *project != config::Project::default());
        self.save_config(config)?;
        self.tell(Change::Config);
        Ok(base.into())
    }

    /// ブラウザーの、プロジェクトだけの値。None なら、全体と同じに戻す。
    fn set_browser(&self, key: &str, value: Option<Value>, project: ProjectId) -> Result<Value, Message> {
        let path = self.project_path(project)?;
        let value = value.map(|value| typed(&value, key == PROFILE).ok_or_else(|| wrong(key, &value, true, &[])));
        let value = value.transpose()?;
        let mut config = self.config_now()?;
        let own = &mut config.projects.entry(path).or_default().browser;
        if key == PROFILE {
            let id = value.as_ref().and_then(Value::as_str);
            id.filter(|id| !id.is_empty()).map_or(Ok(()), |id| self.known_profile(id))?;
            own.profile = id.map(str::to_owned);
        } else {
            let switch = |value: &Value| value.as_bool().ok_or_else(|| wrong(key, value, true, &[]));
            own.automation = value.as_ref().map(switch).transpose()?;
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
        if let Some(editor) = value.as_str().filter(|id| key == "general.editor" && !id.is_empty()) {
            let editors = self.editors().into_iter().map(|(id, _)| id);
            let all: Vec<_> = ["".into(), DEFAULT_APP.into()].into_iter().chain(editors).collect();
            if !all.iter().any(|id| id == editor) {
                return Err(wrong(key, &value, false, &all));
            }
        }
        if let Some(path) = value.as_str().filter(|path| key == "appearance.background_image" && !path.is_empty()) {
            background(path)?;
        }
        let saved = json!(self.save_config(changed)?);
        self.tell(Change::Config);
        // 範囲の外の値は、直されている
        Ok(saved.pointer(&pointer(key)).cloned().unwrap_or_default())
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
        put(&mut config, project.as_deref(), &plugin, &setting, Some(read.clone()));
        self.save_config(config)?;
        self.tell(Change::Config);
        Ok(json!(read))
    }

    /// 画面で選んだセットを一度に変える。全項目が null なら、まとめて元に戻す。
    pub fn set_plugin_group(
        &self,
        plugin: &str,
        group: &str,
        values: Value,
        project: Option<ProjectId>,
    ) -> Result<(), Message> {
        let _turn = self.changing.lock().unwrap_or_else(PoisonError::into_inner);
        let key = format!("plugins.{plugin}.{group}");
        let manifest = self.plugin(plugin).ok_or_else(|| unknown(&key))?.manifest;
        let manifest = manifest.map_err(|problem| broken(plugin, problem))?;
        let group = manifest.setting_groups.iter().find(|g| g.id == group).ok_or_else(|| unknown(&key))?;
        // 画面を出した後に宣言が変わったら、別の値を入れたり、別の項目を消したりしない
        let reset: Value = group.keys.iter().map(|key| (key.clone(), Value::Null)).collect();
        let chosen = if values == reset {
            None
        } else {
            let set = group.sets.iter().find(|set| json!(set.values) == values);
            Some(set.ok_or_else(|| wrong(&key, &values, false, &[]))?)
        };
        // 宣言を読むときに、全項目の値が使えることと、project が同じことを確かめてある
        let mut parts = manifest.settings.iter().filter(|setting| group.keys.contains(&setting.key)).peekable();
        let project = self.changeable(&key, parts.peek().ok_or_else(|| unknown(&key))?, project)?;
        let mut config = self.config_now()?;
        for setting in parts {
            let value = chosen.and_then(|set| set.values.get(&setting.key)).cloned();
            put(&mut config, project.as_deref(), plugin, setting, value);
        }
        self.save_config(config)?;
        self.tell(Change::Config);
        Ok(())
    }

    /// プロジェクトの、worktree を作ったときと消す前のコマンド。`value` が None なら、既定に戻す。
    fn set_worktree(
        &self,
        key: &str,
        item: &str,
        value: Option<Value>,
        project: Option<ProjectId>,
    ) -> Result<Value, Message> {
        let project = project.ok_or_else(|| phrases::error_config_project(Arg::Text(key.into())))?;
        let path = self.project_path(project)?;
        let mut config = self.config_now()?;
        let own = &mut config.projects.entry(path.clone()).or_default().worktree;
        let mut items = worktree_items(own);
        let usual = worktree_items(&Worktree::default()).get(item).cloned().ok_or_else(|| unknown(key))?;
        let value = value.unwrap_or(usual);
        items[item] = value.clone();
        *own = serde_json::from_value(items).map_err(|e| wrong(key, &value, false, &choices(&e.to_string())))?;
        config.projects.retain(|_, project| *project != config::Project::default());
        let saved = self.save_config(config)?;
        self.tell(Change::Config);
        let own = saved.projects.get(&path).map(|own| own.worktree.clone()).unwrap_or_default();
        Ok(worktree_items(&own)[item].take())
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

/// 決めていない項目も入れたもの（保存する形には、決めたものしか無い）。
fn worktree_items(Worktree { folder, naming, branch_naming, setup, run, cleanup }: &Worktree) -> Value {
    json!({ "folder": folder, "naming": naming, "branch_naming": branch_naming, "setup": setup, "run": run, "cleanup": cleanup })
}

/// プロジェクトごとに決める、worktree の項目の名前。全体の値もあるのは、作る場所と、名前の決まり。
fn own_worktree(key: &str, project: Option<ProjectId>) -> Option<&str> {
    key.strip_prefix("worktree.")
        .filter(|item| project.is_some() || !["folder", "naming", "branch_naming"].contains(item))
}

fn pointer(key: &str) -> String {
    format!("/{}", key.replacen('.', "/", 1))
}

/// 文字で渡された値を、項目の種類に合わせる。
fn typed(value: &Value, text: bool) -> Option<Value> {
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
