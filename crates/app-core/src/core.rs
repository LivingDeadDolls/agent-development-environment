use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, OnceLock, PoisonError,
        mpsc::{Receiver, channel},
    },
};

use adapter_config_fs::TomlFile;
use adapter_files::{Finder, LocalDisk};
use adapter_git_worktree::GitWorktrees;
use adapter_image::FolderImages;
use adapter_macos::MacOs;
use adapter_pty::INHERITED;
use adapter_sqlite::{Database, take_turn};
use adapter_terminal_host::{Client, Found, Launcher};
use adapter_webkit::WebKit;
use browser::{Browser, News, PageId, Records, Saving};
use changes::Reviews;
use config::{Config, Language, Settings};
use files::{Drafts, Files, Recents};
use kernel::{Arg, Message, StoreError, TaskId};
use layout::{Layout, Layouts, Pane, Panel};
use open::Links;
use serde::Serialize;
use serde_json::json;
use task::{Board, Project, ProjectId, Task, Tasks};
use terminal::{Front, Listener, ListenerId, Output, Size, Start, Status, TerminalId};

use crate::{
    Change, TERMINAL_HOST,
    changes::Acting,
    commands,
    control::Control,
    errors::{host_error, open_error, open_store_error, settings_error, stop_error, store_error, task_error},
    events::{By, Events},
    files::Watching,
    notices::Notices,
    panes::{DIFF, TERMINAL},
    phrases,
    projects::Cloning,
    setup::{Cleanup, Setups},
    tidy::Typed,
};

/// 動いているターミナル。
#[derive(Debug, Serialize)]
pub struct Running {
    pub task: TaskId,
    pub pane: u32,
    /// 名前に付ける番号
    pub number: u32,
    /// 中でコマンドが動いている
    pub busy: bool,
    /// そのコマンドの名前
    pub command: Option<String>,
    /// そのコマンドが付けた題
    pub title: Option<String>,
}

/// 中で何かが動いているか、状態を知らせているペイン。
#[derive(Debug, Serialize)]
pub struct Active {
    pub task: TaskId,
    pub pane: u32,
    pub command: Option<String>,
    pub title: Option<String>,
    pub status: Option<Status>,
    pub message: Option<String>,
}

/// 開いているタブ 1 つと、その中で前面にあるもの。
#[derive(Debug, Serialize)]
pub struct Opened {
    pub task: TaskId,
    pub pane: Pane,
    /// そのタスクで使っている
    pub used: bool,
    pub front: Front,
}

/// 起動したときの設定。ファイルを読めなければ、既定の値と、その理由。
#[derive(Debug, Serialize)]
pub struct LoadedConfig {
    pub config: Config,
    pub error: Option<Message>,
}

/// 保存先を開けたときに使えるもの。
struct Saved {
    tasks: Tasks,
    layouts: Layouts,
    records: Box<dyn Records>,
    drafts: Box<dyn Drafts>,
    recents: Box<dyn Recents>,
    reviews: Reviews,
}

/// アプリにできることの全部。失敗は、人に見せる文にして返す。
pub struct Core {
    /// 保存先を開けなければ、その理由
    saved: Result<Saved, Message>,
    /// データを使う番。取れなければ、端末ホストもほかのアプリのものかもしれないので、触らない。
    /// 一覧を開けなくても、端末ホストは使うので、持ち続ける
    pub(crate) turn: Result<File, StoreError>,
    pub(crate) terminals: Client,
    pub(crate) links: Links,
    pub(crate) files: Files,
    pub(crate) finder: Finder,
    /// 画面に出しているタスクの、作業フォルダの見張りと、頼んだものの番号
    pub(crate) watching: Mutex<Watching>,
    pub(crate) browser: Browser,
    pub(crate) webkit: WebKit,
    /// ページで起きたことが届く口。画面に知らせ始めるときに、取り出す
    pub(crate) page_news: Mutex<Option<Receiver<News>>>,
    /// ブラウザーのダウンロード。アプリを終えるまで覚える
    pub(crate) savings: Mutex<Vec<Saving>>,
    /// ブラウザーのページを撮ったものを置く所
    pub(crate) shots: PathBuf,
    pub(crate) acting: Acting,
    pub(crate) settings: Settings,
    settings_path: PathBuf,
    /// 最後に読めた、表示する言語の設定
    pub(crate) language: Mutex<Language>,
    /// 設定やパネルを読んで、変えて、書き終えるまで持つ
    pub(crate) changing: Mutex<()>,
    /// 文字と、続く Enter を打ち終えるまで持つ（同時に頼まれた、ほかの文字が間に入らないように）
    // shortcut: 全タブで共有するので、文字の後の Enter を待つ間は別のタブへの送信も待たせる。遅くて困ったら、タブごとに持つ
    pub(crate) typing: Mutex<()>,
    pub(crate) notices: Notices,
    pub(crate) cloning: Cloning,
    pub(crate) typed: Typed,
    pub(crate) events: Events,
    pub(crate) setups: Setups,
    /// このアプリの実行ファイル
    pub(crate) program: PathBuf,
    pub(crate) control: Control,
    /// プラグインの置き場所（付属のものと、利用者のもの）
    pub(crate) plugin_folders: [PathBuf; 2],
    /// 外からの頼みで変わったものを、画面に知らせるもの
    pub(crate) changed: OnceLock<Box<dyn Fn(Change) + Send + Sync>>,
}

/// 画面に出さずに付いたターミナル。
pub(crate) struct Joined {
    pub listener: ListenerId,
    pub size: Size,
    /// 直前までの出力
    pub output: Vec<u8>,
}

/// 打ち込むために付いたターミナル。
pub(crate) struct Input {
    pub listener: ListenerId,
    pub has_output: bool,
    /// シェルは、もう終わっている
    pub ended: bool,
}

