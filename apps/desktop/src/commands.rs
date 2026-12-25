//! 画面から呼ぶコマンド。中身は `Core` を呼ぶだけ。
//! `async` の無いものはメインスレッドで動く。ディスクやプロセスを待つものには付ける（待つ間、画面が固まる）。
//! 入力は順番が変わると困るので付けない。

use std::{collections::BTreeMap, path::PathBuf, sync::mpsc::channel};

use app_core::{
    Active, Archive, CommandLink, Converted, Core, DataRows, DataTable, DiffImage, Inside, LinkPreview, LoadedConfig,
    Opened, Picture, Place, Port, Portion, Recipient, Running, Shortcut, Worktree, phrases,
};
use browser::{Hole, PageId, Rect};
use changes::{
    Act, Branch, Changes, Commit, Conflict, Discarded, History, Listing as Differing, Patch, Point, Review, ReviewAct,
    Scope, Wanted,
};
use chat::{Change, ChatId, Detail, Moved, Numbered, Way};
use config::{Config, Quick, Theme};
use files::{Blame, Document, Draft, Format, FoundFiles, FoundSymbol, Hits, Listing, Mark, Query, Searched, Symbol};
use kernel::{Arg, Message, TaskId};
use layout::{Content, Layout, Panel, Side};
use message::Table;
use objc2_app_kit::NSWindow;
use serde_json::Value;
use task::{Board, Launch, Plan, Project, ProjectId, Task, TaskChange};
use tauri::{
    AppHandle, Manager, State, Theme as Appearance,
    async_runtime::spawn_blocking,
    command,
    ipc::{Channel, InvokeBody, InvokeResponseBody, Request, Response},
};
use tauri_plugin_dialog::DialogExt;
use terminal::{Front, ListenerId, Output, Size, TerminalId};

use crate::{
    clipboard::{self, Dropped},
    drag, glass,
    keys::{self, Keyboard},
    menu, update,
};

/// 今の言語の、文言の表。
#[command(async)]
pub fn messages(core: State<Core>) -> Table {
    app_core::table(core.language())
}

/// 画面で起きた、予期しないエラー。
#[command(async)]
pub fn log_error(message: &str) {
    log::error!(target: "ui", "{message}");
}

/// 画面の外のもの（窓・メニュー・ダイアログ）にも及ぶ設定を反映する。画面の CSS も、この外観に付いてくる。
pub fn apply(app: &AppHandle, config: &Config) {
    if let Err(e) = menu::translate(app) {
        log::error!("could not translate the menu: {e}");
    }
    app.set_theme(match config.appearance.theme {
        Theme::System => None,
        Theme::Light => Some(Appearance::Light),
        Theme::Dark => Some(Appearance::Dark),
    });
    if let Some(window) = app.get_webview_window("main") {
        if let Err(e) = window.set_zoom(config.appearance.zoom as f64 / 100.0) {
            log::error!("could not zoom: {e}");
        }
        if let Err(e) = glass::set(&window, config.appearance.transparency > 0) {
            log::error!("could not change transparency: {e}");
        }
    }
    keys::set(app, config);
}

#[command(async)]
pub fn load_config(app: AppHandle, core: State<Core>) -> LoadedConfig {
    let loaded = core.load_config();
    // 読めなかったら、今のままにする（手で直している途中のことがある）
    if loaded.error.is_none() {
        apply(&app, &loaded.config);
    }
    loaded
}

/// `change` は `{ 分類: { 項目: 値 } }`。使える値に直した、設定の全部を返す。
#[command(async)]
pub fn change_config(app: AppHandle, core: State<Core>, change: Value) -> Result<Config, Message> {
    core.change_config(change).inspect(|config| apply(&app, config))
}

/// 窓の背景にする画像を選んでもらい、設定に書く。変えた後の設定と、画像の URL を返す。選ばずに閉じたら None。
#[command(async)]
pub fn choose_background(handle: AppHandle, core: State<Core>) -> Result<Option<(Config, String)>, Message> {
    let types = ["png", "jpg", "jpeg", "heic", "webp", "gif"];
    let file = handle.dialog().file().add_filter("", &types).blocking_pick_file();
    file.map(|file| core.set_background(&file.to_string())).transpose()
}

/// 窓の背景にする画像の URL。大きな写真の変換に時間がかかるので、ほかのコマンドと分け合わないスレッドで動かす。
#[command]
pub async fn background(handle: AppHandle) -> Result<Option<String>, Message> {
    spawn_blocking(move || handle.state::<Core>().background()).await.expect("background panicked")
}

#[command(async)]
pub fn open_config(core: State<Core>) -> Result<(), Message> {
    core.open_config()
}

#[command(async)]
pub fn open_plugins(core: State<Core>, plugin: Option<String>) -> Result<(), Message> {
    core.open_plugins(plugin.as_deref())
}

/// ショートカットを付けられる操作と、今のキー。
#[command(async)]
pub fn shortcuts(core: State<Core>) -> Vec<Shortcut> {
    core.shortcuts(&core.load_config().config)
}

/// メニューにある操作をする（探す画面から）。
#[command]
pub fn act(app: AppHandle, id: &str) {
    menu::act(&app, id);
}

/// 次に打たれるキーを 1 つ、ほかに渡さずに受け取る（`cmd+shift+t` のような文字）。`stop_keys` で取りやめたら None。
#[command]
pub async fn next_keys(handle: AppHandle) -> Option<String> {
    let next = handle.state::<Keyboard>().next();
    spawn_blocking(move || next.recv().ok()).await.expect("next_keys panicked")
}

#[command]
pub fn stop_keys(keyboard: State<Keyboard>) {
    keyboard.stop();
}

/// 日本語などの変換を始めた・終えた。
#[command]
pub fn composing(keyboard: State<Keyboard>, on: bool) {
    keyboard.compose(on);
}

/// CLI と同じ名前と引数で頼む。プラグインのスクリプトは長くかかることがあるので、ほかのコマンドと分け合わないスレッドで動かす。
#[command]
pub async fn run_command(handle: AppHandle, id: String, args: Value) -> Result<Value, Message> {
    spawn_blocking(move || handle.state::<Core>().run(&id, args)).await.expect("run_command panicked")
}

/// リポジトリに書いてある、よく使うコマンドを、動かしてよいとする。`run` と `to` は、利用者に見せた中身。
#[command(async)]
pub fn allow_quick(core: State<Core>, task: TaskId, name: &str, run: String, to: String) -> Result<(), Message> {
    core.allow_quick(task, name, Quick { run, to })
}

/// プラグインのページから頼まれた、そのプラグインのコマンドを動かす。
#[command]
pub async fn run_page_command(
    handle: AppHandle,
    plugin: String,
    command: String,
    task: TaskId,
    args: Vec<String>,
) -> Result<Value, Message> {
    let run = move || handle.state::<Core>().run_from_page(&plugin, &command, task, args);
    spawn_blocking(run).await.expect("run_page_command panicked")
}

/// クリップボードに文字を入れる。
#[command]
pub fn copy_text(text: &str) {
    clipboard::copy(text);
}

/// 今フォーカスのある所に、クリップボードの中身を貼り付ける。
#[command]
pub fn paste_clipboard() {
    clipboard::paste();
}

/// クリップボードにあるファイルの絶対パス。文字が無く、画像だけなら、一時ファイルにしたもの。
#[command]
pub async fn clipboard_files(handle: AppHandle) -> Vec<String> {
    let (to, from) = channel();
    // 読むのは、メインスレッドで。画像の変換と書き込みは、画面を止めないように、別のスレッドで
    let _ = handle.run_on_main_thread(move || drop(to.send(clipboard::read())));
    let make = move || from.recv().ok().flatten().map(|held| clipboard::paths(&handle.config().identifier, held));
    spawn_blocking(make).await.expect("clipboard_files panicked").unwrap_or_default()
}

/// 画面に落とされたファイルの、使うパス。すぐ消えるものは、写しておいたほう。
#[command]
pub fn keep_files(dropped: State<Dropped>, paths: Vec<String>) -> Vec<String> {
    dropped.paths(paths)
}

