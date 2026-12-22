//! 失敗の記録をファイルに残す。Finder から起動したアプリでは、標準エラー出力はどこにも残らない。

use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    panic,
    path::{Path, PathBuf},
    sync::Mutex,
};

use log::{LevelFilter, Log, Metadata, Record};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

/// 1 つのファイルの大きさの目安。超えたら古いほうへ回すので、残るのは 2 つぶんまで。
const MAX: u64 = 1024 * 1024;

/// 記録を始める。`path` の隣に、1 つ前の分（`….old.txt`）も置く。2 回目からは何もしない。
pub fn init(path: &Path) {
    let file = LogFile { path: path.into(), turn: Mutex::default() };
    if log::set_boxed_logger(Box::new(file)).is_err() {
        return;
    }
    log::set_max_level(LevelFilter::Warn);
    let print = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        log::error!("{info}");
        print(info);
    }));
}

struct LogFile {
    path: PathBuf,
    turn: Mutex<()>,
}

impl LogFile {
    /// 毎回開き直す。書くのは失敗したときだけで、同時に起動した別のアプリが古いほうへ回しても、続きを書ける。
    fn write(&self, line: &str) -> io::Result<()> {
        let _turn = self.turn.lock().unwrap_or_else(|e| e.into_inner());
        if fs::metadata(&self.path).is_ok_and(|m| m.len() > MAX) {
            fs::rename(&self.path, self.path.with_extension("old.txt"))?;
        }
        if let Some(folder) = self.path.parent() {
            fs::create_dir_all(folder)?;
        }
        OpenOptions::new().create(true).append(true).open(&self.path)?.write_all(line.as_bytes())
    }
}

impl Log for LogFile {
    fn enabled(&self, _: &Metadata) -> bool {
        true
    }

    fn log(&self, record: &Record) {
        let now = OffsetDateTime::now_utc();
        let time = now.replace_nanosecond(0).unwrap_or(now).format(&Rfc3339).unwrap_or_default();
        let line = format!("{time} {} {}: {}\n", record.level(), record.target(), record.args());
        let _ = io::stderr().write_all(line.as_bytes());
        // 書けなくても、アプリは止めない。標準エラー出力には出ている
        let _ = self.write(&line);
    }

    fn flush(&self) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_added_and_the_file_never_grows_without_limit() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("new/log.txt");
        let log = LogFile { path: path.clone(), turn: Mutex::default() };
        let record = |text: &str| {
            let args = format_args!("{text}");
            log.log(&Record::builder().level(log::Level::Error).target("test").args(args).build());
        };
        record("first");
        record("second");
        let text = fs::read_to_string(&path).unwrap();
        assert_eq!(text.lines().count(), 2);
        assert!(text.lines().next().unwrap().ends_with("Z ERROR test: first"), "{text}");

        for _ in 0..3 {
            record(&"x".repeat(MAX as usize));
        }
        record("last");
        let old = fs::read_to_string(path.with_extension("old.txt")).unwrap();
        assert!(old.len() as u64 > MAX);
        assert_eq!(fs::read_to_string(&path).unwrap().lines().count(), 1);
        assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 2);
    }

    #[test]
    fn a_panic_is_recorded() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("log.txt");
        init(&path);
        let _ = std::thread::spawn(|| panic!("on purpose")).join();
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("on purpose") && text.contains("lib.rs"), "{text}");
    }
}
