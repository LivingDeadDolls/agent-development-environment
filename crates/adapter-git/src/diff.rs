//! 差分。

use std::{
    borrow::Cow,
    collections::{HashMap, HashSet},
    fs::File as Opened,
    io::Read,
    os::unix::ffi::OsStrExt,
    path::{Component, Path, PathBuf},
    thread,
};

use changes::{Area, ChangeError, File, Hunk, Kind, Listing, Patch, Point, Scope, Wanted};

use crate::{
    Repository,
    checkpoints::unsaved,
    mark,
    status::{INNER, MOST, added, binary, counts, kind},
};

/// 同時に読む差分の数
const AT_ONCE: usize = 4;
/// 1 つのファイルの差分を読む量（バイト）
const PATCH: usize = 8 << 20;
/// これより大きいファイルは、中身の全部を画面に渡さない
const WHOLE: usize = 2 << 20;
/// 文字でないファイルが、本当に変わったかを、中身で確かめる大きさ
const HASHED: u64 = 64 << 20;

impl Repository {
    /// `scope` で違うファイル。
    pub fn files(&self, scope: &Scope) -> Result<Listing, ChangeError> {
        let (from, to) = self.points(scope)?;
        let how = how(&from, &to)?;
        let kinds = ["--raw", "--numstat", "-z", "-M", "--no-ext-diff", "--no-textconv", INNER];
        let found = self.look.text(&[&how[..1], &kinds, &how[1..]].concat()).map_err(ChangeError::Failed)?;
        let area = match scope {
            Scope::Staged => Area::Staged,
            Scope::Uncommitted | Scope::Unstaged => Area::Unstaged,
            Scope::Branch { .. } | Scope::Committed { .. } | Scope::Commit { .. } | Scope::Trees { .. } => {
                Area::Committed
            }
        };
        let mut files = read_files(&found, area, |path, before| self.same(path, before));
        if *scope == Scope::Staged {
            files.retain(|file| file.area != Area::Conflicted);
        }
        if to == Point::Work && from != Point::Index {
            // コミットと比べると、競合しているものも、ふつうの変更に見える
            let found = self.look.text(&["ls-files", "--unmerged", "-z"]).map_err(ChangeError::Failed)?;
            let clashing: HashSet<_> =
                found.split_terminator('\0').filter_map(|one| Some(one.split_once('\t')?.1)).collect();
            let clashing = files.iter_mut().filter(|file| clashing.contains(file.path.as_str()));
            clashing.for_each(|file| file.area = Area::Conflicted);
        }
        if to == Point::Work {
            files.extend(self.untracked()?.into_iter().map(added));
        }
        let more = files.len().saturating_sub(MOST) as u32;
        files.truncate(MOST);
        self.count(&mut files);
        Ok(Listing { from, to, files, more })
    }

    /// 作業フォルダの `path` が、`before` の中身のままか。大きすぎて確かめないものは、違うとみなす。
    fn same(&self, path: &str, before: &str) -> bool {
        let small = self.top.join(path).symlink_metadata().is_ok_and(|info| info.is_file() && info.len() <= HASHED);
        small && self.look.text(&["hash-object", "--no-filters", "--", path]).is_ok_and(|now| now == before)
    }

    /// `scope` の、前と後。
    fn points(&self, scope: &Scope) -> Result<(Point, Point), ChangeError> {
        Ok(match scope {
            Scope::Uncommitted => (Point::Tree(self.head()?), Point::Work),
            Scope::Staged => (Point::Tree(self.head()?), Point::Index),
            Scope::Unstaged => (Point::Index, Point::Work),
            Scope::Branch { base } | Scope::Committed { base } => {
                let name = base.clone().or_else(|| self.base_name(None)).ok_or(ChangeError::NoBase)?;
                let base = self.commit(&name)?;
                // 先端と比べると、そちらで進んだ分が、こちらで消したように見える
                let fork = self.look.text(&["merge-base", &base, "HEAD"]);
                let fork = Point::Tree(fork.map_err(|_| ChangeError::Unknown(name))?);
                (fork, if matches!(scope, Scope::Branch { .. }) { Point::Work } else { Point::Tree(self.head()?) })
            }
            Scope::Commit { id } => {
                let commit = self.commit(id)?;
                let parent = self.commit(&format!("{commit}^1")).or_else(|_| self.nothing())?;
                (Point::Tree(parent), Point::Tree(commit))
            }
            Scope::Trees { from, to } => {
                // 会話の記録は、古いものから手放していく
                let kept = |id: &str| {
                    let found =
                        self.look.text(&["rev-parse", "--verify", "--quiet", &format!("{}^{{tree}}", number(id)?)]);
                    found.map(Point::Tree).map_err(|_| ChangeError::Unknown(id.into()))
                };
                (kept(from)?, kept(to)?)
            }
        })
    }

