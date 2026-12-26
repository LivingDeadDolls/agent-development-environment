//! この CLI の使い方を書いたスキルを、エージェントが読む所に置く。

use std::path::{Path, PathBuf};

use adapter_skill_folder::{Skill, SkillError, State};
use kernel::{Arg, Message};
use message::Messages;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Ask, Nothing};
use crate::{Core, command_name, phrases, table};

/// スキルの中身。`{name}`・`{app}`・`{cli}` は、置くときに入れ替える。
const TEXT: &str = include_str!("../cli-skill.md");

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Install {
    /// 利用者が書き換えてあっても、上書きする
    #[serde(default)]
    force: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Named {
    name: String,
}

impl Core {
    pub(super) fn skills_command(&self, action: &str, ask: Ask) -> Result<Value, Message> {
        let home = std::env::home_dir().unwrap_or_default();
        let name = skill_name();
        let skill = self.cli_skill(&home, &name);
        match action {
            "install" => {
                let Install { force } = ask.read()?;
                place(&skill, force)
            }
            "update" => {
                let Install { force } = ask.read()?;
                if state(&skill)? == State::Missing {
                    return Err(phrases::error_skill_missing(Arg::Text(name)));
                }
                place(&skill, force)
            }
            "installed" => {
                let Nothing {} = ask.read()?;
                let state = match state(&skill)? {
                    State::Missing => return Ok(json!([])),
                    State::Current => "current",
                    State::Old => "old",
                    State::Edited => "edited",
                };
                Ok(json!([{ "name": name, "state": state, "path": skill.file() }]))
            }
            "get" => match ask.read::<Named>()?.name {
                asked if asked == name => Ok(skill.text().trim_end().into()),
                asked => Err(phrases::error_skill_unknown(Arg::Text(name), Arg::Text(asked))),
            },
            _ => ask.unknown(),
        }
    }

    fn cli_skill(&self, home: &Path, name: &str) -> Skill {
        let app = Messages::new(&table("en")).format(&phrases::app_name());
        // 利用者の名前の入ったパスを、なるべく書かない
        let cli = self.control.command();
        let cli = match cli.strip_prefix(home) {
            Ok(inside) => format!("$HOME/{}", inside.display()),
            Err(_) => cli.display().to_string(),
        };
        let text = TEXT.replace("{name}", name).replace("{app}", &app).replace("{cli}", &cli);
        // 共通の場所を読まないエージェントの、スキルのフォルダ。有効にしていなくても、組み込みのものは分かる
        let enabled = self.load_config().config.plugins.enabled;
        let known = self.installed().into_iter().filter(|plugin| plugin.builtin || enabled.contains(&plugin.id));
        let folders = known.filter_map(|plugin| plugin.manifest.ok()?.skill_folder);
        let places: Vec<PathBuf> = folders.filter_map(|at| Some(home.join(at.strip_prefix("~/")?))).collect();
        Skill::new(home, &places, name, &text)
    }
}

fn skill_name() -> String {
    format!("{}-cli", command_name())
}

fn state(skill: &Skill) -> Result<State, Message> {
    skill.state().map_err(|e| failed(&e.to_string()))
}

/// 置いて、その場所を返す。
fn place(skill: &Skill, force: bool) -> Result<Value, Message> {
    skill.install(force).map_err(|e| match e {
        SkillError::Edited(path) => phrases::error_skill_edited(Arg::Text(path.display().to_string())),
        SkillError::Taken(path) => phrases::error_skill_taken(Arg::Text(path.display().to_string())),
        SkillError::Failed(detail) => failed(&detail),
    })?;
    Ok(skill.file().display().to_string().into())
}

fn failed(detail: &str) -> Message {
    log::error!("cannot place the skill: {detail}");
    phrases::error_skill_failed()
}

#[cfg(test)]
mod tests {
    use super::*;

    // 実際のホームに書かずに、CLI から渡る引数だけを確かめる。
    #[test]
    fn skill_arguments_reject_extra_fields() {
        fn check<T: serde::de::DeserializeOwned>(mut args: Value) {
            serde_json::from_value::<T>(args.clone()).unwrap();
            args["typo"] = json!(1);
            assert!(serde_json::from_value::<T>(args).is_err());
        }
        check::<Install>(json!({ "force": true }));
        check::<Nothing>(json!({}));
        check::<Named>(json!({ "name": "x" }));
    }

    #[test]
    fn the_skill_tells_where_the_command_is_and_goes_where_plugins_say() {
        let home = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(home.path().join(".x")).unwrap();
        let bundled = home.path().join("bundled");
        std::fs::create_dir_all(bundled.join("x")).unwrap();
        std::fs::write(bundled.join("x/plugin.toml"), "id = 'x'\nskill_folder = '~/.x/skills'").unwrap();
        let core = Core::open(&home.path().join("the data"), "/no/such/program".into(), bundled);
        let skill = core.cli_skill(home.path(), "x-cli");
        let text = skill.text();
        assert!(text.contains("name: x-cli\n") && text.contains("cli=${TASK_CLI:-$HOME/the data/bin/"), "{text}");
        assert!(!["{name}", "{app}", "{cli}"].iter().any(|left| text.contains(left)));
        place(&skill, false).unwrap();
        assert!(home.path().join(".x/skills/x-cli/SKILL.md").exists());
        // 書いてあるとおりに打つと、空白の入った場所でも動く形になる
        let line = text.lines().find(|line| line.starts_with("cli=")).unwrap();
        let shell = std::process::Command::new("/bin/sh")
            .args(["-c", &format!("{line}; printf %s \"$cli\"")])
            .env("HOME", home.path())
            .env_remove("TASK_CLI")
            .output()
            .unwrap();
        assert_eq!(String::from_utf8(shell.stdout).unwrap(), core.control.command().display().to_string());
    }
}
