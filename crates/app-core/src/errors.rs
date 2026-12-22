//! 責務の crate のエラーを、文言の表の文にする対応表。
//! OS などが返した英語の説明は、画面に出さずログに残す。

use kernel::{Arg, Message};
use task::{StoreError, TaskError};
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
        StoreError::Newer => phrases::error_store_newer(),
        StoreError::Failed(detail) => {
            log::error!("store failed: {detail}");
            phrases::error_store_failed()
        }
    }
}

pub fn pty_error(e: PtyError) -> Message {
    match e {
        PtyError::FolderMissing(path) => phrases::error_folder_missing(Arg::Text(path)),
        PtyError::Failed(detail) => {
            log::error!("terminal failed: {detail}");
            phrases::error_terminal_failed()
        }
    }
}
