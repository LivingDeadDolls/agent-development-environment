//! 利用者がエージェントに渡す、鍵やパスワードなどの値を、短い間だけファイルに置く。

use std::{
    fs::{self, OpenOptions, Permissions},
    io::{self, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
    time::{Duration, Instant},
};

/// 置いておく時間。
const LIFE: Duration = Duration::from_secs(24 * 60 * 60);
/// 時間の過ぎたものを、調べ直すまでの間。
const SWEEP: Duration = Duration::from_secs(10 * 60);
/// 名前の長さの上限（文字）。
const NAME: usize = 64;

/// 値を置くフォルダ。利用者だけが読める。
pub struct SecretFiles {
    pub folder: PathBuf,
    /// 最後に片付けた時刻
    swept: Mutex<Option<Instant>>,
}

/// ファイルの名前にする。コマンドの中に書いても、別の意味にならない文字だけを残す。
fn file_name(name: &str) -> String {
    let safe = |c: char| if c.is_ascii_alphanumeric() || matches!(c, '_' | '-') { c } else { '_' };
    let name: String = name.trim().chars().take(NAME).map(safe).collect();
    if name.is_empty() || name.starts_with('-') { format!("SECRET{name}") } else { name }
}

impl SecretFiles {
    pub fn new(folder: PathBuf) -> Self {
        Self { folder, swept: Mutex::default() }
    }

    /// 時間の過ぎたものを消す。何度呼んでも、調べるのは 10 分に 1 回。
    pub fn sweep(&self) {
        let mut swept = self.swept.lock().unwrap_or_else(PoisonError::into_inner);
        if swept.is_none_or(|at| at.elapsed() > SWEEP) {
            *swept = Some(Instant::now());
            self.values();
        }
    }

    /// 値を書き、その場所を返す。1 つずつ別のフォルダに置くので、同じ名前でも重ならない。
    pub fn put(&self, name: &str, value: &str) -> io::Result<PathBuf> {
        fs::DirBuilder::new().recursive(true).mode(0o700).create(&self.folder)?;
        let own =
            tempfile::Builder::new().permissions(Permissions::from_mode(0o700)).prefix("").tempdir_in(&self.folder)?;
        let path = own.path().join(file_name(name));
        OpenOptions::new().write(true).create_new(true).mode(0o600).open(&path)?.write_all(value.as_bytes())?;
        let _ = own.keep();
        Ok(path)
    }

    /// 今ある値の全部。時間の過ぎたものは消す。
    pub fn values(&self) -> Vec<String> {
        let mut values = vec![];
        for own in fs::read_dir(&self.folder).into_iter().flatten().flatten() {
            let old = own
                .metadata()
                .and_then(|info| info.modified())
                .is_ok_and(|at| at.elapsed().is_ok_and(|age| age > LIFE));
            if old {
                let _ = fs::remove_dir_all(own.path());
                continue;
            }
            let files = fs::read_dir(own.path()).into_iter().flatten().flatten();
            values.extend(files.filter_map(|file| fs::read_to_string(file.path()).ok()));
        }
        values
    }

    /// ここに置いたものなら、消す。
    pub fn remove(&self, path: &Path) {
        if let Some(own) = path.parent().filter(|own| own.parent() == Some(&self.folder)) {
            let _ = fs::remove_dir_all(own);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{fs::FileTimes, time::SystemTime};

    use super::*;

    #[test]
    fn a_value_is_only_readable_by_the_user_and_goes_away_after_a_day() {
        let folder = tempfile::tempdir().unwrap();
        let secrets = SecretFiles::new(folder.path().join("secrets"));
        assert!(secrets.values().is_empty());
        let paths = ["a", "b", "c"].map(|value| secrets.put("API_KEY", value).unwrap());
        for path in &paths {
            assert_eq!(path.file_name().unwrap(), "API_KEY");
            for (at, mode) in [(path.as_path(), 0o600), (path.parent().unwrap(), 0o700), (&secrets.folder, 0o700)] {
                assert_eq!(fs::metadata(at).unwrap().permissions().mode() & 0o777, mode, "{at:?}");
            }
        }
        let sorted = || {
            let mut values = secrets.values();
            values.sort();
            values
        };
        assert_eq!(sorted(), ["a", "b", "c"]);
        secrets.remove(&paths[0]);
        let old = FileTimes::new().set_modified(SystemTime::now() - LIFE - Duration::from_secs(1));
        fs::File::open(paths[1].parent().unwrap()).unwrap().set_times(old).unwrap();
        secrets.sweep();
        assert!(!paths[1].exists());
        assert_eq!(sorted(), ["c"]);
        // ほかの場所のものは消さない
        let other = folder.path().join("keep/x");
        fs::create_dir_all(&other).unwrap();
        secrets.remove(&other);
        assert!(other.exists());
    }

    #[test]
    fn a_name_cannot_become_something_else_in_a_command() {
        for (name, expected) in [
            ("API_KEY", "API_KEY"),
            (" ../../x; rm -rf ~ ", "______x__rm_-rf__"),
            ("鍵", "_"),
            ("", "SECRET"),
            ("-rf", "SECRET-rf"),
        ] {
            assert_eq!(file_name(name), expected, "{name}");
        }
        assert_eq!(file_name(&"a".repeat(500)).len(), NAME);
    }
}
