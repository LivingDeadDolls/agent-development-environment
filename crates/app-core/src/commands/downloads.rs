//! ブラウザーのダウンロードと、ページの外のこと（別の窓、証明書、動いている開発サーバー）。

use std::{path::PathBuf, sync::PoisonError};

use browser::{Act, Progress, Saving};
use kernel::{Arg, Message, TaskId};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Ask, DONE};
use crate::{
    Core,
    errors::{open_error, task_error},
    phrases,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Which {
    download: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Forget {
    /// 無ければ、終わったもの全部
    download: Option<u32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Nothing {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OfPage {
    tab: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OfTask {
    task: TaskId,
}

impl Core {
    pub(super) fn download_command(&self, action: &str, ask: Ask) -> Result<Value, Message> {
        match action {
            "downloads" => {
                let Nothing {} = ask.read()?;
                Ok(self.savings().iter().map(|saving| json!(saving)).collect())
            }
            "download-stop" => {
                self.browser.engine().stop_saving(ask.read::<Which>()?.download);
                DONE
            }
            "download-open" => {
                let file = self.saved_file(ask.read::<Which>()?.download)?;
                self.links.open_path(&file).map_err(open_error)?;
                DONE
            }
            "download-reveal" => {
                let file = self.saved_file(ask.read::<Which>()?.download)?;
                self.links.reveal(&file).map_err(open_error)?;
                DONE
            }
            // 一覧から消すだけで、ファイルは残す
            "download-forget" => {
                let Forget { download } = ask.read()?;
                let gone = |one: &Saving| one.now != Progress::Going && download.is_none_or(|id| one.id == id);
                self.savings().retain(|one| !gone(one));
                DONE
            }
            "trust" => {
                self.browser.engine().trust(self.page_tab(&ask.read::<OfPage>()?.tab)?);
                DONE
            }
            "apart" => {
                let page = self.ready_page(&ask.read::<OfPage>()?.tab)?;
                self.browser.act(page, Act::Apart);
                DONE
            }
            "together" => self.turn_page(ask, Act::Together),
            "servers" => {
                let OfTask { task } = ask.read()?;
                let folder = self.tasks()?.folder(task).map_err(task_error)?;
                let servers = adapter_pty::servers(&folder);
                Ok(servers.into_iter().map(|(port, command)| json!({ "port": port, "command": command })).collect())
            }
            _ => self.profile_command(action, ask),
        }
    }

    pub(crate) fn savings(&self) -> std::sync::MutexGuard<'_, Vec<Saving>> {
        self.savings.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn saved_file(&self, id: u32) -> Result<PathBuf, Message> {
        let found =
            self.savings().iter().find(|one| one.id == id && one.now == Progress::Done).map(|one| one.file.clone());
        found.ok_or_else(|| phrases::error_page_download(Arg::Number(id.into())))
    }
}
