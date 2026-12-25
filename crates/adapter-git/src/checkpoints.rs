//! 会話の往復ごとの、作業フォルダの記録（`chat` の `Checkpoints`）。
//!
//! 記録は、git の tree のまま、隠した参照から指す。コミットにしないのは、`git log --all` やほかの道具の一覧に出さないため。
//! 会話 1 つに参照 1 つで、指す tree の下に、残してある記録を全部ぶら下げる。会話を消すときは、その参照を消せば足りる。
//! 利用者のステージ（index）は、写しを使い、触らない。ブランチとコミットにも触らない。

use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    process,
    sync::atomic::{AtomicU32, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use changes::{ChangeError, Scope};
use chat::{Changed, ChatId, Checkpoints, How, KEPT_FOR, Snapshot, Work};
use git_command::Look;

use crate::{Repository, mark, status::INNER};

/// 参照の置き場所。その下に、どのアプリのデータかの印と、会話の番号が付く。
const REFS: &str = "refs/chat-checkpoints";
/// これより大きいファイルは、中身を残さない（バイト）。
const LARGE: u64 = 5 << 20;
/// 1 回に新しく残す量の上限（バイト）。無視の書き忘れで、ビルドの結果などを残し続けないように。
const ROOM: u64 = 50 << 20;
/// 残しておく数と、時間（ミリ秒）。
const KEPT: usize = 200;
const LONG: u64 = KEPT_FOR as u64 * 1000;
/// 中身を残していないファイルの番号の始まり。サブモジュールのコミットと同じ形で、大きさと時刻を書いておく
/// （中身は分からなくても、変わったことは分かるように）。本物の番号が、こう始まることは無いとみなす。
const UNSAVED: &str = "0000000000";

/// 記録するときの git の指定。
const QUIET: &[&str] = &[
    // 写しのステージの置き場所に、分けたファイルを作らせない
    "-c",
    "core.splitIndex=false",
    // 改行の書き方が違っても、断らずに残す
    "-c",
    "core.safecrlf=false",
    // 履歴（reflog）を残させない。消した記録が、いつまでも残る
    "-c",
    "core.logAllRefUpdates=false",
];

/// 隠した git の参照に残す。
pub struct GitCheckpoints {
    /// どのアプリのデータか。開発用など、別のデータの同じ番号の会話と、混ざらないように
    owner: String,
}

/// tree の中の 1 つ。種類と番号。
type Entry = (String, String);

/// 2 つの tree で違うもの 1 つ。無ければ、種類が `000000`。
struct Differing {
    path: String,
    before: Entry,
    after: Entry,
}

impl Differing {
    fn how(&self) -> How {
        let inner = |(kind, _): &Entry| kind == "160000";
        if inner(&self.before) || inner(&self.after) {
            How::Unsaved
        } else if missing(&self.before) {
            How::Added
        } else if missing(&self.after) {
            How::Deleted
        } else {
            How::Changed
        }
    }
}

fn missing((kind, _): &Entry) -> bool {
    kind == "000000"
}

/// 中身を残していないファイルの番号か。
pub(crate) fn unsaved(id: &str) -> bool {
    // 全部 0 は、「無い」という意味
    id.starts_with(UNSAVED) && id.bytes().any(|byte| byte != b'0')
}

/// ステージの写し。使い終えたら消える。
struct Scratch(PathBuf);

impl Scratch {
    fn empty() -> Self {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let count = COUNT.fetch_add(1, Ordering::Relaxed);
        Self(std::env::temp_dir().join(format!("chat-checkpoint-{}-{count}", process::id())))
    }

    /// 利用者のステージを写す。変わっていないファイルを、読み直さずに済む。
    fn copy(index: &Path) -> std::io::Result<Self> {
        let scratch = Self::empty();
        if index.exists() {
            fs::copy(index, &scratch.0)?;
            // git は、ステージと同じ時刻に変わったファイルを、中身で確かめ直す。時刻が進むと、見落とす
            File::options().write(true).open(&scratch.0)?.set_modified(index.metadata()?.modified()?)?;
        }
        Ok(scratch)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
        let _ = fs::remove_file(self.0.with_extension("lock"));
    }
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_millis() as u64)
}

