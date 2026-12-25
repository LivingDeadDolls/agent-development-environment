//! プラグインの一覧と、オンとオフ。プラグインのコマンドの呼び出し。

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{
        PoisonError,
        atomic::{AtomicBool, Ordering},
        mpsc::{RecvTimeoutError, channel},
    },
    time::{Duration, Instant},
};

use config::Config;
use kernel::{Arg, Message, TaskId};
use plugin::{Manifest, Setting, Text};
use serde::Deserialize;
use serde_json::{Value, json};
use task::{Launch, ProjectId};
use terminal::TerminalId;

use super::{
    Ask, Change, DONE, Nothing,
    config::{typed, wrong},
};
use crate::{
    Core,
    errors::task_error,
    events::By,
    making::CHAT_WITH,
    phrases,
    plugins::{Installed, Secret, in_use, misused, own, shared},
};

/// プラグインが、覚えておきたいものを置くフォルダ。
const PLUGIN_DATA: &str = "TASK_PLUGIN_DATA";
/// 画面の言語（`ja` など）。スクリプトが、エラーの文を合わせる。
const LANGUAGE: &str = "TASK_LANGUAGE";

/// ブランチの名前が付くのを待つ時間。
const NAMING: Duration = Duration::from_secs(10);
/// サイドバーの行が出るのを待つ時間。
const ROWS: Duration = Duration::from_secs(60);
/// 探し終わるのを待つ時間。
const SEARCH: Duration = Duration::from_secs(20);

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
struct Rows {
    plugin: String,
    /// 見ているタスク
    task: Option<TaskId>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Search {
    plugin: String,
    query: String,
    /// 見ているタスク
    task: Option<TaskId>,
    /// このプロジェクトの中で探す（新しいタスクを作る画面。まだ、タスクが無い）
    project: Option<ProjectId>,
    /// 選んだもので、新しいタスクを始める
    #[serde(default)]
    start: bool,
}

/// プラグインのコマンドに渡すもの。どれも、無くてもよい。
#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Call {
    /// そのままスクリプトの引数になる
    #[serde(default)]
    args: Vec<String>,
    /// 呼んだ所
    tab: Option<String>,
    task: Option<TaskId>,
    folder: Option<String>,
    /// この 1 回だけ変える設定（項目 → 値）
    #[serde(default)]
    with: BTreeMap<String, String>,
}

/// `with` を、スクリプトに渡す環境変数にする。使えない値は断る。
fn once(id: &str, settings: &[Setting], with: &BTreeMap<String, String>) -> Result<Vec<(String, String)>, Message> {
    let one = |(key, text): (&String, &String)| {
        let name = format!("plugins.{id}.{key}");
        let setting = settings.iter().find(|setting| setting.key == *key);
        let setting = setting.ok_or_else(|| phrases::error_config_unknown(Arg::Text(name.clone())))?;
        let value = typed(&json!(text), setting.default.is_str()).and_then(|value| serde_json::from_value(value).ok());
        if !value.is_some_and(|value| setting.accepts(&value)) {
            return Err(wrong(&name, &json!(text), setting.default.is_bool(), &setting.choices));
        }
        Ok((variable(key), text.clone()))
    };
    with.iter().map(one).collect()
}

