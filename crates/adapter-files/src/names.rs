//! 作業フォルダの中の、全部のファイルの名前。

use std::{
    collections::{HashSet, VecDeque},
    fs::{File, read_dir},
    io::Read,
    path::{Path, PathBuf},
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicUsize, Ordering},
    },
    thread::{available_parallelism, scope},
};

use files::{Symbol, has_symbols, plain, symbols};
use ignore::{WalkBuilder, WalkState};

/// 返す数。ホームのような所を開いていても、終わるように
const MOST: usize = 500_000;
/// git が無視しているものは、これだけ（`node_modules` だけで、数十万あることがある）
const IGNORED: usize = 100_000;
/// 関数などの名前を探すファイルの大きさ。これより大きいものは、たいてい、ほかのものから作ったもの
const LONG: u64 = 1 << 20;

/// 入らない所。git の中身と、macOS が置く表示の設定。ホームの「ライブラリ」は、ほかのアプリのもので、
/// 読むと macOS が利用者に許可を尋ねる。
pub(crate) fn skipped(path: &Path) -> bool {
    let name = path.file_name().unwrap_or_default();
    name == ".git"
        || name == ".DS_Store"
        || (name == "Library"
            && path.parent().is_some_and(|above| std::env::home_dir().is_some_and(|home| above == home)))
}

/// 全部のファイルを歩く道具。リンクのフォルダと、`skip` のものには入らない。
pub(crate) fn walk(from: &Path, ignored: bool, skip: impl Fn(&Path) -> bool + Send + Sync + 'static) -> WalkBuilder {
    let mut walk = WalkBuilder::new(from);
    // hidden: 名前が . で始まるものも。ignore: ripgrep だけの .ignore は、git とは関係が無い
    walk.hidden(false).ignore(false).filter_entry(move |entry| !skipped(entry.path()) && !skip(entry.path()));
    walk.git_ignore(!ignored).git_global(!ignored).git_exclude(!ignored).parents(!ignored);
    walk
}

/// `root` から見たパス。ファイルか、ファイルへのリンクでなければ None。
pub(crate) fn file_in(root: &Path, path: &Path, kind: Option<std::fs::FileType>) -> Option<String> {
    let kind = kind?;
    let file = kind.is_file() || (kind.is_symlink() && path.is_file());
    file.then(|| path.strip_prefix(root).ok().map(|path| path.to_string_lossy().into_owned())).flatten()
}

/// ファイルの全部（`root` から見たパス。名前の順）。git が無視しているものは入れない。
pub fn names(root: &Path) -> Vec<String> {
    let all = Mutex::new(vec![]);
    let count = AtomicUsize::new(0);
    walk(root, false, |_| false).build_parallel().run(|| {
        Box::new(|entry| {
            let Ok(entry) = entry else { return WalkState::Continue };
            if let Some(path) = file_in(root, entry.path(), entry.file_type()) {
                all.lock().unwrap_or_else(PoisonError::into_inner).push(path);
                if count.fetch_add(1, Ordering::Relaxed) >= MOST {
                    return WalkState::Quit;
                }
            }
            WalkState::Continue
        })
    });
    let mut all = all.into_inner().unwrap_or_else(PoisonError::into_inner);
    all.sort_unstable();
    all
}

/// git が無視しているもの。`kept` は、無視していないものの全部。多すぎるときは、浅い所のものだけ。
pub fn ignored_names(root: &Path, kept: &HashSet<&str>) -> Vec<String> {
    let mut all = vec![];
    let mut left = VecDeque::from([root.to_path_buf()]);
    let mut opened = 0;
    while let Some(folder) = left.pop_front() {
        opened += 1;
        for entry in read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            if skipped(&path) {
                continue;
            }
            let kind = entry.file_type().ok();
            if kind.is_some_and(|kind| kind.is_dir()) {
                left.push_back(path);
            } else if let Some(path) = file_in(root, &path, kind).filter(|path| !kept.contains(path.as_str())) {
                all.push(path);
            }
        }
        if all.len() >= IGNORED || opened >= IGNORED {
            break;
        }
    }
    all
}