fn failed(e: ChangeError) -> String {
    format!("{e:?}")
}

/// 記録を残すための、1 つの作業フォルダ。
struct Place {
    at: Repository,
    /// 利用者がそこで作業させているフォルダなので、設定に書かれた filter は、ふつうの git と同じに動かす
    look: Look,
}

impl Place {
    fn find(folder: &str) -> Result<Option<Self>, String> {
        match Repository::find(Path::new(folder)) {
            Err(ChangeError::Unmanaged) => Ok(None),
            Err(e) => Err(failed(e)),
            Ok(at) => Ok(Some(Self { look: Look::trusted(&at.top), at })),
        }
    }

    fn need(folder: &str) -> Result<Self, String> {
        Self::find(folder)?.ok_or_else(|| "not a repository".into())
    }

    fn git(&self, args: &[&str]) -> Result<String, String> {
        self.look.text(&[QUIET, args].concat())
    }

    /// `index` をステージの代わりにして、`input` を渡す。
    fn staged(&self, index: &Scratch, args: &[&str], input: &[u8]) -> Result<Vec<u8>, String> {
        self.look.given_index(&index.0, &[QUIET, args].concat(), input)
    }

    /// `\0` で区切られたもの。
    fn list(&self, index: &Scratch, args: &[&str]) -> Result<Vec<String>, String> {
        let found = self.staged(index, args, b"")?;
        Ok(String::from_utf8_lossy(&found).split_terminator('\0').map(str::to_owned).collect())
    }

    fn head(&self) -> Option<String> {
        self.git(&["rev-parse", "--verify", "--quiet", "HEAD^{commit}"]).ok()
    }

    /// 今の様子の tree を作る。管理しているものと、まだ管理していないもの（無視しているものを除く）が入る。
    fn write(&self) -> Result<String, String> {
        let index = Scratch::copy(&self.at.git.join("index")).map_err(|e| e.to_string())?;
        let mut paths: BTreeSet<_> =
            self.list(&index, &["diff-files", "--name-only", "-z", INNER])?.into_iter().collect();
        // 末尾が / のものは、中にある別のリポジトリ
        let others = self.list(&index, &["ls-files", "--others", "--exclude-standard", "-z"])?;
        paths.extend(others.into_iter().filter(|path| !path.ends_with('/')));

        let (mut gone, mut kept, mut marks) = (vec![], vec![], vec![]);
        let mut left = ROOM;
        for path in &paths {
            let at = self.at.top.join(path);
            // 入っていたフォルダがリンクに替わっていると、その先の、別のファイルが見える
            let info = at.symlink_metadata().ok().filter(|_| self.at.blocked(path).is_none());
            match info {
                Some(info) if info.is_symlink() || info.is_dir() && at.join(".git").exists() => kept.push(path),
                Some(info) if info.is_file() => {
                    let size = info.len();
                    if size <= LARGE.min(left) && File::open(&at).is_ok() {
                        left -= size;
                        kept.push(path);
                    } else {
                        let time =
                            (info.mtime() as u64).wrapping_mul(1_000_000_000).wrapping_add(info.mtime_nsec() as u64);
                        marks.push((format!("{size:020x}{time:020x}"), path));
                    }
                }
                _ => gone.push(path),
            }
        }
        let lines = |paths: Vec<&String>| paths.into_iter().map(|path| format!("{path}\0")).collect::<String>();
        if !gone.is_empty() {
            self.staged(&index, &["update-index", "--force-remove", "-z", "--stdin"], lines(gone).as_bytes())?;
        }
        if !kept.is_empty() {
            // --remove: 見た後に消えたものは、無かったことにする
            let add = ["update-index", "--add", "--remove", "--replace", "-z", "--stdin"];
            self.staged(&index, &add, lines(kept).as_bytes())?;
        }
        if !marks.is_empty() {
            let width = if self.git(&["rev-parse", "--show-object-format"])? == "sha256" { 64 } else { 40 };
            let marks: String = marks.iter().map(|(id, path)| format!("160000 {id:0>width$} 0\t{path}\0")).collect();
            self.set(&index, &marks)?;
        }
        self.tree(&index)
    }