    /// ファイルごとの差分（`files` の順）。`spaces` が false なら、空白だけの違いを除く。もう無いものなど、読めないものは None。
    pub fn patches(&self, sides: (&Point, &Point), files: &[Wanted], spaces: bool) -> Vec<Option<Patch>> {
        // 1 つずつ git を動かすので、並べて待つ
        let one = |file: &Wanted| {
            let read = self.patch(sides, file, spaces);
            read.inspect_err(|e| ::log::warn!("could not read a difference: {e:?}")).ok()
        };
        let mut all = vec![];
        for part in files.chunks(AT_ONCE) {
            thread::scope(|scope| {
                let reading: Vec<_> = part.iter().map(|file| scope.spawn(|| one(file))).collect();
                all.extend(reading.into_iter().map(|one| one.join().ok().flatten()));
            });
        }
        all
    }

    pub(crate) fn patch(
        &self,
        (from, to): (&Point, &Point),
        Wanted { path, old, fresh }: &Wanted,
        spaces: bool,
    ) -> Result<Patch, ChangeError> {
        if *fresh {
            let (bytes, cut) = self.content(to, path, PATCH)?;
            return Ok(whole(path, &bytes, cut));
        }
        let how = how(from, to)?;
        let fixed = ["-p", "-M", "--no-ext-diff", "--no-textconv", INNER, "--submodule=short", "--unified=3"];
        let mut args = [&how[..1], &fixed].concat();
        if !spaces {
            args.push("--ignore-all-space");
        }
        args.extend(&how[1..]);
        args.extend(["--", path]);
        args.extend(old.as_deref());
        let read = |args: &[&str]| self.look.some(args, PATCH).map_err(ChangeError::Failed);
        let (mut found, mut cut) = read(&args)?;
        // ぶつかっているものは、両方の側と重ねて比べた形で返ってくる。こちらの側とだけ、比べ直す
        if found.starts_with(b"diff --cc ") {
            args.insert(1, "--ours");
            (found, cut) = read(&args)?;
        } else if found.starts_with(b"* Unmerged path ")
            && self.look.text(&["rev-parse", "--verify", "--quiet", &format!(":2:{path}")]).is_err()
        {
            // こちらの側では消していた
            let (bytes, cut) = self.content(to, path, PATCH)?;
            return Ok(whole(path, &bytes, cut));
        }
        // 見出し（パスは UTF-8）と、中身を分けて読む
        let start = found.windows(4).position(|part| part == b"\n@@ ").map_or(found.len(), |at| at + 1);
        let whole = || {
            let after = self.content(to, path, WHOLE).ok().filter(|(bytes, _)| !bytes.is_empty());
            after.or_else(|| self.content(from, old.as_deref().unwrap_or(path), WHOLE).ok()).unwrap_or_default().0
        };
        let patch = [String::from_utf8_lossy(&found[..start]), shown(&found[start..], whole)].concat();
        let patch = Patch { cut, ..read_patch(&patch) };
        Ok(Patch { version: version(path, &patch, &found), ..patch })
    }

    /// 片方の側の、中身の全部。文字のファイルでないか、大きすぎれば None。
    pub fn text(&self, at: &Point, path: &str) -> Result<Option<String>, ChangeError> {
        let (bytes, cut) = self.content(at, path, WHOLE)?;
        Ok((!cut && !binary(&bytes)).then(|| shown(&bytes, || bytes.clone()).into_owned()))
    }

    /// `at` にある `path` の中身の、初めの `most` バイト。もう 1 つは、続きがあったか。
    pub fn content(&self, at: &Point, path: &str, most: usize) -> Result<(Vec<u8>, bool), ChangeError> {
        let blob = |name: &str| self.look.some(&["cat-file", "blob", name], most).map_err(ChangeError::Failed);
        match at {
            Point::Tree(id) => blob(&format!("{}:{path}", number(id)?)),
            Point::Index => blob(&format!(":{path}")),
            Point::Work => read_file(&self.inside(path)?, most).map_err(|_| ChangeError::Moved),
        }
    }

