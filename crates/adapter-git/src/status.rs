//! 作業フォルダの、今の様子。

use std::{
    collections::HashMap,
    fs::{File as Opened, read_to_string},
    io::Read,
    path::Path,
    thread,
};

use changes::{Area, Base, ChangeError, Changes, Doing, File, Kind, Operation, Side, Sides, Upstream};

use crate::{Repository, mark};

/// 一覧に入れる数。無視の書き忘れで、何万ものファイルが並んでも、画面が固まらないように
pub(crate) const MOST: usize = 2000;
/// サブモジュールの中では、git を動かさない（そちらの設定に書かれたプログラムは、止めていない）。使うコミットが変わったことだけを見る
pub(crate) const INNER: &str = "--ignore-submodules=dirty";
/// 行を数えるのに読む、まだ管理していないファイルの大きさと、数（どちらも、これより多ければ数えない）
const COUNTED: (u64, usize) = (1 << 20, 300);
/// ここまでに 0 のバイトがあれば、文字のファイルではない（git と同じ見分け方）
const HEAD: usize = 8000;

/// パス → 足した行と、消した行の数。文字のファイルでなければ None。
pub(crate) type Counts = HashMap<String, (Option<u32>, Option<u32>)>;

impl Repository {
    /// 今の様子。`base` は、起点のブランチ（無ければ、リモートの既定のブランチ）。
    pub fn changes(&self, base: Option<&str>) -> Result<Changes, ChangeError> {
        let Status { head, branch, upstream, mut files, staged } = self.status()?;
        let more = files.len().saturating_sub(MOST) as u32;
        files.truncate(MOST);
        let look = &self.look;
        let has = |area| files.iter().any(|file| file.area == area);
        let (counts, (base, direct), upstream, remote) = thread::scope(|scope| {
            // 数えられなくても、一覧は見せる
            let staged =
                has(Area::Staged).then(|| scope.spawn(|| self.counts(&["diff-index", "--cached", &self.head()?])));
            let unstaged = has(Area::Unstaged).then(|| scope.spawn(|| self.counts(&["diff-files"])));
            let base = scope.spawn(|| {
                let base = self.base(base);
                let name = base.as_ref().map(|base| base.name.as_str());
                let direct = branch.as_deref().is_some_and(|branch| self.is_direct(branch, name));
                (base, direct)
            });
            let upstream = scope.spawn(|| self.upstream(branch.as_deref()?, upstream));
            let remote = look.text(&["remote"]).is_ok_and(|names| !names.is_empty());
            let counts =
                [staged, unstaged].map(|counts| counts.and_then(|counts| join(counts).ok()).unwrap_or_default());
            (counts, join(base), join(upstream), remote)
        });
        for file in &mut files {
            let [staged, unstaged] = &counts;
            let counts = match file.area {
                Area::Staged => staged.get(&file.path),
                Area::Unstaged => unstaged.get(&file.path),
                _ => None,
            };
            (file.added, file.deleted) = counts.copied().unwrap_or_default();
        }
        self.count(&mut files);
        let mut changes = Changes {
            top: self.top.display().to_string(),
            prefix: self.prefix.clone(),
            base: base.filter(|base| Some(&base.name) != branch.as_ref()),
            branch,
            head,
            upstream,
            doing: self.doing(),
            files,
            more,
            staged,
            remote,
            direct,
            next: None,
        };
        changes.next = changes.decide();
        Ok(changes)
    }

    /// 変わったものの全部（行は数えない）。
    pub(crate) fn status(&self) -> Result<Status, ChangeError> {
        let (status, untracked) = thread::scope(|scope| {
            // どちらも、作業フォルダを全部見るので、時間がかかる
            let untracked = scope.spawn(|| self.untracked());
            let kinds = ["--untracked-files=no", INNER, "--find-renames", "--ahead-behind"];
            let status = self.look.text(&[&["status", "--porcelain=v2", "--branch", "-z"][..], &kinds].concat());
            (status, join(untracked))
        });
        let mut status = read(&status.map_err(ChangeError::Failed)?);
        status.files.extend(untracked?.into_iter().map(added));
        Ok(status)
    }

