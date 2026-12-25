//! この Mac に入っているコマンド。動かさずに、ファイルがあるかだけで見分ける。

use std::{
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use crate::{Change, Core};

/// シェルに聞き直すまでの時間。
const FRESH: Duration = Duration::from_secs(10 * 60);

/// コマンドを探すフォルダ（PATH）。
pub(crate) struct Programs {
    folders: Mutex<Vec<PathBuf>>,
    /// シェルが最後に答えた時刻。聞いている間は、持ったままにする（同時に、いくつもシェルを起動しない）
    asked: Mutex<Option<Instant>>,
}

fn split(path: &str) -> Vec<PathBuf> {
    std::env::split_paths(path).filter(|folder| folder.is_absolute()).collect()
}

impl Programs {
    pub fn new(path: &str) -> Self {
        Self { folders: Mutex::new(split(path)), asked: Mutex::default() }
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
        let asked = &self.programs.asked;
        let asked =
            if again { Some(asked.lock().unwrap_or_else(PoisonError::into_inner)) } else { asked.try_lock().ok() };
        let Some(mut asked) = asked.filter(|asked| again || asked.is_none_or(|at| at.elapsed() > FRESH)) else {
            return;
        };
        let ids = || self.installed().into_iter().map(|plugin| plugin.id).collect::<Vec<_>>();
        let before = ids();
        let shell = self.load_config().config.terminal.shell;
        // 答えなければ（とても混んでいるなど）、前に聞いたもののまま。空にすると、見つけていたものが消える
        if let Some(env) = adapter_pty::answered(&std::env::home_dir().unwrap_or_default(), &shell) {
            *self.programs.folders() = env.get("PATH").map(|path| split(path)).unwrap_or_default();
            *asked = Some(Instant::now());
        }
        // 前からあるフォルダに入れたばかりのものは、もう見つかっているが、画面はまだ知らない
        if again || ids() != before {
            self.tell(Change::Config);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, sync::Arc};

    use serde_json::json;

    use super::*;

    #[test]
    fn what_was_found_stays_when_the_shell_does_not_answer() {
        let data = tempfile::tempdir().unwrap();
        let core = Core::open(data.path(), "/no/such/program".into(), "".into());
        let told = Arc::new(Mutex::new(0));
        let count = told.clone();
        let _ = core.changed.set(Box::new(move |_| *count.lock().unwrap() += 1));
        let at = data.path().join("shell");
        let shell = |body: &str| {
            fs::write(&at, format!("#!/bin/sh\n{body}\n")).unwrap();
            fs::set_permissions(&at, PermissionsExt::from_mode(0o755)).unwrap();
            core.run("config.set", json!({ "key": "terminal.shell", "value": at })).unwrap();
            *told.lock().unwrap() = 0;
        };
        let look = |again| {
            core.look_for_programs(again);
            (core.programs.folders()[0].display().to_string(), *told.lock().unwrap())
        };
        shell("PATH=/one:$PATH exec /bin/sh -c \"$4\"");
        assert_eq!(look(false), ("/one".into(), 0), "見つかるものは、変わっていない");
        shell("PATH=/two:$PATH exec /bin/sh -c \"$4\"");
        assert_eq!(look(false), ("/one".into(), 0), "少し前に聞いた");
        assert_eq!(look(true), ("/two".into(), 1));
        shell("exit 0");
        assert_eq!(look(true), ("/two".into(), 1));
    }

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