    /// 作業フォルダの中の、ファイルの場所。外へ出るもの（途中のリンクをたどるものも）は断る。
    pub(crate) fn inside(&self, path: &str) -> Result<PathBuf, ChangeError> {
        let within = Path::new(path).components().all(|part| matches!(part, Component::Normal(_)));
        let at = self.top.join(path);
        let folder = at.parent().and_then(|folder| folder.canonicalize().ok());
        let inside = within && folder.zip(self.top.canonicalize().ok()).is_some_and(|(at, top)| at.starts_with(top));
        if inside { Ok(at) } else { Err(ChangeError::Moved) }
    }
}

/// リンクなら、指す先の名前（git が覚えるのと同じもの）。
fn read_file(at: &Path, most: usize) -> std::io::Result<(Vec<u8>, bool)> {
    let info = at.symlink_metadata()?;
    if info.is_symlink() {
        return Ok((at.read_link()?.as_os_str().as_bytes().to_vec(), false));
    }
    // パイプなどは、読むと終わらない
    if !info.is_file() {
        return Err(std::io::ErrorKind::InvalidInput.into());
    }
    let mut bytes = vec![];
    Opened::open(at)?.take(most as u64 + 1).read_to_end(&mut bytes)?;
    let cut = bytes.len() > most;
    bytes.truncate(most);
    Ok((bytes, cut))
}

/// 画面から戻ってきた番号。ほかの書き方は断る（別の意味で読まれないように）。
fn number(id: &str) -> Result<&str, ChangeError> {
    let plain = !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_hexdigit());
    if plain { Ok(id) } else { Err(ChangeError::Unknown(id.into())) }
}

/// 比べ方。1 つ目が、git のコマンド。
fn how<'a>(from: &'a Point, to: &'a Point) -> Result<Vec<&'a str>, ChangeError> {
    Ok(match (from, to) {
        (Point::Tree(from), Point::Work) => vec!["diff-index", number(from)?],
        (Point::Tree(from), Point::Index) => vec!["diff-index", "--cached", number(from)?],
        (Point::Index, Point::Work) => vec!["diff-files"],
        (Point::Tree(from), Point::Tree(to)) => vec!["diff-tree", "-r", number(from)?, number(to)?],
        _ => return Err(ChangeError::Moved),
    })
}

/// `--raw --numstat -z` の結果。`same` は、作業フォルダのファイルが、前の番号の中身のままかを答えるもの。
fn read_files(found: &str, area: Area, same: impl Fn(&str, &str) -> bool) -> Vec<File> {
    let mut files: Vec<File> = vec![];
    let mut records = found.split_terminator('\0');
    let mut rest = vec![];
    let mut befores = HashMap::new();
    while let Some(record) = records.next() {
        let Some(line) = record.strip_prefix(':') else {
            rest.push(record);
            continue;
        };
        let fields: Vec<_> = line.split(' ').collect();
        let (&[before, after, old_id, new_id, state], Some(path)) = (&fields[..], records.next()) else { continue };
        // 会話の記録で、中身を残していないもの。比べても、変わったことしか分からない
        if [old_id, new_id].into_iter().any(unsaved) {
            continue;
        }
        let letter = state.chars().next().unwrap_or_default();
        let moved = matches!(letter, 'R' | 'C').then(|| records.next()).flatten();
        let (path, old) = moved.map_or((path, None), |new| (new, Some(path.to_owned())));
        let (area, kind) = match kind(letter) {
            Some(kind) => (area, kind),
            None => (Area::Conflicted, Kind::Changed),
        };
        if before == after && new_id.bytes().all(|byte| byte == b'0') {
            befores.insert(path.to_owned(), old_id);
        }
        files.push(File { area, old, kind, submodule: [before, after].contains(&"160000"), ..added(path.into()) });
    }
    let counts = counts(rest);
    // 時刻だけが変わったものは、中身を比べた結果（--numstat）に出てこない。文字でないものは、比べずに出てくる
    let kept = |path: &String| match counts.get(path) {
        Some((None, None)) => !befores.get(path).is_some_and(|before| same(path, before)),
        found => found.is_some(),
    };
    files.retain(|file| file.area == Area::Conflicted || kept(&file.path));
    for file in &mut files {
        (file.added, file.deleted) = counts.get(&file.path).copied().unwrap_or_default();
    }
    // ぶつかっているものは、ふつうの変更としても並ぶ
    let conflicted: Vec<_> =
        files.iter().filter(|file| file.area == Area::Conflicted).map(|file| file.path.clone()).collect();
    files.retain(|file| file.area == Area::Conflicted || !conflicted.contains(&file.path));
    files
}

