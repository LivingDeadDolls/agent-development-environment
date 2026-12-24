//! 中のプログラムの状態の知らせ。いつ知らせるかは `terminal::Watch`、どこに出すかは設定で決まる。

use std::{
    sync::{Mutex, PoisonError},
    time::{Duration, Instant},
};

use adapter_macos::notice;
use config::{Active, Inactive, Notifications};
use kernel::{Arg, Message};
use message::Messages;
use serde::Serialize;
use terminal::{Front, News, Status, TerminalId, Watch};

use crate::{Core, commands, message_layers, phrases};

/// 画面が、見ているペインを知らせてくる間隔（1 秒）より長くする。
const LOOKING: Duration = Duration::from_millis(2500);

/// アプリの中に出す知らせ 1 件。
#[derive(Debug, Clone, Serialize)]
pub struct Notice {
    /// タブの名前（CLI の `tab focus` に渡せる）
    pub tab: String,
    pub status: Status,
    pub project: String,
    pub task: String,
    /// プログラムの説明、付けた題、コマンドの名前のうち、初めにあるもの
    pub detail: String,
}

/// 知らせの本文。説明と題からは、何をしているかが分かるので、`content` を切ってあれば使わない。
fn detail(front: &Front, content: bool) -> String {
    let said = front.message.as_ref().or(front.title.as_ref()).filter(|_| content);
    said.or(front.command.as_ref()).cloned().unwrap_or_default()
}

#[derive(Default)]
pub(crate) struct Notices {
    watch: Mutex<Watch>,
    /// 会話のもの。端末ホストにつながっているかに関わらず、いつも見られるので、分けて覚える
    chats: Mutex<Watch>,
    /// 利用者が最後に見ていたペインと、その時刻
    looking: Mutex<Option<(Instant, Vec<TerminalId>)>>,
    /// 最後に読めた設定
    config: Mutex<Option<Notifications>>,
}

impl Notices {
    pub fn looked(&self, at: Vec<TerminalId>) {
        *self.looking.lock().unwrap_or_else(PoisonError::into_inner) = Some((Instant::now(), at));
    }

    fn seen(&self) -> Vec<TerminalId> {
        let looking = self.looking.lock().unwrap_or_else(PoisonError::into_inner);
        looking.iter().filter(|(when, _)| when.elapsed() < LOOKING).flat_map(|(_, at)| at.clone()).collect()
    }
}

impl Core {
    /// 1 秒ごとに呼ぶ。`active` は、アプリを使っているか。`screen` は、アプリの中に出すもの。返すのは、Dock に出す件数。
    pub fn watch(&self, active: bool, screen: impl Fn(Notice)) -> Result<usize, Message> {
        let chats = self.announce(&self.notices.chats, self.chat_fronts()?, active, &screen)?;
        // つながる前は、前から出ていた状態と、今変わった状態を見分けられない
        if !self.terminals.reach() {
            return Ok(chats);
        }
        Ok(chats + self.announce(&self.notices.watch, self.fronts()?, active, &screen)?)
    }

