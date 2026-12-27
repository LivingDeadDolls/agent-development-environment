//! worktree を作ったときと消す前のコマンド。プロジェクトの設定か、リポジトリの `.worktreesetup` と `.worktreecleanup` に書く。
//! どちらも無ければ、何もしない。リポジトリのものは、タブに中身を出し、許可されるまで動かさない。

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{
        Mutex, PoisonError,
        mpsc::{Receiver, Sender, channel},
    },
    time::Duration,
};

use adapter_git_worktree::{CLEANUP, SETUP, Script, Scripts, Setup};
use config::{Config, Run, Worktree};
use kernel::{Arg, Message, TaskId};
use layout::Layout;
use serde::Deserialize;
use terminal::{Front, Start, Status, TerminalId};

use crate::{
    Change, Core,
    errors::task_error,
    events::{By, Events},
    panes::TERMINAL,
    phrases,
};

/// 消す前のコマンドを待つ時間。超えたら止めて、消すのもやめる。
const LIMIT: Duration = Duration::from_secs(if cfg!(test) { 3 } else { 60 });

/// タスクと一緒に worktree を消すときの、消す前のコマンドの扱い。
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Cleanup {
    #[default]
    Run,
    /// 動かさない
    Skip,
    /// リポジトリのファイルを、この中身なら許可して動かす。見せた後に変わっていたら、許可しない
    Allow(String),
}

/// 何も動いていないのが、続けて何回（秒）までなら待つか。初めは、シェルの起動を待つ。
const STARTING: u32 = 60;
/// 始まった後は、終わる瞬間に、結果より先に見えることがある。
const STARTED: u32 = 3;

/// 動いている、作ったときのコマンド。
struct Watched {
    /// 失敗したら送る。手放すと、終わったことが伝わる
    ended: Sender<()>,
    /// 何も動いていないのを、続けて見た回数と、その上限
    idle: u32,
    most: u32,
}

pub(crate) struct Setups {
    scripts: Scripts,
    /// これからシェルを起動するタブ
    starting: Mutex<BTreeMap<TerminalId, Setup>>,
    watched: Mutex<BTreeMap<TerminalId, Watched>>,
}

/// 使うシェルの、絶対パス。`chosen` は、設定のもの。
fn shell(chosen: &str) -> String {
    let own = || adapter_pty::inherited().remove("SHELL").unwrap_or_else(|| "/bin/zsh".into());
    if chosen.is_empty() { own() } else { chosen.into() }
}

impl Setups {
    pub fn new(data: &Path) -> Self {
        Self { scripts: Scripts(data.join("worktree")), starting: Mutex::default(), watched: Mutex::default() }
    }

    /// セットアップの結果を待っているタブ。
    pub fn watching(&self) -> Vec<TerminalId> {
        self.watched.lock().unwrap_or_else(PoisonError::into_inner).keys().copied().collect()
    }

    /// 作ったときのコマンドを動かすタブなら、それを先に動かす起動のしかたにする。
    pub fn start(&self, terminal: TerminalId, start: Start, events: &Events) -> Result<Start, Message> {
        let setup = self.starting.lock().unwrap_or_else(PoisonError::into_inner).remove(&terminal);
        let Some(setup) = setup else { return Ok(start) };
        let (program, more) = self.scripts.in_tab(&setup, &shell(&start.shell)).map_err(|e| {
            log::error!("cannot place the script of a new tab: {e}");
            phrases::error_terminal_failed()
        })?;
        let by = events.maker(terminal);
        let env = start.env.into_iter().chain(more).chain(by.env()).collect();
        Ok(Start { shell: program, env, ..start })
    }

    /// 新しいタブで動かすもの。無ければ None。
    fn plan(
        &self,
        folder: &Path,
        Worktree { setup, run, cleanup, .. }: Worktree,
        say: impl Fn(Message) -> String,
    ) -> Option<Setup> {
        let asks = match run {
            Run::Never => return None,
            Run::Ask => true,
            Run::Auto => false,
        };
        if !setup.is_empty() {
            return Some(Setup {
                title: say(phrases::setup_title()),
                folder: folder.into(),
                command: setup,
                files: vec![],
                ask: asks.then(|| say(phrases::setup_ask())),
            });
        }
        let making = self.scripts.find(folder, SETUP);
        // 設定に書いてあれば、リポジトリのものは動かさないので、許可も聞かない
        let removing = cleanup.is_empty().then(|| self.scripts.find(folder, CLEANUP)).flatten();
        let top = making.as_ref().or(removing.as_ref())?.folder.clone();
        let command = making.as_ref().map(Script::command).unwrap_or_default();
        let removing = removing.filter(|script| !script.allowed);
        // 削除前の許可を待つ間にセットアップが変わることがある。今すぐ動くものも見せて、答えたときに両方を照合する
        let making = making.filter(|script| asks || !script.allowed || removing.is_some());
        let prompt = match (making.is_some(), removing.is_some()) {
            (true, true) => Some(phrases::setup_ask_both()),
            (true, false) => Some(phrases::setup_ask_files()),
            (false, true) => Some(phrases::setup_ask_cleanup()),
            (false, false) if command.is_empty() => return None,
            (false, false) => None,
        };
        Some(Setup {
            title: say(phrases::setup_title()),
            folder: top,
            command,
            ask: prompt.map(say),
            files: making.into_iter().chain(removing).collect(),
        })
    }
}

