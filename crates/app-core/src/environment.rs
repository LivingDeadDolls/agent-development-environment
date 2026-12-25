//! プロジェクトごとの環境変数。中のターミナル・会話のエージェント・プラグインのスクリプトに渡す。
//! 値は、そのままの文字か、コマンドの出した文字（鍵を、設定ファイルに書かずに済むように）。

use std::{
    collections::BTreeMap,
    path::Path,
    sync::{Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use config::{Config, EnvValue, is_env_name};
use kernel::{Arg, Message};

use crate::{Core, phrases};

/// 値を出すコマンドを待つ時間。指紋やパスワードを聞くものがある。
const LIMIT: Duration = Duration::from_secs(if cfg!(test) { 2 } else { 60 });

/// フォルダとコマンド → コマンドの出した値。
type Values = BTreeMap<(String, String), String>;

/// コマンドの出した値。タブを開くたびに、指紋などを聞かれないように覚えておく。アプリを終えると忘れる。
#[derive(Default)]
pub(crate) struct Fetched {
    values: Mutex<Values>,
    /// 同時に動かすと、同じことを 2 回聞かれる
    turn: Mutex<()>,
}

impl Fetched {
    fn values(&self) -> MutexGuard<'_, Values> {
        self.values.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// 変えられない名前。どのタスクかなど、アプリが渡すもの。
pub(crate) fn is_reserved(name: &str) -> bool {
    name == "PATH" || name.starts_with("TASK_") || name.starts_with("PLUGIN_")
}

impl Core {
    /// `project`（フォルダ）の環境変数。値を出すコマンドが失敗したら、そのことを返す（無いまま、黙って動かさない）。
    /// `wait` でなければ、コマンドは動かさず、もう分かっているものだけにする。
    pub(crate) fn project_env(
        &self,
        config: &Config,
        project: &str,
        wait: bool,
    ) -> Result<BTreeMap<String, String>, Message> {
        let own = config.projects.get(project).into_iter().flat_map(|own| &own.env);
        let usable = own.filter(|(name, _)| is_env_name(name) && !is_reserved(name));
        let one = |(name, value): (&String, &EnvValue)| {
            let value = match value {
                EnvValue::Text(text) => Some(text.clone()),
                EnvValue::Run { run } if wait => Some(self.fetch(project, name, run, false)?),
                EnvValue::Run { run } => self.fetched.values().get(&(project.to_owned(), run.clone())).cloned(),
            };
            Ok(value.map(|value| (name.clone(), value)))
        };
        usable.map(one).filter_map(Result::transpose).collect()
    }

    /// コマンド `run` の出した値。`again` なら、覚えているものを使わない。
    pub(crate) fn fetch(&self, project: &str, name: &str, run: &str, again: bool) -> Result<String, Message> {
        let _turn = self.fetched.turn.lock().unwrap_or_else(PoisonError::into_inner);
        let key = (project.to_owned(), run.to_owned());
        let known = self.fetched.values().get(&key).cloned();
        if let Some(value) = known.filter(|_| !again) {
            return Ok(value);
        }
        let env = self.control.env(None, None);
        let said = adapter_plugin_folder::ask_within(LIMIT, run, Path::new(project), &env).map_err(|why| {
            // 理由には、鍵の置き場所の名前などが入ることがあるので、記録には残さない
            log::warn!("the command for an environment variable failed");
            phrases::error_env_run(Arg::Text(why), Arg::Text(name.into()))
        })?;
        self.fetched.values().insert(key, said.clone());
        Ok(said)
    }
}
