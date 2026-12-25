//! 作業フォルダの様子の記録。往復ごとに残して、変わったものを見せ、前の様子に戻せるようにする。
//! どう残すかは知らない（`adapter-git` が、隠した git の参照に残す）。

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::ChatId;

/// 記録 1 つ。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snapshot {
    /// 中身の番号（git の tree）
    pub tree: String,
    /// そのときいたコミット。まだ 1 つも無ければ None
    pub head: Option<String>,
    /// 取った時刻（UNIX 秒）
    pub time: i64,
}

/// 1 往復で、エージェントが変えたもの。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Work {
    /// 比べる前の側（git の tree）。pull や checkout で入ってきた分は、前からあったことにしてある
    pub from: String,
    pub to: Snapshot,
    /// 変わったファイルと、足した行・消した行の数
    pub files: u32,
    pub added: u32,
    pub deleted: u32,
}

/// 2 つの記録で違うファイル 1 つ。パスは、リポジトリの一番上から見たもの。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Changed {
    pub path: String,
    pub how: How,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum How {
    Added,
    Changed,
    Deleted,
    /// どちらかの中身を残していない（大きいファイル、中にある別のリポジトリ）。戻せない
    Unsaved,
}

/// 記録を残し、比べ、戻す口。`folder` は、作業フォルダ。失敗の理由は、開発者向けの説明。
pub trait Checkpoints: Send + Sync {
    /// 今の様子を残す。git で管理していないフォルダなら None。
    fn take(&self, folder: &str, chat: ChatId) -> Result<Option<Snapshot>, String>;
    /// `before` から始まった往復が終わった。今の様子を残し、変わったものを数える。
    fn finish(&self, folder: &str, chat: ChatId, before: &Snapshot) -> Result<Work, String>;
    /// `from` から `to` までに変わったファイル。どちらも、git の tree。
    fn compare(&self, folder: &str, from: &str, to: &str) -> Result<Vec<Changed>, String>;
    /// `now` の様子から、`files` だけを `to` のときの中身にする。ほかのファイルと、コミット・ブランチ・ステージには触れない。
    /// 戻せなかったもの（同じ名前のフォルダができているなど）を返す。
    fn restore(&self, folder: &str, now: &str, to: &str, files: &[String]) -> Result<Vec<String>, String>;
    /// 会話の記録を、全部片付ける。`folder` は、同じリポジトリの中なら、どこでもよい。
    fn forget(&self, folder: &str, chat: ChatId);
    /// `alive` でない会話の記録が残っていれば、片付ける（会話を消した後に書かれたもの、もう使っていないもの）。
    /// `alive` は、残っているものを調べた後に聞く（その間にできた会話のものを、消さないように）。
    fn sweep(&self, folder: &str, alive: &dyn Fn(ChatId) -> bool);
}

/// 記録を残しておく時間（秒）。
pub const KEPT_FOR: i64 = 30 * 24 * 60 * 60;

/// エージェントが作業した間（往復）の、前と後の tree。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub from: String,
    pub to: String,
}

/// 戻す前に見せる、変わるもの。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Plan {
    /// 戻すと変わるファイル。how は、戻す前と比べて、今どうなっているか（`Added` なら、戻すと消える）
    pub files: Vec<Planned>,
    /// この様子を見て決めた、という印。戻すときに渡す。変わっていたら、見せ直す
    pub seen: String,
    /// 戻す範囲で、コミットかブランチが動いた。それは戻さない
    pub committed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Planned {
    pub path: String,
    pub how: How,
    /// 会話の外でも変わったか、エージェントが変えたのではないもの。頼まれなければ、そのまま残す
    pub outside: bool,
}

