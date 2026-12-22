//! 画面から呼ぶコマンド。中身は `Core` を呼ぶだけ。
//! `async` の無いものはメインスレッドで動く。ディスクやプロセスを待つものには付ける（待つ間、画面が固まる）。
//! 入力は順番が変わると困るので付けない。

use app_core::Core;
use kernel::{Message, TaskId};
use message::Layer;
use task::{Board, Project, ProjectId, Task};
use tauri::{
    AppHandle, Manager, State,
    async_runtime::spawn_blocking,
    command,
    ipc::{Channel, InvokeResponseBody},
};
use tauri_plugin_dialog::DialogExt;
use terminal::{ListenerId, Output, Size};

/// 起動に失敗していれば、その理由。画面が最初に一覧を読むときに受け取って表示する。
pub struct App(pub Result<Core, Message>);

impl App {
    pub fn core(&self) -> Result<&Core, Message> {
        self.0.as_ref().map_err(Clone::clone)
    }
}

#[command]
pub fn message_layers() -> Vec<Layer> {
    app_core::message_layers()
}

/// 画面で起きた、予期しないエラー。
#[command(async)]
pub fn log_error(message: &str) {
    log::error!(target: "ui", "{message}");
}

#[command(async)]
pub fn board(app: State<App>) -> Result<Board, Message> {
    app.core()?.board()
}

/// フォルダを選んでもらい、一覧に足す。選ばずに閉じたら None。
#[command(async)]
pub fn add_project(handle: AppHandle, app: State<App>) -> Result<Option<Project>, Message> {
    let core = app.core()?;
    let folder = handle.dialog().file().blocking_pick_folder();
    folder.map(|f| core.add_project(&f.to_string())).transpose()
}

/// 一覧に出す画像の URL。つながらないフォルダでは長く待つので、ほかのコマンドと分け合わないスレッドで動かす。
#[command]
pub async fn project_image(handle: AppHandle, project: ProjectId) -> Result<Option<String>, Message> {
    spawn_blocking(move || handle.state::<App>().core()?.project_image(project)).await.expect("project_image panicked")
}

#[command(async)]
pub fn add_task(app: State<App>, project: ProjectId, title: &str) -> Result<Task, Message> {
    app.core()?.add_task(project, title)
}

/// 付けた名前を返す。
#[command(async)]
pub fn rename_task(app: State<App>, task: TaskId, title: &str) -> Result<String, Message> {
    app.core()?.rename_task(task, title)
}

#[command(async)]
pub fn remove_task(app: State<App>, task: TaskId) -> Result<(), Message> {
    app.core()?.remove_task(task)
}

#[command(async)]
pub fn remove_project(app: State<App>, project: ProjectId) -> Result<(), Message> {
    app.core()?.remove_project(project)
}

/// 出力は `screen` に、生のバイトのまま届く（JSON の数の配列にすると 4 倍近くに膨らむ）。
/// 描き直し（`Output::Redraw`）は "redraw" に続けて 2 つのバイト列で、シェルの終わりは "exit" で届く。
/// 起動は長く待つことがある（つながらないネットワーク上のフォルダなど）ので、ほかのコマンドと分け合わないスレッドで動かす。
#[command]
pub async fn open_terminal(
    handle: AppHandle,
    task: TaskId,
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
        };
        for message in messages {
            // 送れないのは、画面がもう無いとき
            let _ = screen.send(message);
        }
    };
    spawn_blocking(move || handle.state::<App>().core()?.open_terminal(task, size, restart, Box::new(listener)))
        .await
        .expect("open_terminal panicked")
}

/// `drawn` は、画面が付いてから描き終えたバイト数。
#[command]
pub fn detach_terminal(app: State<App>, listener: ListenerId, drawn: usize) -> Result<(), Message> {
    app.core()?.detach_terminal(listener, drawn);
    Ok(())
}

/// 画面が、付いてから合計 `drawn` バイトまで描き終えた。
#[command]
pub fn terminal_drawn(app: State<App>, listener: ListenerId, drawn: usize) -> Result<(), Message> {
    app.core()?.terminal_drawn(listener, drawn);
    Ok(())
}

#[command]
pub fn write_terminal(app: State<App>, task: TaskId, data: Vec<u8>) -> Result<(), Message> {
    app.core()?.write_terminal(task, &data);
    Ok(())
}

#[command]
pub fn resize_terminal(app: State<App>, task: TaskId, size: Size) -> Result<(), Message> {
    app.core()?.resize_terminal(task, size);
    Ok(())
}

/// 全部のターミナルを、中の作業ごと止める。
#[command(async)]
pub fn stop_terminals(app: State<App>) -> Result<(), Message> {
    app.core()?.stop_terminals()
}
