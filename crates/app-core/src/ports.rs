//! 中のターミナルで動いているものが、待ち受けているポート（開発サーバーなど）。タスクのカードに出す。

use kernel::TaskId;
use serde::Serialize;

use crate::{Core, servers::Server};

/// 待ち受けているポート 1 つ。
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Port {
    pub task: TaskId,
    /// 開いたペイン
    pub pane: u32,
    pub pid: i32,
    pub port: u16,
    pub program: String,
}

impl Core {
    /// 待ち受けているポートの全部。調べるのに 0.3 秒ほどかかるので、出すときだけ聞く。
    pub fn ports(&self) -> Vec<Port> {
        let own = |Server { port, command, terminal, pids, .. }| {
            let tab = terminal?;
            Some(Port { task: tab.task, pane: tab.number, pid: *pids.first()?, port, program: command })
        };
        // 調べられなければ、カードには何も出さない（理由は、記録に残してある）
        let mut all: Vec<_> = self.servers().unwrap_or_default().into_iter().filter_map(own).collect();
        all.sort_by_key(|one| (one.task, one.port));
        all
    }

    /// そのポートを開いているプロセスを終わらせる。もう無ければ、何もしない。
    pub fn stop_port(&self, pid: i32, port: u16) {
        if let Err(e) = self.stop_server(port, Some(pid), false) {
            log::warn!("could not stop the server: {}", e.key);
        }
    }
}