/// 中身を、文字にする。UTF-8 でなければ（Shift_JIS など）、ファイルの全部（`whole`）から、文字コードを見分ける。
fn shown(bytes: &[u8], whole: impl FnOnce() -> Vec<u8>) -> Cow<'_, str> {
    if let Ok(text) = std::str::from_utf8(bytes) {
        return text.into();
    }
    let coding = files::Coding::of(&whole());
    coding.map_or_else(|| String::from_utf8_lossy(bytes), |coding| coding.decode(bytes).into())
}

/// ファイルの全部を、足したものとして見せる。
fn whole(path: &str, bytes: &[u8], cut: bool) -> Patch {
    let marked =
        |patch: Patch| Patch { version: version(path, &patch, &[path.as_bytes(), b"\0", bytes].concat()), ..patch };
    if binary(bytes) {
        return marked(Patch { binary: true, cut, ..Patch::default() });
    }
    let text = shown(bytes, || bytes.to_vec());
    let mut lines: Vec<_> = text.split_terminator('\n').map(|line| format!("+{line}")).collect();
    if !text.is_empty() && !text.ends_with('\n') {
        lines.push("\\".into());
    }
    let hunks = if lines.is_empty() { vec![] } else { vec![Hunk { old: 0, new: 1, title: String::new(), lines }] };
    marked(Patch { hunks, cut, ..Patch::default() })
}

/// 差分の印。ステージしただけで変わらないように、見せる行から作る。行の無いものと、途中までのものは、元の `all` から。
fn version(path: &str, patch: &Patch, all: &[u8]) -> String {
    if patch.hunks.is_empty() || patch.cut {
        return mark(all);
    }
    let hunks = patch.hunks.iter().map(|hunk| format!("\0{} {}\n{}", hunk.old, hunk.new, hunk.lines.join("\n")));
    mark(format!("{path}\0{:?}{}", patch.modes, hunks.collect::<String>()).as_bytes())
}

/// `-p` の結果。種類が変わったもの（ファイル → リンク）は、消した分と足した分が、2 つに分かれて並ぶ。
fn read_patch(patch: &str) -> Patch {
    let mut all = Patch::default();
    let (mut before, mut after) = (None, None);
    // まとまりの残りの行の数（前と後）。中身の行が、見出しに見えることがあるので、数で分ける
    let mut left = (0u32, 0u32);
    for line in patch.split_terminator('\n') {
        let inside = left != (0, 0) || line.starts_with('\\');
        if let Some(hunk) = all.hunks.last_mut().filter(|_| inside) {
            match line.chars().next() {
                Some('+') => left.1 = left.1.saturating_sub(1),
                Some('-') => left.0 = left.0.saturating_sub(1),
                Some('\\') => {}
                _ => left = (left.0.saturating_sub(1), left.1.saturating_sub(1)),
            }
            hunk.lines.push(match line {
                // 空の行の頭の空白は、設定（diff.suppressBlankEmpty）で落ちる
                "" => " ".into(),
                // 続く説明は、git の言語で変わる
                line if line.starts_with('\\') => "\\".into(),
                line => line.into(),
            });
        } else if let Some((place, title)) = line.strip_prefix("@@ -").and_then(|line| line.split_once(" @@")) {
            let range = |text: &str| {
                let (start, count) = text.split_once(',').unwrap_or((text, "1"));
                Some((start.parse().ok()?, count.parse().ok()?))
            };
            let ranges = place.split_once(" +").and_then(|(old, new)| range(old).zip(range(new)));
            let Some(((old, removed), (new, added))) = ranges else { continue };
            left = (removed, added);
            all.hunks.push(Hunk { old, new, title: title.trim().into(), lines: vec![] });
        } else if let Some(mode) = ["old mode ", "deleted file mode "].iter().find_map(|name| line.strip_prefix(name)) {
            before = Some(mode.to_owned());
        } else if let Some(mode) = ["new mode ", "new file mode "].iter().find_map(|name| line.strip_prefix(name)) {
            after = Some(mode.to_owned());
        } else if line.starts_with("Binary files ") {
            all.binary = true;
        }
    }
    all.modes = before.zip(after);
    all
}
