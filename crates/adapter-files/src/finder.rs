//! 作業フォルダの中を、ファイルの名前・関数などの名前・中身で探す。集めた名前は、次のために持っておく。

use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard, OnceLock, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};

use files::{Found, FoundFiles, FoundSymbol, Hits, Name, Query, Searched, Symbol, find};

use crate::{
    names::{ignored_names, names, symbols_in},
    search::{SearchError, search},
};

/// 名前で探す相手。探す画面を開くたびに集め直し、集め終えるまでは、前のものを使う。
struct Index {
    root: PathBuf,
    before: Option<Arc<Vec<Name>>>,
    /// git が無視していないもの
    kept: OnceLock<Arc<Vec<Name>>>,
    /// git が無視しているもの。多いことがあるので、後から足す
    ignored: OnceLock<Vec<Name>>,
    symbols: OnceLock<Symbols>,
}

/// 関数などの名前と、その場所（ファイルのパスと）。順は同じ。
struct Symbols {
    names: Vec<Name>,
    places: Vec<(String, Symbol)>,
}

impl Index {
    fn new(root: PathBuf, before: Option<Arc<Vec<Name>>>) -> Self {
        Self { root, before, kept: OnceLock::new(), ignored: OnceLock::new(), symbols: OnceLock::new() }
    }

    /// 今あるもの。前のものでもよい。
    fn ready(&self) -> Option<&Arc<Vec<Name>>> {
        self.kept.get().or(self.before.as_ref())
    }

    /// 集め終えるまで待つ。
    fn kept(&self) -> &Arc<Vec<Name>> {
        self.kept.get_or_init(|| Arc::new(names(&self.root).into_iter().map(|path| Name::new(path, false)).collect()))
    }

    fn ignored(&self) -> &Vec<Name> {
        self.ignored.get_or_init(|| {
            let kept = self.kept().iter().map(|name| name.text.as_str()).collect();
            ignored_names(&self.root, &kept).into_iter().map(|path| Name::new(path, true)).collect()
        })
    }

    fn symbols(&self) -> &Symbols {
        self.symbols.get_or_init(|| {
            let paths: Vec<_> = self.kept().iter().map(|name| name.text.clone()).collect();
            let all = symbols_in(&self.root, &paths);
            let names = all.iter().map(|(_, symbol)| Name::new(symbol.name.clone(), false)).collect();
            Symbols { names, places: all.into_iter().map(|(i, symbol)| (paths[i].clone(), symbol)).collect() }
        })
    }
}

#[derive(Default)]
pub struct Finder {
    index: Mutex<Option<Arc<Index>>>,
    /// 動いている中身の検索（頼んだ番号と、やめる印）
    searching: Mutex<(u32, Arc<AtomicBool>)>,
}