/// 出力の相対パスを見る所の順。`now` は、中で動いているものが今いるフォルダ（リンクをたどった先で届く）。
/// 別の作業ツリーにいれば（タスクのものではない worktree など）、そちらが先。逆だと、どちらにもある名前の、違うほうを開く。
/// 同じ作業ツリーの中のフォルダなら、タスクのフォルダが先（git は、どこで動かしても、一番上からのパスを出すことが多い）。
fn folders(task: PathBuf, now: Option<PathBuf>) -> Vec<PathBuf> {
    let real = task.canonicalize().unwrap_or_else(|_| task.clone());
    let Some(now) = now.filter(|now| *now != real) else { return vec![task] };
    // 書き方は、タスクのほうにそろえる（エディターが、同じファイルを、別のものとして開かないように）
    let named = |folder: &Path| folder.strip_prefix(&real).map_or(folder.into(), |inside| task.join(inside));
    let top = now.ancestors().take_while(|folder| *folder != real).find(|folder| folder.join(".git").exists());
    match top {
        Some(top) if top == now => vec![named(&now), task],
        Some(top) => vec![named(&now), named(top), task],
        None if now.starts_with(&real) => vec![task.clone(), named(&now)],
        None => vec![now, task],
    }
}

pub(crate) fn background(path: &str) -> Result<String, Message> {
    let unusable = || phrases::error_background(Arg::Text(path.into()));
    adapter_image::background(Path::new(path)).ok_or_else(unusable)
}

impl Core {
    /// `data` は、アプリのデータを置くフォルダ。`program` は、このアプリの実行ファイル（隣に端末ホストのものが無ければ、端末ホストとしても動く）。
    /// `bundled` は、付属のプラグインのフォルダ。
    pub fn open(data: &Path, program: PathBuf, bundled: PathBuf) -> Self {
        let database = data.join("state.db");
        let turn = take_turn(&database);
        let repository = turn.as_ref().map_err(Clone::clone).and_then(|_| Database::open(&database));
        let settings_path = data.join("config.toml");
        // 開発用の起動では、一緒に作り直されないので使わない
        let host = program.with_file_name("terminal-host");
        let host = if !cfg!(debug_assertions) && host.exists() { host } else { program.clone() };
        // データの置き場所の名前が、アプリの ID
        let app = data.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let (pages, page_news) = channel();
        let webkit = WebKit::new(pages);
        let home = std::env::home_dir().unwrap_or_default();
        let config = Settings::new(Box::new(TomlFile(settings_path.clone())));
        let worktrees = GitWorktrees::new(move |project| config.get().ok()?.worktree_folder(project, &home));
        let launcher = Launcher { program: host, argument: TERMINAL_HOST, environment: INHERITED, app };
        Self {
            saved: repository.map_err(|e| open_store_error(e, &database)).map(|r| Saved {
                tasks: Tasks::new(Box::new(r.clone()), Box::new(FolderImages), Box::new(worktrees)),
                layouts: Layouts::new(Box::new(r.clone()), TERMINAL),
                records: Box::new(r.clone()),
                drafts: Box::new(r.clone()),
                recents: Box::new(r.clone()),
                reviews: Reviews::new(Box::new(r)),
            }),
            turn,
            terminals: Client::new(data.join("terminals"), launcher),
            links: Links::new(Box::new(MacOs), std::env::home_dir().unwrap_or_default()),
            files: Files::new(Box::new(LocalDisk)),
            finder: Finder::default(),
            watching: Mutex::default(),
            browser: Browser::new(Box::new(webkit.clone())),
            webkit,
            page_news: Mutex::new(Some(page_news)),
            savings: Mutex::default(),
            shots: data.join("shots"),
            acting: Acting::default(),
            settings: Settings::new(Box::new(TomlFile(settings_path.clone()))),
            settings_path,
            language: Mutex::default(),
            changing: Mutex::default(),
            typing: Mutex::default(),
            notices: Notices::default(),
            cloning: Cloning::default(),
            typed: Typed::default(),
            events: Events::default(),
            setups: Setups::new(data),
            program,
            control: Control::new(data),
            plugin_folders: [bundled, data.join("plugins")],
            changed: OnceLock::new(),
        }
    }

    /// データを使う番を、次に開くアプリに譲る。この後は、終わるだけにする。
    pub fn give_up_turn(&self) {
        if let Ok(turn) = &self.turn
            && let Err(e) = turn.unlock()
        {
            log::error!("cannot give up the turn: {e}");
        }
    }

    pub fn load_config(&self) -> LoadedConfig {
        match self.settings.get() {
            Ok(config) => LoadedConfig { config, error: None },
            Err(e) => LoadedConfig { config: Config::default(), error: Some(settings_error(e, &self.settings_path)) },
        }
    }

    /// 使える値に直したものを返す。
    pub(crate) fn save_config(&self, config: Config) -> Result<Config, Message> {
        self.settings.save(config).map_err(|e| settings_error(e, &self.settings_path))
    }

    /// 窓の背景にする画像の URL。選んでいなければ None。
    pub fn background(&self) -> Result<Option<String>, Message> {
        let chosen = self.load_config().config.appearance.background_image;
        if chosen.is_empty() { Ok(None) } else { background(&chosen).map(Some) }
    }

    /// 選んだ画像を、窓の背景にする。変えた後の設定と、画像の URL を返す。
    pub fn set_background(&self, path: &str) -> Result<(Config, String), Message> {
        let image = background(path)?;
        let config = self.change_config(json!({ "appearance": { "background_image": path } }))?;
        Ok((config, image))
    }

    /// 設定ファイルを、文字を編集するアプリで開く。まだ無ければ、空のものを作る。
    pub fn open_config(&self) -> Result<(), Message> {
        let failed = |e: std::io::Error| settings_error(StoreError::Failed(e.to_string()), &self.settings_path);
        File::options().append(true).create(true).open(&self.settings_path).map_err(failed)?;
        self.links.open(&["/".into()], &self.settings_path.to_string_lossy(), |_| false).map_err(open_error)
    }

    pub(crate) fn tasks(&self) -> Result<&Tasks, Message> {
        self.saved.as_ref().map(|saved| &saved.tasks).map_err(Clone::clone)
    }

    fn layouts(&self) -> Result<&Layouts, Message> {
        self.saved.as_ref().map(|saved| &saved.layouts).map_err(Clone::clone)
    }

    pub(crate) fn records(&self) -> Result<&dyn Records, Message> {
        self.saved.as_ref().map(|saved| &*saved.records).map_err(Clone::clone)
    }

