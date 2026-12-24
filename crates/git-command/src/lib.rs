//! `git` の呼び方。見るだけのもの（`Look`）と、利用者が頼んだことをするもの（`act`）を分ける。

mod act;
mod look;

pub use act::{Failure, Stop, act};
pub use look::Look;

use std::{collections::BTreeMap, path::Path, process::Command};

/// `env` は、環境変数の全部。無ければ、アプリのものを引き継ぐ。
fn command(folder: &Path, env: Option<&BTreeMap<String, String>>) -> Command {
    let mut git = Command::new("git");
    git.arg("-C").arg(folder);
    if let Some(env) = env {
        git.env_clear().envs(env);
    }
    // git のフックの中から起動されたとき、そのリポジトリを操作してしまわないように
    for name in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"] {
        git.env_remove(name);
    }
    // 画面の無い所で、パスワードを聞いて待たない
    git.env("GIT_TERMINAL_PROMPT", "0");
    git
}

#[cfg(test)]
mod tests;
