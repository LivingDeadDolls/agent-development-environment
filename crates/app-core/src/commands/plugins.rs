//! プラグインの一覧と、オンとオフ。プラグインのコマンドの呼び出し。

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{PoisonError, mpsc::channel},
    time::{Duration, Instant},
};

use config::Config;
use kernel::{Arg, Message, TaskId};
use plugin::{Manifest, Setting, Text};
use serde::Deserialize;
use serde_json::{Value, json};
use task::ProjectId;

use super::{Ask, Change, DONE, Nothing, config::wrong};
use crate::{
    Core,
    errors::task_error,
    events::By,
    phrases,
    plugins::{Installed, misused, own, shared},
};

/// プラグインが、覚えておきたいものを置くフォルダ。
const PLUGIN_DATA: &str = "TASK_PLUGIN_DATA";
/// 画面の言語（`ja` など）。スクリプトが、エラーの文を合わせる。
const LANGUAGE: &str = "TASK_LANGUAGE";

/// ブランチの名前が付くのを待つ時間。
const NAMING: Duration = Duration::from_secs(10);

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

/// プラグインのファイル 1 つと、動かすときのフォルダと環境変数。
type Script = (PathBuf, PathBuf, BTreeMap<String, String>);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Page {
    plugin: String,
    page: String,
    /// ページでできること（か、待っているものをやめる `cancel`）。無ければ、行を返す
    action: Option<String>,
    /// 行の値
    row: Option<String>,
    /// 打った文字
    text: Option<String>,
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
                // 読めない間を「全部が無効」と返すと、開いているページが、書きかけのまま消える
                let config = self.config_now()?;
                let language = self.language();
                let one = |Installed { id, folder, builtin, manifest }: Installed| {
                    let enabled = config.plugins.enabled.contains(&id);
                    // 細工した絵を描くと、画面が固まる。有効にするまでは、信頼しない
                    let icon = (icons && (enabled || builtin)).then(|| adapter_plugin_folder::icon(&folder)).flatten();
                    let (manifest, problem) = match manifest {
                        Ok(manifest) => (manifest, None),
                        Err(problem) => {
                            (Manifest { name: Text::Same(id.clone()), ..Manifest::default() }, Some(problem))
                        }
                    };
                    let themes_only = manifest.themes_only();
                    let Manifest {
                        name,
                        version,
                        author,
                        detail,
                        programs,
                        commands,
                        events,
                        settings,
                        setting_groups,
                        setting_pages,
                        themes,
                        pages,
                        ..
                    } = manifest;
                    let command = |c: plugin::Command| json!({ "id": c.id, "title": c.title.of(language), "menu": c.menu, "choices": c.choices, "prompt": c.prompt });
                    let theme = |t: plugin::Theme| json!({ "id": t.id, "title": t.title.of(language), "base": t.base, "colors": t.colors });
                    let events: Vec<_> = events.into_iter().map(|hook| hook.on).collect();
                    let setting = |s: plugin::Setting| {
                        json!({
                            "key": s.key, "title": s.title.of(language), "detail": s.detail.of(language), "choices": s.choices, "asks": s.choices_run.is_some(), "project": s.project, "code": s.code, "page": s.page,
                            "value": shared(&config, &id, &s),
                            "own": project.as_ref().and_then(|path| own(&config, path, &id, &s)),
                        })
                    };
                    let text = |text: Option<Text>| text.map(|text| text.of(language).to_owned());
                    let action = |a: plugin::PageAction| json!({ "id": a.id, "title": a.title.of(language), "place": a.place, "icon": a.icon, "input": text(a.input), "waiting": text(a.waiting) });
                    let setting_page = |p: plugin::SettingPage| json!({ "id": p.id, "title": p.title.of(language), "heading": p.heading.of(language), "icon": p.icon, "actions": p.actions.into_iter().map(action).collect::<Vec<_>>() });
                    let setting_pages: Vec<_> = setting_pages.into_iter().map(setting_page).collect();
                    let set = |s: plugin::SettingSet| json!({ "title": s.title.of(language), "detail": s.detail.of(language), "values": s.values });
                    let group = |g: plugin::SettingGroup| json!({ "id": g.id, "title": g.title.of(language), "detail": g.detail.of(language), "keys": g.keys, "sets": g.sets.into_iter().map(set).collect::<Vec<_>>() });
                    let setting_groups: Vec<_> = setting_groups.into_iter().map(group).collect();
                    let page = |p: plugin::Page| json!({ "id": p.id, "title": p.title.of(language), "file": p.file, "menu": p.menu });
                    let pages: Vec<_> = pages.into_iter().map(page).collect();
                    let commands: Vec<_> = commands.into_iter().map(command).collect();
                    let settings: Vec<_> = settings.into_iter().map(setting).collect();
                    let themes: Vec<_> = themes.into_iter().map(theme).collect();
                    json!({ "id": id, "icon": icon, "builtin": builtin, "name": name.of(language), "version": version, "author": author, "detail": detail.of(language), "enabled": enabled, "problem": problem, "programs": programs, "commands": commands, "events": events, "settings": settings, "setting_groups": setting_groups, "setting_pages": setting_pages, "themes": themes, "themes_only": themes_only, "pages": pages })
                };
                Ok(self.installed().into_iter().map(one).collect())
            }
            "choices" => self.choices(ask),
            "page" => self.setting_page(ask),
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

    /// 設定の子ページの行。操作（`action`）を頼まれたら、それをして、終わるまで待つ。
    fn setting_page(&self, ask: Ask) -> Result<Value, Message> {
        let (id, by) = (ask.id.to_owned(), ask.by);
        let Page { plugin, page, action, row, text } = ask.read()?;
        let Installed { folder, manifest, .. } = self.plugin(&plugin).ok_or_else(|| unknown(&plugin))?;
        let config = self.config_now()?;
        if !config.plugins.enabled.contains(&plugin) {
            return Err(phrases::error_plugin_off(Arg::Text(plugin)));
        }
        let Manifest { settings, setting_pages, .. } = manifest.map_err(|problem| broken(&plugin, problem))?;
        let can = |page: &plugin::SettingPage, action: &str| {
            action == plugin::CANCEL || page.actions.iter().any(|known| known.id == action)
        };
        let found = setting_pages.iter().find(|p| p.id == page);
        let Some(found) = found.filter(|page| action.iter().all(|action| can(page, action))) else {
            return Err(phrases::error_command_arguments(Arg::Text(id)));
        };
        let mut env = self.control.env(None, None);
        env.extend(self.given(&config, None, &plugin, &settings));
        env.extend(by.env());
        let args: Vec<_> = match &action {
            Some(action) => vec![action.clone(), row.unwrap_or_default(), text.unwrap_or_default()],
            None => vec![],
        };
        let said = adapter_plugin_folder::run(&folder.join(&found.run), &args, &folder, &env);
        let said = said.map_err(|problem| {
            log::error!("the setting page {page} of the plugin {plugin} failed");
            phrases::error_plugin_failed(Arg::Text(found.title.of(self.language()).into()), Arg::Text(problem))
        })?;
        if action.is_some() { DONE } else { Ok(json!(plugin::page_rows(&said))) }
    }

    /// 設定の選択肢と、今の値か。調べるものなら、スクリプトに聞く（1 行に 1 つ、`値<タブ>表示名<タブ>短い文字<タブ>棒`。棒は、子ページの行と同じ形）。聞けなければ、宣言に書いてあるもの。
    fn choices(&self, ask: Ask) -> Result<Value, Message> {
        let by = ask.by;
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
            env.extend(by.env());
            let said = adapter_plugin_folder::run(&folder.join(script), std::slice::from_ref(&key), &folder, &env);
            // 理由には、設定の値などが入ることがある
            said.inspect_err(|_| log::warn!("cannot ask for the choices of plugins.{id}.{key}")).ok()
        });
        let own = project.and_then(|path| own(&config, &path, &id, setting));
        let now = own.unwrap_or_else(|| shared(&config, &id, setting));
        let choice = |line: &str| {
            let mut parts = line.split('\t');
            let value = parts.next().unwrap_or_default();
            let title = parts.next().unwrap_or(value);
            let label = parts.next().filter(|label| !label.is_empty());
            let meter = parts.next().and_then(plugin::meter);
            json!({ "value": value, "title": title, "label": label, "meter": meter, "selected": now.as_str() == Some(value) })
        };
        // 「指定なし」にも、スクリプトが表示名を付けられる
        let named = said.iter().flat_map(|said| said.lines()).any(|line| line.starts_with('\t'));
        let unset = setting.choices.iter().filter(|value| said.is_none() || (value.is_empty() && !named));
        Ok(unset.map(String::as_str).chain(said.iter().flat_map(|said| said.lines())).map(choice).collect())
    }

    /// 今使える、プラグインのコマンド。
    pub(super) fn command_list(&self, action: &str, ask: Ask) -> Result<Value, Message> {
        if action != "list" {
            return ask.unknown();
        }
        let Nothing {} = ask.read()?;
        let enabled = self.load_config().config.plugins.enabled;
        let language = self.language();
        let on = self.installed().into_iter().filter(|plugin| enabled.contains(&plugin.id));
        let commands = on.filter_map(|plugin| plugin.manifest.ok()).flat_map(|Manifest { id, commands, .. }| {
            let one =
                move |c: plugin::Command| json!({ "command": format!("{id} {}", c.id), "title": c.title.of(language) });
            commands.into_iter().filter(|command| !command.page_only).map(one)
        });
        Ok(commands.collect())
    }

    /// ブランチの名前を付けてもらい始める。返す関数は、付くまで待つ。付けるものが無いか、間に合わなければ None。
    pub(crate) fn name_branch(
        &self,
        project: ProjectId,
        title: &str,
        by: &By,
    ) -> impl FnOnce() -> Option<String> + use<> {
        let (tell, named) = channel();
        let start = Instant::now();
        if let Some((script, folder, mut env)) = self.branch_namer(project) {
            env.extend(by.env());
            let title = title.to_owned();
            // 間に合わなければ、待たずに置いていく
            std::thread::spawn(move || match adapter_plugin_folder::run(&script, &[title], &folder, &env) {
                Ok(name) => drop(tell.send(name)),
                Err(e) => log::warn!("could not name a branch: {e}"),
            });
        }
        move || {
            let name = named.recv_timeout(NAMING.saturating_sub(start.elapsed())).ok();
            name.filter(|name| !name.is_empty())
        }
    }

    /// ブランチの名前を付けるもの。いくつもあれば、先に有効にしたプラグインのもの。
    fn branch_namer(&self, project: ProjectId) -> Option<Script> {
        let project = self.project_path(project).ok()?;
        self.scripts(&project, None, |manifest| manifest.branch_run.as_ref()).into_iter().next()
    }

    /// 有効なプラグインの、`which` が選ぶファイル。先に有効にしたものから。`project` は、設定を引くプロジェクトのフォルダ。
    fn scripts(
        &self,
        project: &str,
        task: Option<TaskId>,
        which: impl Fn(&Manifest) -> Option<&String>,
    ) -> Vec<Script> {
        let config = self.load_config().config;
        if config.plugins.enabled.is_empty() {
            return Vec::new();
        }
        // 宣言は一度だけ読み、名前順の一覧から、有効にした順に引く。
        let installed = self.installed();
        let one = |id: &String| {
            let index = installed.binary_search_by(|plugin| plugin.id.cmp(id)).ok()?;
            let Installed { folder, manifest, .. } = &installed[index];
            let manifest = manifest.as_ref().ok()?;
            let script = folder.join(which(manifest)?);
            let mut env = self.control.env(task, None);
            env.extend(self.given(&config, Some(project), id, &manifest.settings));
            Some((script, folder.clone(), env))
        };
        config.plugins.enabled.iter().filter_map(one).collect()
    }

    /// ターミナルに出たファイルを、プラグインに開いてもらう。`at` は、行と桁。先に有効にしたものから順に頼み、どれも開けなければ false。
    pub(crate) fn open_with_plugin(&self, task: TaskId, path: &Path, at: &[u32]) -> bool {
        let project = self.tasks().and_then(|tasks| tasks.project_folder(task).map_err(task_error));
        let place = at.iter().map(u32::to_string);
        let args: Vec<_> = std::iter::once(path.to_string_lossy().into_owned()).chain(place).collect();
        let scripts = project.map(|project| self.scripts(&project, Some(task), |manifest| manifest.open_run.as_ref()));
        scripts.unwrap_or_default().iter().any(|(script, folder, env)| {
            let opened = adapter_plugin_folder::run(script, &args, folder, env);
            // 理由には、ターミナルに出たパスが入ることがある
            opened.inspect_err(|_| log::warn!("{} did not open a file", script.display())).is_ok()
        })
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

    /// プラグインのページから頼まれた、そのプラグインのコマンドを動かす。`page_only` のものが動くのは、ここからだけ。
    /// CLI・メニュー・標準のコマンドの中からは、どれも `run` を通る。
    pub fn run_from_page(
        &self,
        plugin: &str,
        command: &str,
        task: TaskId,
        args: Vec<String>,
    ) -> Result<Value, Message> {
        let id = format!("{plugin}.{command}");
        let ask = Ask { id: &id, args: json!({ "task": task, "args": args }), by: &By::default() };
        self.call_plugin(plugin, command, ask, true)
    }

    /// プラグインのコマンドを動かし、終わるまで待つ。返すのは、スクリプトの出力。`page` は、そのプラグインのページが頼んだか。
    pub(super) fn call_plugin(&self, id: &str, action: &str, ask: Ask, page: bool) -> Result<Value, Message> {
        let Some(Installed { folder, manifest, .. }) = self.plugin(id) else { return ask.unknown() };
        if !self.config_now()?.plugins.enabled.iter().any(|enabled| enabled == id) {
            return Err(phrases::error_plugin_off(Arg::Text(id.into())));
        }
        let manifest = manifest.map_err(|problem| broken(id, problem))?;
        let Some(command) = manifest.commands.iter().find(|command| command.id == action) else { return ask.unknown() };
        let (name, by) = (ask.id.to_owned(), ask.by);
        if command.page_only && !page {
            return Err(phrases::error_command_page_only(Arg::Text(name)));
        }
        let mut call: Call = ask.read()?;
        let args = std::mem::take(&mut call.args);
        let (cwd, mut env) = self.prepare(id, &folder, &manifest.settings, call)?;
        env.extend(by.env());
        let said = adapter_plugin_folder::run(&folder.join(&command.run), &args, &cwd, &env);
        let said = said.map_err(|problem| {
            log::error!("the plugin command {name} failed");
            phrases::error_plugin_failed(Arg::Text(name), Arg::Text(problem))
        })?;
        if said.is_empty() { DONE } else { Ok(said.into()) }
    }

    /// 有効なプラグインのスクリプトを、`call` の所で動かすための、フォルダと環境変数。
    fn prepare(
        &self,
        id: &str,
        folder: &Path,
        settings: &[Setting],
        call: Call,
    ) -> Result<(PathBuf, BTreeMap<String, String>), Message> {
        let config = self.config_now()?;
        if !config.plugins.enabled.iter().any(|enabled| enabled == id) {
            return Err(phrases::error_plugin_off(Arg::Text(id.into())));
        }
        let Call { tab, task, folder: from, .. } = call;
        // もう閉じたタブから呼ばれたら、タブを知らないものとして動かす
        let tab = tab.and_then(|tab| self.tab(&tab).ok());
        let task = task.or(tab.map(|tab| tab.task));
        let place = task.map(|task| self.tasks()?.folder(task).map_err(task_error)).transpose()?;
        // worktree の中でも、設定は元のプロジェクトのもの
        let project = task.map(|task| self.tasks()?.project_folder(task).map_err(task_error)).transpose()?;
        // 黙って既定の値で動かさない（権限を絞ったつもりのエージェントが、絞らずに動く）
        for setting in settings {
            if let Some((key, value)) = misused(&config, project.as_deref(), id, setting) {
                return Err(wrong(&key, &json!(value), setting.default.is_bool(), &setting.choices));
            }
        }
        let mut env = self.control.env(task, tab);
        env.extend(self.given(&config, project.as_deref(), id, settings));
        let cwd = from.filter(|from| Path::new(from).is_dir()).or(place).map_or(folder.into(), PathBuf::from);
        if !cwd.is_dir() {
            return Err(phrases::error_folder_missing(Arg::Text(cwd.display().to_string())));
        }
        Ok((cwd, env))
    }

    /// プラグインのスクリプトに渡す、設定の値と、データを置くフォルダと、画面の言語。
    pub(crate) fn given(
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
        let more = [(PLUGIN_DATA, data.display().to_string()), (LANGUAGE, self.language().into())];
        // 設定で選んだシェル。タブで使えるコマンドが、スクリプトでも見つかるように
        let shell = Some(("SHELL", config.terminal.shell.clone())).filter(|(_, shell)| !shell.is_empty());
        settings
            .iter()
            .map(one)
            .chain(more.into_iter().chain(shell).map(|(name, value)| (name.into(), value)))
            .collect()
    }
}

