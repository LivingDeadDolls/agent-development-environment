//! 変わったファイルの印。

use std::collections::BTreeMap;

use serde::Serialize;

use crate::place::below;

/// git から見た状態。後ろのものほど、フォルダの印にするときに優先する。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Mark {
    /// 足した、まだ管理していない
    Added,
    Changed,
    /// 取り込みがぶつかっている
    Conflicted,
}

/// 変わったものの一覧に、それが入っているフォルダの印を足す。
/// パスの末尾が `/` のものは、中がまるごと新しいフォルダ（中のものは、1 つずつは並ばない）。
pub fn marks(changes: Vec<(String, Mark)>) -> BTreeMap<String, Mark> {
    let mut all = BTreeMap::new();
    for (path, mark) in changes {
        let mut folder = String::new();
        for part in path.trim_end_matches('/').split('/') {
            folder = below(&folder, part);
            let kept = all.entry(folder.clone()).or_insert(mark);
            *kept = mark.max(*kept);
        }
        if path.ends_with('/') {
            all.insert(path, mark);
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_show_the_most_important_mark_inside() {
        let changes =
            [("a/b/new.rs", Mark::Added), ("a/c.rs", Mark::Changed), ("d/", Mark::Added), ("e", Mark::Conflicted)];
        let mut changes = changes.map(|(path, mark)| (path.into(), mark));
        let expected = [
            ("a", Mark::Changed),
            ("a/b", Mark::Added),
            ("a/b/new.rs", Mark::Added),
            ("a/c.rs", Mark::Changed),
            ("d", Mark::Added),
            ("d/", Mark::Added),
            ("e", Mark::Conflicted),
        ];
        let expected = expected.map(|(path, mark)| (path.to_owned(), mark)).into();
        assert_eq!(marks(changes.clone().into()), expected);
        changes.reverse();
        assert_eq!(marks(changes.into()), expected);
    }
}