/// クリップボードに、ファイルそのものを入れる。`files` は絶対パス。
#[command]
pub fn copy_file_items(files: Vec<String>) {
    clipboard::copy_files(&files);
}

/// クリップボードに入っているファイルの、絶対パス。無ければ空。
#[command]
pub fn pasted_files() -> Vec<String> {
    clipboard::files()
}

/// ファイルを、ほかのアプリへドラッグして渡し始める。`files` は絶対パス。マウスを押している間に呼ぶ。
#[command]
pub fn drag_files(app: AppHandle, files: Vec<String>) {
    let Some(window) = app.get_webview_window("main") else { return };
    match window.ns_window() {
        // SAFETY: Tauri が作った NSWindow で、窓がある間は生きている。メインスレッドで使っている
        Ok(pointer) => unsafe { pointer.cast::<NSWindow>().as_ref() }.into_iter().for_each(|w| drag::start(w, &files)),
        Err(e) => log::error!("no window to drag from: {e}"),
    }
}

#[command(async)]
pub fn board(core: State<Core>) -> Result<Board, Message> {
    core.board()
}

/// 文字を、利用者が選んだファイルに保存する。`name` は、初めに入れておく名前。選ばずに閉じたら、何もしない。
#[command(async)]
pub fn save_text(handle: AppHandle, name: &str, text: &str) -> Result<(), Message> {
    let Some(file) = handle.dialog().file().set_file_name(name).blocking_save_file() else { return Ok(()) };
    std::fs::write(file.to_string(), text).map_err(|e| {
        log::error!("could not save the output: {e}");
        phrases::error_save_file(Arg::Text(file.to_string()))
    })
}

/// フォルダを選んでもらう。選ばずに閉じたら None。
#[command(async)]
pub fn choose_folder(handle: AppHandle, core: State<Core>) -> Result<Option<String>, Message> {
    // 一覧を開けないなら、選んでもらう前に知らせる
    core.board()?;
    Ok(handle.dialog().file().blocking_pick_folder().map(|folder| folder.to_string()))
}

/// `folder` を一覧に足す。もうあれば、その項目を返す。
#[command(async)]
pub fn add_folder(core: State<Core>, folder: &str) -> Result<Project, Message> {
    core.run("project.add", serde_json::json!({ "folder": folder }))?;
    core.add_project(folder)
}

/// `folder` の中にあるリポジトリ。つながらないフォルダでは長く待つので、ほかのコマンドと分け合わないスレッドで動かす。
#[command]
pub async fn find_repositories(handle: AppHandle, folder: String) -> Vec<String> {
    let find = move || handle.state::<Core>().find_repositories(folder.as_ref());
    spawn_blocking(find).await.expect("find_repositories panicked")
}

/// 新しいプロジェクトを置く所の、初めの候補。
#[command(async)]
pub fn usual_place(core: State<Core>) -> Result<String, Message> {
    core.usual_place()
}

/// `parent` の中に新しいフォルダを作り、一覧に足す。
#[command(async)]
pub fn create_project(core: State<Core>, parent: &str, name: &str, repository: bool) -> Result<Project, Message> {
    core.create_project(parent.as_ref(), name, repository)
}

/// クローンする先のフォルダ。使えない名前などなら、始める前に知らせる。
#[command(async)]
pub fn clone_target(core: State<Core>, url: &str, parent: &str, name: &str) -> Result<String, Message> {
    core.clone_target(url, parent.as_ref(), name)
}

/// リポジトリを取ってきて、一覧に足す。`progress` には、済んだ割合（%）が届く。
#[command]
pub async fn clone_project(
    handle: AppHandle,
    id: u32,
    url: String,
    folder: String,
    progress: Channel<u8>,
) -> Result<Project, Message> {
    // 送れないのは、画面がもう無いとき
    let tell = move |percent| drop(progress.send(percent));
    let take = move || handle.state::<Core>().clone_project(id, &url, &folder, tell);
    spawn_blocking(take).await.expect("clone_project panicked")
}

#[command]
pub fn cancel_clone(core: State<Core>, id: u32) {
    core.cancel_clone(id);
}

/// プロジェクトを並べ替え、変えた後の一覧を返す。
#[command(async)]
pub fn move_project(core: State<Core>, project: ProjectId, index: usize) -> Result<Board, Message> {
    core.move_project(project, index)
}

/// 表示名を変え、変えた後の一覧を返す。空なら、フォルダの名前に戻す。
#[command(async)]
pub fn rename_project(core: State<Core>, project: ProjectId, name: &str) -> Result<Board, Message> {
    core.rename_project(project, name)
}

/// プロジェクトのフォルダを選び直してもらい、変えた後の一覧を返す。選ばずに閉じたら None。
#[command(async)]
pub fn relocate_project(handle: AppHandle, core: State<Core>, project: ProjectId) -> Result<Option<Board>, Message> {
    let folder = handle.dialog().file().blocking_pick_folder();
    folder.map(|folder| core.relocate_project(project, &folder.to_string())).transpose()
}

/// 一覧に出す画像を選んでもらい、変えた後の一覧を返す。選ばずに閉じたら None。
#[command(async)]
pub fn choose_project_icon(handle: AppHandle, core: State<Core>, project: ProjectId) -> Result<Option<Board>, Message> {
    let types = ["png", "jpg", "jpeg", "heic", "webp", "gif", "ico", "icns", "svg"];
    let file = handle.dialog().file().add_filter("", &types).blocking_pick_file();
    file.map(|file| core.set_project_icon(project, &file.to_string())).transpose()
}

/// 一覧に出す画像を、自動で探すものに戻し、変えた後の一覧を返す。
#[command(async)]
pub fn reset_project_icon(core: State<Core>, project: ProjectId) -> Result<Board, Message> {
    core.set_project_icon(project, "")
}

/// 一覧に出す画像の URL。つながらないフォルダでは長く待つので、ほかのコマンドと分け合わないスレッドで動かす。
#[command]
pub async fn project_image(handle: AppHandle, project: ProjectId) -> Result<Option<String>, Message> {
    spawn_blocking(move || handle.state::<Core>().project_image(project)).await.expect("project_image panicked")
}

/// タスクだけの作業フォルダ（worktree）を作れるプロジェクトか。
#[command]
pub async fn can_have_worktrees(handle: AppHandle, project: ProjectId) -> Result<bool, Message> {
    let ask = move || handle.state::<Core>().can_have_worktrees(project);
    spawn_blocking(ask).await.expect("can_have_worktrees panicked")
}

/// worktree の起点に選べるブランチ。
#[command]
pub async fn project_branches(handle: AppHandle, project: ProjectId) -> Result<Vec<app_core::Branch>, Message> {
    spawn_blocking(move || handle.state::<Core>().project_branches(project)).await.expect("project_branches panicked")
}

/// 一覧に足す。残っていること（worktree を作るなど）は、返事をした後も裏で続く。
#[command]
pub async fn add_task(handle: AppHandle, project: ProjectId, title: String, plan: Plan) -> Result<Task, Message> {
    let add = move || {
        let task = handle.state::<Core>().new_task(project, &title, plan)?;
        make_task(&handle, task.id, false);
        Ok(task)
    };
    spawn_blocking(add).await.expect("add_task panicked")
}

/// プロジェクトを選ばずに、空のフォルダで始めるタスクを足す。
#[command]
pub async fn add_scratch_task(handle: AppHandle, title: String, launch: Option<Launch>) -> Result<Task, Message> {
    let add = move || {
        let task = handle.state::<Core>().new_scratch_task(&title, launch)?;
        make_task(&handle, task.id, false);
        Ok(task)
    };
    spawn_blocking(add).await.expect("add_scratch_task panicked")
}

/// プロジェクトを選ばずに始めたタスクのフォルダを、プロジェクトにし、変えた後の一覧を返す。
#[command(async)]
pub fn promote_task(core: State<Core>, task: TaskId) -> Result<Board, Message> {
    core.promote_task(task)?;
    core.board()
}

