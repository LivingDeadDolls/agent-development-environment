//! 本物の git で確かめる。通信はしない（リモートは、隣のフォルダ）。

mod act;
mod flow;
mod look;
mod remote;
mod shelf;

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use changes::{Area, ChangeError, Changes, File, Kind};
use serde_json::json;
use tempfile::TempDir;

use crate::{Hand, Repository, Stop};

const COMMIT_CONFIG: &[&str] = &["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false"];

/// 試験のためのリポジトリ。
struct Place {
    root: TempDir,
}

impl Place {
    /// `web` という名前の、まだコミットの無いリポジトリ。
    fn new() -> Self {
        let place = Self { root: tempfile::tempdir().unwrap() };
        fs::create_dir(place.at("")).unwrap();
        place.git(&["init", "-q", "-b", "main"]);
        for (name, value) in [("user.name", "t"), ("user.email", "t@example.com"), ("commit.gpgsign", "false")] {
            place.git(&["config", name, value]);
        }
        place
    }

    /// リポジトリの中の場所。
    fn at(&self, path: &str) -> PathBuf {
        self.root.path().canonicalize().unwrap().join("web").join(path)
    }

    fn write(&self, path: &str, text: impl AsRef<[u8]>) {
        fs::create_dir_all(self.at(path).parent().unwrap()).unwrap();
        fs::write(self.at(path), text).unwrap();
    }

    fn read(&self, path: &str) -> String {
        fs::read_to_string(self.at(path)).unwrap()
    }

    fn git(&self, args: &[&str]) -> String {
        git(&self.at(""), args)
    }

    /// 全部をコミットする。
    fn commit(&self, message: &str) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "--allow-empty", "-m", message]);
    }

    /// 今の `main` を、`origin` に push する。
    fn publish(&self) -> PathBuf {
        let remote = self.root.path().canonicalize().unwrap().join("remote.git");
        git(self.root.path(), &["init", "-q", "--bare", "-b", "main", remote.to_str().unwrap()]);
        self.git(&["remote", "add", "origin", remote.to_str().unwrap()]);
        self.git(&["push", "-q", "-u", "origin", "main"]);
        remote
    }

    /// ほかの人が、`branch` に 1 つ push する。
    fn someone_pushes(&self, branch: &str, name: &str) {
        let other = self.root.path().join(format!("other-{name}"));
        let remote = self.root.path().join("remote.git");
        git(self.root.path(), &["clone", "-q", "-b", branch, remote.to_str().unwrap(), other.to_str().unwrap()]);
        fs::write(other.join(name), "theirs\n").unwrap();
        git(&other, &["add", "."]);
        git(&other, &["-c", "user.name=o", "-c", "user.email=o@example.com", "commit", "-qm", name]);
        git(&other, &["push", "-q"]);
    }

    fn repository(&self) -> Repository {
        Repository::find(&self.at("")).unwrap()
    }

    /// 利用者が頼んだことをする。
    fn does<T>(&self, act: impl FnOnce(&Hand) -> Result<T, ChangeError>) -> Result<T, ChangeError> {
        // 試す人の設定を使わない
        let env = [("PATH", std::env::var("PATH").unwrap()), ("GIT_CONFIG_GLOBAL", "/dev/null".into())];
        let env = env.map(|(name, value)| (name.into(), value)).into();
        act(&self.repository().by(None, &env, &Stop::default()))
    }

    /// `change` の `act` に渡す JSON から操作を実行する。
    fn change(&self, request: serde_json::Value) -> Result<Option<String>, ChangeError> {
        let act = serde_json::from_value(request).unwrap();
        self.does(|hand| hand.run(&act))
    }

    fn changes(&self) -> Changes {
        self.repository().changes(None).unwrap()
    }
}

fn git(folder: &Path, args: &[&str]) -> String {
    let done = Command::new("git").arg("-C").arg(folder).args(args).output().unwrap();
    assert!(done.status.success(), "{args:?}: {}", String::from_utf8_lossy(&done.stderr));
    String::from_utf8_lossy(&done.stdout).trim_end().into()
}

/// 1 行にしたもの。`置き場所 種類 パス +足した行 -消した行`
fn shown(file: &File) -> String {
    let area = match file.area {
        Area::Conflicted => "!",
        Area::Staged => "S",
        Area::Unstaged => "U",
        Area::Untracked => "?",
        Area::Committed => "C",
    };
    let kind = match file.kind {
        Kind::Added => "A",
        Kind::Changed => "M",
        Kind::Deleted => "D",
        Kind::Renamed => "R",
        Kind::Copied => "C",
        Kind::Retyped => "T",
    };
    let count = |n: Option<u32>| n.map_or("x".into(), |n| n.to_string());
    let old = file.old.as_ref().map(|old| format!("{old} → ")).unwrap_or_default();
    let module = if file.submodule { " (sub)" } else { "" };
    format!("{area} {kind} {old}{} +{} -{}{module}", file.path, count(file.added), count(file.deleted))
}

fn all(files: &[File]) -> Vec<String> {
    files.iter().map(shown).collect()
}