impl Core {
    /// タスクだけの worktree があれば、そのフォルダと、プロジェクトの設定。
    fn worktree_of(&self, task: TaskId, config: &Config) -> Result<Option<(PathBuf, Worktree)>, Message> {
        let tasks = self.tasks()?;
        let folder = tasks.folder(task).map_err(task_error)?;
        let project = tasks.project_folder(task).map_err(task_error)?;
        let own = || config.projects.get(&project).map(|own| own.worktree.clone()).unwrap_or_default();
        Ok((folder != project && Path::new(&folder).is_dir()).then(|| (folder.into(), own())))
    }

    /// 作ったときのコマンドを、新しいタブで動かし始める。使っているタブは、前に出たまま。待たない。
    /// 返すものは、失敗すると届き、終わると切れる。
    pub(crate) fn set_up(&self, task: TaskId, by: &By) -> Receiver<()> {
        let (ended, end) = channel();
        let opened = self.config_now().and_then(|config| {
            let Some((folder, own)) = self.worktree_of(task, &config)? else { return Ok(None) };
            let Some(setup) = self.setups.plan(&folder, own, |message| self.text(&message)) else { return Ok(None) };
            let terminal = self.add_behind(task, "", TERMINAL.into(), by, Layout::add)?;
            let starting = || self.setups.starting.lock().unwrap_or_else(PoisonError::into_inner);
            starting().insert(terminal, setup);
            let opened = self.start_behind(terminal);
            // ホストにつながらないと、Start を作るところまで進まず、コマンドが残る。
            starting().remove(&terminal);
            opened?;
            self.tell(Change::Layout { task });
            Ok(Some(terminal))
        });
        match opened {
            Ok(Some(terminal)) => {
                let one = Watched { ended, idle: 0, most: STARTING };
                self.setups.watched.lock().unwrap_or_else(PoisonError::into_inner).insert(terminal, one);
            }
            Ok(None) => {}
            Err(e) => {
                log::error!("cannot run the setup of the task {}: {e:?}", task.0);
                let _ = ended.send(());
            }
        }
        end
    }

    /// 作ったときのコマンドが終わったかを見る。1 秒ごとに呼ぶ。シェルの無いタブは `fronts` に無くてもよい。
    pub(crate) fn watch_setups(&self, fronts: &[(TerminalId, Front)]) {
        let mut watched = self.setups.watched.lock().unwrap_or_else(PoisonError::into_inner);
        watched.retain(|terminal, one| {
            let front = fronts.iter().find(|(id, _)| id == terminal).map(|(_, front)| front);
            // 結果は、見ると `status` からは消える
            let failed = match front.map(|front| front.result.or(front.status)) {
                Some(Some(Status::Done)) => return false,
                Some(Some(Status::Error)) => true,
                Some(Some(_)) => {
                    (one.idle, one.most) = (0, STARTED);
                    false
                }
                // 聞かれて、やめたときと、タブを閉じたとき。`fronts` を集めた後に開いたタブも、まだ無い
                Some(None) | None => {
                    one.idle += 1;
                    one.idle >= one.most
                }
            };
            if failed {
                let _ = one.ended.send(());
            }
            !failed
        });
    }

    /// 消す前のコマンドを、裏で動かして待つ。うまくいかなければ、その理由（消すのをやめる）。
    pub(crate) fn clean_up(&self, task: TaskId, cleanup: &Cleanup, by: &By) -> Result<(), Message> {
        if *cleanup == Cleanup::Skip {
            return Ok(());
        }
        // 読めないときに、コマンドが無いとみなして消さない
        let config = self.config_now()?;
        let Some((folder, own)) = self.worktree_of(task, &config)? else { return Ok(()) };
        let (folder, command) = if !own.cleanup.is_empty() {
            (folder, own.cleanup)
        } else if own.setup.is_empty() && own.run != Run::Never {
            let Some(script) = self.setups.scripts.find(&folder, CLEANUP) else { return Ok(()) };
            if !script.allowed {
                if *cleanup != Cleanup::Allow(script.content.clone()) {
                    let mut refused = phrases::error_cleanup_refused(Arg::Text(script.name.into()));
                    // 画面だけが使う。CLI の文に入れると、中の制御文字が、出した先のターミナルを動かしてしまう
                    refused.args.insert("content".into(), Arg::Text(script.content));
                    return Err(refused);
                }
                self.setups.scripts.allow(&script).map_err(|e| {
                    log::error!("cannot remember what was allowed: {e}");
                    phrases::error_store_failed()
                })?;
            }
            (script.folder.clone(), script.command())
        } else {
            // 許可を聞いていないので、リポジトリのものは使わない
            return Ok(());
        };
        let shell = shell(&config.terminal.shell);
        let mut env = self.control.env(Some(task), None);
        env.extend(by.env());
        env.insert("SHELL".into(), shell.clone());
        // 画面に理由を出せるように、標準出力も集める
        let args = ["-c", r#"exec "$0" -lic "$1" >&2"#, &shell, &command];
        adapter_plugin_folder::run_within(LIMIT, Path::new("/bin/sh"), &args, &folder, &env).map_err(|failure| {
            log::error!("the cleanup of the task {} failed: {failure}", task.0);
            let detail = Arg::Text(if failure.said.is_empty() { failure.why } else { failure.said });
            let command = Arg::Text(command.clone());
            if failure.late {
                phrases::error_cleanup_late(command, detail)
            } else {
                phrases::error_cleanup_failed(command, detail)
            }
        })
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod watch;