/// プロジェクトのフォルダで作業しているタスクを、worktree に移す。できるまで待つ。
#[command]
pub async fn move_out(handle: AppHandle, task: TaskId, place: task::Place) -> Result<(), Message> {
    spawn_blocking(move || handle.state::<Core>().move_out(task, place)).await.expect("move_out panicked")
}

/// `move_out` を、途中でやめさせる。片付くまで、少し待つことがある。
#[command]
pub async fn stop_moving(handle: AppHandle, task: TaskId) -> Result<(), Message> {
    spawn_blocking(move || handle.state::<Core>().stop_moving(task)).await.expect("stop_moving panicked")
}

/// 止まったタスクの続きを、裏で始める。`skip` なら、止まった所を飛ばす。
#[command]
pub fn resume_task(handle: AppHandle, task: TaskId, skip: bool) {
    make_task(&handle, task, skip);
}

/// 止まったときの理由は、一覧に出る。
fn make_task(handle: &AppHandle, task: TaskId, skip: bool) {
    let handle = handle.clone();
    std::thread::spawn(move || handle.state::<Core>().resume_task(task, skip));
}

/// 名前を変え、変えた後の一覧を返す。空なら、中の会話の題に合わせる。
#[command(async)]
pub fn rename_task(core: State<Core>, task: TaskId, title: &str) -> Result<Board, Message> {
    core.rename_task(task, title)
}

/// ピン留めなどを変え、変えた後の一覧を返す。`change` は、変える項目だけを書いたもの。
#[command(async)]
pub fn change_tasks(core: State<Core>, tasks: Vec<TaskId>, change: TaskChange) -> Result<Board, Message> {
    core.change_tasks(&tasks, &change)
}

/// 並んでいる順のまま、`before` の前（無ければ、最後）に動かし、変えた後の一覧を返す。
#[command(async)]
pub fn move_tasks(core: State<Core>, tasks: Vec<TaskId>, before: Option<TaskId>) -> Result<Board, Message> {
    core.move_tasks(&tasks, before)
}

/// 中のターミナルを全部止める。タブは残り、開くと新しいシェルで始まる。
#[command(async)]
pub fn stop_tasks(core: State<Core>, tasks: Vec<TaskId>) -> Result<(), Message> {
    core.stop_tasks(&tasks)
}

/// 空なら、グループから外す。変えた後の一覧を返す。
#[command(async)]
pub fn group_project(core: State<Core>, project: ProjectId, group: &str) -> Result<Board, Message> {
    core.group_project(project, group)
}

/// それぞれのタスクの作業フォルダで、今選んでいるブランチ。つながらないフォルダがあると、長く待つ。
#[command]
pub async fn task_branches(handle: AppHandle) -> Result<Vec<(TaskId, String)>, Message> {
    spawn_blocking(move || handle.state::<Core>().task_branches()).await.expect("task_branches panicked")
}

/// 中で動いているものが待ち受けているポート。調べるのに 0.3 秒ほどかかる。
#[command]
pub async fn ports(handle: AppHandle) -> Vec<Port> {
    spawn_blocking(move || handle.state::<Core>().ports()).await.expect("ports panicked")
}

/// そのポートを開いているプロセスを終わらせる。
#[command]
pub async fn stop_port(handle: AppHandle, pid: i32, port: u16) {
    spawn_blocking(move || handle.state::<Core>().stop_port(pid, port)).await.expect("stop_port panicked");
}

/// サイドバーの見せ方（幅、たたんだ段など）。形は画面が決める。まだ覚えていなければ null。
#[command(async)]
pub fn view(core: State<Core>) -> Result<Value, Message> {
    core.view()
}

#[command(async)]
pub fn save_view(core: State<Core>, view: Value) -> Result<(), Message> {
    core.save_view(&view)
}

/// 次に起動したときに開くタスクとして覚える。
#[command(async)]
pub fn open_task(core: State<Core>, task: TaskId) -> Result<(), Message> {
    core.open_task(task)
}

/// プラグインの片付けや、worktree の確かめで、長く待つことがある。`remove_project` も同じ。
#[command]
pub async fn remove_task(handle: AppHandle, task: TaskId, keep: bool, save: bool) -> Result<(), Message> {
    let remove = move || {
        let core = handle.state::<Core>();
        if save { core.remove_task_saving(task) } else { core.remove_task(task, keep) }
    };
    spawn_blocking(remove).await.expect("remove_task panicked")
}

/// タスクの worktree は、このアプリが作ったものか。worktree が無ければ None。
#[command(async)]
pub fn made_worktree(core: State<Core>, task: TaskId) -> Result<Option<bool>, Message> {
    core.made_worktree(task)
}

/// 今ある worktree の全部。多いと時間がかかるので、ほかのコマンドと分け合わないスレッドで動かす。
#[command]
pub async fn worktrees(handle: AppHandle) -> Result<Vec<Worktree>, Message> {
    spawn_blocking(move || handle.state::<Core>().worktrees(None)).await.expect("worktrees panicked")
}

/// フォルダの大きさ（バイト）。中を全部たどるので、時間がかかる。
#[command]
pub async fn folder_size(folder: String) -> Option<u64> {
    spawn_blocking(move || app_core::folder_size(folder.as_ref())).await.expect("folder_size panicked")
}

/// どのタスクのものでもない worktree を消す。
#[command]
pub async fn remove_worktree(handle: AppHandle, project: ProjectId, folder: String, save: bool) -> Result<(), Message> {
    let remove = move || handle.state::<Core>().remove_worktree(project, &folder, save);
    spawn_blocking(remove).await.expect("remove_worktree panicked")
}

#[command]
pub async fn remove_project(handle: AppHandle, project: ProjectId) -> Result<(), Message> {
    let remove = move || handle.state::<Core>().remove_project(project);
    spawn_blocking(remove).await.expect("remove_project panicked")
}

/// タスクの、タブと分割の並び。変えるコマンドは、変えた後の並びを返す。
#[command(async)]
pub fn layout(core: State<Core>, task: TaskId) -> Result<Layout, Message> {
    core.layout(task)
}

/// `content` が無ければ、ターミナルを開く。`split_pane` も同じ。
#[command(async)]
pub fn add_group(core: State<Core>, task: TaskId, content: Option<Content>) -> Result<Layout, Message> {
    let content = core.content(task, content)?;
    core.arrange(task, |l| l.add(content))
}

#[command(async)]
pub fn split_pane(
    core: State<Core>,
    task: TaskId,
    pane: u32,
    side: Side,
    content: Option<Content>,
) -> Result<Layout, Message> {
    let content = core.content(task, content)?;
    core.arrange(task, |l| l.split(pane, side, content))
}

/// ペインが何を見せているか（ファイルのパス、URL など）を変える。
#[command(async)]
pub fn set_pane_data(core: State<Core>, task: TaskId, pane: u32, data: Value) -> Result<Layout, Message> {
    core.set_pane_data(task, pane, data)
}

/// グループを、別のグループの `pane` の `side` の側に入れる。中のシェルは動き続ける。
#[command(async)]
pub fn merge_group(core: State<Core>, task: TaskId, group: u32, pane: u32, side: Side) -> Result<Layout, Message> {
    core.arrange(task, |l| l.merge(group, pane, side))
}

/// ペインを、グループの中の `side` の端へ動かす。
#[command(async)]
pub fn place_pane(core: State<Core>, task: TaskId, pane: u32, side: Side) -> Result<Layout, Message> {
    core.arrange(task, |l| l.place(pane, side))
}

/// ペインを、同じグループの `to` の `side` の側へ動かす。
#[command(async)]
pub fn place_pane_beside(core: State<Core>, task: TaskId, pane: u32, to: u32, side: Side) -> Result<Layout, Message> {
    core.arrange(task, |l| l.place_beside(pane, to, side))
}

#[command(async)]
pub fn move_pane(core: State<Core>, task: TaskId, pane: u32, index: usize) -> Result<Layout, Message> {
    core.arrange(task, |l| l.move_pane(pane, index))
}

#[command(async)]
pub fn detach_pane(core: State<Core>, task: TaskId, pane: u32) -> Result<Layout, Message> {
    core.arrange(task, |l| l.detach(pane))
}

