//! ファイルの中身を探す。

use std::{
    fs::{File, metadata},
    io,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

use files::{Hit, Hits, Query, Searched, cut, globs, plain};
use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
use grep_matcher::{LineTerminator, Matcher};
use grep_regex::{RegexMatcher, RegexMatcherBuilder};
use grep_searcher::{BinaryDetection, Searcher, SearcherBuilder, Sink, SinkMatch};

use crate::names::{file_in, in_turn, walk};

/// 合う行の数。これより多ければ、やめる
const MOST: usize = 10_000;
/// 1 つのファイルから返す行の数
const EACH: usize = 1_000;
/// 名前が合ったファイルの数
const NAMES: usize = 50;
/// 一度に手分けして、結果を渡すまでのファイルの数
const CHUNK: usize = 256;
/// これより大きいファイルは、文字コードを見ずに、UTF-8 として読みながら探す
const LARGE: u64 = 20 << 20;

/// 探し方の間違い。開発者向けの説明。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SearchError {
    Regex(String),
    Glob(String),
}

/// `root` の中を探し、見つかるたびに（パスの順に）`tell` に渡す。`stop` が立ったら、途中でやめる。
pub fn search(
    root: &Path,
    query: &Query,
    stop: &AtomicBool,
    mut tell: impl FnMut(Vec<Hits>),
) -> Result<Searched, SearchError> {
    let matcher = RegexMatcherBuilder::new()
        .case_insensitive(!query.exact)
        .word(query.word)
        .fixed_strings(!query.regex)
        .crlf(true)
        .build(&query.text)
        .map_err(|e| SearchError::Regex(e.to_string()))?;
    let [include, exclude] = [&query.include, &query.exclude].map(|text| set(&globs(text)));
    let (include, exclude) = (include?, exclude?);
    let wanted = |path: &String| include.is_empty() || include.is_match(path);
    let mut paths = listed(root, query, exclude, stop);
    paths.retain(wanted);
    let named =
        |path: &&String| matcher.is_match(path.rsplit('/').next().unwrap_or_default().as_bytes()).unwrap_or(false);
    let mut done = Searched { names: paths.iter().filter(named).take(NAMES).cloned().collect(), more: false };
    let mut left = MOST;
    for part in paths.chunks(CHUNK) {
        let one =
            |path: &String| if stop.load(Ordering::Relaxed) { vec![] } else { inside(&root.join(path), &matcher) };
        let mut found = vec![];
        for (path, mut hits) in part.iter().zip(in_turn(part, one)) {
            done.more |= hits.len() > left.min(EACH);
            hits.truncate(left.min(EACH));
            left -= hits.len();
            if !hits.is_empty() {
                found.push(Hits { path: path.clone(), hits });
            }
        }
        if stop.load(Ordering::Relaxed) {
            break;
        }
        if !found.is_empty() {
            tell(found);
        }
        if left == 0 {
            done.more = true;
            break;
        }
    }
    Ok(done)
}

pub(crate) fn set(globs: &[String]) -> Result<GlobSet, SearchError> {
    let failed = |e: globset::Error| SearchError::Glob(e.to_string());
    let mut all = GlobSetBuilder::new();
    for glob in globs {
        // * は、フォルダの区切りを越えない
        all.add(GlobBuilder::new(glob).literal_separator(true).case_insensitive(true).build().map_err(failed)?);
    }
    all.build().map_err(failed)
}

/// 探すファイル（パスの順）。除くフォルダの中は、見に行かない。
fn listed(root: &Path, query: &Query, exclude: GlobSet, stop: &AtomicBool) -> Vec<String> {
    let own = root.to_owned();
    let skip = move |path: &Path| path.strip_prefix(&own).is_ok_and(|path| exclude.is_match(path));
    let mut paths = vec![];
    for entry in walk(&root.join(&query.folder), query.ignored, skip).build().flatten() {
        if stop.load(Ordering::Relaxed) {
            return vec![];
        }
        paths.extend(file_in(root, entry.path(), entry.file_type()));
    }
    paths.sort_unstable();
    paths
}

/// ファイル 1 つの中の、合った行。読めないものと、文字のファイルでないものは、空。
fn inside(file: &Path, matcher: &RegexMatcher) -> Vec<Hit> {
    let mut found = Found { matcher, hits: vec![] };
    let mut searcher = SearcherBuilder::new()
        .binary_detection(BinaryDetection::quit(0))
        .line_terminator(LineTerminator::crlf())
        .line_number(true)
        .build();
    let mut read = || -> io::Result<()> {
        if metadata(file)?.len() > LARGE {
            return searcher.search_file(matcher, &File::open(file)?, &mut found);
        }
        plain(&std::fs::read(file)?).map_or(Ok(()), |text| searcher.search_slice(matcher, text.as_bytes(), &mut found))
    };
    if let Err(e) = read() {
        log::debug!("could not search {}: {e}", file.display());
    }
    found.hits
}

struct Found<'a> {
    matcher: &'a RegexMatcher,
    hits: Vec<Hit>,
}

