//! 前の画面の控え。ホストごと終わった後（Mac の再起動、前の版のホストの入れ替え）に、新しいシェルの上に出すためのもの。
//! 書くのはホスト、読むのと、もう無いタブのものを消すのはアプリ。

use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

use kernel::TaskId;
use terminal::TerminalId;

fn folder(host: &Path) -> PathBuf {
    host.join("screens")
}

fn path(host: &Path, TerminalId { task, number }: TerminalId) -> PathBuf {
    folder(host).join(format!("{}.{number}", task.0))
}

/// 控え。無いか、何も出ていなかったら None。
pub fn read(host: &Path, terminal: TerminalId) -> Option<String> {
    fs::read_to_string(path(host, terminal)).ok().filter(|text| !text.is_empty())
}

pub fn write(host: &Path, terminal: TerminalId, text: &str) -> io::Result<()> {
    fs::create_dir_all(folder(host))?;
    // 書いている途中で電源が切れても、前のものが残るように
    let half = folder(host).join("writing");
    // 出力には、鍵などが混ざっていることがある
    let mut file: File = OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&half)?;
    file.write_all(text.as_bytes())?;
    fs::rename(half, path(host, terminal))
}

/// 無ければ、何もしない。
pub fn remove(host: &Path, terminal: TerminalId) {
    let _ = fs::remove_file(path(host, terminal));
}

pub fn remove_task(host: &Path, task: TaskId) {
    let start = format!("{}.", task.0);
    for one in fs::read_dir(folder(host)).into_iter().flatten().flatten() {
        if one.file_name().to_string_lossy().starts_with(&start) {
            let _ = fs::remove_file(one.path());
        }
    }
}
