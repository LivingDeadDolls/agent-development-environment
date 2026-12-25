//! 中のターミナルで動いているものが、待ち受けているポート（開発サーバーなど）。

use adapter_macos::ports;
use kernel::TaskId;
use serde::Serialize;

use crate::{Core, control::TAB};

/// 待ち受けているポート 1 つ。
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Port {
    pub task: TaskId,
    /// 開いたペイン
    pub pane: u32,
    pub pid: u32,
    pub port: u16,
    pub program: String,
}

impl Core {
    /// 待ち受けているポートの全部。調べるのに 0.3 秒ほどかかるので、出すときだけ聞く。
    pub fn ports(&self) -> Vec<Port> {
        let own = |one: ports::Port| {
            let tab = self.tab(&one.value).ok()?;
            Some(Port { task: tab.task, pane: tab.number, pid: one.pid, port: one.port, program: one.program })
        };
        let mut all: Vec<_> = ports::listening(&self.control.mark(), TAB).into_iter().filter_map(own).collect();
        all.sort_by_key(|one| (one.task, one.port));
        all
    }

    /// そのポートを開いているプロセスを終わらせる。もう無ければ、何もしない。
    pub fn stop_port(&self, pid: u32, port: u16) {
        ports::stop(&self.control.mark(), TAB, pid, port);
    }
}
