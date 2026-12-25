//! 責務の crate のエラーを、文言の表の文にする対応表。
//! OS などが返した英語の説明は、画面に出さずログに残す（利用者が書いたファイルの間違いを除く）。

use std::{
    path::Path,
    sync::{Mutex, PoisonError},
};

use adapter_terminal_host::HostError;
use browser::{Asking, Miss, Problem, Question};
use changes::ChangeError;
use chat::{ChatError, ChatId};
use files::FileError;
use kernel::{Arg, Message, StoreError};
use open::OpenError;
use shortcut::Refused;
use task::{TaskError, WorktreeError};
use terminal::PtyError;

use crate::phrases;

pub fn task_error(e: TaskError) -> Message {
    match e {
        TaskError::BlankTitle => phrases::error_task_title_blank(),
        TaskError::UnknownTask => phrases::error_task_unknown(),
        TaskError::UnknownProject(project) => phrases::error_project_unknown(Arg::Number(project.0)),
        TaskError::LongNote => phrases::error_task_note(),
        TaskError::WrongParent => phrases::error_task_parent(),
        TaskError::UnusableImage(path) => phrases::error_project_icon(Arg::Text(path)),
        TaskError::Making => phrases::error_task_making(),
        TaskError::Housed(folder) => phrases::error_task_housed(Arg::Text(folder)),
        TaskError::KnownProject(path) => phrases::error_project_known(Arg::Text(path)),
        TaskError::NotLoose => phrases::error_task_not_scratch(),
        TaskError::Worktree(e) => worktree_error(e),
        TaskError::Store(e) => store_error(e),
    }
}

fn worktree_error(e: WorktreeError) -> Message {
    match e {
        WorktreeError::Unavailable => phrases::error_worktree_unavailable(),
        WorktreeError::BranchName(name) => phrases::error_worktree_branch_name(Arg::Text(name)),
        WorktreeError::BranchTaken(name) => phrases::error_worktree_branch_taken(Arg::Text(name)),
        WorktreeError::BranchInUse(folder) => phrases::error_worktree_branch_in_use(Arg::Text(folder)),
        WorktreeError::UnknownBase(name) => phrases::error_worktree_base(Arg::Text(name)),
        WorktreeError::NotCommitted(folder) => phrases::error_worktree_not_committed(Arg::Text(folder)),
        WorktreeError::Stopped => phrases::error_task_stopped(),
        WorktreeError::Changed(folder) => phrases::error_worktree_changed(Arg::Text(folder)),
        WorktreeError::Detached(folder) => phrases::error_worktree_detached(Arg::Text(folder)),
        WorktreeError::Nested(folder) => phrases::error_worktree_nested(Arg::Text(folder)),
        WorktreeError::Submodule(folder) => phrases::error_worktree_submodule(Arg::Text(folder)),
        WorktreeError::Pinned(folder) => phrases::error_worktree_pinned(Arg::Text(folder)),
        WorktreeError::Away(folder) => phrases::error_worktree_away(Arg::Text(folder)),
        WorktreeError::Failed(detail) => {
            log::error!("could not make a worktree: {detail}");
            phrases::error_worktree_failed()
        }
        WorktreeError::Stuck { folder, detail } => {
            log::error!("could not remove a worktree: {detail}");
            phrases::error_worktree_stuck(Arg::Text(folder))
        }
    }
}