    /// 保存していない、ファイルの直し。
    pub(crate) fn drafts(&self) -> Result<&dyn Drafts, Message> {
        self.saved.as_ref().map(|saved| &*saved.drafts).map_err(Clone::clone)
    }

    /// 最近開いたファイル。
    pub(crate) fn recents(&self) -> Result<&dyn Recents, Message> {
        self.saved.as_ref().map(|saved| &*saved.recents).map_err(Clone::clone)
    }

    pub(crate) fn reviews(&self) -> Result<&Reviews, Message> {
        self.saved.as_ref().map(|saved| &saved.reviews).map_err(Clone::clone)
    }

    pub fn board(&self) -> Result<Board, Message> {
        self.tasks()?.board().map_err(task_error)
    }

    pub fn add_project(&self, path: &str) -> Result<Project, Message> {
        // リンクを通した別の書き方でも、同じプロジェクトにする。設定はパスで引くので、分かれると片方で効かない
        let real = |path: &str| Path::new(path).canonicalize().ok();
        let projects = self.board()?.projects;
        let same = || {
            let at = real(path)?;
            projects.iter().find(|p| real(&p.path).as_ref() == Some(&at))
        };
        let known = projects.iter().find(|p| p.path == path.trim_end_matches('/')).or_else(same);
        known.map_or_else(|| self.tasks()?.add_project(path).map_err(task_error), |known| Ok(known.clone()))
    }

    pub fn move_project(&self, project: ProjectId, index: usize) -> Result<Board, Message> {
        self.tasks()?.move_project(project, index).map_err(task_error)
    }

    /// 空なら、フォルダの名前に戻す。変えた後の一覧を返す。
    pub fn rename_project(&self, project: ProjectId, name: &str) -> Result<Board, Message> {
        self.tasks()?.rename_project(project, name).map_err(task_error)
    }

    /// `image` は、一覧に出す画像の絶対パス。空なら、自動で探すものに戻す。変えた後の一覧を返す。
    pub fn set_project_icon(&self, project: ProjectId, image: &str) -> Result<Board, Message> {
        self.tasks()?.set_project_icon(project, image).map_err(task_error)
    }

    pub fn project_image(&self, project: ProjectId) -> Result<Option<String>, Message> {
        self.tasks()?.project_image(project).map_err(task_error)
    }

    /// タスクだけの作業フォルダ（worktree）を作れるプロジェクトか。
    pub fn can_have_worktrees(&self, project: ProjectId) -> Result<bool, Message> {
        self.tasks()?.can_have_worktrees(project).map_err(task_error)
    }

    pub fn rename_task(&self, task: TaskId, title: &str) -> Result<String, Message> {
        self.tasks()?.rename_task(task, title).map_err(task_error)
    }

    /// プロジェクトのフォルダそのものを開くためのタスク（`Task::home`）。まだ無ければ作る。準備のコマンドは動かさない。
    pub fn home_task(&self, project: ProjectId) -> Result<Task, Message> {
        self.tasks()?.home(project).map_err(task_error)
    }

    /// 次に起動したときに開くタスクとして覚える。
    pub fn open_task(&self, task: TaskId) -> Result<(), Message> {
        self.tasks()?.open_task(task).map_err(task_error)
    }

    /// 中のターミナルを止められないときは、消さない（消すと、戻れない作業が残る）。
    /// worktree も消す。失うものがあるか、消す前のコマンドがうまくいかなければ、消さずに断る。`keep` なら、worktree は残す。
    pub fn remove_task(&self, task: TaskId, keep: bool, cleanup: &Cleanup) -> Result<(), Message> {
        self.remove_task_by(task, keep, cleanup, &By::default())
    }

    pub(crate) fn remove_task_by(&self, task: TaskId, keep: bool, cleanup: &Cleanup, by: &By) -> Result<(), Message> {
        let tasks = self.tasks()?;
        self.terminals.ready().map_err(host_error)?;
        // まだ作っている途中なら、先にやめさせる。できてしまうと、一覧に無い worktree が残る
        tasks.stop_making(Some(task));
        let with_worktree = !keep && tasks.check_worktree(task).map_err(task_error)?;
        if with_worktree {
            self.clean_up(task, cleanup, by)?;
        }
        self.route_removing(&[task], with_worktree, by);
        let icon = if with_worktree {
            // 動いたままだと、消している途中のフォルダに書き足す
            let running = self.terminals.running().map_err(host_error)?;
            for terminal in running.into_iter().filter(|terminal| terminal.task == task) {
                self.terminals.close(terminal).map_err(host_error)?;
            }
            tasks.remove_worktree(task).map_err(task_error)?
        } else {
            None
        };
        self.route(tasks.remove_task(task).map_err(task_error)?);
        self.tell(Change::Board);
        if let Some(project) = icon {
            self.tell(Change::Icon { project });
        }
        Ok(())
    }

    pub fn remove_project(&self, project: ProjectId) -> Result<(), Message> {
        self.remove_project_by(project, &By::default())
    }

    pub(crate) fn remove_project_by(&self, project: ProjectId, by: &By) -> Result<(), Message> {
        let tasks = self.tasks()?;
        self.terminals.ready().map_err(host_error)?;
        let inside = self.board()?.tasks.into_iter().filter(|task| task.project == project).map(|task| task.id);
        self.route_removing(&inside.collect::<Vec<_>>(), false, by);
        tasks.remove_project(project).map(|events| self.route(events)).map_err(task_error)
    }

    pub fn layout(&self, task: TaskId) -> Result<Layout, Message> {
        self.layouts()?.get(task).map_err(store_error)
    }

    /// 並びを変えて保存し、変えた後のものを返す。
    pub fn arrange(&self, task: TaskId, act: impl FnOnce(&mut Layout)) -> Result<Layout, Message> {
        self.layouts()?.change(task, act).map_err(store_error)
    }

    /// ペインを前に出す。保存できなくても、前に出す。
    pub fn focus_pane(&self, task: TaskId, pane: u32) -> Result<Layout, Message> {
        self.layouts()?.focus(task, pane).map_err(store_error)
    }

    /// 右のサイドパネル。どのタスクでも同じ。
    pub fn panel(&self) -> Result<Panel, Message> {
        self.layouts()?.panel().map_err(store_error)
    }