fn unknown(plugin: &str) -> Message {
    phrases::error_plugin_unknown(Arg::Text(plugin.into()))
}

pub(super) fn broken(plugin: &str, problem: String) -> Message {
    phrases::error_plugin_broken(Arg::Text(problem), Arg::Text(plugin.into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scripts_follow_the_enabled_order_and_read_manifests_once_per_call() {
        let data = tempfile::tempdir().unwrap();
        let root = data.path();
        let core = Core::open(root, root.join("missing"), root.join("bundled"));
        let put = |place: &str, text: &str| {
            let folder = root.join(place);
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(folder.join("plugin.toml"), text).unwrap();
            folder
        };
        put("bundled/a", "id = 'a'\nbranch_run = 'builtin'");
        let a = put("plugins/a", "id = 'a'\nbranch_run = 'own'");
        let z = put("plugins/z", "id = 'z'\nbranch_run = 'first'");
        put("plugins/off", "id = 'off'\nbranch_run = 'disabled'");
        put("plugins/other", "id = 'other'\nopen_run = 'open'");
        let scripts = || {
            let found = core.scripts("", None, |manifest| {
                // 選んでいる途中で次の宣言が壊れても、影響するのは次の呼び出しから。
                if manifest.id == "z" {
                    std::fs::write(a.join("plugin.toml"), "broken [").unwrap();
                }
                manifest.branch_run.as_ref()
            });
            found.into_iter().map(|(script, ..)| script).collect::<Vec<_>>()
        };
        assert!(scripts().is_empty());
        let config = "[plugins]\nenabled = ['missing', 'other', 'z', 'a', 'a']";
        std::fs::write(root.join("config.toml"), config).unwrap();
        assert_eq!(scripts(), [z.join("first"), a.join("own"), a.join("own")]);
        assert_eq!(scripts(), [z.join("first")]);
    }
}
