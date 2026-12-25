use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fs::File,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, OnceLock, PoisonError,
        mpsc::{Receiver, channel},
    },
};

use adapter_agent_process::Programs;
use adapter_config_fs::TomlFile;
use adapter_files::{Finder, Lines, LocalDisk, Watch};
use adapter_git::GitCheckpoints;
use adapter_git_worktree::GitWorktrees;
use adapter_image::FolderImages;
use adapter_macos::{Keychain, MacOs};
use adapter_pty::INHERITED;
use adapter_secret_files::SecretFiles;
use adapter_sqlite::{Database, take_turn};
use adapter_terminal_host::{Client, Found, Launcher};
use adapter_webkit::WebKit;
use browser::{Browser, News, PageId, Records, Saving};
use changes::Reviews;
use chat::Chats;
use config::{Config, Language, Settings};
use files::{Drafts, Files, Recents};
use kernel::{Arg, Message, StoreError, TaskId};
use layout::{Layout, Layouts, Pane, Panel};
use open::Links;
use serde::Serialize;
use serde_json::json;
use task::{Board, Project, ProjectId, Tasks};
use terminal::{Front, Listener, ListenerId, Output, Size, Start, Status, TerminalId};

use crate::{
    Change, TERMINAL_HOST,
    changes::Acting,
    chats::chat_in,
    commands,
    control::{Control, command_name},
    environment::Fetched,
    errors::{host_error, open_error, open_store_error, settings_error, stop_error, store_error, task_error},
    events::{By, Events},
    notices::Notices,
    panes::TERMINAL,
    phrases, programs,
    projects::Cloning,
    tidy::{Watched, enters},
    unsent::Unsent,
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
    /// 中の全部のプロセスが使っているメモリ（バイト）
    pub memory: u64,
    /// 今までに使った CPU の時間（ミリ秒）
    pub cpu: u64,
}

/// 中で何かが動いているか、状態を知らせているペイン。
#[derive(Debug, Serialize)]
pub struct Active {
    pub task: TaskId,
    pub pane: u32,
    pub command: Option<String>,
    /// 会話なら、相手のプラグイン
    pub agent: Option<String>,
    pub title: Option<String>,
    pub status: Option<Status>,
    pub message: Option<String>,
    /// その状態になった時刻（UNIX 秒）。アプリを開く前からなら None
    pub since: Option<i64>,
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
    /// 標準の値
    pub usual: Config,
    pub error: Option<Message>,
}

/// 保存先を開けたときに使えるもの。
struct Saved {
    tasks: Tasks,
    layouts: Layouts,
    drafts: Box<dyn Drafts>,
    recents: Box<dyn Recents>,
    chats: Chats,
    records: Box<dyn Records>,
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
    /// 画面で見せるために作り直した文書の置き場所と、今ある番号
    pub(crate) previews: PathBuf,
    pub(crate) converted: Mutex<Vec<u32>>,
    /// 外の読み込みを許した、HTML のページ
    pub(crate) online: Mutex<BTreeSet<(TaskId, String)>>,
    /// 開けた ZIP の、パスワード
    pub(crate) passwords: Mutex<HashMap<PathBuf, String>>,
    /// 見せている大きいファイルの、行の場所
    pub(crate) long: Mutex<Vec<Arc<Lines>>>,
    /// 画面に出しているタスクの、作業フォルダの見張りと、頼んだものの番号
    pub(crate) watching: Mutex<Option<(u64, Watch)>>,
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
    /// 設定を読んで、変えて、書き終えるまで持つ
    pub(crate) changing: Mutex<()>,
    /// 文字と、続く Enter を打ち終えるまで持つ（同時に頼まれた、ほかの文字が間に入らないように）
    // shortcut: 全部のタブで 1 つなので、別々のタブへ同時に送ると 100ms ずつ並ぶ。遅くて困ったら、タブごとに持つ
    /// 値は、最後に打ち込んだ文字と、その前の、出力の位置（`Front::output`）
    pub(crate) typing: Mutex<BTreeMap<TerminalId, (usize, String)>>,
    /// 外から頼まれた、画面で選ぶプロジェクト。画面がまだ読み込まれていないことがあるので、取りに来るまで持つ
    pub(crate) wanted: Mutex<Option<ProjectId>>,
    pub(crate) notices: Notices,
    pub(crate) cloning: Cloning,
    pub(crate) watched: Watched,
    pub(crate) fetched: Fetched,
    pub(crate) unsent: Unsent,
    pub(crate) events: Events,
    /// 利用者がエージェントに渡す、秘密の値
    pub(crate) secrets: SecretFiles,
    /// このアプリの実行ファイル
    pub(crate) program: PathBuf,
    pub(crate) control: Control,
    /// プラグインの置き場所（付属のものと、利用者のもの）
    pub(crate) plugin_folders: [PathBuf; 2],
    pub(crate) programs: programs::Programs,
    /// プラグインの鍵やパスワードの置き場所
    pub(crate) keychain: Keychain,
    /// 外からの頼みで変わったものを、画面に知らせるもの
    pub(crate) changed: OnceLock<Box<dyn Fn(Change) + Send + Sync>>,
}

