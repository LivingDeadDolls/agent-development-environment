//! この Mac に入っているコマンド。動かさずに、ファイルがあるかだけで見分ける。

use std::{
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError},
};

use crate::{Change, Core};

/// コマンドを探すフォルダ（PATH）。
pub(crate) struct Programs {
    folders: Mutex<Vec<PathBuf>>,
    /// 同時に、いくつもシェルを起動しない
    asking: Mutex<()>,
}

fn split(path: &str) -> Vec<PathBuf> {
    std::env::split_paths(path).filter(|folder| folder.is_absolute()).collect()
}

impl Programs {
    pub fn new(path: &str) -> Self {
        Self { folders: Mutex::new(split(path)), asking: Mutex::default() }
    }

    fn folders(&self) -> MutexGuard<'_, Vec<PathBuf>> {
        self.folders.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `names` のうち、入っている 1 つ目のもの。
    pub fn find<'a>(&self, names: &'a [String]) -> Option<&'a String> {
        let runs = |at: &Path| at.metadata().is_ok_and(|file| file.is_file() && file.permissions().mode() & 0o111 != 0);
        let folders = self.folders();
        names.iter().find(|name| folders.iter().any(|folder| runs(&folder.join(name))))
    }
}

impl Core {
    /// コマンドを探すフォルダを、利用者のシェルに聞く（アプリの PATH には、`.zshrc` などで足したものが無い）。
    /// 使えるエージェントが変わったら、画面に知らせる。シェルの起動を待つので、別のスレッドで呼ぶ。
    /// `again` でなければ、少し前に聞いているか、聞いている途中なら、聞かない。
    pub fn look_for_programs(&self, again: bool) {
        let turn = &self.programs.asking;
        let turn = if again { Some(turn.lock().unwrap_or_else(PoisonError::into_inner)) } else { turn.try_lock().ok() };
        let Some(_turn) = turn else { return };
        let ids = || self.installed().into_iter().map(|plugin| plugin.id).collect::<Vec<_>>();
        let before = ids();
        let home = std::env::home_dir().unwrap_or_default();
        if again {
            self.forget_shell(&home);
        }
        let env = self.shell_environment(&home);
        *self.programs.folders() = env.get("PATH").map(|path| split(path)).unwrap_or_default();
        if ids() != before {
            self.tell(Change::Config);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn a_program_is_found_by_its_file_without_running_it() {
        let root = tempfile::tempdir().unwrap();
        let [first, second] = ["first", "second"].map(|name| root.path().join(name));
        fs::create_dir_all(first.join("folder")).unwrap();
        fs::create_dir(&second).unwrap();
        for (at, mode) in [(first.join("text"), 0o644), (second.join("tool"), 0o755)] {
            fs::write(&at, "").unwrap();
            fs::set_permissions(&at, PermissionsExt::from_mode(mode)).unwrap();
        }
        std::os::unix::fs::symlink(second.join("tool"), first.join("link")).unwrap();
        std::os::unix::fs::symlink("gone", first.join("broken")).unwrap();
        let programs = Programs::new(&format!("{}::rel:{}", first.display(), second.display()));
        let find = |names: &[&str]| programs.find(&names.iter().map(|&name| name.into()).collect::<Vec<_>>()).cloned();
        assert_eq!(find(&["none", "tool", "link"]).as_deref(), Some("tool"));
        assert_eq!(find(&["link"]).as_deref(), Some("link"));
        for name in ["folder", "text", "broken", ""] {
            assert_eq!(find(&[name]), None, "{name}");
        }
    }
}
