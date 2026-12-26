//! 作業フォルダの中を、ファイルの名前・関数などの名前・中身で探す。

use adapter_files::SearchError;
use files::{FoundFiles, FoundSymbol, Hits, Query, Searched};
use kernel::{Arg, Message, TaskId};

use crate::{Core, errors::store_error, phrases};

impl Core {
    /// 名前でファイルを探す。最近開いたものを、前に出す。`fresh` は、探す画面を開いた最初の 1 回だけ。
    pub fn find_names(&self, task: TaskId, query: &str, fresh: bool) -> Result<FoundFiles, Message> {
        let recent = self.recents()?.list(task).map_err(store_error)?;
        Ok(self.finder.names(&self.work_folder(task)?, &recent, query, fresh))
    }

    /// 関数や型などを、名前で全体から探す。
    pub fn find_symbols(&self, task: TaskId, query: &str, fresh: bool) -> Result<Vec<FoundSymbol>, Message> {
        Ok(self.finder.symbols(&self.work_folder(task)?, query, fresh))
    }

    /// 探す画面を閉じた。集めた名前の多くを手放す。
    pub fn close_names(&self) {
        self.finder.close();
    }

    /// 中身を探し、見つかるたびに `tell` に渡す。動くのは 1 つだけで、次に呼ぶと、前のものは途中でやめる。
    /// `id` は、頼んだ順に増える番号。
    pub fn search_files(
        &self,
        id: u64,
        task: TaskId,
        query: &Query,
        tell: impl FnMut(Vec<Hits>),
    ) -> Result<Searched, Message> {
        self.finder.search(id, &self.work_folder(task)?, query, tell).map_err(|e| match e {
            SearchError::Regex(detail) => phrases::error_search_regex(Arg::Text(detail)),
            SearchError::Glob(detail) => phrases::error_search_glob(Arg::Text(detail)),
        })
    }

    /// 動いている検索をやめる。
    pub fn stop_search(&self) {
        self.finder.stop();
    }
}
