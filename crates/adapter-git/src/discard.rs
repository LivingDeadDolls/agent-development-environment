//! 変更を破棄する。破棄したものは、控えを残して、元に戻せるようにする。
//!
//! 控えは、この作業ツリーの記録（`.git`）の中の `discarded/<時刻>/` に、ファイルのまま置く。`git stash` は使わない。
//! どの作業ツリーでも 1 つの一覧を分け合うので、エージェントの `git stash pop` が、こちらのものを取り出してしまう。
//!
//! 破棄するものは、写してから消すのではなく、控えへ動かす。写した後に書き換わった分（エージェントが同時に直している）が、どこにも残らない
//! ため。元の中身を置くのも、あるファイルを上書きしない `git checkout-index` で行う（`git restore` は、黙って上書きする）。

use std::{
    fs, io,
    os::unix::fs::symlink,
    path::{Component, Path, PathBuf},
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
    /// 控えの中のファイルの名前。破棄したのが「消したこと」なら None（元に戻すと、また消える）。動かす前に消えていて、控えに無いこともある
    file: Option<String>,
}

impl Hand<'_> {
    /// ステージしていない変更を破棄し、控えの番号を返す。まだ管理していないファイルは、無くなる。
    pub(crate) fn discard(&self, paths: Option<&[String]>) -> Result<String, ChangeError> {
        // ほかの git が終わるのを待つ間に書き換わったものも、控えに入るように、控えを取る所からやり直す
        self.patiently(|| self.discard_once(paths))
    }

    fn discard_once(&self, paths: Option<&[String]>) -> Result<String, ChangeError> {
        // ほかの git が、作業フォルダを書き換えている途中かもしれない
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
        // ロックの要ることを先にする。できなければ、まだ何も変わっていない
        self.with_once(&["rm", "--cached", "-qf"], &listed)?;
        let kept = self.at.take(&[&old[..], &listed, &new].concat())?;
        self.lay(&old, None, &kept)?;
        listed.iter().chain(&new).for_each(|path| self.at.prune(path));
        Ok(kept)
    }

    /// 控え（`kept`）へ動かした後に、git にある中身を置く。`stage` は、ぶつかったファイルの、どちらの側か。
    /// その間に作られたものがあれば、上書きせずに断り、動かしたものは、できるだけ元の所に戻す。
    pub(crate) fn lay(&self, paths: &[&str], stage: Option<&str>, kept: &str) -> Result<(), ChangeError> {
        if paths.is_empty() {
            return Ok(());
        }
        let stage = stage.map(|stage| format!("--stage={stage}"));
        let how: Vec<_> = ["checkout-index", "-z", "--stdin"].into_iter().chain(stage.as_deref()).collect();
        let done = self.once(&how, paths.join("\0").as_bytes()).inspect_err(|_| self.at.put_back(kept));
        done.map(drop).map_err(|e| match e {
            ChangeError::Failed(said) if said.contains(" already exists, no checkout") => {
                let files = said.lines().filter_map(|line| line.strip_suffix(" already exists, no checkout"));
                ChangeError::Overlaps(files.collect::<Vec<_>>().join("\n"))
            }
            e => e,
        })
    }

    /// 破棄したものを、元に戻す。その後に変えたものは、別の控えに残す。
    pub(crate) fn restore(&self, id: &str) -> Result<(), ChangeError> {
        let folder = self.at.kept(id)?;
        let items = read(&folder)?;
        // 人の用意したリポジトリに、外を指す控えが入っていることがある
        let plain = |file: &String| file.bytes().all(|byte| byte.is_ascii_digit());
        if !items.iter().all(|item| within(&item.path) && item.file.as_ref().is_none_or(plain)) {
            return Err(ChangeError::Moved);
        }
        // 動かす前に消えていたもの
        let items: Vec<_> =
            items.into_iter().filter(|item| item.file.as_ref().is_none_or(|file| exists(&folder.join(file)))).collect();
        let blocked = items.iter().filter(|item| item.file.is_some()).filter_map(|item| self.at.blocked(&item.path));
        if let Some(above) = blocked.into_iter().find(|above| !items.iter().any(|item| item.path == *above)) {
            return Err(ChangeError::Overlaps(above));
        }
        self.at.take(&items.iter().map(|item| item.path.as_str()).collect::<Vec<_>>())?;
        // また消すものと、ファイルに戻すものの下にあったものの、空のフォルダを片付ける
        let under = |path: &str| {
            let above = |file: &Item| path.strip_prefix(&file.path).is_some_and(|rest| rest.starts_with('/'));
            items.iter().filter(|item| item.file.is_some()).any(above)
        };
        let emptied = items.iter().filter(|item| item.file.is_none() || under(&item.path));
        emptied.for_each(|item| self.at.prune(&item.path));
        for Item { path, file } in &items {
            let Some(file) = file else { continue };
            let at = self.at.top.join(path);
            fs::create_dir_all(at.parent().unwrap_or(&at)).map_err(said)?;
            // 間のフォルダが、外へのリンクに替わっていることがある
            let at = self.at.inside(path)?;
            // 動かした後に、作られた
            if exists(&at) {
                return Err(ChangeError::Overlaps(path.clone()));
            }
            copy(&folder.join(file), &at).map_err(said)?;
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
    /// この後に git が書き換えるまでの間に変わった分は、控えに入らない。自分で置き直せるものは、`take` を使う。
    pub(crate) fn keep(&self, paths: &[&str]) -> Result<String, ChangeError> {
        self.shelve(paths, false)
    }

    /// 今のファイルを、控えへ動かし、その番号を返す。書いている途中のものは、続きも控えに入る。
    pub(crate) fn take(&self, paths: &[&str]) -> Result<String, ChangeError> {
        self.shelve(paths, true)
    }

    fn shelve(&self, paths: &[&str], moving: bool) -> Result<String, ChangeError> {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis();
        for old in self.discarded().iter().filter(|one| u128::from(one.time) + KEPT < now) {
            self.forget(&old.id);
        }
        // 続けて呼ばれて、同じ時刻になることがある
        let ids = (now..).map(|time| time.to_string());
        let id = ids.into_iter().find(|id| !self.shelf().join(id).exists()).unwrap_or_default();
        let folder = self.shelf().join(&id);
        let one = |(i, path): (usize, &&str)| {
            // 入っていたフォルダがリンクに替わっていると、その先の、別のファイルが見える
            let here = within(path) && self.blocked(path).is_none();
            let here = here && self.top.join(path).symlink_metadata().is_ok_and(|info| !info.is_dir());
            Item { path: (*path).into(), file: here.then(|| i.to_string()) }
        };
        let items: Vec<_> = paths.iter().enumerate().map(one).collect();
        let list = || fs::write(folder.join(LIST), serde_json::to_vec(&items)?);
        let shelve = || {
            fs::create_dir_all(&folder)?;
            // 動かすなら、一覧を先に書く。途中でアプリが落ちても、動かしたものを見失わない
            if moving {
                list()?;
            }
            for Item { path, file } in &items {
                let Some(file) = file else { continue };
                let (at, to) = (self.top.join(path), folder.join(file));
                match if moving { shift(&at, &to) } else { copy(&at, &to) } {
                    // 動かす前に、消された
                    Err(e) if moving && e.kind() == io::ErrorKind::NotFound => {}
                    done => done?,
                }
            }
            // 写すなら、一覧を最後に書く。途中で止まった控えは、無いものとみなす
            if moving { Ok(()) } else { list() }
        };
        shelve().map_err(said).inspect_err(|_| if moving { self.put_back(&id) } else { self.forget(&id) })?;
        Ok(id)
    }

    /// 控えへ動かしたものを、元の所に戻す。同じ名前のものができていれば、上書きせずに、控えに残す。
    fn put_back(&self, id: &str) {
        let folder = self.shelf().join(id);
        // 一覧が読めなければ、何が入っているか分からないので、消さない
        let Ok(items) = read(&folder) else { return };
        let left = items.iter().filter(|Item { path, file }| {
            let Some(file) = file.as_ref().map(|file| folder.join(file)).filter(|file| exists(file)) else {
                return false;
            };
            let at = self.top.join(path);
            let above = at.parent().map(fs::create_dir_all);
            exists(&at) || above.is_some_and(|made| made.is_err()) || shift(&file, &at).is_err()
        });
        if left.count() == 0 {
            self.forget(id);
        }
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

    /// `path` の入っていたフォルダが、空になっていれば消す。
    fn prune(&self, path: &str) {
        // 間のフォルダがリンクに替わっていれば、その先にあるのは、別のフォルダ
        if self.blocked(path).is_some() {
            return;
        }
        // 空でなければ、消えずに止まる
        let at = self.top.join(path);
        let above = at.ancestors().skip(1).take_while(|folder| **folder != self.top);
        let _ = above.map(fs::remove_dir).collect::<Result<Vec<_>, _>>();
    }
}

/// 作業ツリーの中を指す書き方か。
fn within(path: &str) -> bool {
    !path.is_empty() && Path::new(path).components().all(|part| matches!(part, Component::Normal(_)))
}

fn exists(path: &Path) -> bool {
    path.symlink_metadata().is_ok()
}

/// 動かす。記録（`.git`）が別のディスクにあれば、名前を変えてから写して、消す。
fn shift(from: &Path, to: &Path) -> io::Result<()> {
    match fs::rename(from, to) {
        Err(e) if e.kind() == io::ErrorKind::CrossesDevices => {}
        done => return done,
    }
    let mut name = from.file_name().unwrap_or_default().to_owned();
    name.push(format!(".{}.moving", std::process::id()));
    let aside = from.with_file_name(name);
    fs::rename(from, &aside)?;
    // 戻せないのは、その間に同じ名前で作られたとき。どちらも消さずに残す
    copy(&aside, to).inspect_err(|_| drop((!exists(from)).then(|| fs::rename(&aside, from))))?;
    fs::remove_file(&aside)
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