#[command(async)]
pub fn close_pane(core: State<Core>, task: TaskId, pane: u32) -> Result<Layout, Message> {
    core.close_pane(task, pane)
}

#[command(async)]
pub fn focus_pane(core: State<Core>, task: TaskId, pane: u32) -> Result<Layout, Message> {
    core.focus_pane(task, pane)
}

#[command(async)]
pub fn move_group(core: State<Core>, task: TaskId, group: u32, index: usize) -> Result<Layout, Message> {
    core.arrange(task, |l| l.move_group(group, index))
}

/// 前に出ているグループの、並んだペインの大きさをそろえる。
#[command(async)]
pub fn equalize_panes(core: State<Core>, task: TaskId) -> Result<Layout, Message> {
    core.arrange(task, Layout::equalize)
}

#[command(async)]
pub fn resize_split(core: State<Core>, task: TaskId, split: u32, ratio: f64) -> Result<Layout, Message> {
    core.arrange(task, |l| l.resize(split, ratio))
}

/// 右のサイドパネル。
#[command(async)]
pub fn panel(core: State<Core>) -> Result<Panel, Message> {
    core.panel()
}

#[command(async)]
pub fn set_panel(core: State<Core>, panel: Panel) -> Result<(), Message> {
    core.set_panel(&panel)
}

/// タスクの作業フォルダの、絶対パス。
#[command(async)]
pub fn work_folder(core: State<Core>, task: TaskId) -> Result<PathBuf, Message> {
    core.work_folder(task)
}

/// フォルダの中のファイル（`folders` の順）。`project_image` と同じ理由で、別のスレッドで動かす。`file_marks` も同じ。
#[command]
pub async fn list_files(
    handle: AppHandle,
    task: TaskId,
    folders: Vec<String>,
) -> Result<Vec<Option<Listing>>, Message> {
    spawn_blocking(move || handle.state::<Core>().list_files(task, &folders)).await.expect("list_files panicked")
}

/// git から見て変わったファイルと、それが入っているフォルダの印。
#[command]
pub async fn file_marks(handle: AppHandle, task: TaskId) -> Result<BTreeMap<String, Mark>, Message> {
    spawn_blocking(move || handle.state::<Core>().file_marks(task)).await.expect("file_marks panicked")
}

/// 作業フォルダの中で変わったもののパスを、`changed` に送り続ける。`id` は、頼んだ順に増える番号。
#[command]
pub async fn watch_files(
    handle: AppHandle,
    id: u64,
    task: TaskId,
    changed: Channel<Option<Vec<String>>>,
) -> Result<(), Message> {
    // 送れないのは、画面がもう無いとき
    let watch = move || {
        let core = handle.state::<Core>();
        core.watch_files(id, task, move |paths| drop(changed.send(paths)))
    };
    spawn_blocking(watch).await.expect("watch_files panicked")
}

/// `id` は、`watch_files` に渡した番号。
#[command(async)]
pub fn unwatch_files(core: State<Core>, id: u64) {
    core.unwatch_files(id);
}

/// ファイルを、タスクのタブに開く。`preview` なら、次に開いたものと入れ替わる、仮のタブにする。
#[command(async)]
pub fn show_file(core: State<Core>, task: TaskId, path: &str, place: Place, preview: bool) -> Result<(), Message> {
    core.show_file(task, path, place, preview, true).map(drop)
}

/// 仮のタブを、残すタブにする。
#[command(async)]
pub fn keep_file(core: State<Core>, task: TaskId, path: &str) -> Result<(), Message> {
    core.keep_file(task, path)
}

/// 大きいファイルや、つながらないフォルダでは長く待つので、ほかのコマンドと分け合わないスレッドで動かす。下の 7 つも同じ。
#[command]
pub async fn read_file(handle: AppHandle, task: TaskId, path: String) -> Result<Document, Message> {
    spawn_blocking(move || handle.state::<Core>().read_file(task, &path)).await.expect("read_file panicked")
}

/// 新しい版を返す。`base` は、直し始めたときの版で、外で書き換えられていれば断る。無ければ、新しいファイルを作る。
#[command]
pub async fn save_file(
    handle: AppHandle,
    task: TaskId,
    path: String,
    text: String,
    format: Format,
    base: Option<String>,
) -> Result<String, Message> {
    let save = move || handle.state::<Core>().save_file(task, &path, &text, &format, base.as_deref());
    spawn_blocking(save).await.expect("save_file panicked")
}

#[command]
pub async fn create_file(handle: AppHandle, task: TaskId, path: String, folder: bool) -> Result<(), Message> {
    let create = move || handle.state::<Core>().create_file(task, &path, folder);
    spawn_blocking(create).await.expect("create_file panicked")
}

/// 中身のある新しいファイルを作る（貼り付けた画像など）。
#[command]
pub async fn add_file(handle: AppHandle, task: TaskId, path: String, bytes: Vec<u8>) -> Result<(), Message> {
    spawn_blocking(move || handle.state::<Core>().add_file(task, &path, &bytes)).await.expect("add_file panicked")
}

#[command]
pub async fn rename_file(handle: AppHandle, task: TaskId, from: String, to: String) -> Result<(), Message> {
    let rename = move || handle.state::<Core>().rename_file(task, &from, &to);
    spawn_blocking(rename).await.expect("rename_file panicked")
}

/// `folder` の中へ動かし、動かした後のパスを返す。
#[command]
pub async fn shift_files(
    handle: AppHandle,
    task: TaskId,
    paths: Vec<String>,
    folder: String,
) -> Result<Vec<String>, Message> {
    let shift = move || handle.state::<Core>().shift_files(task, &paths, &folder);
    spawn_blocking(shift).await.expect("shift_files panicked")
}

/// `folder` の中へ写し、写した先のパスを返す。
#[command]
pub async fn copy_files(
    handle: AppHandle,
    task: TaskId,
    paths: Vec<String>,
    folder: String,
) -> Result<Vec<String>, Message> {
    let copy = move || handle.state::<Core>().copy_files(task, &paths, &folder);
    spawn_blocking(copy).await.expect("copy_files panicked")
}

/// ごみ箱に入れる。
#[command]
pub async fn trash_files(handle: AppHandle, task: TaskId, paths: Vec<String>) -> Result<(), Message> {
    spawn_blocking(move || handle.state::<Core>().trash_files(task, &paths)).await.expect("trash_files panicked")
}

/// 作る・動かす・写す・消すのうち、最後にしたことを、元に戻す。戻すものが無ければ false。
#[command]
pub async fn undo_files(handle: AppHandle, task: TaskId) -> Result<bool, Message> {
    spawn_blocking(move || handle.state::<Core>().undo_files(task)).await.expect("undo_files panicked")
}

/// 中に書かれた、関数や型などの名前。
#[command(async)]
pub fn file_symbols(path: &str, text: &str) -> Vec<Symbol> {
    files::symbols(path, text)
}

/// ファイルの中身の全部（フォントなど、画面が自分で読むもの）。
#[command]
pub async fn view_bytes(handle: AppHandle, task: TaskId, path: String) -> Result<Response, Message> {
    let read = move || handle.state::<Core>().view_bytes(task, &path).map(Response::new);
    spawn_blocking(read).await.expect("view_bytes panicked")
}

/// Word や Excel などの文書を、画面で見せられる形に作り直す。
#[command]
pub async fn convert_file(handle: AppHandle, task: TaskId, path: String) -> Result<Converted, Message> {
    spawn_blocking(move || handle.state::<Core>().convert_file(task, &path)).await.expect("convert_file panicked")
}

/// 保存したファイルを、プロジェクトで決めた道具で整える。決めていなければ null。
#[command]
pub async fn tidy_file(
    handle: AppHandle,
    task: TaskId,
    path: String,
    version: String,
) -> Result<Option<Document>, Message> {
    spawn_blocking(move || handle.state::<Core>().tidy_file(task, &path, &version)).await.expect("tidy_file panicked")
}

