//! 出来事の配り先。何が起きたら何が動くかは、ここだけを見れば分かる（ほかの場所で受け手を登録しない）。
//! `run_hooks` が、プラグインの宣言の `[[events]]` に書いたスクリプトを動かす。`by` は、したのが出来事のスクリプトなら、そこまでに動いたもの。

use std::time::{Duration, Instant};

use kernel::{Event, TaskId};
use plugin::On;
use terminal::{Status, TerminalId};

use crate::{Core, events::By, making::Preparing};

/// タスクを消す前に、プラグインの片付けを待つ時間。
const TIDYING: Duration = Duration::from_secs(if cfg!(test) { 4 } else { 10 });

impl Core {
    /// 責務の crate が返した、済んだこと。
    pub(crate) fn route(&self, events: Vec<Event>) {
        let mut removed = vec![];
        for event in events {
            match event {
                Event::TaskRemoved(task) => removed.push(task),
            }
        }
        self.terminals.close_tasks(&removed);
        self.browser.close_tasks(&removed);
        self.events.close_tasks(&removed);
    }

    /// タスクを作った。worktree を作るなら、できた後。待たない。返すものは、`run_hooks` と同じ。
    pub(crate) fn route_added(&self, task: TaskId, by: &By) -> Preparing {
        [self.set_up(task, by), self.run_hooks(On::TaskAdded, task, None, by, true)]
    }

    /// これからタスクを消す。片付けが間に合わなければ、スクリプトは動かしたままで戻る。`worktree` は、一緒に消すか。
    pub(crate) fn route_removing(&self, tasks: &[TaskId], worktree: bool, by: &By) {
        let tidy = |task: &TaskId| self.run_hooks(On::TaskRemoving, *task, None, by, worktree);
        let tidying: Vec<_> = tasks.iter().map(tidy).collect();
        let start = Instant::now();
        for one in tidying {
            // 失敗したものがあっても、ほかのものを待つ
            while one.recv_timeout(TIDYING.saturating_sub(start.elapsed())).is_ok() {}
        }
    }

    /// 中のプログラムが、動き始めてから最初の作業を始めた。
    pub(crate) fn route_started(&self, tab: TerminalId) {
        drop(self.run_hooks(On::TabStarted, tab.task, Some(tab), &self.events.maker(tab), true));
    }

    /// 中のプログラムの状態が変わって、落ち着いた。
    pub(crate) fn route_status(&self, tab: TerminalId, status: Status) {
        let on = match status {
            Status::Working => return,
            Status::Blocked => On::TabBlocked,
            Status::Done => On::TabDone,
            Status::Error => On::TabError,
        };
        // 閉じると作成元を忘れる。先に控えてから、状態を聞いた後で閉じられたタブを除く。
        let by = self.events.maker(tab);
        if self.has_terminal_pane(tab).unwrap_or(false) {
            drop(self.run_hooks(on, tab.task, Some(tab), &by, true));
        }
    }
}