    /// まだ管理していないファイル。中にある別のリポジトリ（エージェントが作った worktree など）は、入れない。
    pub(crate) fn untracked(&self) -> Result<Vec<String>, ChangeError> {
        let names = self.look.text(&["ls-files", "--others", "--exclude-standard", "-z"]);
        let names = names.map_err(ChangeError::Failed)?;
        Ok(names.split_terminator('\0').filter(|name| !name.ends_with('/')).map(str::to_owned).collect())
    }

    /// 比べて違うファイルの、行の数。`how` は、比べ方（`diff-index` など）。
    pub(crate) fn counts(&self, how: &[&str]) -> Result<Counts, ChangeError> {
        let args = [&how[..1], &["--numstat", "-z", "-M", "--no-ext-diff", "--no-textconv", INNER], &how[1..]].concat();
        Ok(counts(self.look.text(&args).map_err(ChangeError::Failed)?.split_terminator('\0')))
    }

    /// まだ管理していないファイルの行を数える。
    pub(crate) fn count(&self, files: &mut [File]) {
        for file in files.iter_mut().filter(|file| file.area == Area::Untracked).take(COUNTED.1) {
            file.added = lines(&self.top.join(&file.path));
            file.deleted = file.added.map(|_| 0);
        }
    }

    /// 起点のブランチ（`origin/main` の形）。選んでいなければ、リモートの既定のブランチ。
    pub fn base_name(&self, chosen: Option<&str>) -> Option<String> {
        // マージした後に消したものなど、もう無ければ、選んでいないのと同じにする
        if let Some(chosen) = chosen.filter(|chosen| self.commit(chosen).is_ok()) {
            return Some(chosen.into());
        }
        let look = &self.look;
        let head = self.points_to("refs/remotes/origin/HEAD");
        let head = head.and_then(|full| Some(full.strip_prefix("refs/remotes/")?.to_owned()));
        // `git clone` していないリポジトリには、HEAD の記録が無い
        let mut names = head.into_iter().chain(["origin/main", "origin/master", "main", "master"].map(str::to_owned));
        names.find(|name| {
            let place = if name.contains('/') { "remotes" } else { "heads" };
            look.text(&["show-ref", "--verify", "--quiet", &format!("refs/{place}/{name}")]).is_ok()
        })
    }

    fn base(&self, chosen: Option<&str>) -> Option<Base> {
        let name = self.base_name(chosen)?;
        let (ahead, behind) = self.apart(&name)?;
        Some(Base { name, ahead, behind })
    }

    /// `name` から見て、進んだ数と遅れた数。
    fn apart(&self, name: &str) -> Option<(u32, u32)> {
        let commit = self.commit(name).ok()?;
        let count = self.look.text(&["rev-list", "--left-right", "--count", &format!("{commit}...HEAD")]).ok()?;
        let (behind, ahead) = count.split_once('\t')?;
        Some((ahead.parse().ok()?, behind.parse().ok()?))
    }

    /// 追いかけているブランチの、リモートと、そこでの名前。名前の違うブランチから始めただけ（`git switch -c fix origin/main`）の
    /// ものは、push する先ではないので、None。
    pub(crate) fn tracked(&self, branch: &str) -> Option<(String, String)> {
        let ask = |key: &str| self.look.text(&["config", key]).ok();
        let theirs = ask(&format!("branch.{branch}.merge"))?;
        let named = || ask("push.default").is_some_and(|how| ["upstream", "tracking"].contains(&how.as_str()));
        let remote = ask(&format!("branch.{branch}.remote"))?;
        (theirs == format!("refs/heads/{branch}") || named()).then_some((remote, theirs))
    }

