//! 利用者への知らせ。中のプログラムの状態（いつ知らせるかは `terminal::Watch`）と、CLI の `notice show`。どこに出すかは設定で決まる。

use std::{
    sync::{Mutex, PoisonError},
    time::{Duration, Instant},
};

use adapter_macos::notice;
use config::{Active, Inactive, Notifications};
use kernel::{Arg, Message, TaskId};
use serde::Serialize;
use serde_json::json;
use terminal::{Front, News, Status, TerminalId, Watch};

use crate::{Core, commands, phrases, tidy::now};

/// 画面が、見ているペインを知らせてくる間隔（1 秒）より長くする。
const LOOKING: Duration = Duration::from_millis(2500);

/// アプリの中に出す知らせ 1 件。
#[derive(Debug, Clone, Serialize)]
pub struct Notice {
    /// 同じものは、新しいものに替わる。初めが、押したときに移る所（タブの名前か、タスクの番号。`open_notice` が読む）
    pub id: String,
    /// 中のプログラムの状態。CLI から出したものなら None
    pub status: Option<Status>,
    /// CLI から出したものの題。状態の知らせなら空
    pub title: String,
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
    /// CLI から頼まれて、まだ出していないもの
    asked: Mutex<Vec<Notice>>,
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
    /// 設定で決まる所に出す。
    fn deliver(&self, notice: Notice, title: &str, active: bool, config: &Notifications, screen: &impl Fn(Notice)) {
        let (inside, outside) = match (active, config.active, config.inactive) {
            (true, Active::App, _) => (true, false),
            (true, Active::Both, _) => (true, true),
            (true, Active::System, _) | (false, _, Inactive::System) => (false, true),
            (true, Active::Off, _) | (false, _, Inactive::Off) => (false, false),
        };
        if outside {
            let place = phrases::notice_place(Arg::Text(notice.project.clone()), Arg::Text(notice.task.clone()));
            notice::show(&notice::Notice {
                id: &notice.id,
                title,
                subtitle: &self.text(&place),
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

    /// 1 秒ごとに呼ぶ。`active` は、アプリを使っているか。`screen` は、アプリの中に出すもの。返すのは、Dock に出す件数。
    pub fn watch(&self, active: bool, screen: impl Fn(Notice)) -> Result<usize, Message> {
        // 知らせるものが無いときも読む。後で設定ファイルが壊れたときに使う
        let config = self.notifications();
        let asked = std::mem::take(&mut *self.notices.asked.lock().unwrap_or_else(PoisonError::into_inner));
        for mut notice in asked {
            if !config.content {
                notice.detail.clear();
            }
            let title = notice.title.clone();
            self.deliver(notice, &title, active, &config, &screen);
        }
        let chats = self.chat_fronts()?;
        self.settle_chats(&chats);
        let (mut count, mut new) = self.announce(&self.notices.chats, &chats, active, &config, &screen)?;
        // つながる前は、前から出ていた状態と、今変わった状態を見分けられない。答えが無い間は、前に見たものを覚えたままにする
        // （忘れると、次に答えたときに、全部をもう一度知らせる）
        let terminals = if self.terminals.reach() { self.fronts()? } else { None };
        if let Some(fronts) = &terminals {
            self.unsent
                .ask(fronts.iter().filter(|(_, f)| f.status == Some(Status::Blocked)).map(|(id, _)| *id).collect());
            self.settle(fronts);
            let (more, called) = self.announce(&self.notices.watch, fronts, active, &config, &screen)?;
            count += more;
            new.extend(called);
        }
        let known = terminals.is_some();
        self.tidy(&[terminals.unwrap_or_default(), chats].concat(), known, &new, now())?;
        Ok(count)
    }

    /// 前に見たときから変わったものを知らせる。返すのは、Dock に出す件数と、新しく変わったペイン。
    fn announce(
        &self,
        watch: &Mutex<Watch>,
        fronts: &[(TerminalId, Front)],
        active: bool,
        config: &Notifications,
        screen: &impl Fn(Notice),
    ) -> Result<(usize, Vec<TerminalId>), Message> {
        let told = |(_, front): &&(TerminalId, Front)| front.status.is_some_and(|status| status != Status::Working);
        let mut fronts: Vec<_> = fronts.iter().filter(told).collect();
        let now = fronts.iter().filter_map(|(id, f)| Some((*id, (f.status?, f.message.clone(), f.changes))));
        let seen = if active { self.notices.seen() } else { vec![] };
        let News { new, gone } = watch.lock().unwrap_or_else(PoisonError::into_inner).step(now, &seen);
        notice::withdraw(&gone.into_iter().map(commands::name).collect::<Vec<_>>());
        if fronts.is_empty() {
            return Ok((0, new));
        }
        let board = self.board()?;
        fronts.retain(|(id, _)| board.tasks.iter().any(|task| task.id == id.task && !task.muted));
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
            let Some((project, task)) = self.place(id.task)? else { continue };
            let notice = Notice {
                id: commands::name(*id),
                status: Some(status),
                title: String::new(),
                project,
                task,
                detail: detail(front, config.content),
            };
            self.deliver(notice, &self.text(&title), active, config, screen);
        }
        Ok((if config.badge { fronts.len() } else { 0 }, new))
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

    /// 知らせに出す、プロジェクトとタスクの名前。もう無いタスクなら None。
    fn place(&self, task: TaskId) -> Result<Option<(String, String)>, Message> {
        let board = self.board()?;
        let Some(task) = board.tasks.into_iter().find(|one| one.id == task) else { return Ok(None) };
        let project = board.projects.into_iter().find(|project| project.id == task.project);
        Ok(Some((project.map(|project| project.name).unwrap_or_default(), task.title)))
    }

    /// 頼まれた知らせを、次に `watch` が呼ばれたときに出す。`to` は、押したときに移る所（タブの名前か、タスクの番号）。
    pub(crate) fn show_notice(&self, task: TaskId, to: &str, title: String, detail: String) -> Result<(), Message> {
        let (project, task) = self.place(task)?.ok_or_else(phrases::error_task_unknown)?;
        let notice = Notice { id: format!("{to}#{title}"), status: None, title, project, task, detail };
        self.notices.asked.lock().unwrap_or_else(PoisonError::into_inner).push(notice);
        Ok(())
    }

    /// 押された知らせの、タブかタスクを画面に出す。`id` は `Notice::id`。
    pub fn open_notice(&self, id: &str) -> Result<(), Message> {
        // アプリの中と macOS の両方に出していたら、もう片方も片付ける
        notice::withdraw(&[id.into()]);
        let to = id.split('#').next().unwrap_or_default();
        let opened = match to.parse::<i64>() {
            Ok(task) => self.run("task.open", json!({ "task": task })),
            Err(_) => self.run("tab.focus", json!({ "tab": to })),
        };
        opened.map(drop)
    }

    /// macOS の通知が押されたときにすることを決める。渡るのは `Notice::id`。メインスレッドで、1 回だけ呼ぶ。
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

    /// どのフォルダも読めるようにする（フルディスクアクセス）、システム設定の画面を開く。
    pub fn open_access_settings(&self) {
        notice::open_access_settings();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::Change;

    #[test]
    fn a_notice_asked_for_follows_the_settings_and_opens_its_tab_or_task() {
        let data = tempfile::tempdir().unwrap();
        let core = Core::open(data.path(), "/no/such/program".into(), "".into());
        let told = Arc::new(Mutex::new(vec![]));
        let log = told.clone();
        let _ = core.changed.set(Box::new(move |change| log.lock().unwrap().push(change)));
        let project = core.add_project(data.path().to_str().unwrap()).unwrap();
        let task = core.add_task(project.id, "fix", None).unwrap().task.id;
        let ask = |args| core.run("notice.show", args);
        // 次に見るときに、設定のとおりに出す
        let shown = |settings: &str| {
            std::fs::write(data.path().join("config.toml"), format!("[notifications]\n{settings}")).unwrap();
            ask(json!({ "title": " a\nb ", "detail": "secret", "tab": format!("{}.1", task.0), "task": task }))
                .unwrap();
            let all = Mutex::new(vec![]);
            core.watch(true, |notice| all.lock().unwrap().push(notice)).unwrap();
            all.into_inner().unwrap()
        };
        let [notice] = &shown("")[..] else { panic!() };
        assert_eq!((notice.title.as_str(), notice.detail.as_str(), notice.task.as_str()), ("a b", "secret", "fix"));
        assert_eq!((&notice.project, notice.status), (&project.name, None));
        assert_eq!(shown("content = false")[0].detail, "");
        assert_eq!([shown("active = \"off\"").len(), shown("active = \"system\"").len()], [0, 0]);
        core.watch(true, |_| panic!("2 回は出さない")).unwrap();

        core.open_notice(&notice.id).unwrap();
        assert_eq!(*told.lock().unwrap(), [Change::Layout { task }, Change::Show { task }]);
        // もう閉じたタブなら、タスクへ
        ask(json!({ "title": "c", "tab": format!("{}.9", task.0), "task": task })).unwrap();
        let [Notice { id, .. }] = &core.notices.asked.lock().unwrap()[..] else { panic!() };
        told.lock().unwrap().clear();
        core.open_notice(id).unwrap();
        assert_eq!(*told.lock().unwrap(), [Change::Show { task }]);

        let refused = |args| ask(args).unwrap_err().key;
        assert_eq!(refused(json!({ "title": "c", "tab": format!("{}.9", task.0) })), "error-tab-unknown");
        assert_eq!(refused(json!({ "title": "c", "task": 99 })), "error-task-unknown");
        for args in [json!({ "title": "\t", "task": task }), json!({ "title": "c" })] {
            assert_eq!(refused(args), "error-command-arguments");
        }
    }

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