/// 設定の値を渡す、環境変数の名前。
fn variable(key: &str) -> String {
    format!("PLUGIN_{}", key.to_uppercase())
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
                let one = |Installed { id, folder, builtin, on: enabled, parent, manifest, .. }: Installed| {
                    let picture = parent.as_ref().map_or_else(|| "icon".to_owned(), |_| format!("icons/{id}"));
                    // 細工した絵を描くと、画面が固まる。有効にするまでは、信頼しない
                    let icon = || adapter_plugin_folder::icon(&folder, &picture);
                    let icon = (icons && (enabled || builtin)).then(icon).flatten();
                    let (manifest, problem) = match manifest {
                        Ok(manifest) => (manifest, None),
                        Err(problem) => {
                            (Manifest { name: Text::Same(id.clone()), ..Manifest::default() }, Some(problem))
                        }
                    };
                    let [agent, writes, searches] =
                        [&manifest.agent_run, &manifest.text_run, &manifest.search_run].map(Option::is_some);
                    let agents = !manifest.agents.is_empty();
                    let Manifest {
                        name,
                        version,
                        author,
                        detail,
                        programs,
                        commands,
                        events,
                        settings,
                        themes,
                        pages,
                        sidebar,
                        cards,
                        ..
                    } = manifest;
                    let turn = |one: plugin::Sidebar| json!({ "every": one.every });
                    let command = |c: plugin::Command| json!({ "id": c.id, "title": c.title.of(language), "menu": c.menu, "choices": c.choices, "starts": c.starts, "prompt": c.prompt });
                    let theme = |t: plugin::Theme| json!({ "id": t.id, "title": t.title.of(language), "base": t.base, "colors": t.colors });
                    let events: Vec<_> = events.into_iter().map(|hook| hook.on).collect();
                    let setting = |s: &plugin::Setting| {
                        // 鍵は、置いてあるかだけ
                        let value = match s.secret {
                            true => json!(Secret::new(&config, &id, &settings, s).is_kept()),
                            false => json!(shared(&config, &id, s)),
                        };
                        json!({
                            "key": s.key, "title": s.title.of(language), "detail": s.detail.of(language), "choices": s.choices, "asks": s.choices_run.is_some(), "project": s.project, "secret": s.secret,
                            "value": value,
                            "own": project.as_ref().and_then(|path| own(&config, path, &id, s)),
                        })
                    };
                    let page = |p: plugin::Page| json!({ "id": p.id, "title": p.title.of(language), "file": p.file, "menu": p.menu });
                    let pages: Vec<_> = pages.into_iter().map(page).collect();
                    let commands: Vec<_> = commands.into_iter().map(command).collect();
                    let shown = settings.iter().filter(|s| in_use(&config, &id, &settings, s));
                    let settings: Vec<_> = shown.map(setting).collect();
                    let themes: Vec<_> = themes.into_iter().map(theme).collect();
                    json!({ "id": id, "parent": parent, "icon": icon, "builtin": builtin, "name": name.of(language), "version": version, "author": author, "detail": detail.of(language), "enabled": enabled, "problem": problem, "programs": programs, "agent": agent, "agents": agents, "writes": writes, "searches": searches, "commands": commands, "events": events, "settings": settings, "themes": themes, "pages": pages, "sidebar": sidebar.map(turn), "cards": cards.map(turn) })
                };
                Ok(self.installed().into_iter().map(one).collect())
            }
            "choices" => self.choices(ask),
            // サイドバーの下の行と、タスクのカードに足すもの
            "rows" | "cards" => {
                let Rows { plugin, task } = ask.read()?;
                let Installed { id, folder, manifest, on, .. } =
                    self.plugin(&plugin).ok_or_else(|| unknown(&plugin))?;
                let mut manifest = manifest.map_err(|problem| broken(&id, problem))?;
                if !on {
                    return Err(phrases::error_plugin_off(Arg::Text(id)));
                }
                let (cwd, env) = self.prepare(&folder, &manifest, Call { task, ..Call::default() })?;
                let shown = if action == "rows" { manifest.sidebar.take() } else { manifest.cards.take() };
                let Some(shown) = shown else { return Ok(json!([])) };
                let said = adapter_plugin_folder::read_within(ROWS, &folder.join(shown.run), &cwd, &env);
                let said = said.map_err(|problem| phrases::error_plugin_failed(Arg::Text(id), Arg::Text(problem)))?;
                Ok(if action == "rows" { json!(plugin::rows(&said)) } else { json!(plugin::cards(&said)) })
            }
            "search" => {
                let Search { plugin, query, task, project, start } = ask.read()?;
                let Installed { id, folder, manifest, on, .. } =
                    self.plugin(&plugin).ok_or_else(|| unknown(&plugin))?;
                let manifest = manifest.map_err(|problem| broken(&id, problem))?;
                if !on {
                    return Err(phrases::error_plugin_off(Arg::Text(id)));
                }
                let project = project.map(|project| self.project_path(project)).transpose()?;
                let call = Call { task, folder: project.clone(), ..Call::default() };
                let (cwd, mut env) = self.prepare(&folder, &manifest, call)?;
                if project.is_some() {
                    env.extend(self.given(&self.config_now()?, project.as_deref(), &manifest));
                }
                let Some(script) = &manifest.search_run else { return Ok(json!([])) };
                let args: Vec<_> = [query].into_iter().chain(start.then(|| "start".into())).collect();
                let said = adapter_plugin_folder::answer(
                    SEARCH,
                    &folder.join(script),
                    &args,
                    "",
                    &cwd,
                    &env,
                    &adapter_plugin_folder::Stop::default(),
                );
                let said = said.map_err(|problem| phrases::error_plugin_failed(Arg::Text(id), Arg::Text(problem)))?;
                Ok(json!(plugin::hits(&said)))
            }
            "enable" => {
                let OfPlugin { plugin } = ask.read()?;
                let Installed { manifest, .. } = self.plugin(&plugin).ok_or_else(|| unknown(&plugin))?;
                manifest.map_err(|problem| broken(&plugin, problem))?;
                self.switch(&plugin, true)
            }
            // もう置いていないものも、オフにできる
            "disable" => self.switch(&ask.read::<OfPlugin>()?.plugin, false),
            "look" => {
                let Nothing {} = ask.read()?;
                self.look_for_programs(true);
                DONE
            }
            _ => ask.unknown(),
        }
    }

    /// 設定の選択肢と、今の値か。調べるものなら、スクリプトに聞く（1 行に 1 つ、`値<タブ>表示名`）。聞けなければ、宣言に書いてあるもの。
    fn choices(&self, ask: Ask) -> Result<Value, Message> {
        let Choices { plugin: id, key, project } = ask.read()?;
        let Installed { folder, manifest, on, .. } = self.plugin(&id).ok_or_else(|| unknown(&id))?;
        let manifest = manifest.map_err(|problem| broken(&id, problem))?;
        let unknown_key = || phrases::error_config_unknown(Arg::Text(format!("plugins.{id}.{key}")));
        let setting = manifest.settings.iter().find(|setting| setting.key == key).ok_or_else(unknown_key)?;
        let config = self.config_now()?;
        let project = project.map(|project| self.project_path(project)).transpose()?;
        // 有効にしていないプラグインのスクリプトは、動かさない
        let script = setting.choices_run.as_ref().filter(|_| on);
        let said = script.and_then(|script| {
            let mut env = self.control.env(None, None);
            env.extend(self.given(&config, project.as_deref(), &manifest));
            let said = adapter_plugin_folder::run(&folder.join(script), std::slice::from_ref(&key), &folder, &env);
            // 理由には、設定の値などが入ることがある
            said.inspect_err(|_| log::warn!("cannot ask for the choices of plugins.{id}.{key}")).ok()
        });
        let own = project.and_then(|path| own(&config, &path, &id, setting));
        let now = own.unwrap_or_else(|| shared(&config, &id, setting));
        let choice = |line: &str| {
            let (value, title) = line.split_once('\t').unwrap_or((line, line));
            json!({ "value": value, "title": title, "selected": now.as_str() == Some(value) })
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
        let language = self.language();
        let on = self.installed().into_iter().filter(|plugin| plugin.on);
        let commands = on.filter_map(|plugin| plugin.manifest.ok()).flat_map(|Manifest { id, commands, .. }| {
            let one =
                move |c: plugin::Command| json!({ "command": format!("{id} {}", c.id), "title": c.title.of(language) });
            commands.into_iter().filter(|command| !command.page_only).map(one)
        });
        Ok(commands.collect())
    }

    /// 使えるプラグインの宣言。無効か、読めなければ、その理由。
    fn usable(&self, id: &str) -> Result<Manifest, Message> {
        self.config_now()?;
        let Installed { manifest, on, .. } = self.plugin(id).ok_or_else(|| unknown(id))?;
        if !on {
            return Err(phrases::error_plugin_off(Arg::Text(id.into())));
        }
        manifest.map_err(|problem| broken(id, problem))
    }

    /// `<プラグイン>` か `<プラグイン>.<コマンド>` の指す、新しいタスクで一緒に始められるもの。画面のある会話なら `chat.<プラグイン>`。
    pub(crate) fn starter(&self, name: &str) -> Result<String, Message> {
        let unknown = || phrases::error_command_unknown(Arg::Text(name.into()));
        if let Some(agent) = name.strip_prefix(CHAT_WITH) {
            return self.usable(agent)?.agent_run.map(|_| name.into()).ok_or_else(unknown);
        }
        let (id, command) = name.split_once('.').map_or((name, None), |(id, command)| (id, Some(command)));
        let commands = self.usable(id)?.commands;
        let found = commands.into_iter().find(|one| one.starts && command.is_none_or(|command| command == one.id));
        found.map(|one| format!("{id}.{}", one.id)).ok_or_else(unknown)
    }

    /// 始められるものか。始める前に分かる間違いを、先に知らせる。
    pub(crate) fn check_launch(&self, Launch { command, prompt, with }: &Launch) -> Result<(), Message> {
        let command = self.starter(command)?;
        let (id, action) = command.split_once('.').unwrap_or((&command, ""));
        if command.starts_with(CHAT_WITH) {
            // 会話の設定は、始めてから、相手に聞いて選ぶ
            return once(id, &[], with).map(drop);
        }
        let Manifest { commands, settings, name, .. } = self.usable(id)?;
        // 黙って、指示の無いまま始めない
        if !prompt.trim().is_empty() && !commands.iter().any(|one| one.id == action && one.prompt) {
            return Err(phrases::error_agent_unknown(Arg::Text(name.of(self.language()).into())));
        }
        once(id, &settings, with).map(drop)
    }

    /// ブランチの名前を付けてもらい始める。返す関数は、付くか、印が立つまで待つ。付けるものが無いか、間に合わなければ None。
    pub(crate) fn name_branch(
        &self,
        project: ProjectId,
        title: &str,
    ) -> impl FnOnce(&AtomicBool) -> Option<String> + use<> {
        let (tell, named) = channel();
        let start = Instant::now();
        if let Some((script, folder, env)) = self.branch_namer(project) {
            let title = title.to_owned();
            // 間に合わなければ、待たずに置いていく
            std::thread::spawn(move || match adapter_plugin_folder::run(&script, &[title], &folder, &env) {
                Ok(name) => drop(tell.send(name)),
                Err(e) => log::warn!("could not name a branch: {e}"),
            });
        }
        move |stop| {
            let mut name = Err(RecvTimeoutError::Timeout);
            while name == Err(RecvTimeoutError::Timeout) && start.elapsed() < NAMING && !stop.load(Ordering::Relaxed) {
                name = named.recv_timeout(Duration::from_millis(50));
            }
            name.ok().filter(|name| !name.is_empty())
        }
    }

    /// ブランチの名前を付けるもの。
    fn branch_namer(&self, project: ProjectId) -> Option<Script> {
        let project = self.project_path(project).ok()?;
        self.writer(Some(&project), |manifest| manifest.branch_run.as_ref())
    }

    /// 文を書くもの。設定で選んだプラグインのもの。無ければ、先に有効にしたもの。
    pub(crate) fn writer(&self, project: Option<&str>, which: impl Fn(&Manifest) -> Option<&String>) -> Option<Script> {
        let chosen = self.load_config().config.changes.writer;
        let of = |id: Option<&str>| {
            let which =
                |manifest: &Manifest| which(manifest).filter(|_| id.is_none_or(|id| manifest.id == id)).cloned();
            self.scripts(project, None, which).into_iter().next()
        };
        of(Some(&chosen)).or_else(|| of(None))
    }

    /// 有効なプラグインの、`which` が選ぶファイル。先に有効にしたものから。`project` は、設定を引くプロジェクトのフォルダ。
    fn scripts(
        &self,
        project: Option<&str>,
        task: Option<TaskId>,
        which: impl Fn(&Manifest) -> Option<String>,
    ) -> Vec<Script> {
        let config = self.load_config().config;
        let one = |id: &String| {
            let Installed { folder, manifest, .. } = self.plugin(id)?;
            let manifest = manifest.ok()?;
            let script = folder.join(which(&manifest)?);
            let mut env = self.control.env(task, None);
            env.extend(self.given(&config, project, &manifest));
            Some((script, folder, env))
        };
        config.plugins.enabled.iter().filter_map(one).collect()
    }

    /// ターミナルに出たファイルを、プラグインに開いてもらう。`at` は、行と桁。先に有効にしたものから順に頼み、どれも開けなければ false。
    pub(crate) fn open_with_plugin(&self, task: TaskId, path: &Path, at: &[u32]) -> bool {
        let project = self.tasks().and_then(|tasks| tasks.project_folder(task).map_err(task_error));
        let place = at.iter().map(u32::to_string);
        let args: Vec<_> = std::iter::once(path.to_string_lossy().into_owned()).chain(place).collect();
        let scripts =
            project.map(|project| self.scripts(Some(&project), Some(task), |manifest| manifest.open_run.clone()));
        scripts.unwrap_or_default().iter().any(|(script, folder, env)| {
            let opened = adapter_plugin_folder::run(script, &args, folder, env);
            // 理由には、ターミナルに出たパスが入ることがある
            opened.inspect_err(|_| log::warn!("{} did not open a file", script.display())).is_ok()
        })
    }

    fn switch(&self, plugin: &str, on: bool) -> Result<Value, Message> {
        let _turn = self.changing.lock().unwrap_or_else(PoisonError::into_inner);
        let mut config = self.config_now()?;
        let auto = self.plugin(plugin).is_some_and(|plugin| plugin.auto);
        let (enabled, disabled) = (&mut config.plugins.enabled, &mut config.agents.disabled);
        for list in [&mut *enabled, &mut *disabled] {
            list.retain(|id| id != plugin);
        }
        match (on, auto) {
            (true, false) => enabled.push(plugin.into()),
            (false, true) => disabled.push(plugin.into()),
            _ => {}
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
        self.config_now()?;
        let Some(Installed { folder, manifest, on, .. }) = self.plugin(id) else { return ask.unknown() };
        if !on {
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
        let once = once(id, &manifest.settings, &call.with)?;
        let task = call.task.or_else(|| Some(self.tab(call.tab.as_deref()?).ok()?.task));
        let (cwd, mut env) = self.prepare(&folder, &manifest, call)?;
        if let Some(task) = task {
            let project = self.tasks()?.project_folder(task).map_err(task_error)?;
            env.extend(self.project_env(&self.config_now()?, &project, true)?);
        }
        env.extend(once);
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
        folder: &Path,
        manifest: &Manifest,
        call: Call,
    ) -> Result<(PathBuf, BTreeMap<String, String>), Message> {
        let config = self.config_now()?;
        let Call { tab, task, folder: from, .. } = call;
        // もう閉じたタブから呼ばれたら、タブを知らないものとして動かす
        let tab = tab.and_then(|tab| self.tab(&tab).ok());
        // 外のターミナルから呼ばれると、どのタスクかは届かない
        let around = || self.only_task_in(from.as_deref()?);
        let task = task.or(tab.map(|tab| tab.task)).or_else(around);
        let place = task.map(|task| self.tasks()?.folder(task).map_err(task_error)).transpose()?;
        let env = self.script_env(&config, manifest, task, tab, from.as_deref())?;
        let cwd = from.filter(|from| Path::new(from).is_dir()).or(place).map_or(folder.into(), PathBuf::from);
        if !cwd.is_dir() {
            return Err(phrases::error_folder_missing(Arg::Text(cwd.display().to_string())));
        }
        Ok((cwd, env))
    }

    /// `task` のために動かすスクリプトの環境変数。`tab` は、呼んだ所。使えない設定の値があれば断る。
    /// `task` が分からなければ、`folder` のプロジェクトの設定にする。
    pub(crate) fn script_env(
        &self,
        config: &Config,
        manifest: &Manifest,
        task: Option<TaskId>,
        tab: Option<TerminalId>,
        folder: Option<&str>,
    ) -> Result<BTreeMap<String, String>, Message> {
        // worktree の中でも、設定は元のプロジェクトのもの
        let project = task.map(|task| self.tasks()?.project_folder(task).map_err(task_error)).transpose()?;
        let project = project.or_else(|| self.project_path(self.project_at(folder?).ok()?).ok());
        // 黙って既定の値で動かさない（権限を絞ったつもりのエージェントが、絞らずに動く）
        for setting in &manifest.settings {
            if let Some((key, value)) = misused(config, project.as_deref(), &manifest.id, setting) {
                return Err(wrong(&key, &json!(value), setting.default.is_bool(), &setting.choices));
            }
        }
        let mut env = self.control.env(task, tab);
        env.extend(self.given(config, project.as_deref(), manifest));
        Ok(env)
    }

    /// プラグインのスクリプトに渡す、設定の値と、エージェントの `with` と、データを置くフォルダと、画面の言語。
    pub(crate) fn given(
        &self,
        config: &Config,
        project: Option<&str>,
        manifest: &Manifest,
    ) -> BTreeMap<String, String> {
        let Manifest { id: plugin, settings, with, .. } = manifest;
        let one = |setting: &Setting| {
            let own = project.and_then(|path| own(config, path, plugin, setting));
            let value = match own.unwrap_or_else(|| shared(config, plugin, setting)) {
                _ if setting.secret => {
                    let secret = Secret::new(config, plugin, settings, setting);
                    let found = secret.is_kept().then(|| self.keychain.find(&secret.place())).flatten();
                    found.unwrap_or_default()
                }
                config::Value::String(text) => text,
                other => other.to_string(),
            };
            (variable(&setting.key), value)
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
            .chain(with.iter().map(|(key, value)| (format!("TASK_AGENT_{}", key.to_uppercase()), value.clone())))
            .chain(more.into_iter().chain(shell).map(|(name, value)| (name.into(), value)))
            .collect()
    }
}

fn unknown(plugin: &str) -> Message {
    phrases::error_plugin_unknown(Arg::Text(plugin.into()))
}

pub(crate) fn broken(plugin: &str, problem: String) -> Message {
    phrases::error_plugin_broken(Arg::Text(problem), Arg::Text(plugin.into()))
}