/// git とフックが出したものは、直すのが利用者なので、見せる。
pub fn change_error(e: ChangeError) -> Message {
    match e {
        ChangeError::Unmanaged => phrases::error_change_unmanaged(),
        ChangeError::Locked(path) => phrases::error_change_locked(Arg::Text(path)),
        ChangeError::Doing => phrases::error_change_doing(),
        ChangeError::Moved => phrases::error_change_moved(),
        ChangeError::Stopped => phrases::error_change_stopped(),
        ChangeError::Nothing => phrases::error_change_nothing(),
        ChangeError::Nameless => phrases::error_change_nameless(),
        ChangeError::Behind => phrases::error_change_behind(),
        ChangeError::NoRemote => phrases::error_change_no_remote(),
        ChangeError::Conflicted => phrases::error_change_conflicted(),
        ChangeError::Dirty => phrases::error_change_dirty(),
        ChangeError::Detached => phrases::error_change_detached(),
        ChangeError::Binary => phrases::error_change_binary(),
        ChangeError::NoBase => phrases::error_change_no_base(),
        ChangeError::Unknown(name) => phrases::error_change_unknown(Arg::Text(name)),
        ChangeError::BranchName(name) => phrases::error_worktree_branch_name(Arg::Text(name)),
        ChangeError::BranchTaken(name) => phrases::error_worktree_branch_taken(Arg::Text(name)),
        ChangeError::Applied => phrases::error_change_applied(),
        ChangeError::Alone(count) => phrases::error_change_alone(Arg::Number(count.into())),
        ChangeError::Overlaps(files) => phrases::error_change_overlaps(Arg::Text(files)),
        ChangeError::Failed(said) => phrases::error_change_failed(Arg::Text(said)),
    }
}

pub fn chat_error(e: ChatError, chat: ChatId) -> Message {
    match e {
        ChatError::Unknown => phrases::error_chat_unknown(Arg::Text(chat.0.to_string())),
        ChatError::Blank => phrases::error_chat_blank(),
        ChatError::NotAsking => phrases::error_chat_not_asking(),
        ChatError::Answer => phrases::error_chat_answer(),
        ChatError::Option => phrases::error_chat_value(),
        ChatError::NotWaiting => phrases::error_chat_not_waiting(),
        ChatError::Busy => phrases::error_chat_busy(),
        ChatError::Unable => phrases::error_chat_unable(),
        ChatError::Unrecorded => phrases::error_chat_unrecorded(),
        ChatError::Stale => phrases::error_chat_stale(),
        ChatError::TooMany => phrases::error_chat_too_many(Arg::Number(chat::MOST as i64)),
        ChatError::NotShelved => phrases::error_chat_not_shelved(),
        ChatError::TooLong => phrases::error_chat_too_long(Arg::Number((chat::LONG / 1024 / 1024) as i64)),
        ChatError::TooLarge => phrases::error_chat_too_large(Arg::Number((chat::TOTAL / 1024 / 1024) as i64)),
        ChatError::Store(e) => store_error(e),
    }
}

pub fn store_error(e: StoreError) -> Message {
    match e {
        StoreError::InUse => phrases::error_store_in_use(),
        StoreError::Newer => phrases::error_store_newer(),
        StoreError::Full => phrases::error_store_full(),
        StoreError::Failed(detail) => {
            // 毎秒読むものがある。同じ失敗が続く間は 1 回だけ残す（ほかの記録が押し流される）
            static LAST: Mutex<String> = Mutex::new(String::new());
            let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
            if *last != detail {
                log::error!("store failed: {detail}");
                *last = detail;
            }
            phrases::error_store_failed()
        }
    }
}

/// データを開けなかったとき。壊れていれば直すのは利用者なので、場所も見せる。
pub fn open_store_error(e: StoreError, path: &Path) -> Message {
    match e {
        StoreError::Failed(_) => {
            store_error(e);
            phrases::error_store_open(Arg::Text(path.display().to_string()))
        }
        e => store_error(e),
    }
}

