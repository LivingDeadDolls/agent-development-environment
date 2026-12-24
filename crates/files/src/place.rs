//! 触ってよい場所。

use std::path::{Component, Path, PathBuf};

use crate::FileError;

/// 作業フォルダから見たパスを、絶対パスにする。外へ出るもの（`..` や絶対パス）は断る。空なら、作業フォルダそのもの。
/// リンクをたどって外へ出るかは、書き込む前に別に確かめる。
pub fn inside(root: &Path, path: &str) -> Result<PathBuf, FileError> {
    let within = Path::new(path).components().all(|part| matches!(part, Component::Normal(_)));
    if within { Ok(root.join(path)) } else { Err(FileError::Outside(path.into())) }
}

/// `folder` の中の `name` の、作業フォルダから見たパス。
pub fn below(folder: &str, name: &str) -> String {
    if folder.is_empty() { name.into() } else { format!("{folder}/{name}") }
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
