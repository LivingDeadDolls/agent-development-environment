//! 画面から呼ぶコマンド。中身は `Core` を呼ぶだけ。

use app_core::Core;
use kernel::{Message, TaskId};
use message::Layer;
use task::{Board, ProjectId};
use tauri::{
    AppHandle, State, command,
    ipc::{Channel, InvokeResponseBody},
};
use tauri_plugin_dialog::DialogExt;
use terminal::{ListenerId, Output, Size};

/// 起動に失敗していれば、その理由。画面が最初に一覧を読むときに受け取って表示する。
pub struct App(pub Result<Core, Message>);

impl App {
    fn core(&self) -> Result<&Core, Message> {
        self.0.as_ref().map_err(Clone::clone)
    }
}

#[command]
pub fn message_layers() -> Vec<Layer> {
    app_core::message_layers()
}

#[command]
pub fn board(app: State<App>) -> Result<Board, Message> {
    app.core()?.board()
}

/// フォルダを選んでもらい、一覧に足す。選ばずに閉じたら None。
/// 閉じるまで待つので、画面を止めないように別のスレッドで動かす。
#[command(async)]
pub fn add_project(handle: AppHandle, app: State<App>) -> Result<Option<ProjectId>, Message> {
    let core = app.core()?;
    let folder = handle.dialog().file().blocking_pick_folder();
    folder.map(|f| core.add_project(&f.to_string())).transpose()
}

#[command]
pub fn add_task(app: State<App>, project: ProjectId, title: &str) -> Result<TaskId, Message> {
    app.core()?.add_task(project, title)
}

/// 出力は `screen` に、生のバイトのまま届く（JSON の数の配列にすると 4 倍近くに膨らむ）。
/// シェルが終わったら null が届く。
#[command]
pub fn open_terminal(app: State<App>, task: TaskId, size: Size, screen: Channel) -> Result<ListenerId, Message> {
    let listener = move |output: Output| {
        // 送れないのは、画面がもう無いとき
        let _ = screen.send(match output {
            Output::Data(data) => InvokeResponseBody::Raw(data.to_vec()),
            Output::Exit => InvokeResponseBody::Json("null".into()),
        });
    };
    app.core()?.open_terminal(task, size, Box::new(listener))
}

#[command]
pub fn detach_terminal(app: State<App>, task: TaskId, listener: ListenerId) -> Result<(), Message> {
    app.core()?.detach_terminal(task, listener);
    Ok(())
}

#[command]
pub fn write_terminal(app: State<App>, task: TaskId, data: &str) -> Result<(), Message> {
    app.core()?.write_terminal(task, data);
    Ok(())
}

#[command]
pub fn resize_terminal(app: State<App>, task: TaskId, size: Size) -> Result<(), Message> {
    app.core()?.resize_terminal(task, size);
    Ok(())
}
