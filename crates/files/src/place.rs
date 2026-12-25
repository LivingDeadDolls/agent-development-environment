//! 触ってよい場所。書き込むのは、作業フォルダの中だけ。リンクをたどって外へ出るものも断る。

use std::path::{Component, Path, PathBuf};

use crate::{FileError, Files};

/// 作業フォルダから見たパスを、絶対パスにする。外へ出るもの（`..` や絶対パス）は断る。空なら、作業フォルダそのもの。
pub fn inside(root: &Path, path: &str) -> Result<PathBuf, FileError> {
    let within = Path::new(path).components().all(|part| matches!(part, Component::Normal(_)));
    if within { Ok(root.join(path)) } else { Err(FileError::Outside(path.into())) }
}

/// `folder` の中の `name` の、作業フォルダから見たパス。
pub fn below(folder: &str, name: &str) -> String {
    if folder.is_empty() { name.into() } else { format!("{folder}/{name}") }
}

impl Files {
    fn real(&self, path: &str, at: &Path) -> Result<PathBuf, FileError> {
        self.disk.real(at).map_err(|e| FileError::new(path, &e))
    }

    /// 中身を書き換える所か、画面に配る所。リンクは、たどった先にする（リンクそのものは残る）。
    pub fn target(&self, root: &Path, path: &str) -> Result<PathBuf, FileError> {
        let at = self.real(path, &inside(root, path)?)?;
        if at.starts_with(self.real(path, root)?) { Ok(at) } else { Err(FileError::Outside(path.into())) }
    }

    /// 名前を変える・動かす・消すもの。リンクは、リンクそのもの。作業フォルダそのものには、しない。
    pub(crate) fn entry(&self, root: &Path, path: &str) -> Result<PathBuf, FileError> {
        let at = inside(root, path)?;
        match (at.parent(), at.file_name()) {
            (Some(folder), Some(name)) if !path.is_empty() => {
                let folder = self.real(path, folder)?;
                if folder.starts_with(self.real(path, root)?) {
                    return Ok(folder.join(name));
                }
            }
            _ => {}
        }
        Err(FileError::Outside(path.into()))
    }

    /// これから作る所。途中のフォルダは、まだ無いことがある。
    pub(crate) fn room(&self, root: &Path, path: &str) -> Result<PathBuf, FileError> {
        let at = inside(root, path)?;
        let nearest = at.ancestors().skip(1).find_map(|above| self.disk.real(above).ok());
        let within = nearest.is_some_and(|above| self.disk.real(root).is_ok_and(|root| above.starts_with(root)));
        if within && !path.is_empty() { Ok(at) } else { Err(FileError::Outside(path.into())) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_paths_that_stay_in_the_folder_are_accepted() {
        let root = Path::new("/w/web");
        for (path, at) in [("", "/w/web/"), ("src/a.rs", "/w/web/src/a.rs"), ("..a/b..", "/w/web/..a/b..")] {
            assert_eq!(inside(root, path), Ok(at.into()), "{path}");
        }
        for path in ["..", "../web/a", "src/../../a", "/w/web/a", "/", "./a", "."] {
            assert_eq!(inside(root, path), Err(FileError::Outside(path.into())), "{path}");
        }
    }
}
