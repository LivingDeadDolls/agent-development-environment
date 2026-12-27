//! プラグインの一覧と、オンとオフ。プラグインのコマンドの呼び出し。

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::PoisonError,
    time::{Duration, Instant},
};

use config::Config;
use kernel::{Arg, Message, TaskId};
use plugin::{Importable, Manifest, Setting, Text};
use serde::Deserialize;
use serde_json::{Value, json};
use task::{Names, ProjectId};

use super::{Ask, Change, DONE, Nothing, config::wrong};
use crate::{
    BESIDE, Core,
    errors::task_error,
    events::By,
    phrases,
    plugins::{Installed, misused, own, shared},
};

/// プラグインが、覚えておきたいものを置くフォルダ。
const PLUGIN_DATA: &str = "TASK_PLUGIN_DATA";
/// 画面の言語（`ja` など）。スクリプトが、エラーの文を合わせる。
const LANGUAGE: &str = "TASK_LANGUAGE";

/// 取り込めるものの一覧と、紐付けを待つ時間。
const IMPORTING: Duration = Duration::from_secs(if cfg!(test) { 3 } else { 30 });
/// 名前が付くのを待つ時間。
const NAMING: Duration = Duration::from_secs(if cfg!(test) { 3 } else { 20 });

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
    /// 保存せずに、この値になっているものとして聞く（選べる effort は、モデルで変わる）
    #[serde(default)]
    settings: BTreeMap<String, String>,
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
    /// タブを開くなら、新しいタブの代わりに、このタブを分けて開く（`3.2 right`）
    beside: Option<String>,
    /// この 1 回だけの設定
    #[serde(default)]
    settings: BTreeMap<String, String>,
}

/// 選んだ値を、設定の代わりに渡す。宣言に無いものと、使えない値は断る。
fn choose(
    env: &mut BTreeMap<String, String>,
    plugin: &str,
    settings: &[Setting],
    chosen: BTreeMap<String, String>,
) -> Result<(), Message> {
    for (key, value) in chosen {
        let name = format!("plugins.{plugin}.{key}");
        let setting = settings.iter().find(|setting| setting.key == key);
        let setting = setting.ok_or_else(|| phrases::error_config_unknown(Arg::Text(name.clone())))?;
        if !setting.accepts(&value.clone().into()) {
            return Err(wrong(&name, &json!(value), setting.default.is_bool(), &setting.choices));
        }
        env.insert(variable(setting), value);
    }
    Ok(())
}