    pub fn set_panel(&self, panel: &Panel) -> Result<(), Message> {
        self.write_panel(|layouts| layouts.set_panel(panel))
    }

    /// CLI が開閉だけを変える間に、画面から保存した中身を古い値で上書きさせない。
    pub(crate) fn write_panel(&self, write: impl FnOnce(&Layouts) -> Result<(), StoreError>) -> Result<(), Message> {
        let _turn = self.changing.lock().unwrap_or_else(PoisonError::into_inner);
        write(self.layouts()?).map_err(store_error)
    }

    /// シェルを止めてから、並びから消す（逆にすると、途中で落ちたときに、戻れないシェルが残る）。
    pub fn close_pane(&self, task: TaskId, pane: u32) -> Result<Layout, Message> {
        // データの番を取れていなければ、ほかのアプリのシェルなので、止めない
        self.layouts()?;
        for terminal in self.terminals_in(task, &[pane]) {
            self.terminals.close(terminal).map_err(host_error)?;
        }
        let lost = self.unsaved(task, &[pane], vec![]).unwrap_or_default();
        let left = self.remove_pane(TerminalId { task, number: pane })?;
        // 閉じてよいと確かめた後なので、残さない。残すと、次に開いたときに、捨てたはずの直しが出る
        lost.iter().for_each(|path| drop(self.keep_draft(task, path, None)));
        self.browser.close(PageId { task, pane });
        Ok(left)
    }

    /// 個別の終了処理が不要なものだけなら、まとめて閉じる。None なら close_pane で 1 つずつ閉じる。
    pub fn close_panes_together(&self, task: TaskId, panes: &[u32]) -> Result<Option<Layout>, Message> {
        // 差分とプラグインのページだけ。シェルを止めたり、下書きを捨てたり、ブラウザーを閉じたりするのは close_pane。
        let simple = |pane: &Pane| {
            pane.kind == DIFF
                || pane.kind.split_once('.').is_some_and(|(plugin, page)| !plugin.is_empty() && !page.is_empty())
        };
        let left = self.layouts()?.close_together(task, panes, simple).map_err(store_error)?;
        if left.is_some() {
            for &number in panes {
                self.pane_closed(TerminalId { task, number });
            }
        }
        Ok(left)
    }

    /// 並びから消せたら、作ったスクリプトも忘れる。シェルを起動できなかったときも同じ。
    pub(crate) fn remove_pane(&self, tab: TerminalId) -> Result<Layout, Message> {
        let left = self.arrange(tab.task, |layout| layout.close(tab.number))?;
        self.pane_closed(tab);
        Ok(left)
    }

    fn pane_closed(&self, tab: TerminalId) {
        self.events.closed(tab);
        self.tell(Change::Closed { task: tab.task, pane: tab.number });
    }

    /// ペインのうち、ターミナルのもの。並びを読めなければ、全部をターミナルとみなす（動いているものを、見落とさない）。
    fn terminals_in(&self, task: TaskId, panes: &[u32]) -> Vec<TerminalId> {
        let layout = self.layout(task).unwrap_or_default();
        let others: Vec<_> = layout.panes().iter().filter(|pane| pane.kind != TERMINAL).map(|pane| pane.id).collect();
        let terminals = panes.iter().filter(|pane| !others.contains(pane));
        terminals.map(|&number| TerminalId { task, number }).collect()
    }

    /// 動いているターミナルの全部。一覧の順に並べる。
    pub fn running(&self) -> Result<Vec<Running>, Message> {
        let running = self.terminals.running().map_err(host_error)?;
        let mut all = vec![];
        for task in self.board()?.tasks.into_iter().filter(|t| running.iter().any(|r| r.task == t.id)) {
            let here = running.iter().filter(|r| r.task == task.id).map(|r| r.number);
            // 並びを読めなくても、動いていることは見せる
            let panes: Vec<_> = match self.layout(task.id) {
                Ok(layout) => layout.panes().iter().map(|pane| (pane.id, pane.number)).collect(),
                Err(_) => here.clone().map(|id| (id, id)).collect(),
            };
            for (pane, number) in panes.into_iter().filter(|(id, _)| here.clone().any(|here| here == *id)) {
                let terminal = TerminalId { task: task.id, number: pane };
                let Front { busy, command, title, .. } = self.terminals.front(terminal).map_err(host_error)?;
                all.push(Running { task: task.id, pane, number, busy, command, title });
            }
        }
        Ok(all)
    }

