//! プロジェクトごとの環境変数。

use std::{collections::BTreeMap, path::PathBuf, sync::PoisonError};

use config::{EnvValue, is_env_name, read_env};
use kernel::{Arg, Message};
use serde::Deserialize;
use serde_json::{Value, json};
use task::ProjectId;

use super::{Ask, Change, DONE};
use crate::{Core, environment::is_reserved, phrases};

// どのプロジェクトのものか。どれも、`project` が無ければ、`folder` の入っているもの
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct List {
    project: Option<ProjectId>,
    #[serde(default)]
    folder: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Set {
    project: Option<ProjectId>,
    #[serde(default)]
    folder: String,
    name: String,
    value: String,
    /// `value` は、値を出すコマンド
    #[serde(default)]
    run: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Named {
    project: Option<ProjectId>,
    #[serde(default)]
    folder: String,
    name: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Import {
    project: Option<ProjectId>,
    #[serde(default)]
    folder: String,
    /// `.env` の中身。無ければ `file` を読む
    text: Option<String>,
    file: Option<PathBuf>,
}

fn unusable(name: &str) -> Message {
    phrases::error_env_name(Arg::Text(name.into()))
}

impl Core {
    pub(super) fn env_command(&self, action: &str, ask: Ask) -> Result<Value, Message> {
        match action {
            "list" => {
                let List { project, folder } = ask.read()?;
                let path = self.env_place(project, &folder)?;
                let own = self.config_now()?.projects.remove(&path).unwrap_or_default().env;
                let one = |(name, value): (String, EnvValue)| match value {
                    EnvValue::Text(value) => json!({ "name": name, "value": value, "run": false }),
                    EnvValue::Run { run } => json!({ "name": name, "value": run, "run": true }),
                };
                Ok(own.into_iter().map(one).collect())
            }
            "set" => {
                let Set { project, folder, name, value, run } = ask.read()?;
                let path = self.env_place(project, &folder)?;
                let name = name.trim();
                if !is_env_name(name) || is_reserved(name) {
                    return Err(unusable(name));
                }
                let value = if run { EnvValue::Run { run: value } } else { EnvValue::Text(value) };
                self.change_env(&path, |env| drop(env.insert(name.into(), value)))
            }
            "remove" => {
                let Named { project, folder, name } = ask.read()?;
                self.change_env(&self.env_place(project, &folder)?, |env| drop(env.remove(&name)))
            }
            "import" => {
                let Import { project, folder, text, file } = ask.read()?;
                let path = self.env_place(project, &folder)?;
                let read = |file: PathBuf| {
                    let missing = |_| phrases::error_env_file(Arg::Text(file.display().to_string()));
                    std::fs::read_to_string(&file).map_err(missing)
                };
                let text = text.map_or_else(|| read(file.unwrap_or_default()), Ok)?;
                let found: Vec<_> = read_env(&text).into_iter().filter(|(name, _)| !is_reserved(name)).collect();
                let count = found.len();
                let values = found.into_iter().map(|(name, value)| (name, EnvValue::Text(value)));
                self.change_env(&path, |env| env.extend(values))?;
                Ok(count.into())
            }
            "check" => {
                let Named { project, folder, name } = ask.read()?;
                let path = self.env_place(project, &folder)?;
                match self.config_now()?.projects.remove(&path).and_then(|mut own| own.env.remove(&name)) {
                    Some(EnvValue::Run { run }) => self.fetch(&path, &name, &run, true).map(drop)?,
                    Some(EnvValue::Text(_)) => {}
                    None => return Err(unusable(&name)),
                }
                DONE
            }
            _ => ask.unknown(),
        }
    }

    /// プロジェクトのフォルダ。
    fn env_place(&self, project: Option<ProjectId>, folder: &str) -> Result<String, Message> {
        self.project_path(project.map_or_else(|| self.project_at(folder), Ok)?)
    }

    fn change_env(&self, path: &str, act: impl FnOnce(&mut BTreeMap<String, EnvValue>)) -> Result<Value, Message> {
        let _turn = self.changing.lock().unwrap_or_else(PoisonError::into_inner);
        let mut config = self.config_now()?;
        act(&mut config.projects.entry(path.into()).or_default().env);
        config.projects.retain(|_, project| *project != config::Project::default());
        self.save_config(config)?;
        self.tell(Change::Config);
        DONE
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::making::tests::Room;

    #[test]
    fn variables_of_a_project_reach_what_runs_in_it() {
        let room = Room::new();
        let run = |id: &str, mut args: Value| {
            args["project"] = json!(room.project);
            room.core.run(id, args).map_err(|e| e.key)
        };
        let set = |name: &str, value: &str, run_it: bool| {
            run("env.set", json!({ "name": name, "value": value, "run": run_it }))
        };
        set("MODE", "dev", false).unwrap();
        set("KEY", "echo secret; echo x >> count", true).unwrap();
        assert_eq!(run("env.import", json!({ "text": "A=1\nTASK_ID=9\nMODE=\"two words\"\n" })), Ok(json!(2)));
        let listed = run("env.list", json!({})).unwrap();
        let listed: Vec<_> = listed.as_array().unwrap().iter().map(|one| one["name"].as_str().unwrap()).collect();
        assert_eq!(listed, ["A", "KEY", "MODE"]);
        for name in ["PATH", "TASK_ID", "PLUGIN_X", "1A", "a b", ""] {
            assert_eq!(set(name, "x", false), Err("error-env-name".into()), "{name}");
        }
        room.script(&format!("echo \"$A,$KEY,$MODE\" >> '{}'", room.ran().display()));
        let start = || {
            room.add(json!({ "title": "a", "agent": "x" }))?;
            Ok::<_, String>(std::fs::read_to_string(room.ran()).unwrap().lines().last().unwrap().to_owned())
        };
        assert_eq!((start(), start()), (Ok("1,secret,two words".into()), Ok("1,secret,two words".into())));
        let count = || std::fs::read_to_string(room.web().join("count")).unwrap().lines().count();
        assert_eq!(count(), 1, "値は、聞き直さない");
        run("env.check", json!({ "name": "KEY" })).unwrap();
        assert_eq!(count(), 2);
        // 値を取れなければ、無いまま動かさない
        set("KEY", "echo why >&2; exit 1", true).unwrap();
        assert_eq!(start(), Err("error-env-run".into()));
        assert_eq!(run("env.check", json!({ "name": "KEY" })), Err("error-env-run".into()));
        run("env.remove", json!({ "name": "KEY" })).unwrap();
        assert_eq!(start(), Ok("1,,two words".into()));
    }
}