/// `line` 行目を、最後に変えたコミット。
#[command]
pub async fn blame(handle: AppHandle, task: TaskId, path: String, line: u32) -> Result<Option<Blame>, Message> {
    spawn_blocking(move || handle.state::<Core>().blame(task, &path, line)).await.expect("blame panicked")
}

/// HTML のページに、外の読み込みを許す。`allow` でなければ、聞くだけ。許しているかを返す。
#[command]
pub fn page_online(core: State<Core>, task: TaskId, path: &str, allow: bool) -> bool {
    core.page_online(task, path, allow)
}

/// ZIP の中のものの一覧。
#[command]
pub async fn archive_entries(handle: AppHandle, task: TaskId, path: String) -> Result<Archive, Message> {
    spawn_blocking(move || handle.state::<Core>().archive(task, &path)).await.expect("archive_entries panicked")
}

/// パスワードの付いた ZIP の中を、見られるようにする。`name` は、合っているかを確かめるもの。
#[command]
pub async fn unlock_archive(
    handle: AppHandle,
    task: TaskId,
    path: String,
    name: String,
    password: String,
) -> Result<(), Message> {
    let unlock = move || handle.state::<Core>().unlock_archive(task, &path, &name, &password);
    spawn_blocking(unlock).await.expect("unlock_archive panicked")
}

/// EPUB の章（読む順。中のパス）。
#[command]
pub async fn book_chapters(handle: AppHandle, task: TaskId, path: String) -> Result<Vec<String>, Message> {
    spawn_blocking(move || handle.state::<Core>().book(task, &path)).await.expect("book_chapters panicked")
}

/// SQLite の表とビュー。
#[command]
pub async fn database_tables(handle: AppHandle, task: TaskId, path: String) -> Result<Vec<DataTable>, Message> {
    spawn_blocking(move || handle.state::<Core>().database(task, &path)).await.expect("database_tables panicked")
}

/// SQLite の表の、`from`（0 から）からの行。
#[command]
pub async fn database_rows(
    handle: AppHandle,
    task: TaskId,
    path: String,
    table: String,
    from: usize,
    count: usize,
) -> Result<DataRows, Message> {
    let read = move || handle.state::<Core>().database_rows(task, &path, &table, from, count);
    spawn_blocking(read).await.expect("database_rows panicked")
}

/// 大きい文字のファイルの、`from`（0 から）からの行。
#[command]
pub async fn long_lines(
    handle: AppHandle,
    task: TaskId,
    path: String,
    from: usize,
    count: usize,
) -> Result<Portion, Message> {
    let read = move || handle.state::<Core>().long_lines(task, &path, from, count);
    spawn_blocking(read).await.expect("long_lines panicked")
}

/// 画像を、クリップボードに入れる。
#[command]
pub fn copy_image(core: State<Core>, task: TaskId, path: &str) -> Result<(), Message> {
    let file = core.image_file(task, path)?;
    if clipboard::copy_image(&file) { Ok(()) } else { Err(phrases::error_view_image()) }
}

/// 画面で描いた画像（PNG）を、クリップボードに入れる。
#[command]
pub fn copy_picture(png: Vec<u8>) {
    clipboard::copy_png(&png);
}

/// 外のページを、既定のブラウザーで開く。
#[command(async)]
pub fn open_url(core: State<Core>, url: &str) -> Result<(), Message> {
    core.open_url(url)
}

/// 名前でファイルを探す。空なら、最近開いたもの。`fresh` は、探す画面を開いた最初の 1 回だけ。
#[command]
pub async fn find_names(handle: AppHandle, task: TaskId, query: String, fresh: bool) -> Result<FoundFiles, Message> {
    spawn_blocking(move || handle.state::<Core>().find_names(task, &query, fresh)).await.expect("find_names panicked")
}

/// 関数や型などを、名前で全体から探す。
#[command]
pub async fn find_symbols(
    handle: AppHandle,
    task: TaskId,
    query: String,
    fresh: bool,
) -> Result<Vec<FoundSymbol>, Message> {
    let find = move || handle.state::<Core>().find_symbols(task, &query, fresh);
    spawn_blocking(find).await.expect("find_symbols panicked")
}

/// 名前で探す画面を閉じた。
#[command(async)]
pub fn close_names(core: State<Core>) {
    core.close_names();
}

/// 中身を探し、見つかるたびに `found` に送る。動くのは 1 つだけで、次に呼ぶと、前のものは途中で終わる。`id` は、頼んだ順に増える番号。
#[command]
pub async fn search_files(
    handle: AppHandle,
    id: u64,
    task: TaskId,
    query: Query,
    found: Channel<Vec<Hits>>,
) -> Result<Searched, Message> {
    // 送れないのは、画面がもう無いとき
    let search = move || {
        let core = handle.state::<Core>();
        core.search_files(id, task, &query, |hits| drop(found.send(hits)))
    };
    spawn_blocking(search).await.expect("search_files panicked")
}

/// 動いている中身の検索をやめる。
#[command(async)]
pub fn stop_search(core: State<Core>) {
    core.stop_search();
}

/// 保存していない直しのあるファイル。
#[command(async)]
pub fn draft_paths(core: State<Core>, task: TaskId) -> Result<Vec<String>, Message> {
    core.draft_paths(task)
}

#[command(async)]
pub fn draft(core: State<Core>, task: TaskId, path: &str) -> Result<Option<Draft>, Message> {
    core.draft(task, path)
}

/// `draft` が無ければ、直しを捨てる。
#[command(async)]
pub fn keep_draft(core: State<Core>, task: TaskId, path: &str, draft: Option<Draft>) -> Result<(), Message> {
    core.keep_draft(task, path, draft.as_ref())
}

/// ペインのうち、閉じると直しが失われるファイル。`dirty` は、画面で直しているもの。
#[command(async)]
pub fn unsaved(core: State<Core>, task: TaskId, panes: Vec<u32>, dirty: Vec<String>) -> Result<Vec<String>, Message> {
    core.unsaved(task, &panes, dirty)
}

/// 既定のアプリで開く。`open_link` と同じ理由で、別のスレッドで動かす。
#[command]
pub async fn open_file(handle: AppHandle, task: TaskId, path: String) -> Result<(), Message> {
    spawn_blocking(move || handle.state::<Core>().open_file(task, &path)).await.expect("open_file panicked")
}

/// Finder で場所を示す。
#[command(async)]
pub fn reveal_file(core: State<Core>, task: TaskId, path: &str) -> Result<(), Message> {
    core.reveal_file(task, path)
}

/// 作業フォルダの、git から見た今の様子。git で管理していなければ None。`project_image` と同じ理由で、別のスレッドで動かす。続きの 5 つも同じ。
#[command]
pub async fn changes(handle: AppHandle, task: TaskId) -> Result<Option<Changes>, Message> {
    spawn_blocking(move || handle.state::<Core>().changes(task)).await.expect("changes panicked")
}

/// `scope` で違うファイル。
#[command]
pub async fn changed_files(handle: AppHandle, task: TaskId, scope: Scope) -> Result<Differing, Message> {
    spawn_blocking(move || handle.state::<Core>().changed_files(task, &scope)).await.expect("changed_files panicked")
}

/// ファイルごとの差分。引数の意味は `Repository::patches`。
#[command]
pub async fn patches(
    handle: AppHandle,
    task: TaskId,
    from: Point,
    to: Point,
    files: Vec<Wanted>,
    spaces: bool,
) -> Result<Vec<Option<Patch>>, Message> {
    let read = move || handle.state::<Core>().patches(task, (&from, &to), &files, spaces);
    spawn_blocking(read).await.expect("patches panicked")
}

/// 比べている片方の側の、中身の全部。文字のファイルでないか、大きすぎれば None。
#[command]
pub async fn change_text(handle: AppHandle, task: TaskId, at: Point, path: String) -> Result<Option<String>, Message> {
    spawn_blocking(move || handle.state::<Core>().change_text(task, &at, &path)).await.expect("change_text panicked")
}

#[command]
pub async fn branches(handle: AppHandle, task: TaskId) -> Result<Vec<Branch>, Message> {
    spawn_blocking(move || handle.state::<Core>().branches(task)).await.expect("branches panicked")
}

