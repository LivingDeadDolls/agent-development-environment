//! プラグインの一覧と、オンとオフ。プラグインのコマンドの呼び出し。

use std::{collections::BTreeMap, path::Path, sync::PoisonError};

use config::Config;
use kernel::{Arg, Message, TaskId};
use plugin::{Manifest, Setting};
use serde::Deserialize;
use serde_json::{Value, json};
use task::ProjectId;

use super::{Ask, Change, DONE, Nothing, config::wrong};
use crate::{
    Core,
    errors::task_error,
    phrases,
    plugins::{Installed, misused, own, shared},
};

/// プラグインが、覚えておきたいものを置くフォルダ。
const PLUGIN_DATA: &str = "TASK_PLUGIN_DATA";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct List {
    /// 設定の値を、このプロジェクトのものにする
    project: Option<ProjectId>,
    /// アイコンも、画像の URL で返す（画面が使う。長いので、CLI には出さない）
    #[serde(default)]
    icons: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OfPlugin {
    plugin: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Choices {
    plugin: String,
    key: String,
    project: Option<ProjectId>,
}

/// プラグインのコマンドに渡すもの。どれも、無くてもよい。
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Call {
    /// そのままスクリプトの引数になる
    #[serde(default)]
    args: Vec<String>,
    /// 呼んだ所
    tab: Option<String>,
    task: Option<TaskId>,
    folder: Option<String>,
}

impl Core {
    pub(super) fn plugin_command(&self, action: &str, ask: Ask) -> Result<Value, Message> {
        match action {
            "list" => {
                let List { project, icons } = ask.read()?;
                let project = project.map(|project| self.project_path(project)).transpose()?;
                let config = self.load_config().config;
                let one = |Installed { id, folder, builtin, manifest }: Installed| {
                    let icon = icons.then(|| adapter_plugin_folder::icon(&folder)).flatten();
                    let enabled = config.plugins.enabled.contains(&id);
                    let Manifest { name, version, author, detail, programs, commands, settings, .. } = match manifest {
                        Ok(manifest) => manifest,
                        Err(problem) => {
                            return json!({ "id": id, "icon": icon, "builtin": builtin, "name": id, "version": "", "author": "", "detail": "", "enabled": enabled, "problem": problem, "programs": [], "commands": [], "settings": [] });
                        }
                    };
                    let command = |c: plugin::Command| json!({ "id": c.id, "title": c.title, "menu": c.menu });
                    let setting = |s: plugin::Setting| {
                        json!({
                            "key": s.key, "title": s.title, "detail": s.detail, "choices": s.choices, "asks": s.choices_run.is_some(), "project": s.project,
                            "value": shared(&config, &id, &s),
                            "own": project.as_ref().and_then(|path| own(&config, path, &id, &s)),
                        })
                    };
                    let commands: Vec<_> = commands.into_iter().map(command).collect();
                    let settings: Vec<_> = settings.into_iter().map(setting).collect();
                    json!({ "id": id, "icon": icon, "builtin": builtin, "name": name, "version": version, "author": author, "detail": detail, "enabled": enabled, "problem": null, "programs": programs, "commands": commands, "settings": settings })
                };
                Ok(self.installed().into_iter().map(one).collect())
            }
            "choices" => self.choices(ask),
            "enable" => {
                let OfPlugin { plugin } = ask.read()?;
                let Installed { manifest, .. } = self.plugin(&plugin).ok_or_else(|| unknown(&plugin))?;
                manifest.map_err(|problem| broken(&plugin, problem))?;
                self.switch(&plugin, true)
            }
            // もう置いていないものも、オフにできる
            "disable" => self.switch(&ask.read::<OfPlugin>()?.plugin, false),
            _ => ask.unknown(),
        }
    }

    /// 設定の選択肢。調べるものなら、スクリプトに聞く（1 行に 1 つ、`値<タブ>表示名`）。聞けなければ、宣言に書いてあるもの。
    fn choices(&self, ask: Ask) -> Result<Value, Message> {
        let Choices { plugin: id, key, project } = ask.read()?;
        let Installed { folder, manifest, .. } = self.plugin(&id).ok_or_else(|| unknown(&id))?;
        let settings = manifest.map_err(|problem| broken(&id, problem))?.settings;
        let unknown_key = || phrases::error_config_unknown(Arg::Text(format!("plugins.{id}.{key}")));
        let setting = settings.iter().find(|setting| setting.key == key).ok_or_else(unknown_key)?;
        let config = self.config_now()?;
        let project = project.map(|project| self.project_path(project)).transpose()?;
        // 有効にしていないプラグインのスクリプトは、動かさない
        let script = setting.choices_run.as_ref().filter(|_| config.plugins.enabled.contains(&id));
        let said = script.and_then(|script| {
            let mut env = self.control.env(None, None);
            env.extend(self.given(&config, project.as_deref(), &id, &settings));
            let said = adapter_plugin_folder::run(&folder.join(script), std::slice::from_ref(&key), &folder, &env);
            said.inspect_err(|e| log::warn!("cannot ask for the choices of plugins.{id}.{key}: {e}")).ok()
        });
        let choice = |line: &str| {
            let (value, title) = line.split_once('\t').unwrap_or((line, line));
            json!({ "value": value, "title": title })
        };
        let unset = setting.choices.iter().filter(|value| said.is_none() || value.is_empty());
        Ok(unset.map(String::as_str).chain(said.iter().flat_map(|said| said.lines())).map(choice).collect())
    }

    /// 今使える、プラグインのコマンド。
    pub(super) fn command_list(&self, action: &str, ask: Ask) -> Result<Value, Message> {
        if action != "list" {
            return ask.unknown();
        }
        let Nothing {} = ask.read()?;
        let enabled = self.load_config().config.plugins.enabled;
        let on = self.installed().into_iter().filter(|plugin| enabled.contains(&plugin.id));
        let commands = on.filter_map(|plugin| plugin.manifest.ok()).flat_map(|Manifest { id, commands, .. }| {
            commands.into_iter().map(move |c| json!({ "command": format!("{id} {}", c.id), "title": c.title }))
        });
        Ok(commands.collect())
    }

    fn switch(&self, plugin: &str, on: bool) -> Result<Value, Message> {
        let _turn = self.changing.lock().unwrap_or_else(PoisonError::into_inner);
        let mut config = self.config_now()?;
        let enabled = &mut config.plugins.enabled;
        enabled.retain(|id| id != plugin);
        if on {
            enabled.push(plugin.into());
        }
        self.save_config(config)?;
        self.tell(Change::Config);
        DONE
    }

    /// プラグインのコマンドを動かし、終わるまで待つ。返すのは、スクリプトの出力。
    pub(super) fn call_plugin(&self, id: &str, action: &str, ask: Ask) -> Result<Value, Message> {
        let Some(Installed { folder, manifest, .. }) = self.plugin(id) else { return ask.unknown() };
        let config = self.config_now()?;
        if !config.plugins.enabled.iter().any(|enabled| enabled == id) {
            return Err(phrases::error_plugin_off(Arg::Text(id.into())));
        }
        let manifest = manifest.map_err(|problem| broken(id, problem))?;
        let Some(command) = manifest.commands.iter().find(|command| command.id == action) else { return ask.unknown() };
        let name = ask.id.to_owned();
        let Call { args, tab, task, folder: from } = ask.read()?;
        // もう閉じたタブから呼ばれたら、タブを知らないものとして動かす
        let tab = tab.and_then(|tab| self.tab(&tab).ok());
        let task = tab.map(|tab| tab.task).or(task);
        let place = task.map(|task| self.tasks()?.folder(task).map_err(task_error)).transpose()?;
        // 黙って既定の値で動かさない（権限を絞ったつもりのエージェントが、絞らずに動く）
        for setting in &manifest.settings {
            if let Some(value) = misused(&config, place.as_deref(), id, setting) {
                let key = format!("plugins.{id}.{}", setting.key);
                return Err(wrong(&key, &json!(value), setting.default.is_bool(), &setting.choices));
            }
        }
        let mut env = self.control.env(task, tab);
        env.extend(self.given(&config, place.as_deref(), id, &manifest.settings));
        let cwd = from.filter(|from| Path::new(from).is_dir()).or(place).map_or(folder.clone(), Into::into);
        if !cwd.is_dir() {
            return Err(phrases::error_folder_missing(Arg::Text(cwd.display().to_string())));
        }
        let said = adapter_plugin_folder::run(&folder.join(&command.run), &args, &cwd, &env);
        let said = said.map_err(|problem| {
            log::error!("the plugin command {name} failed");
            phrases::error_plugin_failed(Arg::Text(name), Arg::Text(problem))
        })?;
        if said.is_empty() { DONE } else { Ok(said.into()) }
    }

    /// プラグインのスクリプトに渡す、設定の値と、データを置くフォルダ。
    fn given(
        &self,
        config: &Config,
        project: Option<&str>,
        plugin: &str,
        settings: &[Setting],
    ) -> BTreeMap<String, String> {
        let one = |setting: &Setting| {
            let own = project.and_then(|path| own(config, path, plugin, setting));
            let value = match own.unwrap_or_else(|| shared(config, plugin, setting)) {
                config::Value::String(text) => text,
                other => other.to_string(),
            };
            (format!("PLUGIN_{}", setting.key.to_uppercase()), value)
        };
        let data = self.plugin_folders[1].with_file_name("plugin-data").join(plugin);
        if let Err(e) = std::fs::create_dir_all(&data) {
            log::error!("cannot make the data folder of the plugin {plugin}: {e}");
        }
        settings.iter().map(one).chain([(PLUGIN_DATA.into(), data.display().to_string())]).collect()
    }
}

fn unknown(plugin: &str) -> Message {
    phrases::error_plugin_unknown(Arg::Text(plugin.into()))
}

fn broken(plugin: &str, problem: String) -> Message {
    phrases::error_plugin_broken(Arg::Text(problem), Arg::Text(plugin.into()))
}