    fn set(&self, index: &Scratch, entries: &str) -> Result<(), String> {
        let add = ["update-index", "--add", "--replace", "-z", "--index-info"];
        self.staged(index, &add, entries.as_bytes()).map(drop)
    }

    fn tree(&self, index: &Scratch) -> Result<String, String> {
        // 一部だけを取ってきたリポジトリでは、手元に無いものがある
        let tree = self.staged(index, &["write-tree", "--missing-ok"], b"")?;
        Ok(String::from_utf8_lossy(&tree).trim().to_owned())
    }

    fn differing(&self, from: &str, to: &str) -> Result<Vec<Differing>, String> {
        let found =
            self.git(&["diff-tree", "-r", "-z", "--raw", "--no-renames", "--no-abbrev", tree(from)?, tree(to)?])?;
        let mut records = found.split_terminator('\0');
        let mut all = vec![];
        while let Some((line, path)) = records.next().zip(records.next()) {
            let fields: Vec<_> = line.trim_start_matches(':').split(' ').collect();
            let &[before, after, old, new, _] = &fields[..] else { return Err("an unexpected difference".into()) };
            let entry = |kind: &str, id: &str| (kind.to_owned(), id.to_owned());
            all.push(Differing { path: path.into(), before: entry(before, old), after: entry(after, new) });
        }
        Ok(all)
    }

    /// `differing` と、その変わり方。書き戻しても元の中身になるとは限らないものは、残していないものとして扱う。
    fn compared(&self, from: &str, to: &str) -> Result<Vec<(Differing, How)>, String> {
        let all = self.differing(from, to)?;
        let reshaped = self.reshaped(&all)?;
        let how = |one: &Differing| if reshaped.contains(&one.path) { How::Unsaved } else { one.how() };
        Ok(all.into_iter().map(|one| (how(&one), one)).map(|(how, one)| (one, how)).collect())
    }

    /// 中身を書き換える filter が動くもの（ノートブックの出力を削るものなど）。残るのは、書き換えた後の中身だけ。
    /// Git LFS は、元の中身に戻せる。
    fn reshaped(&self, all: &[Differing]) -> Result<BTreeSet<String>, String> {
        let paths: String = all.iter().map(|one| format!("{}\0", one.path)).collect();
        let found = self.look.given(&["check-attr", "-z", "--stdin", "filter"], paths.as_bytes())?;
        let found = String::from_utf8_lossy(&found);
        let words: Vec<_> = found.split_terminator('\0').collect();
        let named = words.as_chunks::<3>().0.iter().map(|[path, _, name]| (*path, *name));
        let named: Vec<_> = named.filter(|(_, name)| !["unspecified", "unset", "set", "lfs"].contains(name)).collect();
        if named.is_empty() {
            return Ok(BTreeSet::new());
        }
        // 名前が書いてあるだけで、入れていなければ、何も動かない。1 つも無ければ、失敗として返る
        let ask = ["config", "--null", "--name-only", "--get-regexp", r"^filter\..*\.(clean|process)$"];
        let set = self.git(&ask).unwrap_or_default();
        let set: BTreeSet<_> =
            set.split('\0').filter_map(|key| Some(key.strip_prefix("filter.")?.rsplit_once('.')?.0)).collect();
        Ok(named.into_iter().filter(|(_, name)| set.contains(name)).map(|(path, _)| path.to_owned()).collect())
    }