/// 画面に出さずに付いたターミナル。
pub(crate) struct Joined {
    pub listener: ListenerId,
    pub size: Size,
    /// 直前までの出力
    pub output: Vec<u8>,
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
        let keychain = Keychain::new(&app);
        let (pages, page_news) = channel();
        let webkit = WebKit::new(pages);
        // データの置き場所の外。バックアップにも、検索にも入らない
        let secrets = std::env::temp_dir().join(format!("{app}.secrets"));
        let launcher = Launcher { program: host, argument: TERMINAL_HOST, environment: INHERITED, app };
        Self {
            saved: repository.map_err(|e| open_store_error(e, &database)).map(|r| Saved {
                tasks: Tasks::new(Box::new(r.clone()), Box::new(FolderImages), Box::<GitWorktrees>::default()),
                layouts: Layouts::new(Box::new(r.clone()), TERMINAL),
                records: Box::new(r.clone()),
                drafts: Box::new(r.clone()),
                recents: Box::new(r.clone()),
                chats: Chats::new(
                    Arc::new(r.clone()),
                    Box::new(Programs),
                    Some(Arc::new(GitCheckpoints::new(data))),
                    &command_name(),
                    env!("CARGO_PKG_VERSION"),
                ),
                reviews: Reviews::new(Box::new(r)),
            }),
            turn,
            terminals: Client::new(data.join("terminals"), launcher),
            links: Links::new(Box::new(MacOs), std::env::home_dir().unwrap_or_default()),
            files: Files::new(Box::new(LocalDisk)),
            finder: Finder::default(),
            previews: data.join("previews"),
            converted: Mutex::default(),
            online: Mutex::default(),
            passwords: Mutex::default(),
            long: Mutex::default(),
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
            wanted: Mutex::default(),
            notices: Notices::default(),
            cloning: Cloning::default(),
            watched: Watched::default(),
            fetched: Fetched::default(),
            unsent: Unsent::default(),
            events: Events::default(),
            secrets: SecretFiles::new(secrets),
            program,
            control: Control::new(data),
            plugin_folders: [bundled, data.join("plugins")],
            programs: programs::Programs::new(&std::env::var("PATH").unwrap_or_default()),
            keychain,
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
        let usual = Config::default();
        match self.settings.get() {
            Ok(config) => LoadedConfig { config, usual, error: None },
            Err(e) => {
                LoadedConfig { config: usual.clone(), usual, error: Some(settings_error(e, &self.settings_path)) }
            }
        }
    }

