//! 設定ファイルを読み書きする。

use std::{
    fs,
    io::{self, Write},
    path::PathBuf,
};

use config::ConfigFile;
use kernel::StoreError;

/// 設定ファイルの場所。
pub struct TomlFile(pub PathBuf);

fn failed(e: io::Error) -> StoreError {
    StoreError::Failed(e.to_string())
}

impl TomlFile {
    /// リンクの先が無い（外付けディスクが外れているなど）。まだ無いファイルとして扱うと、黙って既定の設定になり、
    /// 次に保存したときに、リンクが消える。
    fn dangling(&self) -> bool {
        self.0.is_symlink() && !self.0.exists()
    }
}

impl ConfigFile for TomlFile {
    fn read(&self) -> Result<String, StoreError> {
        match fs::read_to_string(&self.0) {
            Err(e) if e.kind() == io::ErrorKind::NotFound && !self.dangling() => Ok(String::new()),
            read => read.map_err(failed),
        }
    }

    fn write(&self, text: &str) -> Result<(), StoreError> {
        let path = match fs::canonicalize(&self.0) {
            Err(e) if self.dangling() => return Err(failed(e)),
            path => path.unwrap_or_else(|_| self.0.clone()),
        };
        let folder = path.parent().ok_or_else(|| failed(io::ErrorKind::InvalidInput.into()))?;
        fs::create_dir_all(folder).map_err(failed)?;
        // リンク先で、同じ名前の別のファイルを消さないように、毎回新しい名前で作る
        let mut new = tempfile::NamedTempFile::new_in(folder).map_err(failed)?;
        // 本人だけが読めるようにしてあるものを、付け替えて緩めない。権限の無い所（ネットワークの先など）では、そのまま続ける
        if let Ok(old) = fs::metadata(&path) {
            let _ = new.as_file().set_permissions(old.permissions());
        }
        // 付け替える前に、ディスクに書き終える。電源が落ちたときに、空のファイルが残らないように
        new.write_all(text.as_bytes()).map_err(failed)?;
        match new.as_file().sync_all() {
            // ネットワークの先など、待つ手段が無い所がある（ENOTSUP・ENOTTY・EINVAL）
            Err(e) if matches!(e.raw_os_error(), Some(45 | 25 | 22)) => {}
            done => done.map_err(failed)?,
        }
        new.persist(path).map(drop).map_err(|e| failed(e.error))
    }
}

#[cfg(test)]
mod tests {
    use std::{fs::Permissions, os::unix::fs::PermissionsExt};

    use super::*;

    #[test]
    fn a_missing_file_is_empty_and_a_link_stays_a_link() {
        let folder = tempfile::tempdir().unwrap();
        let (link, real) = (folder.path().join("new/config.toml"), folder.path().join("prefs.conf"));
        let file = TomlFile(link.clone());
        assert_eq!(file.read(), Ok(String::new()));
        file.write("a = 1\n").unwrap();
        assert_eq!(file.read(), Ok("a = 1\n".into()));
        fs::rename(&link, &real).unwrap();
        std::os::unix::fs::symlink(&real, &link).unwrap();
        file.write("a = 2\n").unwrap();
        assert!(link.is_symlink());
        assert_eq!(fs::read_to_string(&real).unwrap(), "a = 2\n");
        fs::set_permissions(&real, Permissions::from_mode(0o600)).unwrap();
        let neighbor = real.with_extension("toml.new");
        fs::write(&neighbor, "keep").unwrap();
        fs::set_permissions(&neighbor, Permissions::from_mode(0o400)).unwrap();
        file.write("a = 3\n").unwrap();
        assert_eq!(fs::read_to_string(neighbor).unwrap(), "keep");
        assert_eq!(fs::read_to_string(&real).unwrap(), "a = 3\n");
        assert_eq!(fs::metadata(&real).unwrap().permissions().mode() & 0o777, 0o600);
        fs::set_permissions(&real, Permissions::from_mode(0o640)).unwrap();
        file.write("a = 4\n").unwrap();
        assert_eq!(fs::metadata(&real).unwrap().permissions().mode() & 0o777, 0o640);
        fs::remove_file(&real).unwrap();
        assert!(file.read().is_err() && file.write("a = 3\n").is_err());
        assert!(link.is_symlink());
    }
}
