//! 保存してある並びの読み込み。前の形も、今の形にして読む。
//! 項目が足りないものや、つじつまの合わないものは、空の並びとみなさずに失敗にする（上書きして、タブを失わないように）。

use std::collections::HashSet;

use serde::{Deserialize, Deserializer};

use crate::model::{Direction, Group, Layout, Node, Pane, Split};

#[derive(Deserialize)]
#[serde(untagged)]
pub(crate) enum Saved {
    Now {
        groups: Vec<Group>,
        #[serde(deserialize_with = "written")]
        active: Option<u32>,
        last: u32,
    },
    /// ペインごとに、タブの列があった形
    Before {
        #[serde(deserialize_with = "written")]
        root: Option<OldNode>,
        #[serde(deserialize_with = "written")]
        focused: Option<u32>,
        last: u32,
    },
}

/// null はよいが、書いていないものは失敗にする（`Option` は、そのままだと、どちらも None になる）。
fn written<'de, T: Deserialize<'de>, D: Deserializer<'de>>(from: D) -> Result<Option<T>, D::Error> {
    Option::deserialize(from)
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum OldNode {
    /// 中身は、今の `Pane` と同じ形
    Pane {
        id: u32,
        tabs: Vec<Pane>,
        active: u32,
    },
    Split {
        id: u32,
        direction: Direction,
        ratio: f64,
        children: Box<[OldNode; 2]>,
    },
}

impl TryFrom<Saved> for Layout {
    type Error = &'static str;

    fn try_from(saved: Saved) -> Result<Self, Self::Error> {
        let layout = match saved {
            Saved::Now { groups, active, last } => Self { groups, active, last },
            Saved::Before { root: None, last, .. } => Self { groups: vec![], active: None, last },
            Saved::Before { root: Some(root), focused, last } => converted(root, focused, last)?,
        };
        let known = |id| layout.groups.iter().any(|group| group.id == id);
        let active = layout.active.map_or(layout.groups.is_empty(), known);
        if !active || !layout.groups.iter().all(|group| group.has(group.focused)) {
            return Err("the layout points to something that is not there");
        }
        // どの種類の番号も同じ続きから発行する。次にペインとグループを足しても、同じ番号を使わないこと
        let mut used = HashSet::new();
        let mut valid = |id| (1..=layout.last).contains(&id) && used.insert(id);
        if layout.last.checked_add(2).is_none()
            || !layout.groups.iter().all(|group| valid(group.id) && valid_ids(&group.root, &mut valid))
        {
            return Err("invalid layout ids");
        }
        Ok(layout)
    }
}

fn valid_ids(node: &Node, valid: &mut impl FnMut(u32) -> bool) -> bool {
    match node {
        Node::Pane(pane) => valid(pane.id),
        Node::Split(split) => valid(split.id) && split.children.iter().all(|child| valid_ids(child, valid)),
    }
}

/// 分割が無ければ、タブを 1 つずつグループにする。あれば、見えていたものを 1 つのグループにして先頭に置き、隠れていたタブを
/// その後ろに 1 つずつ並べる。中身の番号は変えない（動いているターミナルとの対応）。
fn converted(root: OldNode, focused: Option<u32>, mut last: u32) -> Result<Layout, &'static str> {
    let mut group = |root: Node, focused| {
        last = last.checked_add(1).ok_or("no more layout ids")?;
        Ok(Group { id: last, root, focused })
    };
    let single = |pane: Pane| (pane.id, Node::Pane(pane));
    let (groups, active) = if let OldNode::Pane { tabs, active, .. } = root {
        let at = tabs.iter().position(|tab| tab.id == active).ok_or("the tab in front is not there")?;
        (tabs.into_iter().map(single).map(|(id, root)| group(root, id)).collect::<Result<Vec<_>, _>>()?, at)
    } else {
        let (mut hidden, mut used) = (vec![], None);
        let root = visible(root, focused, &mut hidden, &mut used)?;
        let front = group(root, used.ok_or("the pane in use is not there")?);
        let hidden = hidden.into_iter().map(single).map(|(id, root)| group(root, id));
        (std::iter::once(front).chain(hidden).collect::<Result<Vec<_>, _>>()?, 0)
    };
    Ok(Layout { active: Some(groups[active].id), groups, last })
}

