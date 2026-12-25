//! 待ち受けているポート（動いている開発サーバーなど）。

use kernel::{Message, TaskId};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Ask, DONE, name};
use crate::{Core, servers::Server};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct List {
    task: Option<TaskId>,
    /// ほかのアプリのものも出す
    #[serde(default)]
    all: bool,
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
    pub(super) fn port_command(&self, action: &str, ask: Ask) -> Result<Value, Message> {
        match action {
            "list" => {
                let List { task, all } = ask.read()?;
                let shown = |server: &Server| match server.terminal {
                    Some(terminal) => task.is_none_or(|task| terminal.task == task),
                    None => all && task.is_none(),
                };
                let row = |server: Server| {
                    json!({
                        "port": server.port,
                        "tab": server.terminal.map(name),
                        "command": server.command,
                        "url": server.url(),
                        "shared": server.is_shared(),
                        "pid": server.pids.first(),
                    })
                };
                Ok(self.servers()?.into_iter().filter(shown).map(row).collect())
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