/// `to` までのコミットのうち、`from` に入っていないもの。新しいものから 100 件まで。
#[command]
pub async fn commits(
    handle: AppHandle,
    task: TaskId,
    from: Option<String>,
    to: String,
) -> Result<Vec<Commit>, Message> {
    spawn_blocking(move || handle.state::<Core>().commits(task, from.as_deref(), &to)).await.expect("commits panicked")
}

/// コミットのメッセージの全部。
#[command]
pub async fn commit_message(handle: AppHandle, task: TaskId, commit: String) -> Result<String, Message> {
    spawn_blocking(move || handle.state::<Core>().commit_message(task, &commit)).await.expect("commit_message panicked")
}

/// 破棄した変更の控え。
#[command]
pub async fn discarded(handle: AppHandle, task: TaskId) -> Result<Vec<Discarded>, Message> {
    spawn_blocking(move || handle.state::<Core>().discarded(task)).await.expect("discarded panicked")
}

/// 変更に、頼まれたことをする。フックや通信で、長くかかることがある。
#[command]
pub async fn change(handle: AppHandle, task: TaskId, act: Act) -> Result<Option<String>, Message> {
    spawn_blocking(move || handle.state::<Core>().change(task, &act)).await.expect("change panicked")
}

/// 比べている片方の側の、画像。
#[command]
pub async fn change_image(
    handle: AppHandle,
    task: TaskId,
    at: Point,
    path: String,
) -> Result<Option<DiffImage>, Message> {
    let read = move || handle.state::<Core>().change_image(task, &at, &path);
    spawn_blocking(read).await.expect("change_image panicked")
}

/// ぶつかったファイルの、まだ決めていない所。
#[command]
pub async fn conflicts(handle: AppHandle, task: TaskId, path: String) -> Result<Option<Vec<Conflict>>, Message> {
    spawn_blocking(move || handle.state::<Core>().conflicts(task, &path)).await.expect("conflicts panicked")
}

/// コミットメッセージを、プラグインに書いてもらう。
#[command]
pub async fn write_message(handle: AppHandle, task: TaskId) -> Result<String, Message> {
    spawn_blocking(move || handle.state::<Core>().write_message(task)).await.expect("write_message panicked")
}

/// `title` から付けた、まだ無いブランチの名前。
#[command]
pub async fn free_branch(handle: AppHandle, task: TaskId, title: String) -> Result<String, Message> {
    spawn_blocking(move || handle.state::<Core>().free_branch(task, &title)).await.expect("free_branch panicked")
}

/// エージェントに指示を渡す。`tab` は動いているもの、`agent` は新しく始めるもののプラグイン（`chat` なら、会話で始める）。
#[command]
pub async fn ask_agent(
    handle: AppHandle,
    task: TaskId,
    tab: Option<String>,
    agent: Option<String>,
    chat: Option<bool>,
    text: String,
) -> Result<(), Message> {
    let ask = move || {
        let to = Recipient::of(tab.as_deref(), agent.as_deref(), chat.unwrap_or_default())?;
        handle.state::<Core>().ask_agent(task, to, &text)
    };
    spawn_blocking(ask).await.expect("ask_agent panicked")
}

/// 動いている `change` と `write_message` を、途中でやめる。
#[command]
pub fn stop_change(core: State<Core>, task: TaskId) {
    core.stop_change(task);
}

/// 差分のタブを出す。もうあれば、そのタブを使う。
#[command(async)]
pub fn show_changes(core: State<Core>, task: TaskId, scope: Scope, path: Option<String>) -> Result<(), Message> {
    core.show_changes(task, scope, path.as_deref(), true).map(drop)
}

/// ファイルの、前のコミットの中身。
#[command]
pub async fn committed_text(handle: AppHandle, task: TaskId, path: String) -> Result<String, Message> {
    spawn_blocking(move || handle.state::<Core>().committed_text(task, &path)).await.expect("committed_text panicked")
}

/// リモートの新しいものを、裏で取ってくる。設定で選んでいなければ、何もしない。
#[command]
pub async fn fetch_behind(handle: AppHandle, task: TaskId) -> Result<(), Message> {
    spawn_blocking(move || handle.state::<Core>().fetch_behind(task)).await.expect("fetch_behind panicked")
}

/// コミットの履歴。
#[command]
pub async fn history(handle: AppHandle, task: TaskId, all: bool, most: usize) -> Result<History, Message> {
    spawn_blocking(move || handle.state::<Core>().history(task, all, most)).await.expect("history panicked")
}

/// 履歴のタブを出す。もうあれば、そのタブを使う。
#[command(async)]
pub fn show_history(core: State<Core>, task: TaskId) -> Result<(), Message> {
    core.show_history(task)
}

/// レビューの記録（メモ、確認した印、起点のブランチ、打ちかけのメッセージ）。
#[command(async)]
pub fn review(core: State<Core>, task: TaskId) -> Result<Review, Message> {
    core.review(task)
}

#[command(async)]
pub fn change_review(core: State<Core>, task: TaskId, act: ReviewAct) -> Result<(), Message> {
    core.change_review(task, act).map(drop)
}

/// メモの番号 → 今の行。引数の意味は `patches` と同じ。
#[command]
pub async fn note_places(
    handle: AppHandle,
    task: TaskId,
    from: Point,
    to: Point,
) -> Result<BTreeMap<u32, (u32, u32)>, Message> {
    let find = move || handle.state::<Core>().note_places(task, &from, &to);
    spawn_blocking(find).await.expect("note_places panicked")
}

/// 中にいくつものリポジトリがある作業フォルダの、リポジトリと、見ているもの。
#[command]
pub async fn repositories_in(handle: AppHandle, task: TaskId) -> Result<Inside, Message> {
    spawn_blocking(move || handle.state::<Core>().repositories_in(task)).await.expect("repositories_in panicked")
}

#[command]
pub fn choose_repository(core: State<Core>, task: TaskId, path: String) {
    core.choose_repository(task, path);
}

/// 作業フォルダを、git で管理し始める。
#[command]
pub async fn start_managing(handle: AppHandle, task: TaskId) -> Result<(), Message> {
    spawn_blocking(move || handle.state::<Core>().start_managing(task)).await.expect("start_managing panicked")
}

/// 動いているターミナルの全部。
#[command(async)]
pub fn running(core: State<Core>) -> Result<Vec<Running>, Message> {
    core.running()
}

/// ペインのどれかの中で、何かが動いている途中か（閉じる前に確かめる）。
#[command(async)]
pub fn panes_busy(core: State<Core>, task: TaskId, panes: Vec<u32>) -> Result<bool, Message> {
    core.panes_busy(task, &panes)
}

/// それぞれのペインの中で動いているコマンドと、その状態（タブに出す）。`seen` は、利用者が見ているペイン。
#[command(async)]
pub fn pane_fronts(core: State<Core>, task: TaskId, panes: Vec<u32>, seen: Vec<u32>) -> Vec<Front> {
    core.looking(task, &seen);
    core.pane_fronts(task, &panes, &seen)
}

/// 全部のタスクの、開いているタブ（探す画面に出す）。
#[command(async)]
pub fn tabs(core: State<Core>) -> Result<Vec<Opened>, Message> {
    core.tabs()
}

/// 日本語の名前の読み（ローマ字）。たくさんあると時間がかかるので、ほかのコマンドと分け合わないスレッドで動かす。
#[command]
pub async fn readings(texts: Vec<String>) -> Vec<String> {
    spawn_blocking(move || app_core::readings(&texts)).await.expect("readings panicked")
}

/// 中で何かが動いているか、状態を知らせているペインの全部（サイドバーに出す）。
#[command(async)]
pub fn active(core: State<Core>) -> Result<Vec<Active>, Message> {
    core.active()
}

/// アプリの中の知らせが押された。そのタブかタスクを画面に出す。
#[command(async)]
pub fn open_notice(core: State<Core>, id: &str) -> Result<(), Message> {
    core.open_notice(id)
}