/// ファイルの中の、関数や型などの名前の全部（どのファイルのものか。`paths` の番号）。
pub fn symbols_in(root: &Path, paths: &[String]) -> Vec<(usize, Symbol)> {
    let asked: Vec<usize> = (0..paths.len()).filter(|i| has_symbols(&paths[*i])).collect();
    let one = |i: &usize| {
        let text = small(&root.join(&paths[*i]))?;
        Some(symbols(&paths[*i], &plain(&text)?).into_iter().map(|symbol| (*i, symbol)).collect::<Vec<_>>())
    };
    in_turn(&asked, one).into_iter().flatten().flatten().collect()
}

/// 大きすぎるものは None。
fn small(file: &PathBuf) -> Option<Vec<u8>> {
    let mut bytes = vec![];
    File::open(file).ok()?.take(LONG + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= LONG).then_some(bytes)
}

/// いくつものスレッドで行い、結果を元の順に並べる。
pub(crate) fn in_turn<T: Sync, R: Send>(all: &[T], act: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let threads = available_parallelism().map_or(1, usize::from).min(8).min(all.len().max(1));
    let work = || {
        let mut done = vec![];
        loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            let Some(one) = all.get(i) else { return done };
            done.push((i, act(one)));
        }
    };
    let mut done: Vec<(usize, R)> = scope(|scope| {
        let threads: Vec<_> = (0..threads).map(|_| scope.spawn(work)).collect();
        threads.into_iter().flat_map(|thread| thread.join().unwrap_or_else(|e| std::panic::resume_unwind(e))).collect()
    });
    done.sort_unstable_by_key(|(i, _)| *i);
    done.into_iter().map(|(_, result)| result).collect()
}

#[cfg(test)]
mod tests {
    use std::{fs, os::unix::fs::symlink};

    use super::*;

    #[test]
    fn files_are_listed_with_those_that_git_ignores_apart() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        let write = |name: &str, text: &str| {
            fs::create_dir_all(root.join(name).parent().unwrap()).unwrap();
            fs::write(root.join(name), text).unwrap();
        };
        write(".gitignore", "node_modules\n.env\n*.log\n");
        write(".git/config", "");
        write("src/a.rs", "pub fn first() {}\n");
        write("src/b.rs", "struct Second;\n");
        write(".github/ci.yml", "");
        write(".env", "");
        write("src/x.log", "");
        write("node_modules/a/index.js", "function hidden() {}");
        write(".DS_Store", "");
        symlink(root.join("src"), root.join("to-folder")).unwrap();
        symlink(root.join("src/a.rs"), root.join("to-file")).unwrap();
        symlink(root.join("none"), root.join("broken")).unwrap();
        let kept = names(root);
        assert_eq!(kept, [".github/ci.yml", ".gitignore", "src/a.rs", "src/b.rs", "to-file"]);
        let mut ignored = ignored_names(root, &kept.iter().map(String::as_str).collect());
        assert_eq!(ignored[0], ".env", "浅いものから");
        ignored.sort();
        assert_eq!(ignored, [".env", "node_modules/a/index.js", "src/x.log"]);
        let found: Vec<_> = symbols_in(root, &kept).into_iter().map(|(i, s)| (kept[i].as_str(), s.name)).collect();
        assert_eq!(found, [("src/a.rs", "first".to_owned()), ("src/b.rs", "Second".into())]);
        assert!(names(&root.join("none")).is_empty());
    }

    #[test]
    fn work_done_by_many_threads_keeps_its_order() {
        let all: Vec<usize> = (0..1000).collect();
        assert_eq!(in_turn(&all, |i| i * 2), all.iter().map(|i| i * 2).collect::<Vec<_>>());
        assert_eq!(in_turn(&[], |i: &usize| *i), []);
    }
}
