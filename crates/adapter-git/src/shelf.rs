//! 破棄したものの控え。リポジトリ全体の記録（`.git`）の中の `discarded/<時刻>/` に、ファイルのまま置く。
//! worktree では、その登録の中にも一覧だけをハードリンクで置く。登録を外すと本体から戻せるようになる。
//!
//! `git stash` は使わない。どの作業ツリーでも 1 つの一覧を分け合うので、エージェントの `git stash pop` が、こちらのものを取り出してしまう。

use std::{
    collections::HashSet,
    ffi::CString,
    fs::{self, File, OpenOptions},
    io::{self, Write},
    os::unix::{
        ffi::OsStrExt,
        fs::{MetadataExt, symlink},
    },
    path::{Component, Path, PathBuf},
    sync::atomic::{AtomicU32, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use changes::{ChangeError, Discarded};
use serde::{Deserialize, Serialize};

use crate::Repository;

/// 控えを残しておく時間（ミリ秒）。
const KEPT: u128 = 30 * 24 * 60 * 60 * 1000;
/// 控えの中の、一覧のファイル。
const LIST: &str = "list.json";

/// 自分で持ったロックに書く印。後ろは、このアプリのプロセスの番号
pub(crate) const MINE: &str = "moving files: ";

/// 控えの中の 1 つ。
#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct Item {
    pub path: String,
    /// 控えの中のファイルの名前。破棄したのが「消したこと」なら None（元に戻すと、また消える）
    pub file: Option<String>,
}

/// git のロックを持っている間。ファイルを動かしている途中の様子を、エージェントの `git add -A` などが、コミットに入れてしまわないように。
pub(crate) struct Held(PathBuf, File);

impl Held {
    /// まだ自分のものか。ほかの人が外して、別の git が取り直していることがある
    pub(crate) fn owns(&self) -> bool {
        let id = |info: fs::Metadata| (info.dev(), info.ino());
        self.1.metadata().is_ok_and(|mine| self.0.symlink_metadata().is_ok_and(|at| id(mine) == id(at)))
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        if self.owns()
            && let Err(e) = fs::remove_file(&self.0)
        {
            ::log::error!("could not remove a lock: {e}");
        }
    }
}

impl Repository {
    /// ほかの git が持っていたら、`Locked`。持っている間に動かしてよい git は、ロックの要らないもの（`checkout-index` など）だけ。
    pub(crate) fn hold(&self) -> Result<Held, ChangeError> {
        let lock = self.lock();
        match OpenOptions::new().write(true).create_new(true).open(&lock) {
            Ok(file) => {
                let mut held = Held(lock, file);
                write!(held.1, "{MINE}{}", std::process::id()).map_err(said)?;
                Ok(held)
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Err(ChangeError::Locked(lock.display().to_string())),
            Err(e) => Err(said(e)),
        }
    }

    /// `hold` の途中でアプリが終わり、残っていたロックを外す。ほかの git のものと、動いているアプリのものは、外さない。
    pub(crate) fn let_go(&self) -> bool {
        let lock = self.lock();
        // git が書いているものは、もっと大きいことがある
        let short = lock.metadata().is_ok_and(|info| info.len() < 64);
        let text = short.then(|| fs::read_to_string(&lock).ok()).flatten();
        let Some(owner) = text.and_then(|text| text.strip_prefix(MINE)?.parse().ok()) else { return false };
        // SAFETY: 0 は、いるかを聞くだけで、何も送らない
        let gone =
            unsafe { libc::kill(owner, 0) } != 0 && io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH);
        gone && fs::remove_file(lock).is_ok()
    }

    fn lock(&self) -> PathBuf {
        self.git.join("index.lock")
    }

    pub(crate) fn shelf(&self) -> PathBuf {
        self.common.join("discarded")
    }

    /// この作業ツリーで戻せる控えだけ。名前を使い回した別の worktree からも戻せないようにする。
    fn saved(&self, id: &str) -> Result<PathBuf, ChangeError> {
        let info = |path: &Path| path.symlink_metadata().map_err(missing_or_failed);
        let local = self.git.join("discarded").join(id);
        let mine = info(&local)?;
        // 以前の版では、worktree の登録の中に、控えごと置いていた
        if self.git != self.common && mine.is_dir() {
            return Ok(local);
        }
        let folder = self.shelf().join(id);
        if !info(&folder)?.is_dir() {
            return Err(ChangeError::Moved);
        }
        let list = info(&folder.join(LIST))?;
        let ours = if self.git == self.common {
            list.nlink() == 1
        } else {
            list.nlink() == 2 && mine.ino() == list.ino() && mine.dev() == list.dev()
        };
        (list.is_file() && ours).then_some(folder).ok_or(ChangeError::Moved)
    }

    /// 番号の控えの、場所と中身。
    pub(crate) fn kept(&self, id: &str) -> Result<(PathBuf, Vec<Item>), ChangeError> {
        // 画面から戻ってきた番号
        let number = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
        if !number(id) {
            return Err(ChangeError::Moved);
        }
        let folder = self.saved(id)?;
        let mut items = read(&folder)?;
        // 人の用意したリポジトリに、外を指す控えが入っていることがある
        if !items.iter().all(|item| within(&item.path) && item.file.as_deref().is_none_or(number)) {
            return Err(ChangeError::Moved);
        }
        // 控えへ動かす前に、消えていたもの
        items.retain(|item| item.file.as_ref().is_none_or(|file| exists(&folder.join(file))));
        Ok((folder, items))
    }

    /// 破棄した変更の控え。新しいものから。
    pub fn discarded(&self) -> Result<Vec<Discarded>, ChangeError> {
        let entries = match fs::read_dir(self.git.join("discarded")) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(vec![]),
            other => other.map_err(said)?,
        };
        let mut all = Vec::new();
        let mut failed = None;
        for entry in entries {
            let Ok(id) = entry.map_err(said)?.file_name().into_string() else { continue };
            let Ok(time) = id.parse() else { continue };
            match self.saved(&id).and_then(|folder| read(&folder)) {
                Ok(items) => all.push(Discarded { time, id, paths: items.into_iter().map(|item| item.path).collect() }),
                Err(ChangeError::Moved) => {}
                Err(e) => failed = Some(e),
            }
        }
        // 1 つの控えが壊れても、ほかの控えは戻せるようにする。読めなかっただけなら、空とは区別する。
        if all.is_empty()
            && let Some(e) = failed
        {
            return Err(e);
        }
        all.sort_by_key(|one| std::cmp::Reverse(one.time));
        Ok(all)
    }

    /// 古い控えを片付ける。
    pub(crate) fn tidy(&self) {
        let Ok(all) = self.discarded() else { return };
        for old in all.iter().filter(|one| u128::from(one.time) + KEPT < now()) {
            self.forget(&old.id);
        }
    }

    /// 今のファイルの控えを残し、その番号を返す。macOS では、中身を分け合う写し（APFS のクローン）になる。
    /// この後に git が書き換えるまでの間に変わった分は、控えに入らない。自分で置き直せるものは、`take` を使う。
    pub(crate) fn keep(&self, paths: &[&str]) -> Result<String, ChangeError> {
        self.tidy();
        self.shelve(paths, false)
    }

    /// 今のファイルを、控えへ動かし、その番号を返す。書いている途中のものは、続きも控えに入る。
    pub(crate) fn take(&self, paths: &[&str]) -> Result<String, ChangeError> {
        self.shelve(paths, true)
    }

    fn shelve(&self, paths: &[&str], moving: bool) -> Result<String, ChangeError> {
        fs::create_dir_all(self.shelf()).map_err(said)?;
        let local = (self.git != self.common).then(|| self.git.join("discarded"));
        if let Some(local) = &local {
            fs::create_dir_all(local).map_err(said)?;
        }
        let mut id = now();
        let folder = loop {
            if local.as_ref().is_some_and(|local| exists(&local.join(id.to_string()))) {
                id += 1;
                continue;
            }
            let folder = self.shelf().join(id.to_string());
            match fs::create_dir(&folder) {
                // 続けて呼ばれて、同じ時刻になることがある
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => id += 1,
                made => break made.map(|()| folder).map_err(said)?,
            }
        };
        // 一覧も、どの worktree のものかを示すリンクも、ファイルを動かす前に用意する
        let prepare = || {
            let list = folder.join(LIST);
            fs::File::create_new(&list)?;
            if let Some(local) = local {
                fs::hard_link(list, local.join(id.to_string()))?;
            }
            Ok(())
        };
        prepare().inspect_err(|_| drop(fs::remove_dir_all(&folder))).map_err(said)?;
        // ステージした分と、していない分の両方に、同じファイルが出ることがある
        let mut seen = HashSet::new();
        let paths = paths.iter().filter(|path| seen.insert(**path));
        let one = |(i, path): (usize, &&str)| {
            // 入っていたフォルダがリンクに替わっていると、その先の、別のファイルが見える
            let here = within(path) && self.blocked(path).is_none();
            let here = here && self.top.join(path).symlink_metadata().is_ok_and(|info| !info.is_dir());
            Item { path: (*path).into(), file: here.then(|| i.to_string()) }
        };
        let items: Vec<_> = paths.enumerate().map(one).collect();
        let list = || fs::write(folder.join(LIST), serde_json::to_vec(&items)?);
        let shelve = || {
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
        let id = id.to_string();
        shelve().map_err(said).inspect_err(|_| if moving { self.put_back(&id) } else { self.forget(&id) })?;
        Ok(id)
    }

    /// 控えへ動かしたものを、元の所に戻す。同じ名前のものができていれば、上書きせずに、控えに残す。
    pub(crate) fn put_back(&self, id: &str) {
        let folder = self.shelf().join(id);
        // 一覧が読めなければ、何が入っているか分からないので、消さない
        let Ok(items) = read(&folder) else { return };
        let back = |Item { path, file }: &Item| {
            let Some(from) = file.as_ref().map(|file| folder.join(file)).filter(|from| exists(from)) else {
                return true;
            };
            let at = self.top.join(path);
            at.parent().map_or(Ok(()), fs::create_dir_all).and_then(|()| shift(&from, &at)).is_ok()
        };
        // 1 つできなくても、残りも戻す
        if items.iter().filter(|item| !back(item)).count() == 0 {
            self.forget(id);
        }
    }

    pub(crate) fn forget(&self, id: &str) {
        let Ok(folder) = self.saved(id) else { return };
        let local = self.git.join("discarded").join(id);
        let remove = || {
            fs::remove_dir_all(&folder)?;
            if folder != local {
                fs::remove_file(local)?;
            }
            Ok::<_, io::Error>(())
        };
        if let Err(e) = remove() {
            ::log::warn!("could not remove kept changes: {e}");
        }
    }

    /// `path` の入っているはずのフォルダのうち、フォルダでないもの（ファイルかリンクに替わっている）。
    pub(crate) fn blocked(&self, path: &str) -> Option<String> {
        let above = Path::new(path).ancestors().skip(1).filter(|above| !above.as_os_str().is_empty());
        let mut above = above.filter(|above| self.top.join(above).symlink_metadata().is_ok_and(|info| !info.is_dir()));
        above.next().map(|above| above.display().to_string())
    }

    /// `path` がフォルダで、中に、`known` のほかのファイルがあるか。
    pub(crate) fn holds_more(&self, path: &str, known: &dyn Fn(&str) -> bool) -> bool {
        let folder = self.top.join(path);
        if !is_folder(&folder) {
            return false;
        }
        // 読めなければ、あるとみなす
        let Ok(mut entries) = fs::read_dir(folder) else { return true };
        entries.any(|entry| {
            let Ok(entry) = entry else { return true };
            let inner = format!("{path}/{}", entry.file_name().to_string_lossy());
            if is_folder(&entry.path()) { self.holds_more(&inner, known) } else { !known(&inner) }
        })
    }

    /// `path` に置く。もう何かあれば、上書きせずに断る。`make` は、渡された場所に作る。
    pub(crate) fn put(&self, path: &str, make: impl FnOnce(&Path) -> io::Result<()>) -> Result<(), ChangeError> {
        // 間のフォルダが、外へのリンクに替わっていることがある
        place(&self.inside(path)?, make).map_err(|e| match e.kind() {
            io::ErrorKind::AlreadyExists => ChangeError::Overlaps(path.into()),
            _ => said(e),
        })
    }

    /// `path` の入っていたフォルダが、空になっていれば消す。
    pub(crate) fn prune(&self, path: &str) {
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

fn now() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis()
}

/// 作業ツリーの中を指す書き方か。
fn within(path: &str) -> bool {
    !path.is_empty() && Path::new(path).components().all(|part| matches!(part, Component::Normal(_)))
}

fn exists(path: &Path) -> bool {
    path.symlink_metadata().is_ok()
}

fn is_folder(path: &Path) -> bool {
    path.symlink_metadata().is_ok_and(|info| info.is_dir())
}

/// 空のフォルダだけでできていれば、消す。
pub(crate) fn clear(folder: &Path) {
    if !is_folder(folder) {
        return;
    }
    fs::read_dir(folder).into_iter().flatten().flatten().for_each(|entry| clear(&entry.path()));
    let _ = fs::remove_dir(folder);
}

/// `at` に、まだ何も無ければ置く。あれば `AlreadyExists`。`make` は、渡された場所（隣の、仮の名前）に作る。
fn place(at: &Path, make: impl FnOnce(&Path) -> io::Result<()>) -> io::Result<()> {
    let aside = beside(at);
    make(&aside).and_then(|()| rename(&aside, at)).inspect_err(|_| drop(fs::remove_file(&aside)))
}

/// 隣の、仮の名前。
fn beside(path: &Path) -> PathBuf {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    path.with_file_name(format!(".moving-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)))
}

/// 動かす。動かす先に何かあれば `AlreadyExists`。
pub(crate) fn shift(from: &Path, to: &Path) -> io::Result<()> {
    match rename(from, to) {
        Err(e) if e.kind() == io::ErrorKind::CrossesDevices => {}
        done => return done,
    }
    // 記録（`.git`）が、別のディスクにある。名前を変えてから写すと、写した後に書き換わらない
    let aside = beside(from);
    fs::rename(from, &aside)?;
    // 戻せないのは、その間に同じ名前で作られたとき。どちらも消さずに残す
    place(to, |made| copy(&aside, made)).inspect_err(|_| drop(rename(&aside, from)))?;
    fs::remove_file(&aside)
}

/// 名前を変える。`to` に何かあれば、上書きせずに `AlreadyExists`（ふつうの `rename` は、黙って上書きする）。
fn rename(from: &Path, to: &Path) -> io::Result<()> {
    let [old, new] = [from, to].map(|path| CString::new(path.as_os_str().as_bytes()));
    let (old, new) = (old?, new?);
    // SAFETY: どちらも、NUL で終わる文字で、呼んでいる間は生きている
    if unsafe { libc::renamex_np(old.as_ptr(), new.as_ptr(), libc::RENAME_EXCL) } == 0 {
        return Ok(());
    }
    let e = io::Error::last_os_error();
    // この呼び方を知らないディスク（ネットワークのものなど）では、確かめてから変える
    match e.raw_os_error() {
        Some(libc::ENOTSUP | libc::EINVAL) if exists(to) => Err(io::ErrorKind::AlreadyExists.into()),
        Some(libc::ENOTSUP | libc::EINVAL) => fs::rename(from, to),
        _ => Err(e),
    }
}

fn missing_or_failed(e: io::Error) -> ChangeError {
    if e.kind() == io::ErrorKind::NotFound { ChangeError::Moved } else { said(e) }
}

fn read(folder: &Path) -> Result<Vec<Item>, ChangeError> {
    let list = fs::read(folder.join(LIST)).map_err(missing_or_failed)?;
    // 一覧を書き込む前の控えは、まだ使えない。
    if list.is_empty() {
        return Err(ChangeError::Moved);
    }
    serde_json::from_slice(&list).map_err(|e| ChangeError::Failed(e.to_string()))
}

/// リンクは、リンクのまま写す。
pub(crate) fn copy(from: &Path, to: &Path) -> io::Result<()> {
    if from.is_symlink() { symlink(fs::read_link(from)?, to) } else { fs::copy(from, to).map(drop) }
}

pub(crate) fn said(e: io::Error) -> ChangeError {
    ChangeError::Failed(e.to_string())
}