/// `target` に戻すと変わるファイルを、エージェントだけが変えたものと、そうでないものに分ける。
///
/// `spans` は、戻す範囲でエージェントが作業した間（古い順）。その間と間に変わったものは、会話の外（利用者やほかのプログラム）が変えたもの。
/// `beside` は、その間に、同じ作業フォルダのほかの会話が作業した間。
// shortcut: 往復の途中で利用者が変えた分は、エージェントのものと見分けられない。戻す前の様子は残すので、元に戻せる
pub(crate) fn plan(
    compare: impl Fn(&str, &str) -> Result<Vec<Changed>, String>,
    target: &str,
    spans: &[Span],
    beside: &[Span],
    now: &Snapshot,
) -> Result<Vec<Planned>, String> {
    let paths = |from: &str, to: &str| -> Result<BTreeSet<String>, String> {
        if from == to {
            return Ok(BTreeSet::new());
        }
        Ok(compare(from, to)?.into_iter().map(|one| one.path).collect())
    };
    let (mut own, mut others) = (BTreeSet::new(), BTreeSet::new());
    let mut last = target;
    for Span { from, to } in spans {
        others.extend(paths(last, from)?);
        own.extend(paths(from, to)?);
        last = to;
    }
    others.extend(paths(last, &now.tree)?);
    for Span { from, to } in beside {
        others.extend(paths(from, to)?);
    }
    let planned = |Changed { path, how }| Planned {
        outside: how == How::Unsaved || others.contains(&path) || !own.contains(&path),
        path,
        how,
    };
    Ok(compare(target, &now.tree)?.into_iter().map(planned).collect())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    type Tree = BTreeMap<&'static str, &'static str>;

    /// 名前の付いた様子どうしを比べる。
    fn compare(trees: &BTreeMap<&str, Tree>, from: &str, to: &str) -> Vec<Changed> {
        let (from, to) = (&trees[from], &trees[to]);
        let paths: BTreeSet<_> = from.keys().chain(to.keys()).copied().collect();
        let how = |path: &str| match (from.get(path), to.get(path)) {
            (Some(a), Some(b)) if a == b => None,
            (Some(&"large"), _) | (_, Some(&"large")) => Some(How::Unsaved),
            (None, _) => Some(How::Added),
            (_, None) => Some(How::Deleted),
            _ => Some(How::Changed),
        };
        paths.into_iter().filter_map(|path| Some(Changed { path: path.into(), how: how(path)? })).collect()
    }

    #[test]
    fn what_someone_else_changed_is_told_apart_from_the_work_of_the_agent() {
        let trees: BTreeMap<_, Tree> = [
            (
                "b1",
                [("agent", "1"), ("both", "1"), ("user", "1"), ("gone", "1"), ("big", "large"), ("same", "1")].into(),
            ),
            ("a1", [("agent", "2"), ("both", "2"), ("user", "1"), ("new", "1"), ("same", "2"), ("big", "1")].into()),
            // 往復の間に、利用者が変えた
            ("b2", [("agent", "2"), ("both", "3"), ("user", "2"), ("new", "1"), ("same", "2"), ("big", "1")].into()),
            ("a2", [("agent", "3"), ("both", "3"), ("user", "2"), ("new", "1"), ("same", "1"), ("big", "1")].into()),
            // 最後の往復の後に、利用者が足した
            (
                "now",
                [("agent", "3"), ("both", "3"), ("user", "2"), ("new", "1"), ("same", "1"), ("big", "1"), ("own", "1")]
                    .into(),
            ),
        ]
        .into();
        let span = |from: &str, to: &str| Span { from: from.into(), to: to.into() };
        let now = Snapshot { tree: "now".into(), head: None, time: 0 };
        let compare = |from: &str, to: &str| Ok(compare(&trees, from, to));
        let spans = [span("b1", "a1"), span("b2", "a2")];
        let found = plan(compare, "b1", &spans, &[], &now).unwrap();
        let brief: Vec<_> = found.iter().map(|one| (one.path.as_str(), one.how, one.outside)).collect();
        let expected = [
            ("agent", How::Changed, false),
            ("big", How::Unsaved, true),
            ("both", How::Changed, true),
            ("gone", How::Deleted, false),
            ("new", How::Added, false),
            ("own", How::Added, true),
            ("user", How::Changed, true),
        ];
        // same は、もう元の中身に戻っているので、並ばない
        assert_eq!(brief, expected);
        // 記録の無い往復のものは、エージェントが変えたと言い切れない
        let unknown = plan(compare, "b1", &[], &[], &now).unwrap();
        assert!(unknown.iter().all(|one| one.outside));
        // 同じ時間に、ほかの会話が変えたもの
        let shared = plan(compare, "b1", &spans, &[span("b2", "a2")], &now).unwrap();
        let own: Vec<_> = shared.iter().filter(|one| !one.outside).map(|one| one.path.as_str()).collect();
        assert_eq!(own, ["gone", "new"]);
    }
}