impl Sink for &mut Found<'_> {
    type Error = io::Error;

    fn matched(&mut self, _: &Searcher, line: &SinkMatch<'_>) -> Result<bool, io::Error> {
        let bytes = line.bytes();
        // 大きいファイルでは、UTF-8 でないことがある
        let text = String::from_utf8_lossy(bytes);
        let mut places = vec![];
        self.matcher.find_iter(text.as_bytes(), |hit| {
            places.push((hit.start(), hit.end()));
            true
        })?;
        self.hits.push(cut(line.line_number().unwrap_or(1) as u32, &text, &places));
        // 1 つ多く調べて、まだあることが分かるように
        Ok(self.hits.len() <= EACH)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    struct Folder(tempfile::TempDir);

    impl Folder {
        fn new(files: &[(&str, &[u8])]) -> Self {
            let folder = tempfile::tempdir().unwrap();
            for (name, bytes) in files {
                fs::create_dir_all(folder.path().join(name).parent().unwrap()).unwrap();
                fs::write(folder.path().join(name), bytes).unwrap();
            }
            Self(folder)
        }

        /// `パス:行:桁 文字` にして返す。
        fn search(&self, query: &Query) -> (Vec<String>, Searched) {
            let mut all = vec![];
            let tell = |found: Vec<Hits>| {
                for Hits { path, hits } in found {
                    all.extend(hits.iter().map(|hit| format!("{path}:{}:{} {}", hit.line, hit.column, hit.text)));
                }
            };
            let done = search(self.0.path(), query, &AtomicBool::new(false), tell).unwrap();
            (all, done)
        }
        fn find(&self, query: &Query) -> Vec<String> {
            self.search(query).0
        }
    }

    fn query(text: &str) -> Query {
        Query { text: text.into(), ..Query::default() }
    }

    #[test]
    fn lines_are_found_in_every_kind_of_text_file() {
        let japanese =
            |encoding: &'static encoding_rs::Encoding| encoding.encode("一行目\r\n設定の画面\r\n").0.into_owned();
        let wide: Vec<u8> = "\u{feff}設定\n".encode_utf16().flat_map(u16::to_le_bytes).collect();
        let folder = Folder::new(&[
            (".gitignore", b"ignored\n"),
            (".git/config", "設定".as_bytes()),
            ("a/utf8.txt", "  設定、設定\n".as_bytes()),
            ("b/sjis.txt", &japanese(encoding_rs::SHIFT_JIS)),
            ("c/euc.txt", &japanese(encoding_rs::EUC_JP)),
            ("d/utf16.txt", &wide),
            ("e/binary", "設定\0".as_bytes()),
            ("ignored/x.txt", "設定\n".as_bytes()),
            ("設定.md", b""),
        ]);
        let (found, done) = folder.search(&query("設定"));
        assert_eq!(
            found,
            [
                "a/utf8.txt:1:3 設定、設定",
                "b/sjis.txt:2:1 設定の画面",
                "c/euc.txt:2:1 設定の画面",
                "d/utf16.txt:1:1 設定"
            ]
        );
        assert_eq!(done, Searched { names: vec!["設定.md".into()], more: false });
        let all = folder.find(&Query { ignored: true, ..query("設定") });
        assert_eq!((all.len(), &*all[4]), (5, "ignored/x.txt:1:1 設定"));
    }

    #[test]
    fn a_search_can_be_narrowed() {
        let folder = Folder::new(&[
            ("src/a.ts", b"Panel panel panels\nother\npanel\n"),
            ("src/deep/b.test.ts", b"panel (1)\n"),
            ("docs/c.md", b"panel\n"),
            ("d.ts", b"panel\n"),
        ]);
        let files = |query: Query| {
            let mut all: Vec<_> =
                folder.find(&query).iter().map(|hit| hit.split(':').next().unwrap().to_owned()).collect();
            all.dedup();
            all
        };
        assert_eq!(files(query("panel")), ["d.ts", "docs/c.md", "src/a.ts", "src/deep/b.test.ts"]);
        assert_eq!(files(Query { exclude: "src".into(), ..query("panel") }), ["d.ts", "docs/c.md"]);
        assert_eq!(
            files(Query { include: "*.ts".into(), exclude: "*.test.*".into(), ..query("panel") }),
            ["d.ts", "src/a.ts"]
        );
        assert_eq!(files(Query { include: "./*.ts".into(), ..query("panel") }), ["d.ts"]);
        assert_eq!(files(Query { folder: "src/deep".into(), ..query("panel") }), ["src/deep/b.test.ts"]);
        assert_eq!(
            folder.find(&Query { exact: true, word: true, ..query("panel") })[2..],
            ["src/a.ts:1:7 Panel panel panels", "src/a.ts:3:1 panel", "src/deep/b.test.ts:1:1 panel (1)"]
        );
        assert_eq!(folder.find(&query("panel (1)")), ["src/deep/b.test.ts:1:1 panel (1)"], "そのままの文字");
        assert_eq!(folder.find(&Query { regex: true, ..query(r"^p\w+ \(") }), ["src/deep/b.test.ts:1:1 panel (1)"]);
        let failed = |query| search(folder.0.path(), &query, &AtomicBool::new(false), |_| {});
        assert!(matches!(failed(Query { regex: true, ..query("(") }), Err(SearchError::Regex(_))));
        assert!(matches!(failed(Query { include: "{a".into(), ..query("a") }), Err(SearchError::Glob(_))));
    }

    #[test]
    fn a_search_ends_when_there_is_too_much_or_when_it_is_stopped() {
        let many = "x\n".repeat(EACH + 5);
        let names: Vec<_> = (0..12).map(|i| format!("{i:02}.txt")).collect();
        let folder = Folder::new(&names.iter().map(|name| (name.as_str(), many.as_bytes())).collect::<Vec<_>>());
        let (found, done) = folder.search(&query("x"));
        assert_eq!((found.len(), done.more), (MOST, true));
        let mut told = 0;
        search(folder.0.path(), &query("x"), &AtomicBool::new(true), |_| told += 1).unwrap();
        assert_eq!(told, 0);
    }
}
