//! 頼まれる前から、裏で用意しておく worktree。時間のほとんどはファイルを取り出すのにかかるので、名前を決めている間に済ませる。
//! 使うときに、決まった場所へ移し、ブランチを付ける。リポジトリのフックは、使うときまで動かさない。

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    process::Command,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Duration,
};

use task::{Base, WorktreeError};

use crate::{
    discard,
    git::{git, git_until, parallel, runs_hooks, stopped},
    set_aside, wait_for,
};

/// 名前の始まり。後ろに、用意したアプリのプロセスの番号が付く。
const AHEAD: &str = ".preparing-";
/// 最後に頼まれてから、使われないまま残しておく時間。
const KEEP: Duration = Duration::from_secs(5 * 60);

/// リポジトリ 1 つ分。
#[derive(Default)]
struct Slot {
    /// 用意できたもの。用意している間は、取ったままにする（使う側は、できるまで待つ）
    tree: Mutex<Option<PathBuf>>,
    /// 頼まれた回数。待つ間に増えていなければ、もう要らない
    asked: AtomicU64,
}

#[derive(Default)]
pub struct Ahead {
    slots: Mutex<HashMap<PathBuf, Arc<Slot>>>,
    /// アプリを終えるとき
    ending: AtomicBool,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// 使わなかったものを、登録ごと消す。
fn drop_tree(top: &Path, tree: &Path) {
    let _ = set_aside(tree).map(|aside| discard(&aside));
    let _ = git(top, &["worktree", "remove", "--force", "--force", "--", &tree.display().to_string()]);
}

/// 前に落ちたアプリが残したものを消す。ほかのアプリが、今使っているものは残す。
fn sweep(top: &Path, root: &Path) {
    let alive = |pid: &str| Command::new("/bin/kill").args(["-0", pid]).output().is_ok_and(|out| out.status.success());
    for entry in std::fs::read_dir(root).into_iter().flatten().flatten() {
        let name = entry.file_name();
        let pid = name.to_str().and_then(|name| name.strip_prefix(AHEAD)?.split('-').next());
        if pid.is_some_and(|pid| !alive(pid)) {
            drop_tree(top, &entry.path());
        }
    }
}

fn head(tree: &Path) -> Option<String> {
    git(tree, &["rev-parse", "HEAD"]).ok()
}

/// 中身を `commit` にする。もうそのとおりなら、何もしない。やめさせられたら false。
pub fn settle(tree: &Path, commit: &str, stop: &AtomicBool) -> Result<bool, String> {
    if head(tree).as_deref() == Some(commit) {
        return Ok(true);
    }
    git_until(tree, &[&parallel(tree)[..], &["reset", "--hard", "--quiet", commit]].concat(), stop, None, |_| {})
}

impl Ahead {
    fn slot(&self, top: &Path) -> Arc<Slot> {
        lock(&self.slots).entry(top.into()).or_default().clone()
    }

    /// 用意する。もうあれば、起点に合わせるだけ。`top` はリポジトリの一番上で、`root` は worktree を置く所。
    pub fn prepare(&self, top: &Path, root: &Path, base: &Base) -> Result<(), WorktreeError> {
        let slot = self.slot(top);
        let asked = slot.asked.fetch_add(1, Ordering::SeqCst) + 1;
        let mut tree = lock(&slot.tree);
        // 待つ間に、別の起点で頼み直された。前の版の git は、後からフックを動かせない
        if slot.asked.load(Ordering::SeqCst) != asked || stopped(&self.ending) || !runs_hooks(top) {
            return Ok(());
        }
        if let Some(ready) = tree.take() {
            if settle(&ready, &base.commit, &self.ending) == Ok(true) {
                *tree = Some(ready);
            } else {
                drop_tree(top, &ready);
            }
        }
        if tree.is_none() {
            sweep(top, root);
            let failed = |e: std::io::Error| WorktreeError::Place(root.display().to_string(), e.to_string());
            let root = std::fs::create_dir_all(root).and_then(|()| root.canonicalize()).map_err(failed)?;
            let new = root.join(format!("{AHEAD}{}-{asked}", std::process::id()));
            let add = ["-c", "core.hooksPath=/dev/null", "worktree", "add", "--quiet", "--detach"];
            let shown = new.display().to_string();
            let args = [&parallel(top)[..], &add, &[&shown, &base.commit]].concat();
            if git_until(top, &args, &self.ending, None, |_| {}) != Ok(true) {
                drop_tree(top, &new);
                return Ok(());
            }
            *tree = Some(new);
        }
        drop(tree);
        let top = top.to_owned();
        std::thread::spawn(move || {
            std::thread::sleep(KEEP);
            if slot.asked.load(Ordering::SeqCst) == asked
                && let Some(unused) = lock(&slot.tree).take()
            {
                drop_tree(&top, &unused);
            }
        });
        Ok(())
    }

    /// 用意してあるものを、`to` に移して使う。用意している途中なら、できるまで待つ。無いか、移せなければ false。
    /// `to` は、場所を取ってある空のフォルダ。
    pub fn take(&self, top: &Path, to: &Path, stop: &AtomicBool) -> bool {
        let slot = self.slot(top);
        let Some(mut tree) = wait_for(&slot.tree, stop) else { return false };
        let Some(ready) = tree.take() else { return false };
        // 空のフォルダがあると、その中に移る
        let [from, into] = [&ready, to].map(|path| path.display().to_string());
        let moved = std::fs::remove_dir(to).is_ok() && git(top, &["worktree", "move", "--", &from, &into]).is_ok();
        if !moved {
            drop_tree(top, &ready);
            let _ = std::fs::create_dir(to);
        }
        moved
    }

    /// 使わなかったものを、全部片付ける。
    pub fn end(&self) {
        self.ending.store(true, Ordering::Relaxed);
        for (top, slot) in std::mem::take(&mut *lock(&self.slots)) {
            if let Some(unused) = lock(&slot.tree).take() {
                drop_tree(&top, &unused);
            }
        }
    }
}