    /// ペインのどれかの中で、何かが動いている途中か。
    pub fn panes_busy(&self, task: TaskId, panes: &[u32]) -> Result<bool, Message> {
        for terminal in self.terminals_in(task, panes) {
            if self.terminals.front(terminal).map_err(host_error)?.busy {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// それぞれのペインの中で動いているコマンドと、その状態。`seen` は、利用者が見ているペイン（作業の結果は、見たら消える）。
    pub fn pane_fronts(&self, task: TaskId, panes: &[u32], seen: &[u32]) -> Vec<Front> {
        let ids = |panes: &[u32]| panes.iter().map(|&number| TerminalId { task, number }).collect::<Vec<_>>();
        self.terminals.fronts(&ids(panes), &ids(seen)).unwrap_or_else(|| vec![Front::default(); panes.len()])
    }

    /// 利用者が今見ているペイン。離れたら、空で呼ぶ（離れた後のことは、知らせる）。
    pub fn looking(&self, task: TaskId, panes: &[u32]) {
        self.notices.looked(panes.iter().map(|&number| TerminalId { task, number }).collect());
    }

    /// 中で何かが動いているか、状態を知らせているペインの全部。まだ使えないタスクは、用意の途中なら作業中、止まっていればエラー。
    pub fn active(&self) -> Result<Vec<Active>, Message> {
        let one = |(TerminalId { task, number: pane }, front): (TerminalId, Front)| {
            let Front { busy, command, title, status, message, .. } = front;
            (busy || status.is_some()).then_some(Active { task, pane, command, title, status, message })
        };
        let making = self.board()?.tasks.into_iter().filter_map(|task| {
            let status = if task.making?.step.is_some() { Status::Working } else { Status::Error };
            let front = Front { status: Some(status), ..Front::default() };
            Some((TerminalId { task: task.id, number: 0 }, front))
        });
        let all = self.fronts()?.unwrap_or_default().into_iter();
        Ok(making.chain(all).filter_map(one).collect())
    }

    /// 裏で作っている worktree とクローンを、全部やめさせて片付ける。アプリを終える直前に呼ぶ。
    pub fn stop_making(&self) {
        self.cloning.stop(None);
        if let Ok(tasks) = self.tasks() {
            tasks.stop_making(None);
            tasks.end();
        }
    }

    /// 印と知らせを調べるターミナルと、その中で前面にあるもの。分からなければ None（何も動いていないのとは違う）。
    pub(crate) fn fronts(&self) -> Result<Option<Vec<(TerminalId, Front)>>, Message> {
        let board = self.board()?;
        // もう 1 本つなぐ費用がある。小さな一覧では直接聞き、100 件ほどまでは開いた数が少ないときだけ絞る。
        let tasks = board.tasks.len();
        let narrow = |opened| tasks > 128 || (tasks > 16 && opened < tasks / 2);
        Ok(self.terminals.watch_fronts(narrow, |running| self.panes_to_watch(board, running)))
    }

    /// 一覧とタブの順で、まだ並びにあるターミナルだけ。動いているものが分かれば、そのタスクの並びだけを読む。
    pub(crate) fn panes_to_watch(&self, board: Board, running: &[TerminalId]) -> Vec<TerminalId> {
        let mut by_task = BTreeMap::<_, BTreeSet<_>>::new();
        if !running.is_empty() {
            // 一覧を調べた後に始まったセットアップも、結果を待っていれば直接聞く。
            for id in running.iter().copied().chain(self.setups.watching()) {
                by_task.entry(id.task).or_default().insert(id.number);
            }
        }
        let mut ids = vec![];
        for task in board.tasks {
            let here = by_task.get(&task.id);
            if !running.is_empty() && here.is_none() {
                continue;
            }
            // 読めないものがあっても、ほかのタスクの印と知らせは止めない。読めないことは、開いたときに知らせる
            let Ok(layout) = self.layout(task.id) else { continue };
            for pane in layout.panes() {
                if pane.kind == TERMINAL && here.is_none_or(|numbers| numbers.contains(&pane.id)) {
                    ids.push(TerminalId { task: task.id, number: pane.id });
                }
            }
        }
        ids
    }

    /// 全部のタスクのペインと、そのタスクで使っているものか。
    fn all_panes(&self) -> Result<Vec<(TaskId, bool, Pane)>, Message> {
        let mut all = vec![];
        for task in self.board()?.tasks {
            let Ok(layout) = self.layout(task.id) else { continue };
            let used = commands::focused(&layout);
            all.extend(layout.panes().into_iter().map(|pane| (task.id, Some(pane.id) == used, pane.clone())));
        }
        Ok(all)
    }

    /// 全部のタスクの、開いているタブ。中のことが分からなければ、何も動いていないものとして返す。
    pub fn tabs(&self) -> Result<Vec<Opened>, Message> {
        let panes = self.all_panes()?;
        let ids: Vec<_> = panes.iter().map(|(task, _, pane)| TerminalId { task: *task, number: pane.id }).collect();
        let fronts = self.terminals.fronts(&ids, &[]).unwrap_or_else(|| vec![Front::default(); ids.len()]);
        let one = |((task, used, pane), front)| Opened { task, pane, used, front };
        Ok(panes.into_iter().zip(fronts).map(one).collect())
    }

    /// ターミナルの出力に書かれたもののうち、本当にあるファイルかフォルダ。
    pub fn find_files(&self, terminal: TerminalId, texts: &[String]) -> Result<Vec<bool>, Message> {
        let folders = self.folders_of(terminal)?;
        Ok(texts.iter().map(|text| self.links.find(&folders, text).is_some()).collect())
    }

    /// 出力にあるリンク（URL かファイルのパス）を開く。`at` は、パスに付いていた行と桁。
    pub fn open_link(&self, terminal: TerminalId, link: &str, at: &[u32]) -> Result<(), Message> {
        let task = terminal.task;
        let chosen = |path: &Path| self.open_with_plugin(task, path, at) || self.open_chosen(task, path, at);
        self.links.open(&self.folders_of(terminal)?, link, chosen).map_err(open_error)
    }

    /// 出力の相対パスを見る所。分からないことがあっても（前の版のホストなど）、タスクのフォルダからは見る。
    // shortcut: 前の出力の後で cd していると、見つからないか、別のものが見つかる。困ったら、出力ごとに覚える
    fn folders_of(&self, terminal: TerminalId) -> Result<Vec<PathBuf>, Message> {
        let task = self.tasks()?.folder(terminal.task).map_err(task_error)?;
        let now = self.terminals.front::<()>(terminal).ok().and_then(|front| adapter_pty::folder(front.foreground?));
        Ok(folders(task.into(), now.map(PathBuf::from)))
    }

    /// 中のプログラム（無ければシェル）が動き始めた時刻（1970 年からの秒）。分からなければ None。
    pub fn pane_started(&self, terminal: TerminalId) -> Option<i64> {
        adapter_pty::started(self.terminals.front::<()>(terminal).ok()?.foreground?)
    }

    /// 中のプログラム（無ければシェル）が今いるフォルダの名前。ホームは `~`。分からなければ None。
    /// つながらないネットワークのフォルダにいると、返事が無い
    pub fn pane_folder(&self, terminal: TerminalId) -> Option<String> {
        let folder = PathBuf::from(adapter_pty::folder(self.terminals.front::<()>(terminal).ok()?.foreground?)?);
        let name = if std::env::home_dir().is_some_and(|home| home == folder) {
            "~".into()
        } else {
            folder.file_name()?.to_string_lossy()
        };
        Some(name.into())
    }

    pub fn open_terminal(
        &self,
        terminal: TerminalId,
        size: Size,
        restart: bool,
        listener: Listener,
    ) -> Result<ListenerId, Message> {
        // データの番を取れていなければ（ほかのアプリが使っている）、その理由を返す
        if self.turn.is_err() {
            self.tasks()?;
        }
        self.terminals.open(terminal, || self.start(terminal), size, restart, listener).map_err(host_error)
    }

    pub(crate) fn has_terminal_pane(&self, terminal: TerminalId) -> Result<bool, Message> {
        let here = |pane: &&layout::Pane| pane.id == terminal.number && pane.kind == TERMINAL;
        Ok(self.layout(terminal.task)?.panes().iter().any(here))
    }

    fn start(&self, terminal: TerminalId) -> Result<Start, Message> {
        let folder = self.tasks()?.folder(terminal.task).map_err(task_error)?;
        // 使おうとしている間に閉じられたタブのシェルは、どこからも見えないまま残る
        if !self.has_terminal_pane(terminal)? {
            return Err(phrases::error_tab_unknown(Arg::Text(commands::name(terminal))));
        }
        let config = self.load_config().config;
        // アプリのもの（PATH や TASK_ID など）は、プラグインでは変えられない
        let mut env = self.plugin_env(&config);
        env.extend(self.control.terminal_env(terminal));
        let shell = config.terminal.shell;
        // 渡すと、portable-pty は黙ってログインシェルを起動する
        if !shell.is_empty() && !(Path::new(&shell).is_absolute() && Path::new(&shell).is_file()) {
            return Err(phrases::error_shell_missing(Arg::Text(shell)));
        }
        self.setups.start(terminal, Start { folder, shell, env }, &self.events)
    }

    /// 画面に出さずに付く。シェルが無ければ起動する。使い終えたら `detach` する。
    pub(crate) fn join_behind(&self, terminal: TerminalId, listener: Listener) -> Result<(ListenerId, Size), Message> {
        self.terminals.join(terminal, || self.start(terminal), listener).map_err(host_error)
    }

    /// 打ち込むときだけ、直前までの出力を省いてもらう。
    pub(crate) fn join_input(&self, terminal: TerminalId) -> Result<Input, Message> {
        let ended = Arc::new(Mutex::new(false));
        let end = ended.clone();
        let listener = move |output: Output| {
            if matches!(output, Output::Exit | Output::Lost) {
                *end.lock().unwrap_or_else(PoisonError::into_inner) = true;
            }
        };
        let joined = self.terminals.join_input(terminal, || self.start(terminal), Box::new(listener));
        let (listener, has_output) = joined.map_err(host_error)?;
        let ended = *ended.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(Input { listener, has_output, ended })
    }

    /// 今の表示を読むか、貼り付けを受け取れるか確かめるために、直前までの出力も受け取る。
    pub(crate) fn join_terminal(&self, terminal: TerminalId) -> Result<Joined, Message> {
        let heard = Arc::new(Mutex::new(vec![]));
        let hear = heard.clone();
        let listener = move |output: Output| {
            if let Output::Redraw { seen, unseen } = output {
                *hear.lock().unwrap_or_else(PoisonError::into_inner) = [seen, unseen].concat();
            }
        };
        let (listener, size) = self.join_behind(terminal, Box::new(listener))?;
        // 直前までの出力は、開けたという返事より先に届いている
        let output = std::mem::take(&mut *heard.lock().unwrap_or_else(PoisonError::into_inner));
        Ok(Joined { listener, size, output })
    }

    /// 直前までの出力を読む。シェルが無ければ起動する。
    pub(crate) fn glance_terminal(&self, terminal: TerminalId) -> Result<Joined, Message> {
        let joined = self.join_terminal(terminal)?;
        self.terminals.detach(joined.listener, 0);
        Ok(joined)
    }

    pub fn detach_terminal(&self, listener: ListenerId, drawn: usize) {
        self.terminals.detach(listener, drawn);
    }

    pub fn detach_all_terminals(&self) {
        self.terminals.detach_all();
    }

    pub fn terminal_drawn(&self, listener: ListenerId, bytes: usize) {
        self.terminals.drawn(listener, bytes);
    }

    pub fn write_terminal(&self, listener: ListenerId, data: &[u8], reply: bool) {
        // 全画面のプログラムでは、ホイールで読んだだけでも、矢印のキーが送られる
        if let Some(terminal) = self.terminals.shown(listener).filter(|_| !reply && data.contains(&b'\r')) {
            self.typed.add(terminal.task);
        }
        self.terminals.write(listener, data, reply);
    }

    /// 前の版の端末ホストを、中で何も動いていなければ、今の版に入れ替える。
    pub fn renew_terminals(&self) {
        if self.turn.is_ok()
            && let Err(e) = self.terminals.renew()
        {
            log::error!("could not renew the terminal host: {e}");
        }
    }

    /// もう一覧に無いタスクのターミナルを止める。削除の途中でアプリが落ちると、戻れないまま裏に残る。
    /// 後で再試行するときだけ false を返す。
    pub fn close_orphans(&self) -> bool {
        if self.saved.is_err() {
            return true;
        }
        // 先にターミナルを見る。一覧を先に見ると、その後に作られたタスクを止めてしまう
        let Ok(left) = self.terminals.left_running() else { return false };
        if left.is_empty() {
            return true;
        }
        let Ok(board) = self.board() else { return false };
        let left = left.into_iter().map(|terminal| terminal.task);
        let orphans: Vec<_> = left.filter(|left| board.tasks.iter().all(|t| t.id != *left)).collect();
        self.terminals.close_tasks(&orphans);
        true
    }

    /// 返したものを手放すまで、新しいターミナルを開かせない。
    pub fn pause_terminals(&self) -> Result<impl Sized + '_, Message> {
        self.terminals.pause().map_err(stop_error)
    }

    /// 裏で動いているターミナル。無ければ None。
    pub fn find_terminals(&self) -> Result<Option<Found>, Message> {
        match &self.turn {
            Ok(_) => self.terminals.find().map_err(stop_error),
            Err(StoreError::InUse) => Ok(None),
            Err(e) => Err(store_error(e.clone())),
        }
    }

    /// 見つけたターミナルを全部、中の作業ごと止める。
    pub fn stop_terminals(&self, found: Found) -> Result<(), Message> {
        // 画面に終わりを知らせない。知らせると、シェルが自分で終わったとみなして、タブを全部閉じてしまう
        self.terminals.detach_all();
        found.stop().map_err(stop_error)
    }

    /// 前の版で開いたターミナルを全部、中の作業ごと止める。
    pub fn replace_terminals(&self) -> Result<(), Message> {
        self.terminals.replace().map_err(stop_error)
    }

    pub fn resize_terminal(&self, listener: ListenerId, size: Size) {
        self.terminals.resize(listener, size);
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    #[test]
    fn terminals_can_be_managed_even_when_the_store_cannot_be_opened() {
        let data = tempfile::tempdir().unwrap();
        std::fs::create_dir(data.path().join("state.db")).unwrap();
        let core = Core::open(data.path(), "/no/such/program".into(), "".into());
        assert!(core.board().is_err());
        assert!(core.turn.is_ok() && core.find_terminals().unwrap().is_none());
        // 一覧を開けないアプリが残っている間に、別のアプリが端末ホストを使い始めない
        let next = || Core::open(data.path(), "/no/such/program".into(), "".into()).turn.err();
        assert_eq!(next(), Some(StoreError::InUse));
        core.give_up_turn();
        assert_eq!(next(), None, "更新して開き直すときは、終わる前に譲る");
    }

    #[test]
    fn a_folder_reached_through_a_link_is_the_same_project() {
        let data = tempfile::tempdir().unwrap();
        let core = Core::open(data.path(), "/no/such/program".into(), "".into());
        let [real, link, other] = ["web", "link", "other"].map(|name| data.path().join(name));
        std::fs::create_dir(&real).unwrap();
        std::fs::create_dir(&other).unwrap();
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let add = |path: &Path| core.add_project(path.to_str().unwrap()).unwrap().id;
        assert_eq!(add(&link), add(&real));
        assert_ne!(add(&link), add(&other));
        assert_eq!(core.board().unwrap().projects.len(), 2);
    }

    #[test]
    fn a_relative_path_is_looked_up_first_in_the_working_tree_the_program_is_in() {
        let data = tempfile::tempdir().unwrap();
        let root = data.path().canonicalize().unwrap();
        let [real, link, other] = ["web", "link", "other"].map(|name| root.join(name));
        std::fs::create_dir_all(real.join("src")).unwrap();
        std::fs::create_dir_all(real.join(".trees/fix/src")).unwrap();
        std::fs::write(real.join(".trees/fix/.git"), "gitdir: x").unwrap();
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let at = |now: &Path| folders(link.clone(), Some(now.into()));
        assert_eq!(at(&real.join("src")), [link.clone(), link.join("src")]);
        assert_eq!(at(&other), [other.clone(), link.clone()]);
        // 中と、隣にある worktree。git が出すパスのために、その一番上も見る
        let fix = Path::new(".trees/fix");
        assert_eq!(at(&real.join(fix)), [link.join(fix), link.clone()]);
        assert_eq!(at(&real.join(fix).join("src")), [link.join(fix).join("src"), link.join(fix), link.clone()]);
        std::fs::create_dir_all(other.join("src")).unwrap();
        std::fs::write(other.join(".git"), "gitdir: x").unwrap();
        assert_eq!(at(&other), [other.clone(), link.clone()]);
        assert_eq!(at(&other.join("src")), [other.join("src"), other.clone(), link.clone()]);
        assert_eq!([at(&real), folders(link.clone(), None)], [[link.clone()], [link]]);
    }

    #[test]
    fn terminals_are_left_alone_when_it_is_unknown_whether_another_app_uses_them() {
        let data = tempfile::tempdir().unwrap();
        // 番を取るファイルを作れない
        std::fs::create_dir(data.path().join("state.lock")).unwrap();
        let core = Core::open(data.path(), "/no/such/program".into(), "".into());
        assert_eq!(core.find_terminals().err().unwrap().key, "error-store-failed");
    }

    #[test]
    fn a_shell_is_not_started_for_a_closed_tab() {
        let data = tempfile::tempdir().unwrap();
        let core = Core::open(data.path(), "/no/such/program".into(), "".into());
        let project = core.add_project(data.path().to_str().unwrap()).unwrap();
        let task = core.add_task(project.id, "a", None).unwrap().task.id;
        let start = |number| core.start(TerminalId { task, number }).map(|_| ()).map_err(|e| e.key);
        let pane = core.layout(task).unwrap().panes()[0].id;
        assert_eq!((start(pane), start(pane + 1)), (Ok(()), Err("error-tab-unknown".into())));
    }

    #[test]
    fn closing_together_checks_the_current_layout_without_contacting_the_host() {
        let data = tempfile::tempdir().unwrap();
        let open = || Core::open(data.path(), "/no/such/program".into(), "".into());
        let core = open();
        let project = core.add_project(data.path().to_str().unwrap()).unwrap();
        let [task, other] = ["a", "b"].map(|title| core.add_task(project.id, title, None).unwrap().task.id);
        let setup = |l: &mut Layout| {
            l.add("example.page");
            l.add("diff");
        };
        let untouched = core.arrange(other, setup).unwrap();
        core.arrange(task, setup).unwrap();
        assert!(!core.panes_busy(task, &[3, 5]).unwrap());
        let mut expected = core
            .arrange(task, |l| {
                l.split(3, layout::Side::Left, TERMINAL);
                l.move_group(l.groups[2].id, 0);
                l.add("example.page");
                l.set_data(9, json!("draft"));
            })
            .unwrap();
        std::fs::create_dir(data.path().join("terminals")).unwrap();
        std::fs::write(data.path().join("terminals/socket"), "").unwrap();
        let (send, told) = channel();
        let _ = core.changed.set(Box::new(move |change| send.send(change).unwrap()));
        let tab = |number| TerminalId { task, number };
        let by = By::take(&mut json!({ "by": "a/tab-done" }));
        for id in [3, 5, 9] {
            core.events.made(tab(id), &by);
        }
        assert_eq!(core.close_panes_together(task, &[3, 7, 5]).unwrap(), None);
        assert_eq!(core.events.maker(tab(3)), by);
        assert_eq!(core.events.maker(tab(5)), by);
        assert!(told.try_recv().is_err());
        assert_eq!(core.close_pane(task, 7).unwrap_err().key, "error-terminal-lost");
        assert_eq!(core.layout(task).unwrap(), expected);
        expected.close(3);
        expected.close(5);
        assert_eq!(core.close_panes_together(task, &[3, 5]).unwrap().as_ref(), Some(&expected));
        assert_eq!(core.close_panes_together(task, &[3, 9]).unwrap(), None);
        for pane in [3, 5] {
            assert!(core.events.maker(tab(pane)).is_empty());
            assert_eq!(told.try_recv().unwrap(), Change::Closed { task, pane });
        }
        assert!(told.try_recv().is_err());
        assert_eq!(core.events.maker(tab(9)), by);
        drop(core);
        // 並んで動く試験が起動したばかりのプログラムは、exec するまで、番のファイルも開いたまま持つ
        let start = Instant::now();
        let mut reopened = open();
        while reopened.saved.is_err() && start.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(10));
            reopened = open();
        }
        assert_eq!(reopened.layout(task).unwrap(), expected);
        assert_eq!(reopened.layout(other).unwrap(), untouched);

        for kind in [crate::panes::FILE, crate::panes::BROWSER, "unknown", "."] {
            let before = reopened.arrange(task, |l| l.add(kind)).unwrap();
            let pane = before.panes().into_iter().find(|p| p.kind == kind).unwrap().id;
            assert_eq!(reopened.close_panes_together(task, &[9, pane]).unwrap(), None);
            assert_eq!(reopened.layout(task).unwrap(), before);
        }
    }

    #[test]
    fn a_task_that_cannot_be_read_does_not_hide_the_others() {
        let data = tempfile::tempdir().unwrap();
        let core = Core::open(data.path(), "/no/such/program".into(), "".into());
        let project = core.add_project(data.path().to_str().unwrap()).unwrap();
        let [broken, fine] = ["a", "b"].map(|title| core.add_task(project.id, title, None).unwrap().task.id);
        for task in [broken, fine] {
            core.arrange(task, |l| l.add(TERMINAL)).unwrap();
        }
        let cut = format!("UPDATE layouts SET data = '{{' WHERE task = {}", broken.0);
        let edited = std::process::Command::new("/usr/bin/sqlite3").arg(data.path().join("state.db")).arg(cut).status();
        assert!(edited.unwrap().success());
        assert!(core.layout(broken).is_err());
        let [a, b] = [broken, fine].map(|task| TerminalId { task, number: 1 });
        assert_eq!(core.panes_to_watch(core.board().unwrap(), &[a, b]), [b]);
        let tabs = core.tabs().unwrap();
        assert!(!tabs.is_empty() && tabs.iter().all(|tab| tab.task == fine));
    }

    #[test]
    fn only_shells_still_in_the_board_and_layout_are_watched_in_tab_order() {
        use layout::LayoutRepository;

        let data = tempfile::tempdir().unwrap();
        let core = Core::open(data.path(), "/no/such/program".into(), "".into());
        let project = core.add_project(data.path().to_str().unwrap()).unwrap();
        let [first, idle, last] = ["a", "b", "c"].map(|title| core.add_task(project.id, title, None).unwrap().task.id);
        let layout = core
            .arrange(first, |l| {
                l.add("example.page");
                l.add(TERMINAL);
                l.add(TERMINAL);
                l.move_group(l.groups[3].id, 0);
            })
            .unwrap();
        let ids = layout.panes().into_iter().map(|p| TerminalId { task: first, number: p.id }).collect::<Vec<_>>();
        let [moved, original, page, closed] = ids[..] else { panic!() };
        core.arrange(first, |l| l.close(closed.number)).unwrap();
        let [other, orphan] = [last, TaskId(99)].map(|task| TerminalId { task, number: 1 });
        let watch = |running: &[TerminalId]| core.panes_to_watch(core.board().unwrap(), running);
        assert_eq!(core.fronts().unwrap(), None);
        assert_eq!(watch(&[other, closed, page, original, orphan, moved]), [moved, original, other]);
        assert_eq!(watch(&[original]), [original]);
        assert!(watch(&[orphan, closed]).is_empty());
        // 並びは初めて読むと保存される。シェルの無いタスクには触らない
        let db = Database::open(&data.path().join("state.db")).unwrap();
        assert_eq!(LayoutRepository::load(&db, idle).unwrap(), None);
        // 動いているものを調べられないときも、ターミナルだけを聞く。タブの一覧には全部出す
        assert_eq!(watch(&[]), [moved, original, TerminalId { task: idle, number: 1 }, other]);
        assert_eq!(core.tabs().unwrap().len(), 5);
    }

    #[test]
    fn no_board_is_needed_when_no_shells_were_left_running() {
        let data = tempfile::tempdir().unwrap();
        let core = Core::open(data.path(), "/no/such/program".into(), "".into());
        assert!(core.board().is_ok());
        // 開いた後で一覧を読めなくする。照合する相手がいなければ、やり直す必要はない
        let edited = std::process::Command::new("/usr/bin/sqlite3")
            .arg(data.path().join("state.db"))
            .arg("PRAGMA user_version = 2147483647")
            .status();
        assert!(edited.unwrap().success());
        assert_eq!(core.board().unwrap_err().key, "error-store-newer");
        assert!(core.close_orphans());
    }

    #[test]
    fn a_second_app_leaves_the_terminals_of_the_first_alone() {
        let data = tempfile::tempdir().unwrap();
        let first = Core::open(data.path(), "/no/such/program".into(), "".into());
        let second = Core::open(data.path(), "/no/such/program".into(), "".into());
        assert!(first.turn.is_ok() && second.turn.is_err());
        // ホストのふり。つながれたら分かる
        std::fs::create_dir(data.path().join("terminals")).unwrap();
        std::fs::write(data.path().join("terminals/socket"), "").unwrap();
        assert!(first.find_terminals().is_err());
        assert!(second.find_terminals().unwrap().is_none());
        assert!(second.close_orphans());
        let size = Size { cols: 80, rows: 24 };
        let refused = second.open_terminal(TerminalId { task: TaskId(1), number: 1 }, size, false, Box::new(|_| {}));
        assert_eq!(refused.unwrap_err().key, "error-store-in-use");
        assert_eq!(second.remove_task(TaskId(1), false, &Cleanup::Run).unwrap_err().key, "error-store-in-use");
        assert!(!first.close_orphans(), "確かめられなければ、後でやり直す");
    }
}