pub fn settings_error(e: StoreError, path: &Path) -> Message {
    let detail = if let StoreError::Failed(detail) = e { detail } else { format!("{e:?}") };
    // 2 行目からは、書き間違えた行そのもの。トークンなどが入っていることがある
    log::error!("settings failed: {}", detail.lines().next().unwrap_or_default());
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

pub fn file_error(e: FileError) -> Message {
    match e {
        FileError::Outside(path) => phrases::error_file_outside(Arg::Text(path)),
        FileError::Missing(path) => phrases::error_file_missing(Arg::Text(path)),
        FileError::Denied(path) => phrases::error_file_denied(Arg::Text(path)),
        FileError::Taken(path) => phrases::error_file_taken(Arg::Text(path)),
        FileError::Changed(path) => phrases::error_file_changed(Arg::Text(path)),
        FileError::Used(path) => phrases::error_file_used(Arg::Text(path)),
        FileError::Unwritable { letter, encoding } => {
            phrases::error_file_letter(Arg::Text(encoding), Arg::Text(letter.into()))
        }
        FileError::Full => phrases::error_store_full(),
        FileError::Failed { path, detail } => {
            log::error!("could not use a file: {detail}");
            phrases::error_file_failed(Arg::Text(path))
        }
    }
}

pub fn stop_error(e: std::io::Error) -> Message {
    log::error!("terminal host did not stop: {e}");
    phrases::error_terminal_stop()
}

pub fn shortcut_error(e: Refused) -> Message {
    match e {
        Refused::Unreadable(text) => phrases::error_shortcut_unreadable(Arg::Text(text)),
        Refused::Input(keys) => phrases::error_shortcut_input(Arg::Text(keys.symbols())),
        Refused::System(keys) => phrases::error_shortcut_system(Arg::Text(keys.symbols())),
        Refused::Taken { keys, by } => phrases::error_shortcut_taken(Arg::Text(by), Arg::Text(keys.symbols())),
    }
}

pub fn open_error(e: OpenError) -> Message {
    if let OpenError::Failed(detail) = e {
        log::error!("open failed: {detail}");
    }
    phrases::error_link()
}

/// ページにさせられなかった理由。中に入る文字は、ページが決めたもの。
pub fn page_miss(miss: Miss) -> Message {
    let short = |text: String| Arg::Text(text.replace(char::is_control, " ").chars().take(300).collect());
    match miss {
        Miss::Asking(Asking { question, site, text, .. }) => match question {
            Question::Alert | Question::Confirm | Question::Prompt => {
                phrases::error_page_asking(short(site), short(text))
            }
            Question::Login => phrases::error_page_asking_login(short(site)),
            Question::App | Question::Camera | Question::Microphone | Question::Both => {
                phrases::error_page_asking_wish(short(site))
            }
        },
        Miss::Gone => phrases::error_page_gone(),
        Miss::Nothing => phrases::error_page_nothing(),
        Miss::Selector => phrases::error_page_selector(),
        Miss::Hidden => phrases::error_page_hidden(),
        Miss::Disabled => phrases::error_page_disabled(),
        Miss::Untypable => phrases::error_page_untypable(),
        Miss::Fileless => phrases::error_page_fileless(),
        Miss::Filing => phrases::error_page_filing(),
        Miss::Native => phrases::error_page_native(),
        Miss::Far => phrases::error_page_far(),
        Miss::Choice => phrases::error_page_choice(),
        Miss::Covered(over) => phrases::error_page_covered(short(over)),
        Miss::Key => phrases::error_page_key(),
        Miss::Silent => phrases::error_page_silent(),
        Miss::Script(why) => phrases::error_page_script(short(why)),
    }
}

/// ページを開けない理由。
pub fn page_error(problem: Problem) -> Message {
    match problem {
        Problem::Address => phrases::browser_problem_address(),
        Problem::Unknown => phrases::browser_problem_unknown(),
        Problem::Refused => phrases::browser_problem_refused(),
        Problem::Offline => phrases::browser_problem_offline(),
        Problem::Timeout => phrases::browser_problem_timeout(),
        Problem::Certificate => phrases::browser_problem_certificate(),
        Problem::Crashed => phrases::browser_problem_crashed(),
        Problem::Failed(detail) => {
            log::error!("could not open a page: {detail}");
            phrases::browser_problem_failed()
        }
    }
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