    /// push する先。`found` は、追いかけているブランチ。
    fn upstream(&self, branch: &str, found: Option<Tracked>) -> Option<Upstream> {
        let (remote, _) = self.tracked(branch)?;
        let (name, counts) = match (self.push_remote(branch).filter(|own| *own != remote), found) {
            // 取り込む先とは別の所に push する。まだ無ければ、これから作る
            (Some(own), _) => {
                let name = format!("{own}/{branch}");
                let counts = self.apart(&format!("refs/remotes/{name}"))?;
                (name, Some(counts))
            }
            (None, Some(found)) => found,
            // 場所が URL で書かれていて、向こうのことは分からない（フォークのプルリクエストを取り出したものなど）
            (None, None) => (remote, None),
        };
        let Some((ahead, behind)) = counts else {
            return Some(Upstream { name, tip: None, ahead: 0, behind: 0, rewritten: false });
        };
        let tip = self.commit(&format!("refs/remotes/{name}")).ok();
        let rewritten = ahead > 0 && behind > 0 && tip.as_ref().is_some_and(|tip| self.had(branch, tip));
        Some(Upstream { name, tip, ahead, behind, rewritten })
    }

    /// `commit` が、ブランチの前の先端のどれかに入っているか。入っていれば、書き換えて外したもので、ほかの人のものではない
    /// （`git push --force-if-includes` と同じ見分け方）。
    pub(crate) fn had(&self, branch: &str, commit: &str) -> bool {
        let branch = format!("refs/heads/{branch}");
        let before = self.look.text(&["log", "--walk-reflogs", "--max-count=500", "--format=^%H", &branch]);
        let Ok(before) = before.map(|before| format!("{commit}\n{before}\n")) else { return false };
        let left = self.look.given(&["rev-list", "--max-count=1", "--stdin"], before.as_bytes());
        left.is_ok_and(|left| left.is_empty())
    }

    /// 途中で止まっている操作。
    pub(crate) fn doing(&self) -> Option<Doing> {
        let has = |name: &str| self.git.join(name).exists();
        let word = |name: &str| read_to_string(self.git.join(name)).ok().map(|text| text.trim().to_owned());
        // リベースの間は、ほかの印も一緒にあることがある
        for (folder, now, all) in [("rebase-merge", "msgnum", "end"), ("rebase-apply", "next", "last")] {
            // git am の途中は、リベースではない
            if has(folder) && !has("rebase-apply/applying") {
                let number = |name: &str| word(&format!("{folder}/{name}"))?.parse().ok();
                let branch = word(&format!("{folder}/head-name"));
                let branch = branch.and_then(|branch| branch.strip_prefix("refs/heads/").map(str::to_owned));
                return Some(Doing { operation: Operation::Rebase, branch, step: number(now).zip(number(all)) });
            }
        }
        let marks = [
            ("MERGE_HEAD", Operation::Merge),
            ("CHERRY_PICK_HEAD", Operation::CherryPick),
            ("REVERT_HEAD", Operation::Revert),
            ("BISECT_LOG", Operation::Bisect),
        ];
        let found = marks.into_iter().find(|(name, _)| has(name));
        found.map(|(_, operation)| Doing { operation, branch: None, step: None })
    }
}

fn join<T>(thread: thread::ScopedJoinHandle<'_, T>) -> T {
    thread.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic))
}

/// まだ管理していないファイル。
pub(crate) fn added(path: String) -> File {
    File {
        area: Area::Untracked,
        path,
        old: None,
        kind: Kind::Added,
        added: None,
        deleted: None,
        submodule: false,
        sides: None,
    }
}

/// 文字のファイルではない。
pub(crate) fn binary(bytes: &[u8]) -> bool {
    bytes[..bytes.len().min(HEAD)].contains(&0)
}

/// 文字のファイルの、行の数。リンクはたどらない。
fn lines(path: &Path) -> Option<u32> {
    let info = path.symlink_metadata().ok()?;
    if info.is_symlink() {
        return Some(1);
    }
    if !info.is_file() || info.len() > COUNTED.0 {
        return None;
    }
    let mut bytes = vec![];
    Opened::open(path).ok()?.take(COUNTED.0).read_to_end(&mut bytes).ok()?;
    let ends = bytes.iter().filter(|byte| **byte == b'\n').count();
    let rest = usize::from(bytes.last().is_some_and(|last| *last != b'\n'));
    (!binary(&bytes)).then_some((ends + rest) as u32)
}