fn lock<T>(held: &Mutex<T>) -> MutexGuard<'_, T> {
    held.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Finder {
    /// `fresh` なら、集め直し始める。
    fn index(&self, root: &Path, fresh: bool) -> Arc<Index> {
        let mut held = lock(&self.index);
        let index = match held.take().filter(|index| index.root == root) {
            Some(index) if !fresh => index,
            same => {
                let index = Arc::new(Index::new(root.into(), same.and_then(|index| index.ready().cloned())));
                let new = index.clone();
                thread::spawn(move || new.ignored().len());
                index
            }
        };
        *held = Some(index.clone());
        index
    }

    /// 名前でファイルを探す。`recent` は、最近開いたもの（新しい順）。`fresh` は、探す画面を開いた最初の 1 回だけ。
    pub fn names(&self, root: &Path, recent: &[String], query: &str, fresh: bool) -> FoundFiles {
        let index = self.index(root, fresh);
        let kept = index.ready().unwrap_or_else(|| index.kept());
        let ignored = index.ignored.get();
        let found = find(&[kept, ignored.map_or(&[], Vec::as_slice)], recent, query);
        FoundFiles { found, more: ignored.is_none() }
    }

    /// 関数や型などを、名前で全体から探す。
    pub fn symbols(&self, root: &Path, query: &str, fresh: bool) -> Vec<FoundSymbol> {
        let index = self.index(root, fresh);
        let Symbols { names, places } = index.symbols();
        let place = |found: Found| {
            let (path, symbol) = places[found.at].clone();
            FoundSymbol { path, symbol, marks: found.marks }
        };
        find(&[names], &[], query).into_iter().map(place).collect()
    }

    /// 探す画面を閉じた。ファイルの名前だけを残して（次に、すぐ出せるように）、ほかは手放す。
    pub fn close(&self) {
        let mut held = lock(&self.index);
        *held = held.take().map(|index| Arc::new(Index::new(index.root.clone(), index.ready().cloned())));
    }

    /// 中身を探し、見つかるたびに `tell` に渡す。動くのは 1 つだけで、次に呼ぶと、前のものは途中でやめる。
    /// `id` は、頼んだ順に増える番号（頼みは、順に届くとは限らない）。
    pub fn search(
        &self,
        id: u32,
        root: &Path,
        query: &Query,
        tell: impl FnMut(Vec<Hits>),
    ) -> Result<Searched, SearchError> {
        let stop = Arc::new(AtomicBool::new(false));
        {
            let mut searching = lock(&self.searching);
            if searching.0 > id {
                return Ok(Searched::default());
            }
            searching.1.store(true, Ordering::Relaxed);
            *searching = (id, stop.clone());
        }
        search(root, query, &stop, tell)
    }

    /// 動いている検索をやめる。
    pub fn stop(&self) {
        lock(&self.searching).1.store(true, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, time::Duration};

    use super::*;

    fn folder(files: &[(&str, &str)]) -> tempfile::TempDir {
        let folder = tempfile::tempdir().unwrap();
        fs::create_dir_all(folder.path().join("src")).unwrap();
        fs::create_dir(folder.path().join(".git")).unwrap();
        for (name, text) in files {
            fs::write(folder.path().join(name), text).unwrap();
        }
        folder
    }

    #[test]
    fn names_are_gathered_anew_while_the_old_ones_are_used() {
        let folder = folder(&[
            (".gitignore", "*.log"),
            ("src/view.rs", "pub fn show_view() {}\nstruct View;\n"),
            ("src/viewer.rs", "const VIEWS: u8 = 1;\n"),
            ("view.log", ""),
        ]);
        let finder = Finder::default();
        // 無視しているものが足されるまで
        let find = |query: &str| {
            let mut fresh = true;
            loop {
                let FoundFiles { found, more } = finder.names(folder.path(), &["src/viewer.rs".into()], query, fresh);
                if !more {
                    return found.into_iter().map(|found| found.text).collect::<Vec<_>>();
                }
                fresh = false;
                thread::sleep(Duration::from_millis(5));
            }
        };
        assert_eq!(find("view"), ["src/viewer.rs", "src/view.rs", "view.log"]);
        assert_eq!(find(""), ["src/viewer.rs"]);

        fs::write(folder.path().join("src/new_view.rs"), "").unwrap();
        assert!(finder.names(folder.path(), &[], "new_view", false).found.is_empty(), "開いたままなら、前のもの");
        finder.close();
        assert!(!finder.names(folder.path(), &[], "src/view", false).found.is_empty(), "閉じても、すぐに出せる");
        assert_eq!(find("new_view"), ["src/new_view.rs"], "開き直すと、足されたものも出る");

        let names = |query: &str| {
            let all = finder.symbols(folder.path(), query, true).into_iter();
            all.map(|found| format!("{} {}:{}", found.symbol.name, found.path, found.symbol.line)).collect::<Vec<_>>()
        };
        assert_eq!(names("view"), ["View src/view.rs:2", "VIEWS src/viewer.rs:1", "show_view src/view.rs:1"]);
    }

    #[test]
    fn only_the_newest_search_goes_on() {
        let folder = folder(&[("a.txt", "one\ntwo\n")]);
        let finder = Finder::default();
        let search = |id: u32, text: &str| {
            let mut found = 0;
            let query = Query { text: text.into(), ..Query::default() };
            finder.search(id, folder.path(), &query, |hits| found += hits.len()).unwrap();
            found
        };
        assert_eq!((search(5, "two"), search(4, "two")), (1, 0), "後から届いた、前の頼み");
        finder.stop();
        assert_eq!(search(6, "o"), 1);
    }
}