    /// 前に見たときから変わったものを知らせる。返すのは、Dock に出す件数。
    fn announce(
        &self,
        watch: &Mutex<Watch>,
        mut fronts: Vec<(TerminalId, Front)>,
        active: bool,
        screen: &impl Fn(Notice),
    ) -> Result<usize, Message> {
        fronts.retain(|(_, front)| front.status.is_some_and(|status| status != Status::Working));
        let now = fronts.iter().filter_map(|(id, f)| Some((*id, (f.status?, f.message.clone(), f.changes))));
        let seen = if active { self.notices.seen() } else { vec![] };
        let News { new, gone } = watch.lock().unwrap_or_else(PoisonError::into_inner).step(now, &seen);
        notice::withdraw(&gone.into_iter().map(commands::name).collect::<Vec<_>>());
        // 知らせるものが無いときも読む。後で設定ファイルが壊れたときに使う
        let config = self.notifications();
        if fronts.is_empty() {
            return Ok(0);
        }
        let text = |message: Message| Messages::new(&message_layers()).format(&message);
        for (id, front) in fronts.iter().filter(|(id, _)| new.contains(id)) {
            let Some(status) = front.status else { continue };
            let (wanted, title) = match status {
                Status::Blocked => (config.blocked, phrases::tab_blocked()),
                Status::Done => (config.done, phrases::tab_done()),
                Status::Error => (config.error, phrases::tab_error()),
                Status::Working => continue,
            };
            if !wanted {
                continue;
            }
            let board = self.board()?;
            let Some(task) = board.tasks.into_iter().find(|task| task.id == id.task) else { continue };
            let project = board.projects.into_iter().find(|project| project.id == task.project);
            let notice = Notice {
                tab: commands::name(*id),
                status,
                project: project.map(|project| project.name).unwrap_or_default(),
                task: task.title,
                detail: detail(front, config.content),
            };
            let (inside, outside) = match (active, config.active, config.inactive) {
                (true, Active::App, _) => (true, false),
                (true, Active::Both, _) => (true, true),
                (true, Active::System, _) | (false, _, Inactive::System) => (false, true),
                (true, Active::Off, _) | (false, _, Inactive::Off) => (false, false),
            };
            if outside {
                notice::show(&notice::Notice {
                    id: &notice.tab,
                    title: &text(title),
                    subtitle: &text(phrases::notice_place(
                        Arg::Text(notice.project.clone()),
                        Arg::Text(notice.task.clone()),
                    )),
                    body: &notice.detail,
                    sound: config.sound,
                });
            } else if inside && config.sound {
                notice::chime();
            }
            if inside {
                screen(notice);
            }
        }
        Ok(if config.badge { fronts.len() } else { 0 })
    }

    /// 設定ファイルを読めない間は、最後に読めたもの。既定に戻すと、切ってあるもの（内容など）まで出してしまう。
    fn notifications(&self) -> Notifications {
        // 1 秒ごとに読むので、失敗を記録しない（ほかの記録が押し流される）。画面と CLI が知らせる
        let loaded = self.settings.get();
        let mut last = self.notices.config.lock().unwrap_or_else(PoisonError::into_inner);
        if let Ok(config) = loaded {
            *last = Some(config.notifications);
        }
        last.clone().unwrap_or(Notifications { content: false, ..Notifications::default() })
    }

    /// macOS の通知が押されたときにすることを決める。渡るのは、タブの名前。メインスレッドで、1 回だけ呼ぶ。
    pub fn on_notice_opened(&self, act: impl Fn(String) + 'static) {
        notice::on_open(act);
    }

    /// Dock のアイコンに件数を出す前に呼ぶ。
    pub fn allow_badge(&self) {
        notice::ask(|| {});
    }

    /// 通知の許可を変える、システム設定の画面を開く。
    pub fn open_notice_settings(&self) {
        notice::open_settings();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_text_is_what_was_said_or_the_title_and_neither_when_the_content_is_off() {
        for (message, title, shown) in [
            (Some("ok?"), Some("fix"), "ok?"),
            (Some("ok?"), None, "ok?"),
            (None, Some("fix"), "fix"),
            (None, None, "x"),
        ] {
            let [command, message, title] = [Some("x"), message, title].map(|text| text.map(str::to_owned));
            let front = Front { command, message, title, ..Front::default() };
            assert_eq!([detail(&front, true), detail(&front, false)], [shown, "x"]);
        }
    }

    #[test]
    fn what_was_turned_off_stays_off_while_the_settings_are_broken() {
        let data = tempfile::tempdir().unwrap();
        let write = |text: &str| std::fs::write(data.path().join("config.toml"), text).unwrap();
        let core = Core::open(data.path(), "/no/such/program".into(), "".into());
        write("[terminal");
        assert!(!core.notifications().content, "まだ 1 度も読めていない");
        write("");
        assert!(core.notifications().content);
        write("[notifications]\ndone = false\ncontent = false\n");
        let off = core.notifications();
        assert!(!off.done && !off.content);
        write("[terminal");
        assert_eq!(core.notifications(), off);
    }
}
