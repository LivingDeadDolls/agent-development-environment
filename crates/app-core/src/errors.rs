//! 責務の crate のエラーを、文言の表の文にする対応表。
//! OS などが返した英語の説明は、画面に出さずログに残す（利用者が書いたファイルの間違いを除く）。

use std::path::Path;

use adapter_terminal_host::HostError;
use kernel::{Arg, Message, StoreError};
use open::OpenError;
use task::TaskError;
use terminal::PtyError;

use crate::phrases;

pub fn task_error(e: TaskError) -> Message {
    match e {
        TaskError::BlankTitle => phrases::error_task_title_blank(),
        TaskError::UnknownTask => phrases::error_task_unknown(),
        TaskError::Store(e) => store_error(e),
    }
}

pub fn store_error(e: StoreError) -> Message {
    match e {
        StoreError::InUse => phrases::error_store_in_use(),
        StoreError::Newer => phrases::error_store_newer(),
        StoreError::Failed(detail) => {
            log::error!("store failed: {detail}");
            phrases::error_store_failed()
        }
    }
}

pub fn settings_error(e: StoreError, path: &Path) -> Message {
    log::error!("settings failed: {e:?}");
    let detail = if let StoreError::Failed(detail) = e { detail } else { String::new() };
    // 直すのは利用者なので、どの行の何が違うかも見せる
    phrases::error_settings(Arg::Text(detail.trim_end().into()), Arg::Text(path.display().to_string()))
}

pub fn host_error(e: HostError<Message>) -> Message {
    match e {
        HostError::Folder(e) => e,
        HostError::Pty(e) => pty_error(e),
        HostError::OtherVersion { running } => phrases::error_terminal_version(Arg::Number(running as i64)),
        HostError::Lost(detail) => {
            log::error!("terminal host lost: {detail}");
            phrases::error_terminal_lost()
        }
    }
}

pub fn stop_error(e: std::io::Error) -> Message {
    log::error!("terminal host did not stop: {e}");
    phrases::error_terminal_stop()
}

pub fn open_error(e: OpenError) -> Message {
    if let OpenError::Failed(detail) = e {
        log::error!("open failed: {detail}");
    }
    phrases::error_link()
}

fn pty_error(e: PtyError) -> Message {
    match e {
        PtyError::FolderMissing(path) => phrases::error_project_folder_missing(Arg::Text(path)),
        PtyError::Failed(detail) => {
            log::error!("terminal failed: {detail}");
            phrases::error_terminal_failed()
        }
    }
}