    /// ファイルと、それで空になったフォルダを消す。中身は、今の様子の記録に残っている。
    fn remove(&self, path: &str) -> io::Result<()> {
        // 間のフォルダが無ければ、ファイルも無い。リンクに替わっていれば、その先にあるのは、別のファイル
        let Some(at) = self.at.inside(path).ok().filter(|_| self.at.blocked(path).is_none()) else { return Ok(()) };
        // 先に戻したもののフォルダに、替わっている
        if at.symlink_metadata().is_ok_and(|info| info.is_dir()) {
            return Ok(());
        }
        match fs::remove_file(&at) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => {
                self.at.prune(path);
                Ok(())
            }
        }
    }

    /// 往復の間に、pull や checkout で入ってきた分を、`before` にも入れた tree。入ってきたものが無ければ、`before` のまま。
    fn without_incoming(&self, before: &Snapshot, after: &Snapshot) -> Result<String, String> {
        let same = || Ok(before.tree.clone());
        let (Some(old), Some(new)) = (&before.head, &after.head) else { return same() };
        if old == new {
            return same();
        }
        // 往復が始まる前からあったコミットは、ほかから入ってきたもの。エージェントのコミットは、始まった後にできる
        let start = before.time - 1;
        let made = self.git(&["log", "-1", "--format=%ct", new])?.parse::<i64>().unwrap_or(i64::MAX);
        let theirs = if made <= start {
            new.clone()
        } else {
            self.git(&["rev-list", "--max-count=1", &format!("--min-age={start}"), new, &format!("^{old}")])?
        };
        if theirs.is_empty() {
            return same();
        }
        let paths = |from: &str, to: &str| -> Result<BTreeSet<String>, String> {
            Ok(self.differing(from, to)?.into_iter().map(|one| one.path).collect())
        };
        // 始まる前にコミットのままで、終わったときに入ってきたもののままなら、エージェントは触っていない
        let touched = &paths(old, &before.tree)? | &paths(&theirs, &after.tree)?;
        let came: String = self
            .differing(&before.tree, &after.tree)?
            .into_iter()
            .filter(|one| !touched.contains(&one.path))
            // 種類が 0 なら、無くなったこと
            .map(|Differing { path, after: (kind, id), .. }| format!("{kind} {id} 0\t{path}\0"))
            .collect();
        if came.is_empty() {
            return same();
        }
        let index = Scratch::empty();
        self.staged(&index, &["read-tree", &before.tree], b"")?;
        self.set(&index, &came)?;
        self.tree(&index)
    }
}

/// tree の番号。画面や保存先から戻ってくるので、ほかの書き方は断る（別の意味で読まれないように）。
fn tree(id: &str) -> Result<&str, String> {
    let plain = !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_hexdigit());
    if plain { Ok(id) } else { Err("not a tree".into()) }
}

impl GitCheckpoints {
    /// `data` は、アプリのデータを置くフォルダ。
    pub fn new(data: &Path) -> Self {
        Self { owner: mark(data.as_os_str().as_encoded_bytes()) }
    }

    fn reference(&self, chat: ChatId) -> String {
        format!("{REFS}/{}/{}", self.owner, chat.0)
    }

    /// `trees` を、会話の参照の下に足す。古いものと、多すぎるものは手放す（次の `git gc` で消える）。
    fn hold(&self, place: &Place, chat: ChatId, trees: &[&str]) -> Result<(), String> {
        let reference = self.reference(chat);
        let held = place.git(&["rev-parse", "--verify", "--quiet", &reference]);
        let held = held.map_or(Ok(String::new()), |held| place.git(&["ls-tree", &held]))?;
        // 名前は、残した時刻。並べた順が、残した順になる
        let mut all: BTreeMap<u64, String> = BTreeMap::new();
        for line in held.lines() {
            let entry =
                line.split_once('\t').and_then(|(entry, name)| Some((name.parse().ok()?, entry.split(' ').nth(2)?)));
            all.extend(entry.map(|(name, id)| (name, id.to_owned())));
        }
        let now = now();
        for tree in trees {
            // すぐ前と同じなら、時刻だけを新しくする
            let last = all.pop_last();
            let name = last.as_ref().map_or(now, |(name, _)| now.max(name + 1));
            all.extend(last.filter(|(_, last)| last != tree));
            all.insert(name, (*tree).to_owned());
        }
        let old = all.len().saturating_sub(KEPT);
        let kept = all.iter().skip(old).filter(|(name, _)| **name + LONG >= now);
        let lines: String = kept.map(|(name, id)| format!("040000 tree {id}\t{name:015}\n")).collect();
        let top = place.look.given(&["mktree"], lines.as_bytes())?;
        place.git(&["update-ref", &reference, String::from_utf8_lossy(&top).trim()]).map(drop)
    }

    fn record(&self, place: &Place, chat: ChatId) -> Result<Snapshot, String> {
        let time = (now() / 1000) as i64;
        let snapshot = Snapshot { tree: place.write()?, head: place.head(), time };
        self.hold(place, chat, &[&snapshot.tree])?;
        Ok(snapshot)
    }
}