/// 設定の値を渡す、環境変数の名前。
fn variable(setting: &Setting) -> String {
    format!("PLUGIN_{}", setting.key.to_uppercase())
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
                        import,
                        commands,
                        events,
                        settings,
                        setting_groups,
                        setting_pages,
                        themes,
                        pages,
                        ..
                    } = manifest;
                    let command = |c: plugin::Command| json!({ "id": c.id, "title": c.title.of(language), "menu": c.menu, "choices": c.choices, "prompt": c.prompt, "options": c.options });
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
                    json!({ "id": id, "icon": icon, "builtin": builtin, "name": name.of(language), "version": version, "author": author, "detail": detail.of(language), "enabled": enabled, "problem": problem, "programs": programs, "import": text(import.map(|import| import.title)), "commands": commands, "events": events, "settings": settings, "setting_groups": setting_groups, "setting_pages": setting_pages, "themes": themes, "themes_only": themes_only, "pages": pages })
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
        let Choices { plugin: id, key, project, settings: chosen } = ask.read()?;
        let Installed { folder, manifest, .. } = self.plugin(&id).ok_or_else(|| unknown(&id))?;
        let settings = manifest.map_err(|problem| broken(&id, problem))?.settings;
        let unknown_key = || phrases::error_config_unknown(Arg::Text(format!("plugins.{id}.{key}")));
        let setting = settings.iter().find(|setting| setting.key == key).ok_or_else(unknown_key)?;
        let config = self.config_now()?;
        let project = project.map(|project| self.project_path(project)).transpose()?;
        // 有効にしていないプラグインのスクリプトは、動かさない
        let script = setting.choices_run.as_ref().filter(|_| config.plugins.enabled.contains(&id));
        let mut env = self.control.env(None, None);
        env.extend(self.given(&config, project.as_deref(), &id, &settings));
        env.extend(by.env());
        choose(&mut env, &id, &settings, chosen)?;
        let said = script.and_then(|script| {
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

    /// `<プラグイン>` か `<プラグイン>.<コマンド>` の指す、新しいタスクで一緒に始められるコマンド。
    pub(crate) fn starter(&self, name: &str) -> Result<String, Message> {
        let (id, command) = name.split_once('.').map_or((name, None), |(id, command)| (id, Some(command)));
        let Installed { manifest, .. } = self.plugin(id).ok_or_else(|| unknown(id))?;
        if !self.config_now()?.plugins.enabled.iter().any(|enabled| enabled == id) {
            return Err(phrases::error_plugin_off(Arg::Text(id.into())));
        }
        let commands = manifest.map_err(|problem| broken(id, problem))?.commands;
        let found = commands.into_iter().find(|one| one.prompt && command.is_none_or(|command| command == one.id));
        let found = found.map(|one| format!("{id}.{}", one.id));
        found.ok_or_else(|| phrases::error_command_unknown(Arg::Text(name.into())))
    }

    /// ワークツリー名とブランチ名を付けられるプラグイン。設定でオフにしたものは除く。先に有効にしたものから。
    pub fn namers(&self, project: ProjectId) -> Result<Vec<String>, Message> {
        let config = self.config_now()?;
        let path = self.project_path(project)?;
        let able = |id: &&String| {
            let manifest = self.plugin(id).and_then(|plugin| plugin.manifest.ok());
            manifest.is_some_and(|Manifest { names, settings, .. }| {
                let setting = names.and_then(|names| settings.into_iter().find(|one| one.key == names.setting));
                let on = |one| own(&config, &path, id, &one).unwrap_or_else(|| shared(&config, id, &one));
                setting.is_some_and(|one| on(one).as_bool() == Some(true))
            })
        };
        Ok(config.plugins.enabled.iter().filter(able).cloned().collect())
    }

    /// タスクの名前から、ワークツリー名とブランチ名を付けてもらう。命名規則を決めてあれば、従わせる。返すものは、そのまま作れる名前。
    /// 付けられなければ None（理由は、記録に残す）。
    pub(crate) fn generate_names(&self, project: ProjectId, plugin: &str, title: &str) -> Option<Names> {
        let on = |all: Vec<String>| all.iter().any(|id| id == plugin);
        let path = self.namers(project).is_ok_and(on).then(|| self.project_path(project).ok())??;
        let run = |manifest: &Manifest| manifest.names.as_ref().map(|names| names.run.clone());
        let found = self.scripts(&path, None, |id, manifest| run(manifest).filter(|_| id == plugin)).into_iter().next();
        let (script, folder, env) = found?;
        let config = self.config_now().ok()?;
        let [for_folder, for_branch] = config.naming(&path);
        let args = [title.trim(), for_folder, for_branch];
        let said = adapter_plugin_folder::read_within(NAMING, &script, &args, &folder, &env);
        let said = said.inspect_err(|why| log::warn!("{plugin} could not name a task: {why}")).ok()?;
        let mut lines = said.lines().map(str::trim).filter(|line| !line.is_empty()).map(str::to_owned);
        let (Some(worktree), Some(branch), None) = (lines.next(), lines.next(), lines.next()) else {
            log::warn!("{plugin} could not name a task: {said}");
            return None;
        };
        self.tasks().ok()?.usable_names(project, Names { worktree, branch }).ok()
    }

    /// `[import]` のファイルを、決まった引数で動かし、出力を返す。
    fn import(
        &self,
        project: &str,
        task: Option<TaskId>,
        plugin: &str,
        folder: Option<&str>,
        args: &[&str],
    ) -> Result<String, Message> {
        let run = |manifest: &Manifest| manifest.import.as_ref().map(|import| import.run.clone());
        let found =
            self.scripts(project, task, |id, manifest| run(manifest).filter(|_| id == plugin)).into_iter().next();
        let (script, own, env) = found.ok_or_else(|| phrases::error_plugin_off(Arg::Text(plugin.into())))?;
        let folder = folder.map_or(own.as_path(), Path::new);
        if !folder.is_dir() {
            return Err(phrases::error_project_folder_missing(Arg::Text(folder.display().to_string())));
        }
        let start = Instant::now();
        adapter_plugin_folder::read_within(IMPORTING, &script, args, folder, &env).map_err(|detail| {
            log::warn!("{plugin} could not {} what to import", args[0]);
            // 時間切れの理由は、プラグインの言葉ではない
            if start.elapsed() < IMPORTING {
                phrases::error_import_failed(Arg::Text(detail))
            } else {
                phrases::error_import_late()
            }
        })
    }

    /// プラグインが見つけた、新しいタスクの元にできるもの。`words` が空なら、新しいもの。
    pub fn importables(&self, project: ProjectId, plugin: &str, words: &str) -> Result<Vec<Importable>, Message> {
        let path = self.project_path(project)?;
        self.import(&path, None, plugin, Some(&path), &["list", words.trim()]).map(|said| plugin::importables(&said))
    }

    /// 取り込んだものを、タスクに紐付ける。覚えるのは、プラグイン。
    pub fn link_import(&self, task: TaskId, plugin: &str, value: &str, title: &str) -> Result<(), Message> {
        // 作業する所ができる前に呼ばれるので、タスクのフォルダは使わない
        let project = self.tasks()?.project_folder(task).map_err(task_error)?;
        self.import(&project, Some(task), plugin, None, &["link", value, title]).map(drop)
    }

    /// 有効なプラグインの、`which` が選ぶファイル。先に有効にしたものから。`project` は、設定を引くプロジェクトのフォルダ。
    fn scripts(
        &self,
        project: &str,
        task: Option<TaskId>,
        which: impl Fn(&str, &Manifest) -> Option<String>,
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
            let script = folder.join(which(id, manifest)?);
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
        let scripts =
            project.map(|project| self.scripts(&project, Some(task), |_, manifest| manifest.open_run.clone()));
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
        let beside = call.beside.take().map(|beside| (BESIDE.into(), beside));
        let (cwd, mut env) = self.prepare(id, &folder, &manifest.settings, call)?;
        env.extend(beside);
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
        let Call { tab, task, folder: from, settings: chosen, .. } = call;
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
        choose(&mut env, id, settings, chosen)?;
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
            (variable(setting), value)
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
        put("bundled/a", "id = 'a'\nopen_run = 'builtin'");
        let a = put("plugins/a", "id = 'a'\nopen_run = 'own'");
        let z = put("plugins/z", "id = 'z'\nopen_run = 'first'");
        put("plugins/off", "id = 'off'\nopen_run = 'disabled'");
        put("plugins/other", "id = 'other'");
        let scripts = || {
            let found = core.scripts("", None, |_, manifest| {
                // 選んでいる途中で次の宣言が壊れても、影響するのは次の呼び出しから。
                if manifest.id == "z" {
                    std::fs::write(a.join("plugin.toml"), "broken [").unwrap();
                }
                manifest.open_run.clone()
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