/// 見えていたタブだけの、同じ形の分割。隠れていたタブは `hidden` に、`focused` のペインで見えていたタブは `used` に入れる。
fn visible(
    node: OldNode,
    focused: Option<u32>,
    hidden: &mut Vec<Pane>,
    used: &mut Option<u32>,
) -> Result<Node, &'static str> {
    match node {
        OldNode::Pane { id, mut tabs, active } => {
            let at = tabs.iter().position(|tab| tab.id == active).ok_or("the tab in front is not there")?;
            let pane = tabs.remove(at);
            hidden.extend(tabs);
            if focused == Some(id) {
                *used = Some(pane.id);
            }
            Ok(Node::Pane(pane))
        }
        OldNode::Split { id, direction, ratio, children } => {
            let [first, second] = *children;
            let children = [visible(first, focused, hidden, used)?, visible(second, focused, hidden, used)?];
            Ok(Node::Split(Split { id, direction, ratio, children: Box::new(children) }))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::tests::show;

    fn read(saved: &str) -> Layout {
        let layout: Layout = serde_json::from_str(saved).unwrap();
        let again = serde_json::to_string(&layout).unwrap();
        assert_eq!(serde_json::from_str::<Layout>(&again).unwrap(), layout, "今の形で保存しても、同じに読める");
        layout
    }

    fn tab(id: u32, number: u32) -> String {
        format!(r#"{{"id":{id},"kind":"terminal","number":{number}}}"#)
    }

    fn pane(id: u32, tabs: &[String], active: u32) -> String {
        format!(r#"{{"pane":{{"id":{id},"tabs":[{}],"active":{active}}}}}"#, tabs.join(","))
    }

    /// 落ちたら、期待する文字列を直すのではなく、前の形も読めるようにする（利用者の手元に、この形で残っている）。
    #[test]
    fn layouts_saved_by_earlier_versions_can_still_be_read() {
        let saved = r#"{"root":{"split":{"id":5,"direction":"right","ratio":0.6,"children":[
            {"pane":{"id":2,"tabs":[{"id":1,"kind":"terminal","number":1}],"active":1}},
            {"pane":{"id":4,"tabs":[{"id":3,"kind":"terminal","number":2}],"active":3}}]}},"focused":2,"last":5}"#;
        let mut l = read(saved);
        assert_eq!(show(&l), "[(1! | 3)]*");
        l.add("terminal");
        assert_eq!(show(&l), "[(1! | 3)] [7]*", "番号は、前の続き");
        let now = r#"{"groups":[{"id":6,"root":{"split":{"id":5,"direction":"right","ratio":0.6,"children":[
            {"pane":{"id":1,"kind":"terminal","number":1}},{"pane":{"id":3,"kind":"terminal","number":2}}]}},"focused":1}],
            "active":6,"last":6}"#;
        assert_eq!(read(now), read(saved));
    }

    #[test]
    fn tabs_without_a_split_become_groups_in_the_same_order() {
        let tabs = [tab(1, 1), tab(6, 4), tab(3, 2)];
        let l = read(&format!(r#"{{"root":{},"focused":2,"last":9}}"#, pane(2, &tabs, 6)));
        assert_eq!(show(&l), "[1] [6]* [3]");
        assert_eq!(l.panes().iter().map(|p| p.number).collect::<Vec<_>>(), [1, 4, 2]);
        assert_eq!(l.last, 12);
    }

    #[test]
    fn what_was_visible_stays_together_and_hidden_tabs_follow() {
        let split = |id, direction: &str, ratio, [a, b]: [String; 2]| {
            format!(r#"{{"split":{{"id":{id},"direction":"{direction}","ratio":{ratio},"children":[{a},{b}]}}}}"#)
        };
        let left = pane(20, &[tab(1, 1), tab(2, 2), tab(3, 3)], 2);
        let [up, down] = [pane(21, &[tab(4, 4)], 4), pane(22, &[tab(5, 5), tab(6, 6)], 6)];
        let root = split(30, "right", 0.25, [left, split(31, "down", 0.75, [up, down])]);
        let l = read(&format!(r#"{{"root":{root},"focused":22,"last":40}}"#));
        assert_eq!(show(&l), "[(2 | (4 / 6!))]* [1] [3] [5]");
        let Node::Split(Split { id: 30, ratio: 0.25, children, .. }) = &l.groups[0].root else { panic!() };
        let Node::Split(Split { id: 31, ratio: 0.75, .. }) = children[1] else { panic!() };
    }

    #[test]
    fn a_task_without_tabs_stays_empty() {
        let mut l = read(r#"{"root":null,"focused":null,"last":7}"#);
        assert_eq!((show(&l).as_str(), l.last), ("", 7));
        l.add("terminal");
        assert_eq!(show(&l), "[8]*");
        assert_eq!(read(r#"{"groups":[],"active":null,"last":7}"#).last, 7);
    }

    #[test]
    fn what_cannot_be_understood_is_not_an_empty_layout() {
        let one = pane(2, &[tab(1, 1)], 1);
        let two = format!(r#"{{"split":{{"id":5,"direction":"right","ratio":0.5,"children":[{one},{one}]}}}}"#);
        let group = |focused| format!(r#"{{"id":2,"root":{{"pane":{}}},"focused":{focused}}}"#, tab(1, 1));
        for broken in [
            "",
            "null",
            "{}",
            r#"{"last":7}"#,
            r#"{"focused":null,"last":7}"#,
            r#"{"root":null,"last":7}"#,
            r#"{"root":null,"focused":null}"#,
            r#"{"root":{"tree":{}},"focused":null,"last":7}"#,
            r#"{"groups":[],"last":7}"#,
            r#"{"tabs":[],"active":null,"last":7}"#,
            &format!(r#"{{"root":{},"focused":2,"last":7}}"#, pane(2, &[], 1)),
            &format!(r#"{{"root":{},"focused":2,"last":7}}"#, pane(2, &[tab(1, 1)], 9)),
            &format!(r#"{{"root":{two},"focused":9,"last":7}}"#),
            &format!(r#"{{"groups":[{}],"active":null,"last":7}}"#, group(1)),
            &format!(r#"{{"groups":[{}],"active":9,"last":7}}"#, group(1)),
            &format!(r#"{{"groups":[{}],"active":2,"last":7}}"#, group(9)),
            &format!(r#"{{"groups":[{}],"active":2,"last":0}}"#, group(1)),
            &format!(r#"{{"groups":[{}],"active":2,"last":1}}"#, group(1)),
            &format!(r#"{{"groups":[{},{}],"active":2,"last":7}}"#, group(1), group(1)),
            &format!(r#"{{"root":{one},"focused":2,"last":0}}"#),
            &format!(r#"{{"root":{one},"focused":2,"last":4294967295}}"#),
            &format!(r#"{{"root":{two},"focused":2,"last":7}}"#),
        ] {
            assert!(serde_json::from_str::<Layout>(broken).is_err(), "{broken}");
        }
    }
}
