//! 変更を破棄する。破棄したものは、控えを残して、元に戻せるようにする。
//!
//! 控えは、この作業ツリーの記録（`.git`）の中の `discarded/<時刻>/` に、ファイルのまま置く。`git stash` は使わない。
//! どの作業ツリーでも 1 つの一覧を分け合うので、エージェントの `git stash pop` が、こちらのものを取り出してしまう。

use std::{
    fs, io,
    os::unix::fs::symlink,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use changes::{Area, ChangeError, Discarded, File, Kind};
use serde::{Deserialize, Serialize};

use crate::{Repository, act::Hand};

/// 控えを残しておく時間（ミリ秒）。
const KEPT: u128 = 30 * 24 * 60 * 60 * 1000;
/// 控えの中の、一覧のファイル。
const LIST: &str = "list.json";

/// 控えの中の 1 つ。
#[derive(Debug, Serialize, Deserialize)]
struct Item {
    path: String,
    /// 控えの中のファイルの名前。破棄したのが「消したこと」なら None（元に戻すと、また消える）
    file: Option<String>,
}

impl Hand<'_> {
    /// ステージしていない変更を破棄し、控えの番号を返す。まだ管理していないファイルは、無くなる。
    pub(crate) fn discard(&self, paths: Option<&[String]>) -> Result<String, ChangeError> {
        // ほかの git が終わるのを待つ間に書き換わったものも、控えに入るように、控えを取る所からやり直す
        self.patiently(|| self.discard_once(paths))
    }

    fn discard_once(&self, paths: Option<&[String]>) -> Result<String, ChangeError> {
        // ロックがある間に控えを取ると、取った後で書き換わり、そのすぐ後にロックが外れたとき、書き換わった分が消える
        let lock = self.at.git.join("index.lock");
        if lock.exists() {
            return Err(ChangeError::Locked(lock.display().to_string()));
        }
        let mut files = self.pick(paths, &[Area::Unstaged, Area::Untracked])?;
        // 中のリポジトリの、どのコミットを使うかの違い。こちらの控えでは戻せない
        files.retain(|file| !file.submodule);
        if files.is_empty() {
            return Err(ChangeError::Moved);
        }
        // 消したファイルと同じ名前のフォルダができていると、git は、その中身ごと消して、ファイルを戻す（一覧には出ない）
        let folder = |file: &&File| self.at.top.join(&file.path).symlink_metadata().is_ok_and(|info| info.is_dir());
        if let Some(file) = files.iter().find(folder) {
            return Err(ChangeError::Overlaps(format!("{}/", file.path)));
        }
        // 入っていたフォルダが、ファイルに替わっているときも、同じように消す。それも破棄するなら、控えに入る
        let blocked = files.iter().filter_map(|file| self.at.blocked(&file.path));
        if let Some(above) = blocked.into_iter().find(|above| !files.iter().any(|file| file.path == *above)) {
            return Err(ChangeError::Overlaps(above));
        }
        // `git add -N` しただけのもの（`listed`）には、戻す中身がまだ無い。その名前に変えたことになっていれば、前の名前のものを戻す
        let (mut old, mut listed, mut new): (Vec<&str>, Vec<_>, Vec<_>) = Default::default();
        for File { area, path, kind, old: before, .. } in &files {
            let moved = matches!(kind, Kind::Renamed | Kind::Copied);
            match area {
                Area::Untracked => new.push(path.as_str()),
                _ if moved || *kind == Kind::Added => listed.push(path.as_str()),
                _ => old.push(path),
            }
            old.extend(before.as_deref().filter(|_| *kind == Kind::Renamed));
        }
        let kept = self.at.keep(&[&old[..], &listed, &new].concat())?;
        // 管理しているものを先に戻す。できなければ、まだ管理していないものは消さない。途中まで変わっていることがあるので、控えは残す
        self.with_once(&["restore", "--worktree"], &old).inspect_err(|e| {
            if matches!(e, ChangeError::Locked(_)) {
                self.at.forget(&kept);
            }
        })?;
        self.with(&["rm", "--cached", "-qf"], &listed)?;
        for path in listed.into_iter().chain(new) {
            self.at.remove(path).map_err(said)?;
        }
        Ok(kept)
    }

    /// 破棄したものを、元に戻す。その後に変えたものは、別の控えに残す。
    pub(crate) fn restore(&self, id: &str) -> Result<(), ChangeError> {
        let folder = self.at.kept(id)?;
        let items = read(&folder)?;
        // 人の用意したリポジトリに、外を指す控えが入っていることがある
        let plain = |file: &String| file.bytes().all(|byte| byte.is_ascii_digit());
        if !items.iter().filter_map(|item| item.file.as_ref()).all(plain) {
            return Err(ChangeError::Moved);
        }
        let blocked = items.iter().filter(|item| item.file.is_some()).filter_map(|item| self.at.blocked(&item.path));
        if let Some(above) = blocked.into_iter().find(|above| !items.iter().any(|item| item.path == *above)) {
            return Err(ChangeError::Overlaps(above));
        }
        self.at.keep(&items.iter().map(|item| item.path.as_str()).collect::<Vec<_>>())?;
        for Item { path, file } in &items {
            self.at.remove(path).map_err(said)?;
            let Some(file) = file else { continue };
            let at = self.at.top.join(path);
            fs::create_dir_all(at.parent().unwrap_or(&at)).map_err(said)?;
            // 間のフォルダが、外へのリンクに替わっていることがある
            copy(&folder.join(file), &self.at.inside(path)?).map_err(said)?;
        }
        self.at.forget(id);
        Ok(())
    }
}

