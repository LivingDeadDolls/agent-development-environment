//! 動いているサーバー（待ち受けているポート）。

use kernel::{Message, TaskId};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Ask, DONE, name};
use crate::{Core, servers::Server};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct List {
    task: Option<TaskId>,
}

/// `pid` は、同じポートのものがいくつもあるときに、どれか。
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OfPort {
    port: u16,
    pid: Option<i32>,
    #[serde(default)]
    force: bool,
}

impl Core {
    pub(super) fn server_command(&self, action: &str, ask: Ask) -> Result<Value, Message> {
        match action {
            "list" => {
                let List { task } = ask.read()?;
                let here = |server: &Server| task.is_none() || server.terminal.map(|terminal| terminal.task) == task;
                let row = |server: Server| {
                    json!({
                        "port": server.port,
                        "command": server.command,
                        "tab": server.terminal.map(name),
                        "url": server.url(),
                        "shared": server.is_shared(),
                        "pid": server.pids.first(),
                    })
                };
                Ok(self.servers()?.into_iter().filter(here).map(row).collect())
            }
            "open" => {
                let OfPort { port, pid, .. } = ask.read()?;
                self.open_server(port, pid)?;
                DONE
            }
            "stop" => {
                let OfPort { port, pid, force } = ask.read()?;
                self.stop_server(port, pid, force)?;
                DONE
            }
            _ => ask.unknown(),
        }
    }
}