/// 通知の許可を変える、システム設定の画面を開く。
#[command]
pub fn open_notice_settings(core: State<Core>) {
    core.open_notice_settings();
}

/// どのフォルダも読めるようにする（フルディスクアクセス）、システム設定の画面を開く。
#[command]
pub fn open_access_settings(core: State<Core>) {
    core.open_access_settings();
}

/// 外から頼まれた、画面で選ぶプロジェクト。1 度だけ返す。
#[command]
pub fn wanted_project(core: State<Core>) -> Option<ProjectId> {
    core.take_wanted()
}

/// 外のターミナルのための、CLI のリンク。
#[command]
pub fn command_link(core: State<Core>) -> CommandLink {
    core.command_link()
}

/// 置くか、外す。macOS がパスワードを聞くことがあるので、別のスレッドで待つ。
#[command]
pub async fn set_command_link(handle: AppHandle, on: bool) -> Result<CommandLink, Message> {
    spawn_blocking(move || handle.state::<Core>().set_command_link(on)).await.expect("set_command_link panicked")
}

/// 出力に書かれたもののうち、本当にあるファイルかフォルダ。`project_image` と同じ理由で、別のスレッドで動かす。
#[command]
pub async fn find_files(handle: AppHandle, task: TaskId, pane: u32, texts: Vec<String>) -> Result<Vec<bool>, Message> {
    let terminal = TerminalId { task, number: pane };
    spawn_blocking(move || handle.state::<Core>().find_files(terminal, &texts)).await.expect("find_files panicked")
}

/// 出力にあるリンク（URL かファイルのパス）を開く。`at` は、パスに付いていた行と桁。
#[command]
pub async fn open_link(handle: AppHandle, task: TaskId, pane: u32, link: String, at: Vec<u32>) -> Result<(), Message> {
    let terminal = TerminalId { task, number: pane };
    spawn_blocking(move || handle.state::<Core>().open_link(terminal, &link, &at)).await.expect("open_link panicked")
}

/// 出力は `screen` に、生のバイトのまま届く（JSON の数の配列にすると 4 倍近くに膨らむ）。
/// 描き直し（`Output::Redraw`）は "redraw" に続けて 2 つのバイト列で、シェルの終わりは "exit"、頼まれて止めたことは "stopped"、
/// シェルを持つプロセスごと無くなったことは "lost" で届く。
/// 起動は長く待つことがある（つながらないネットワーク上のフォルダなど）ので、ほかのコマンドと分け合わないスレッドで動かす。
#[command]
pub async fn open_terminal(
    handle: AppHandle,
    task: TaskId,
    pane: u32,
    size: Size,
    restart: bool,
    screen: Channel,
) -> Result<ListenerId, Message> {
    let listener = move |output: Output| {
        let bytes = |data: &[u8]| InvokeResponseBody::Raw(data.to_vec());
        let mark = |json: &str| InvokeResponseBody::Json(json.into());
        let messages = match output {
            Output::Redraw { seen, unseen } => vec![mark("\"redraw\""), bytes(seen), bytes(unseen)],
            Output::Data(data) => vec![bytes(data)],
            Output::Exit => vec![mark("\"exit\"")],
            Output::Stopped => vec![mark("\"stopped\"")],
            Output::Lost => vec![mark("\"lost\"")],
        };
        for message in messages {
            // 送れないのは、画面がもう無いとき
            let _ = screen.send(message);
        }
    };
    let terminal = TerminalId { task, number: pane };
    spawn_blocking(move || handle.state::<Core>().open_terminal(terminal, size, restart, Box::new(listener)))
        .await
        .expect("open_terminal panicked")
}

/// `drawn` は、画面が付いてから描き終えたバイト数。
#[command]
pub fn detach_terminal(core: State<Core>, listener: ListenerId, drawn: usize) {
    core.detach_terminal(listener, drawn);
}

/// 画面が、付いてから合計 `drawn` バイトまで描き終えた。
#[command]
pub fn terminal_drawn(core: State<Core>, listener: ListenerId, drawn: usize) {
    core.terminal_drawn(listener, drawn);
}

#[command]
pub fn write_terminal(core: State<Core>, listener: ListenerId, data: Vec<u8>, reply: bool) {
    core.write_terminal(listener, &data, reply);
}

#[command]
pub fn resize_terminal(core: State<Core>, listener: ListenerId, size: Size) {
    core.resize_terminal(listener, size);
}

/// 画面に開けた穴に、ブラウザーのページを置く。`over` は、穴の上に出している画面の部品。`covered` は、ダイアログなどを出している間。
#[command]
pub fn place_pages(core: State<Core>, holes: Vec<Hole>, over: Vec<Rect>, covered: bool) {
    core.place_pages(&holes, &over, covered);
}

/// キーボードを、そのペインのページに渡す。無ければ、画面に戻す。
#[command]
pub fn focus_page(core: State<Core>, task: Option<TaskId>, pane: Option<u32>) {
    core.focus_page(task.zip(pane).map(|(task, pane)| PageId { task, pane }));
}

/// ページの中の道具を呼ぶ。返事を待つので、ほかのコマンドと分け合わないスレッドで動かす。
#[command]
pub async fn page_tool(
    handle: AppHandle,
    task: TaskId,
    pane: u32,
    name: String,
    args: Value,
) -> Result<Value, Message> {
    let page = PageId { task, pane };
    spawn_blocking(move || handle.state::<Core>().page_tool(page, &name, args)).await.expect("page_tool panicked")
}

/// ページの見えている所か、その中の `area` を撮る。
#[command]
pub async fn shoot_page(handle: AppHandle, task: TaskId, pane: u32, area: Option<Rect>) -> Result<Picture, Message> {
    let page = PageId { task, pane };
    spawn_blocking(move || handle.state::<Core>().shoot_page(page, area)).await.expect("shoot_page panicked")
}

/// リンクの先のページの、題と説明と画像。分からなければ None。
#[command]
pub async fn link_preview(handle: AppHandle, url: String) -> Option<LinkPreview> {
    spawn_blocking(move || handle.state::<Core>().link_preview(&url)).await.expect("link_preview panicked")
}

/// 動画の 1 コマ（画面に出せる URL）。
#[command]
pub async fn page_frame(handle: AppHandle, task: TaskId, pane: u32) -> Result<String, Message> {
    let page = PageId { task, pane };
    spawn_blocking(move || handle.state::<Core>().page_frame(page)).await.expect("page_frame panicked")
}

/// 録ったもの（MP4）を、ファイルにする。返すのは、置いた所。
#[command(async)]
pub fn keep_recording(core: State<Core>, request: Request) -> Result<String, Message> {
    let InvokeBody::Raw(movie) = request.body() else {
        return Err(phrases::error_page_file(Arg::Text(String::new())));
    };
    core.keep_recording(movie)
}

/// 書き込んだ画像（PNG）を、ファイルにする。
#[command(async)]
pub fn keep_picture(core: State<Core>, request: Request) -> Result<Picture, Message> {
    let InvokeBody::Raw(png) = request.body() else { return Err(phrases::error_page_file(Arg::Text(String::new()))) };
    core.keep_picture(png)
}

/// 会話に画面を付ける。今の状態と最後のほうのやり取りが最初に、続けて変わったものが、`screen` に届く（形は `chat::Change`）。
/// `within` は、見るサブエージェントの番号。会話そのものなら None。
#[command(async)]
pub fn listen_chat(
    core: State<Core>,
    chat: ChatId,
    within: Option<u32>,
    screen: Channel,
) -> Result<chat::ListenerId, Message> {
    let listener = move |change: &Change| {
        let change = serde_json::to_string(change).expect("plain data");
        // 送れないのは、画面がもう無いとき
        let _ = screen.send(InvokeResponseBody::Json(change));
    };
    core.listen_chat(chat, within, Box::new(listener))
}

#[command(async)]
pub fn leave_chat(core: State<Core>, chat: ChatId, listener: chat::ListenerId) {
    core.leave_chat(chat, listener);
}