/// `--numstat -z` の結果（NUL で分けたもの）。
pub(crate) fn counts<'a>(records: impl IntoIterator<Item = &'a str>) -> Counts {
    let mut all = Counts::new();
    let mut records = records.into_iter();
    while let Some(record) = records.next() {
        let [added, deleted, path] = record.splitn(3, '\t').collect::<Vec<_>>()[..] else { continue };
        // 名前を変えたものは、パスが空で、前と後のパスが続く
        let path = if path.is_empty() { records.nth(1).unwrap_or_default() } else { path };
        all.insert(path.into(), (added.parse().ok(), deleted.parse().ok()));
    }
    all
}

/// 追いかけているブランチの名前と、進んだ数・遅れた数（リモートから消えていれば None）。
type Tracked = (String, Option<(u32, u32)>);

#[derive(Default)]
pub(crate) struct Status {
    pub head: Option<String>,
    pub branch: Option<String>,
    upstream: Option<Tracked>,
    pub files: Vec<File>,
    /// ステージした中身の印
    pub staged: String,
}

pub(crate) fn kind(letter: char) -> Option<Kind> {
    Some(match letter {
        'A' => Kind::Added,
        'M' => Kind::Changed,
        'D' => Kind::Deleted,
        'R' => Kind::Renamed,
        'C' => Kind::Copied,
        'T' => Kind::Retyped,
        _ => return None,
    })
}

/// `git status --porcelain=v2 --branch -z` の結果。
fn read(status: &str) -> Status {
    let mut found = Status::default();
    let (mut conflicted, mut staged, mut unstaged) = (vec![], vec![], vec![]);
    let mut contents = String::new();
    let mut records = status.split_terminator('\0');
    while let Some(record) = records.next() {
        let Some((sort, rest)) = record.split_once(' ') else { continue };
        // パスの前にある項目の数
        let before = match sort {
            "#" => {
                header(&mut found, rest);
                continue;
            }
            "1" => 7,
            "2" => 8,
            "u" => 9,
            _ => continue,
        };
        let old = if sort == "2" { records.next() } else { None };
        let fields: Vec<_> = rest.splitn(before + 1, ' ').collect();
        let (Some(path), &[x, y]) = (fields.get(before), &fields[0].chars().collect::<Vec<_>>()[..]) else { continue };
        let file = |area, letter| {
            let kind = kind(letter)?;
            let old = old.filter(|_| matches!(kind, Kind::Renamed | Kind::Copied)).map(str::to_owned);
            Some(File { area, old, kind, submodule: fields[1].starts_with('S'), ..added((*path).into()) })
        };
        if sort == "u" {
            let side = |letter, other| match (letter, other) {
                ('A', _) => Side::Added,
                // 片方だけが足したもの（同じファイルを、別々の名前に変えたとき）は、もう片方には無い
                ('D', _) | ('U', 'A') => Side::Deleted,
                _ => Side::Changed,
            };
            let sides = Some(Sides { ours: side(x, y), theirs: side(y, x) });
            conflicted.extend(file(Area::Conflicted, 'M').map(|file| File { sides, ..file }));
            continue;
        }
        if let Some(file) = file(Area::Staged, x) {
            // 種類（実行できるかなど）と、中身の番号
            contents += &format!("{x} {} {} {path}\0", fields[3], fields[6]);
            staged.push(file);
        }
        unstaged.extend(file(Area::Unstaged, y));
    }
    found.files = [conflicted, staged, unstaged].concat();
    found.staged = mark(contents.as_bytes());
    found
}

fn header(found: &mut Status, line: &str) {
    let Some((name, value)) = line.split_once(' ') else { return };
    let real = |none: &str| (value != none).then(|| value.to_owned());
    match name {
        "branch.oid" => found.head = real("(initial)"),
        "branch.head" => found.branch = real("(detached)"),
        "branch.upstream" => found.upstream = Some((value.into(), None)),
        "branch.ab" => {
            let numbers = value.split_once(' ').and_then(|(ahead, behind)| {
                Some((ahead.strip_prefix('+')?.parse().ok()?, behind.strip_prefix('-')?.parse().ok()?))
            });
            if let Some((_, counts)) = &mut found.upstream {
                *counts = numbers;
            }
        }
        _ => {}
    }
}
