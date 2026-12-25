//! 前の画面の控え。ホストごと終わった後（Mac の再起動、前の版のホストの入れ替え）に、新しいシェルの上に出すためのもの。
//! 書くのはホスト、読むのと、もう無いタブのものを消すのはアプリ。置くフォルダがあるかどうかが、残すかどうかのスイッチになる
//! （設定を変えると、動いているホストにもすぐに効く。前の版のアプリしかいなければ、残さない）。

use std::{
    fs::{self, DirBuilder, File, OpenOptions},
    io::{self, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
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

/// 残し始めるか、残すのをやめて、残っているものも消す。
pub fn switch(host: &Path, on: bool) -> io::Result<()> {
    if on {
        return DirBuilder::new().recursive(true).mode(0o700).create(folder(host));
    }
    match fs::remove_dir_all(folder(host)) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// 残すことになっているか。
pub fn is_on(host: &Path) -> bool {
    folder(host).is_dir()
}

/// 控え。無いか、何も出ていなかったら None。
pub fn read(host: &Path, terminal: TerminalId) -> Option<String> {
    fs::read_to_string(path(host, terminal)).ok().filter(|text| !text.is_empty())
}

pub fn write(host: &Path, terminal: TerminalId, text: &str) -> io::Result<()> {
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
