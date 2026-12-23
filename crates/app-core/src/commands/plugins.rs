//! プラグインの一覧と、オンとオフ。プラグインのコマンドの呼び出し。

use std::{path::Path, sync::PoisonError};

use kernel::{Arg, Message, TaskId};
use plugin::Manifest;
use serde::Deserialize;
use serde_json::{Value, json};
use task::ProjectId;

use super::{Ask, Change, DONE, Nothing};
use crate::{
    Core,
    errors::task_error,
    phrases,
    plugins::{Installed, own, shared},
};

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
                    let Manifest { name, version, author, detail, commands, settings, .. } = match manifest {
                        Ok(manifest) => manifest,
                        Err(problem) => {
                            return json!({ "id": id, "icon": icon, "builtin": builtin, "name": id, "version": "", "author": "", "detail": "", "enabled": enabled, "problem": problem, "commands": [], "settings": [] });
                        }
                    };
                    let command = |c: plugin::Command| json!({ "id": c.id, "title": c.title, "menu": c.menu });
                    let setting = |s: plugin::Setting| {
                        json!({
                            "key": s.key, "title": s.title, "detail": s.detail, "choices": s.choices, "project": s.project,
                            "value": shared(&config, &id, &s),
                            "own": project.as_ref().and_then(|path| own(&config, path, &id, &s)),
                        })
                    };
                    let commands: Vec<_> = commands.into_iter().map(command).collect();
                    let settings: Vec<_> = settings.into_iter().map(setting).collect();
                    json!({ "id": id, "icon": icon, "builtin": builtin, "name": name, "version": version, "author": author, "detail": detail, "enabled": enabled, "problem": null, "commands": commands, "settings": settings })
                };
                Ok(self.installed().into_iter().map(one).collect())
            }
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
        let mut env = self.control.env(task, tab);
        env.extend(manifest.settings.iter().map(|setting| {
            let own = place.as_ref().and_then(|path| own(&config, path, id, setting));
            let value = match own.unwrap_or_else(|| shared(&config, id, setting)) {
                config::Value::String(text) => text,
                other => other.to_string(),
            };
            (format!("PLUGIN_{}", setting.key.to_uppercase()), value)
        }));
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
}

fn unknown(plugin: &str) -> Message {
    phrases::error_plugin_unknown(Arg::Text(plugin.into()))
}

fn broken(plugin: &str, problem: String) -> Message {
    phrases::error_plugin_broken(Arg::Text(problem), Arg::Text(plugin.into()))
}
