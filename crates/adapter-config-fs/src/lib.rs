//! 設定ファイルを読み書きする。

use std::{fs, io, path::PathBuf};

use config::ConfigFile;
use kernel::StoreError;

/// 設定ファイルの場所。
pub struct TomlFile(pub PathBuf);

fn failed(e: io::Error) -> StoreError {
    StoreError::Failed(e.to_string())
}

impl ConfigFile for TomlFile {
    fn read(&self) -> Result<String, StoreError> {
        match fs::read_to_string(&self.0) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(String::new()),
            read => read.map_err(failed),
        }
    }

    fn write(&self, text: &str) -> Result<(), StoreError> {
        let path = fs::canonicalize(&self.0).unwrap_or_else(|_| self.0.clone());
        let new = path.with_extension("toml.new");
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder).map_err(failed)?;
        }
        fs::write(&new, text).and_then(|_| fs::rename(&new, &path)).map_err(failed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_file_is_empty_and_a_link_stays_a_link() {
        let folder = tempfile::tempdir().unwrap();
        let (link, real) = (folder.path().join("new/config.toml"), folder.path().join("mine.toml"));
        let file = TomlFile(link.clone());
        assert_eq!(file.read(), Ok(String::new()));
        file.write("a = 1\n").unwrap();
        assert_eq!(file.read(), Ok("a = 1\n".into()));
        fs::rename(&link, &real).unwrap();
        std::os::unix::fs::symlink(&real, &link).unwrap();
        file.write("a = 2\n").unwrap();
        assert!(link.is_symlink());
        assert_eq!(fs::read_to_string(&real).unwrap(), "a = 2\n");
    }
}