/// `before` 番より前のやり取りを、新しいほうから 1 画面分。`within` は、見るサブエージェントの番号。
#[command(async)]
pub fn chat_items(core: State<Core>, chat: ChatId, within: Option<u32>, before: u32) -> Result<Vec<Numbered>, Message> {
    core.chat_items(chat, within, before)
}

/// `text` が入っているかもしれないやり取り。
#[command(async)]
pub fn search_chat(core: State<Core>, chat: ChatId, text: &str) -> Result<Vec<Numbered>, Message> {
    core.search_chat(chat, text)
}

/// 道具の呼び出しの中身（渡したものと、返ってきたもの）。
#[command(async)]
pub fn chat_detail(core: State<Core>, chat: ChatId, number: u32) -> Result<Option<Detail>, Message> {
    core.chat_detail(chat, number)
}

/// 前に送った指示を、`before` 番より前から、新しいほうを 1 回分。
#[command(async)]
pub fn sent_prompts(core: State<Core>, chat: ChatId, before: u32) -> Result<Vec<Numbered>, Message> {
    core.sent_prompts(chat, before)
}

/// 書きかけの文を覚える。
#[command(async)]
pub fn keep_chat_draft(core: State<Core>, chat: ChatId, text: &str) -> Result<(), Message> {
    core.keep_chat_draft(chat, text)
}

/// 書きかけの指示を送る。`now` は、作業の途中でも、すぐに渡す。`instead` は、断る許可の確認（やり取りの番号）。
#[command(async)]
pub fn send_chat_draft(
    core: State<Core>,
    chat: ChatId,
    text: &str,
    now: bool,
    instead: Option<u32>,
) -> Result<(), Message> {
    core.send_chat_draft(chat, text, instead.map_or(if now { Way::Now } else { Way::Queue }, Way::Instead))
}

/// 書きかけの指示を、付けたものごと取っておく。
#[command(async)]
pub fn shelve_draft(core: State<Core>, chat: ChatId, text: &str) -> Result<(), Message> {
    core.shelve_draft(chat, text)
}

/// 取っておいた `at` 番目を戻し、その文を返す。
#[command(async)]
pub fn unshelve_draft(core: State<Core>, chat: ChatId, at: usize, text: &str) -> Result<String, Message> {
    core.unshelve_draft(chat, at, text)
}

/// 書きかけの指示を、いくつかのエージェントに送る。相手ごとのタスクは、返事をした後も、裏で用意が続く。
#[command]
pub async fn send_to_many(
    handle: AppHandle,
    chat: ChatId,
    text: String,
    agents: Vec<String>,
) -> Result<Vec<TaskId>, Message> {
    let send = move || {
        let tasks: Vec<_> =
            handle.state::<Core>().send_to_many(chat, &text, &agents)?.into_iter().map(|task| task.id).collect();
        tasks.iter().for_each(|task| make_task(&handle, *task, false));
        Ok(tasks)
    };
    spawn_blocking(send).await.expect("send_to_many panicked")
}

/// タスクが今いるブランチ。
#[command(async)]
pub fn current_branch(core: State<Core>, task: TaskId) -> Option<String> {
    core.current_branch(task)
}

/// 書きかけの指示に、ファイルかフォルダ（絶対パス）を付ける。画像の変換に時間がかかるので、別のスレッドで動かす。
#[command]
pub async fn attach_files(handle: AppHandle, chat: ChatId, paths: Vec<String>) -> Result<(), Message> {
    spawn_blocking(move || handle.state::<Core>().attach_files(chat, &paths)).await.expect("attach_files panicked")
}

/// 書きかけの指示に、ファイルになっていない画像（base64）を付ける。
#[command]
pub async fn attach_image(handle: AppHandle, chat: ChatId, name: String, data: String) -> Result<(), Message> {
    let attach = move || handle.state::<Core>().attach_image(chat, name, &data);
    spawn_blocking(attach).await.expect("attach_image panicked")
}

/// 付けるファイルを選んでもらう。選ばずに閉じたら空。
#[command(async)]
pub fn choose_attachments(handle: AppHandle) -> Vec<String> {
    let files = handle.dialog().file().blocking_pick_files().unwrap_or_default();
    files.iter().map(ToString::to_string).collect()
}

#[command(async)]
pub fn detach(core: State<Core>, chat: ChatId, id: u32) -> Result<(), Message> {
    core.detach(chat, id)
}

/// 付けた、抜き出した文。
#[command(async)]
pub fn attached_text(core: State<Core>, chat: ChatId, id: u32) -> Result<Option<String>, Message> {
    core.attached_text(chat, id)
}

/// 付けた、抜き出した文のコメントを変える。
#[command(async)]
pub fn annotate(core: State<Core>, chat: ChatId, id: u32, note: &str) -> Result<(), Message> {
    core.annotate(chat, id, note)
}

/// 秘密の値を、場所だけを渡すファイルにして、書きかけの指示に付ける。
#[command(async)]
pub fn attach_secret(core: State<Core>, chat: ChatId, name: &str, value: &str) -> Result<(), Message> {
    core.attach_secret(chat, name, value)
}

/// エージェントに頼まれた秘密の値を渡す。断るなら `value` は無し。
#[command(async)]
pub fn answer_secret(core: State<Core>, chat: ChatId, id: u64, value: Option<String>) -> Result<(), Message> {
    core.answer_secret(chat, id, value.as_deref())
}

/// 付けた画像の URL。
#[command(async)]
pub fn attached_image(core: State<Core>, chat: ChatId, id: u32, small: bool) -> Result<Option<String>, Message> {
    core.attached_image(chat, id, small)
}

/// エージェントが動いていなければ、動かす。
#[command(async)]
pub fn wake_chat(core: State<Core>, chat: ChatId) -> Result<(), Message> {
    core.wake_chat(chat)
}

/// 会話を戻すと変わるファイル。作業フォルダの記録が無ければ None。`number` は、どの指示の前まで戻すか。None なら、前に戻したのを、元に戻す。
#[command]
pub async fn plan_chat(handle: AppHandle, chat: ChatId, number: Option<u32>) -> Result<Option<chat::Plan>, Message> {
    spawn_blocking(move || handle.state::<Core>().plan_chat(chat, number)).await.expect("plan_chat panicked")
}

/// 会話を戻す。`files` は、一緒に戻すファイル、`seen` は、それを決めたときの様子（`chat::Plan::seen`）。
#[command]
pub async fn move_chat(
    handle: AppHandle,
    chat: ChatId,
    number: Option<u32>,
    files: Vec<String>,
    seen: String,
) -> Result<Moved, Message> {
    let go = move || handle.state::<Core>().move_chat(chat, number, &files, &seen);
    spawn_blocking(go).await.expect("move_chat panicked")
}

/// 契約の枠を使い切った会話を、枠が戻ったら続けるか、続けないか。
#[command(async)]
pub fn wait_for_quota(core: State<Core>, chat: ChatId, on: bool) -> Result<(), Message> {
    core.wait_for_quota(chat, on)
}

/// 利用者が、待っている指示を直している間、送らずに待つ。None なら、直すのをやめた。
#[command(async)]
pub fn hold_waiting(core: State<Core>, chat: ChatId, id: Option<u64>) -> Result<(), Message> {
    core.hold_waiting(chat, id)
}

/// 前の版で開いたターミナルを全部、中の作業ごと止める。
#[command(async)]
pub fn replace_terminals(core: State<Core>) -> Result<(), Message> {
    core.replace_terminals()
}

/// 新しい版を確かめられるビルドか。
#[command]
pub fn can_update(app: AppHandle) -> bool {
    update::possible(app.config())
}

/// 今より新しい版。無ければ None。
#[command]
pub async fn check_update(handle: AppHandle) -> Result<Option<String>, Message> {
    update::check(&handle).await
}

/// 見つけた版をダウンロードして入れ替え、開き直す。`progress` には、済んだ割合（%）が届く。
#[command]
pub async fn install_update(handle: AppHandle, progress: Channel<u64>) -> Result<(), Message> {
    update::install(handle, progress).await
}

/// ダウンロードをやめる。`install_update` は、何もせずに終わる。
#[command]
pub fn cancel_update() {
    update::cancel();
}