impl Repository {
    fn shelf(&self) -> PathBuf {
        self.git.join("discarded")
    }

    /// 番号の控えの場所。
    fn kept(&self, id: &str) -> Result<PathBuf, ChangeError> {
        // 画面から戻ってきた番号
        let number = !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_digit());
        let folder = self.shelf().join(id);
        if number && folder.is_dir() { Ok(folder) } else { Err(ChangeError::Moved) }
    }

    /// 破棄した変更の控え。新しいものから。
    pub fn discarded(&self) -> Vec<Discarded> {
        let one = |entry: fs::DirEntry| {
            let id = entry.file_name().into_string().ok()?;
            let paths = read(&entry.path()).ok()?.into_iter().map(|item| item.path).collect();
            Some(Discarded { time: id.parse().ok()?, id, paths })
        };
        let mut all: Vec<_> = fs::read_dir(self.shelf()).into_iter().flatten().flatten().filter_map(one).collect();
        all.sort_by_key(|one| std::cmp::Reverse(one.time));
        all
    }

    /// 今のファイルの控えを残し、その番号を返す。macOS では、中身を分け合う写し（APFS のクローン）になる。
    pub(crate) fn keep(&self, paths: &[&str]) -> Result<String, ChangeError> {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis();
        for old in self.discarded().iter().filter(|one| u128::from(one.time) + KEPT < now) {
            self.forget(&old.id);
        }
        // 続けて呼ばれて、同じ時刻になることがある
        let ids = (now..).map(|time| time.to_string());
        let id = ids.into_iter().find(|id| !self.shelf().join(id).exists()).unwrap_or_default();
        let folder = self.shelf().join(&id);
        let keep = || {
            fs::create_dir_all(&folder)?;
            let mut items = vec![];
            for (i, path) in paths.iter().enumerate() {
                let (at, file) = (self.top.join(path), i.to_string());
                // 入っていたフォルダがリンクに替わっていると、その先の、別のファイルが見える
                let here = self.blocked(path).is_none() && at.symlink_metadata().is_ok_and(|info| !info.is_dir());
                if here {
                    copy(&at, &folder.join(&file))?;
                }
                items.push(Item { path: (*path).into(), file: here.then_some(file) });
            }
            // 一覧を最後に書く。途中で止まった控えは、無いものとみなす
            fs::write(folder.join(LIST), serde_json::to_vec(&items)?)
        };
        keep().map_err(said).inspect_err(|_| self.forget(&id))?;
        Ok(id)
    }

    fn forget(&self, id: &str) {
        if let Err(e) = fs::remove_dir_all(self.shelf().join(id)) {
            ::log::warn!("could not remove kept changes: {e}");
        }
    }

    /// `path` の入っているはずのフォルダのうち、フォルダでないもの（ファイルかリンクに替わっている）。
    pub(crate) fn blocked(&self, path: &str) -> Option<String> {
        let above = Path::new(path).ancestors().skip(1).filter(|above| !above.as_os_str().is_empty());
        let mut above = above.filter(|above| self.top.join(above).symlink_metadata().is_ok_and(|info| !info.is_dir()));
        above.next().map(|above| above.display().to_string())
    }

    /// ファイルと、それで空になったフォルダを消す。
    pub(crate) fn remove(&self, path: &str) -> io::Result<()> {
        // 間のフォルダが無ければ、ファイルも無い。リンクに替わっていれば、その先にあるのは、別のファイル
        let Some(at) = self.inside(path).ok().filter(|_| self.blocked(path).is_none()) else { return Ok(()) };
        // 先に戻したもののフォルダに、替わっている
        if at.symlink_metadata().is_ok_and(|info| info.is_dir()) {
            return Ok(());
        }
        match fs::remove_file(&at) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
        // 空でなければ、消えずに止まる
        let above = at.ancestors().skip(1).take_while(|folder| **folder != self.top);
        let _ = above.map(fs::remove_dir).collect::<Result<Vec<_>, _>>();
        Ok(())
    }
}

fn read(folder: &Path) -> Result<Vec<Item>, ChangeError> {
    let list = fs::read(folder.join(LIST)).map_err(said)?;
    serde_json::from_slice(&list).map_err(|e| ChangeError::Failed(e.to_string()))
}

/// リンクは、リンクのまま写す。
fn copy(from: &Path, to: &Path) -> io::Result<()> {
    if from.is_symlink() { symlink(fs::read_link(from)?, to) } else { fs::copy(from, to).map(drop) }
}

fn said(e: io::Error) -> ChangeError {
    ChangeError::Failed(e.to_string())
}