    /// 使える値に直したものを返す。
    pub(crate) fn save_config(&self, config: Config) -> Result<Config, Message> {
        let saved = self.settings.save(config).map_err(|e| settings_error(e, &self.settings_path))?;
        self.terminals.save_screens(saved.terminal.restore_screen);
        Ok(saved)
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

    pub(crate) fn chats(&self) -> Result<&Chats, Message> {
        self.saved.as_ref().map(|saved| &saved.chats).map_err(Clone::clone)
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

    /// 外から頼まれた、画面で選ぶプロジェクト。1 度だけ返す。
    pub fn take_wanted(&self) -> Option<ProjectId> {
        self.wanted.lock().unwrap_or_else(PoisonError::into_inner).take()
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
        Ok(!self.is_scratch(project)? && self.tasks()?.can_have_worktrees(project).map_err(task_error)?)
    }

    /// 空なら、中のプログラムが付けた題に合わせる。変えた後の一覧を返す。
    pub fn rename_task(&self, task: TaskId, title: &str) -> Result<Board, Message> {
        let tasks = self.tasks()?;
        if title.trim().is_empty() {
            self.name_by_itself(task)?;
        } else {
            // 先に外す。後にすると、その間に `tidy` が、中の題で上書きすることがある
            tasks.tidy(|one| one.auto &= one.id != task).map_err(task_error)?;
            tasks.rename_task(task, title).map_err(task_error)?;
        }
        tasks.board().map_err(task_error)
    }

    pub fn group_project(&self, project: ProjectId, group: &str) -> Result<Board, Message> {
        self.tasks()?.group_project(project, group).map_err(task_error)
    }

    pub fn task_branches(&self) -> Result<Vec<(TaskId, String)>, Message> {
        self.tasks()?.task_branches().map_err(task_error)
    }

    /// 次に起動したときに開くタスクとして覚える。
    pub fn open_task(&self, task: TaskId) -> Result<(), Message> {
        self.tasks()?.open_task(task).map_err(task_error)
    }

    /// 中のターミナルを止められないときは、消さない（消すと、戻れない作業が残る）。
    /// worktree も消す。失うものがあれば、何もせずに断る。`keep` なら、worktree は残す。
    pub fn remove_task(&self, task: TaskId, keep: bool) -> Result<(), Message> {
        self.remove_task_by(task, keep, false, &By::default())
    }

    /// 失うものを、後で取り出せる所（git の stash か、新しいブランチ）に移してから、worktree と一緒に消す。
    pub fn remove_task_saving(&self, task: TaskId) -> Result<(), Message> {
        self.remove_task_by(task, false, true, &By::default())
    }

    pub(crate) fn remove_task_by(&self, task: TaskId, keep: bool, save: bool, by: &By) -> Result<(), Message> {
        let tasks = self.tasks()?;
        self.terminals.ready().map_err(host_error)?;
        // まだ作っている途中なら、先にやめさせる。できてしまうと、一覧に無い worktree が残る
        tasks.stop_making(Some(task));
        let with_worktree = !keep && tasks.check_worktree(task, save).map_err(task_error)?;
        let records = self.chat_records(task);
        self.route_removing(&[task], with_worktree, by);
        if with_worktree {
            // 動いたままだと、消している途中のフォルダに書き足す
            let running = self.terminals.running().map_err(host_error)?;
            for terminal in running.into_iter().filter(|terminal| terminal.task == task) {
                self.terminals.close(terminal).map_err(host_error)?;
            }
            self.chats()?.close_task(task).map_err(store_error)?;
            if save {
                tasks.save_worktree(task).map_err(task_error)?;
            }
            tasks.remove_worktree(task).map_err(task_error)?;
        }
        tasks.remove_task(task).map(|events| self.route(events)).map_err(task_error)?;
        // 消し終えてから片付ける。途中で断られたら、まだ戻せるように
        records.into_iter().for_each(|(chats, folder)| self.forget_chat_records(&chats, &folder));
        Ok(())
    }

    pub fn remove_project(&self, project: ProjectId) -> Result<(), Message> {
        self.remove_project_by(project, &By::default())
    }

    pub(crate) fn remove_project_by(&self, project: ProjectId, by: &By) -> Result<(), Message> {
        let tasks = self.tasks()?;
        self.terminals.ready().map_err(host_error)?;
        let inside = self.board()?.tasks.into_iter().filter(|task| task.project == project).map(|task| task.id);
        let inside = inside.collect::<Vec<_>>();
        self.route_removing(&inside, false, by);
        let records: Vec<_> = inside.iter().filter_map(|task| self.chat_records(*task)).collect();
        tasks.remove_project(project).map(|events| self.route(events)).map_err(task_error)?;
        records.into_iter().for_each(|(chats, folder)| self.forget_chat_records(&chats, &folder));
        Ok(())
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
        self.layouts()?.set_panel(panel).map_err(store_error)
    }

    /// シェルを止めてから、並びから消す（逆にすると、途中で落ちたときに、戻れないシェルが残る）。
    /// 会話のエージェントは、アプリと一緒に終わるので、消してから止める。会話は残る。
    pub fn close_pane(&self, task: TaskId, pane: u32) -> Result<Layout, Message> {
        // データの番を取れていなければ、ほかのアプリのシェルなので、止めない
        self.layouts()?;
        for terminal in self.terminals_in(task, &[pane]) {
            self.terminals.close(terminal).map_err(host_error)?;
        }
        let lost = self.unsaved(task, &[pane], vec![]).unwrap_or_default();
        let chat = self.layout(task)?.panes().into_iter().find(|one| one.id == pane).and_then(chat_in);
        let left = self.arrange(task, |l| l.close(pane))?;
        // 閉じてよいと確かめた後なので、残さない。残すと、次に開いたときに、捨てたはずの直しが出る
        lost.iter().for_each(|path| drop(self.keep_draft(task, path, None)));
        if let Some(chat) = chat {
            self.release_chat(task, chat, &left);
        }
        self.browser.close(PageId { task, pane });
        Ok(left)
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
                let Front { busy, command, title, foreground, .. } =
                    self.terminals.front(terminal).map_err(host_error)?;
                let used = foreground.map(adapter_pty::usage).unwrap_or_default();
                let cpu = used.cpu.as_millis() as u64;
                all.push(Running { task: task.id, pane, number, busy, command, title, memory: used.memory, cpu });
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
        Ok(self.chats_busy(task, panes))
    }

    /// それぞれのペインの中で動いているコマンドと、その状態。`seen` は、利用者が見ているペイン（作業の結果は、見たら消える）。
    pub fn pane_fronts(&self, task: TaskId, panes: &[u32], seen: &[u32]) -> Vec<Front> {
        let ids = |panes: &[u32]| panes.iter().map(|&number| TerminalId { task, number }).collect::<Vec<_>>();
        let terminals = self.terminals.fronts(&ids(panes), &ids(seen));
        let mut fronts = terminals.unwrap_or_else(|| vec![Front::default(); panes.len()]);
        self.fill_chat_fronts(task, panes, seen, &mut fronts);
        fronts
    }

    /// 利用者が今見ているペイン。離れたら、空で呼ぶ（離れた後のことは、知らせる）。
    pub fn looking(&self, task: TaskId, panes: &[u32]) {
        self.notices.looked(panes.iter().map(|&number| TerminalId { task, number }).collect());
    }

    /// 中で何かが動いているか、状態を知らせているペインの全部。会話は、一度でも答えたもの。
    /// まだ使えないタスクは、用意の途中なら作業中、止まっていればエラー（ペインの番号は 0）。
    pub fn active(&self) -> Result<Vec<Active>, Message> {
        let since = self.watched.since();
        let one = |(id, front, agent): (TerminalId, Front, Option<String>)| {
            let Front { busy, command, title, status, message, .. } = front;
            let (TerminalId { task, number: pane }, since) = (id, since.get(&id).copied());
            let shown = busy || status.is_some() || agent.is_some();
            shown.then_some(Active { task, pane, command, agent, title, status, message, since })
        };
        let making = self.board()?.tasks.into_iter().filter_map(|task| {
            let status = if task.making?.step.is_some() { Status::Working } else { Status::Error };
            let front = Front { status: Some(status), ..Front::default() };
            Some((TerminalId { task: task.id, number: 0 }, front, None))
        });
        let terminals = self.fronts()?.unwrap_or_default().into_iter().map(|(id, front)| (id, front, None));
        let chats = self.shown_chats()?.into_iter().map(|(agent, id, front)| (id, front, Some(agent)));
        Ok(making.chain(terminals).chain(chats).filter_map(one).collect())
    }

    /// 裏で作っている worktree とクローンを、全部やめさせて片付ける。アプリを終える直前に呼ぶ。
    pub fn stop_making(&self) {
        self.cloning.stop(None);
        if let Ok(tasks) = self.tasks() {
            tasks.stop_making(None);
        }
    }

    /// 全部のペインと、その中で前面にあるもの。分からなければ None（何も動いていないのとは違う）。
    pub(crate) fn fronts(&self) -> Result<Option<Vec<(TerminalId, Front)>>, Message> {
        let ids = self.panes()?;
        Ok(self.terminals.fronts(&ids, &[]).map(|fronts| ids.into_iter().zip(fronts).collect()))
    }

    /// 全部のペイン。
    fn panes(&self) -> Result<Vec<TerminalId>, Message> {
        let ids = |(task, _, pane): (TaskId, bool, Pane)| TerminalId { task, number: pane.id };
        Ok(self.all_panes()?.into_iter().map(ids).collect())
    }

    /// 全部のタスクのペインと、そのタスクで使っているものか。
    fn all_panes(&self) -> Result<Vec<(TaskId, bool, Pane)>, Message> {
        let mut all = vec![];
        for task in self.board()?.tasks {
            // 読めないものがあっても、ほかのタスクの印と知らせは止めない。読めないことは、開いたときに知らせる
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
        let chosen = |path: &Path| self.open_with_plugin(task, path, at) || self.open_inside(task, path, at);
        self.links.open(&self.folders_of(terminal)?, link, chosen).map_err(open_error)
    }

    /// 出力の相対パスを見る所。分からないことがあっても（前の版のホストなど）、タスクのフォルダからは見る。
    // shortcut: 前の出力の後で cd していると、見つからないか、別のものが見つかる。困ったら、出力ごとに覚える
    fn folders_of(&self, terminal: TerminalId) -> Result<Vec<PathBuf>, Message> {
        let task = self.tasks()?.folder(terminal.task).map_err(task_error)?;
        let now = self.terminals.front::<()>(terminal).ok().and_then(|front| adapter_pty::folder(front.foreground?));
        Ok(folders(task.into(), now.map(PathBuf::from)))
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
        self.follow_settings();
        self.terminals.open(terminal, || self.start(terminal), size, restart, listener).map_err(host_error)
    }

    fn start(&self, terminal: TerminalId) -> Result<Start, Message> {
        let folder = self.tasks()?.folder(terminal.task).map_err(task_error)?;
        // 使おうとしている間に閉じられたタブのシェルは、どこからも見えないまま残る
        let here = |pane: &&layout::Pane| pane.id == terminal.number && pane.kind == TERMINAL;
        if !self.layout(terminal.task)?.panes().iter().any(here) {
            return Err(phrases::error_tab_unknown(Arg::Text(commands::name(terminal))));
        }
        let config = self.load_config().config;
        let project = self.tasks()?.project_folder(terminal.task).map_err(task_error)?;
        // アプリのもの（PATH や TASK_ID など）は、プラグインでも、プロジェクトの設定でも変えられない
        let mut env = self.plugin_env();
        env.extend(self.project_env(&config, &project, true)?);
        env.extend(self.control.terminal_env(terminal));
        let shell = config.terminal.shell;
        // 渡すと、portable-pty は黙ってログインシェルを起動する
        if !shell.is_empty() && !(Path::new(&shell).is_absolute() && Path::new(&shell).is_file()) {
            return Err(phrases::error_shell_missing(Arg::Text(shell)));
        }
        // 端末ホストごと終わる前の画面（Mac を再起動した、完全に終了した）
        let kept = config.terminal.restore_screen.then(|| self.terminals.kept(terminal)).flatten();
        let end = || self.text(&phrases::terminal_restored());
        let before = kept.map(|kept| format!("{kept}\x1b[2m── {} ──\x1b[m\r\n", end())).unwrap_or_default();
        Ok(Start { folder, shell, args: config.terminal.shell_args, env, before })
    }

    /// 設定ファイルは、直接書き換えられることもある。
    fn follow_settings(&self) {
        self.terminals.save_screens(self.load_config().config.terminal.restore_screen);
    }

    /// 画面に出さずに付く。シェルが無ければ起動する。使い終えたら `detach` する。
    /// `since` があれば、出た量（`Front::output`）がそれになった後の出力だけを受け取る。
    pub(crate) fn join_terminal(&self, terminal: TerminalId, since: Option<usize>) -> Result<Joined, Message> {
        let heard = Arc::new(Mutex::new((vec![], false)));
        let hear = heard.clone();
        let listener = move |output: Output| {
            let (all, ended) = &mut *hear.lock().unwrap_or_else(PoisonError::into_inner);
            match output {
                Output::Redraw { seen, unseen } => *all = [seen, unseen].concat(),
                Output::Data(_) => {}
                Output::Exit | Output::Stopped | Output::Lost => *ended = true,
            }
        };
        self.follow_settings();
        let joined = self.terminals.join(terminal, || self.start(terminal), since, Box::new(listener));
        let (listener, size) = joined.map_err(host_error)?;
        // 直前までの出力は、開けたという返事より先に届いている
        let (output, ended) = std::mem::take(&mut *heard.lock().unwrap_or_else(PoisonError::into_inner));
        Ok(Joined { listener, size, output, ended })
    }

    /// 直前までの出力を読む。シェルが無ければ起動する。
    pub(crate) fn glance_terminal(&self, terminal: TerminalId) -> Result<Joined, Message> {
        let joined = self.join_terminal(terminal, None)?;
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
        if let Some(terminal) = self.terminals.shown(listener).filter(|_| !reply) {
            self.unsent.hear(terminal, data);
            // 全画面のプログラムでは、ホイールで読んだだけでも、矢印のキーが送られる
            if enters(data) {
                self.watched.typed(terminal.task);
            }
        }
        self.terminals.write(listener, data, reply);
    }

    /// 前の版の端末ホストを、中で何も動いていなければ、今の版に入れ替える。
    pub fn renew_terminals(&self) {
        let config::Terminal { shell, shell_args, .. } = self.load_config().config.terminal;
        if self.turn.is_ok()
            && let Err(e) = self.terminals.renew(adapter_pty::line_of(&shell, &shell_args).as_deref())
        {
            log::error!("could not renew the terminal host: {e}");
        }
    }

    /// もう一覧に無いタスクのターミナルを止める。削除の途中でアプリが落ちると、戻れないまま裏に残る。
    /// 確かめられなかったら false。
    pub fn close_orphans(&self) -> bool {
        if self.saved.is_err() {
            return true;
        }
        // 先にターミナルを見る。一覧を先に見ると、その後に作られたタスクを止めてしまう
        let (Ok(left), Ok(board)) = (self.terminals.left_running(), self.board()) else { return false };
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
        assert_eq!(at(&real.join(fix).join("src")), [link.join(fix).join("src"), link.join(fix), link.clone()]);
        std::fs::create_dir_all(other.join("src")).unwrap();
        std::fs::write(other.join(".git"), "gitdir: x").unwrap();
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
        let seen = core.panes().unwrap();
        assert!(!seen.is_empty() && seen.iter().all(|id| id.task == fine));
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
        let size = Size::new(80, 24);
        let refused = second.open_terminal(TerminalId { task: TaskId(1), number: 1 }, size, false, Box::new(|_| {}));
        assert_eq!(refused.unwrap_err().key, "error-store-in-use");
        assert_eq!(second.remove_task(TaskId(1), false).unwrap_err().key, "error-store-in-use");
        assert!(!first.close_orphans(), "確かめられなければ、後でやり直す");
    }
}