impl Checkpoints for GitCheckpoints {
    fn take(&self, folder: &str, chat: ChatId) -> Result<Option<Snapshot>, String> {
        Place::find(folder)?.map(|place| self.record(&place, chat)).transpose()
    }

    fn finish(&self, folder: &str, chat: ChatId, before: &Snapshot) -> Result<Work, String> {
        let place = Place::need(folder)?;
        let to = self.record(&place, chat)?;
        let from = place.without_incoming(before, &to)?;
        if from != before.tree {
            self.hold(&place, chat, &[&from, &to.tree])?;
        }
        let scope = Scope::Trees { from: from.clone(), to: to.tree.clone() };
        let listed = place.at.files(&scope).map_err(failed)?;
        let sum = |of: fn(&changes::File) -> Option<u32>| listed.files.iter().filter_map(of).sum();
        let files = listed.files.len() as u32 + listed.more;
        Ok(Work { from, to, files, added: sum(|file| file.added), deleted: sum(|file| file.deleted) })
    }

    fn compare(&self, folder: &str, from: &str, to: &str) -> Result<Vec<Changed>, String> {
        let compared = Place::need(folder)?.compared(from, to)?;
        Ok(compared.into_iter().map(|(one, how)| Changed { how, path: one.path }).collect())
    }

    fn restore(&self, folder: &str, now: &str, to: &str, files: &[String]) -> Result<Vec<String>, String> {
        let place = Place::need(folder)?;
        let wanted: BTreeSet<_> = files.iter().collect();
        let mut compared = place.compared(now, to)?;
        compared.retain(|(one, _)| wanted.contains(&one.path));
        let mut left = vec![];
        let mut writing = vec![];
        for (Differing { path, .. }, how) in &compared {
            match how {
                How::Unsaved => left.push(path.clone()),
                // 先に消す。ファイルとフォルダが入れ替わっていることがある
                How::Deleted => place.remove(path).map_err(|e| format!("{path}: {e}"))?,
                How::Added | How::Changed => writing.push((path, *how)),
            }
        }
        let (blocked, writing): (Vec<_>, Vec<_>) = writing.into_iter().partition(|(path, how)| {
            let found = place.at.top.join(path).symlink_metadata();
            // 今の記録に無いのに、ある。後から無視するようになったファイルなどで、上書きすると、中身がどこにも残らない
            let unknown = *how == How::Added && found.is_ok();
            // 同じ名前のフォルダか、入っていたフォルダの名前のファイルが残っていると、git は、それを中身ごと消して書く
            unknown || found.is_ok_and(|info| info.is_dir()) || place.at.blocked(path).is_some()
        });
        left.extend(blocked.into_iter().map(|(path, _)| path.clone()));
        if !writing.is_empty() {
            let index = Scratch::empty();
            place.staged(&index, &["read-tree", tree(to)?], b"")?;
            let lines: String = writing.iter().map(|(path, _)| format!("{path}\0")).collect();
            place.staged(&index, &["checkout-index", "--force", "-z", "--stdin"], lines.as_bytes())?;
        }
        Ok(left)
    }

    fn forget(&self, folder: &str, chat: ChatId) {
        // もう無いフォルダや、git で管理していないフォルダには、記録も無い
        let Ok(Some(place)) = Place::find(folder) else { return };
        if let Err(e) = place.git(&["update-ref", "-d", &self.reference(chat)]) {
            ::log::warn!("could not remove the checkpoints of a chat: {e}");
        }
    }

    fn sweep(&self, folder: &str, alive: &dyn Fn(ChatId) -> bool) {
        let Ok(Some(place)) = Place::find(folder) else { return };
        let own = format!("{REFS}/{}/", self.owner);
        let found = place.git(&["for-each-ref", "--format=%(refname)", &own]).unwrap_or_default();
        let chats = found.lines().filter_map(|name| Some(ChatId(name.strip_prefix(&own)?.parse().ok()?)));
        chats.filter(|chat| !alive(*chat)).for_each(|chat| self.forget(folder, chat));
    }
}
