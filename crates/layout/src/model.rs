use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::saved::Saved;

/// 1 つのタスクの並び。番号は、グループ・ペイン・分割で重ならない。消した番号は使い回さない（前のペインの中身を引き継がないように）。
/// この形のまま保存する。形を変えるときは、前の形も読めるようにし（saved.rs）、`adapter-sqlite` の版を上げる。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "Saved")]
pub struct Layout {
    /// タブ列の順
    pub groups: Vec<Group>,
    /// 前に出ているグループ。タブが 1 つも無いときだけ None
    pub active: Option<u32>,
    pub(crate) last: u32,
}

/// 一緒に見せる、分割したペインのまとまり。分割していなければ、ペインは 1 つ。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Group {
    pub id: u32,
    pub root: Node,
    /// 最後に使っていたペイン
    pub focused: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Node {
    Pane(Pane),
    Split(Split),
}

/// 中身を 1 つ見せるペイン。番号は、中のターミナルの番号でもある。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pane {
    pub id: u32,
    /// 中身の種類
    pub kind: String,
    /// タスクの中の、同じ種類の中での番号（名前に付ける）。空いている一番小さいもの
    pub number: u32,
    /// 何を見せているか（ファイルのパス、URL など）。形は種類が決め、ここでは読まない。無ければ null
    #[serde(default, skip_serializing_if = "Value::is_null")]
    pub data: Value,
    /// 利用者が付けた名前。空なら、中身が決める
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title: String,
}

/// 利用者が付ける名前の長さの上限（文字）。
const TITLE: usize = 100;

/// これから開くペインの中身。項目の意味は `Pane` と同じ。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Content {
    pub kind: String,
    #[serde(default)]
    pub data: Value,
}

impl From<&str> for Content {
    fn from(kind: &str) -> Self {
        Self { kind: kind.into(), data: Value::Null }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Split {
    pub id: u32,
    pub direction: Direction,
    /// 1 つ目の割合
    pub ratio: f64,
    pub children: Box<[Node; 2]>,
}

/// 2 つ目を置く側。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    Right,
    Down,
}

/// ペインのどの側か。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Left,
    Right,
    Up,
    Down,
}

impl Side {
    /// この側に分けたときに、並ぶ向き。
    fn direction(self) -> Direction {
        if matches!(self, Self::Left | Self::Right) { Direction::Right } else { Direction::Down }
    }
}

impl Layout {
    /// 前に出ているグループの次に、分割の無いグループを足し、前に出す。
    pub fn add(&mut self, content: impl Into<Content>) {
        let pane = self.pane(content.into());
        let at = self.active.and_then(|id| self.position(id)).map_or(self.groups.len(), |at| at + 1);
        self.insert(at, pane);
    }

    /// ペインを 2 つに分け、`side` の側に新しいペインを開く。同じ向きに並んでいるものは、同じ大きさにする。
    pub fn split(&mut self, pane: u32, side: Side, content: impl Into<Content>) {
        if self.group_of(pane).is_none() {
            return;
        }
        let (new, id) = (self.pane(content.into()), self.number());
        if let Some(group) = self.group_of(pane) {
            group.focused = new.id;
            group.root.put_beside(pane, side, id, Node::Pane(new));
            self.active = Some(group.id);
        }
    }

    /// グループを、別のグループの `pane` の `side` の側に、中の分割を保ったまま入れる。入れた先を前に出す。
    pub fn merge(&mut self, group: u32, pane: u32, side: Side) {
        let Some(from) = self.position(group) else { return };
        if self.group_of(pane).is_none_or(|to| to.id == group) {
            return;
        }
        let id = self.number();
        let moved = self.groups.remove(from);
        if let Some(to) = self.group_of(pane) {
            to.root.put_beside(pane, side, id, moved.root);
            to.focused = moved.focused;
            self.active = Some(to.id);
        }
    }

    /// ペインを、すぐ右の新しいグループにして、前に出す。分割していなければ、何もしない。
    pub fn detach(&mut self, pane: u32) {
        let Some(at) = self.groups.iter().position(|g| g.panes().len() > 1 && g.has(pane)) else { return };
        if let Some(pane) = self.take(pane) {
            self.insert(at + 1, pane);
        }
    }

    /// ペインを、グループの中の `side` の端へ動かす。同じ向きに並んでいるものとは、同じ大きさにする。
    pub fn place(&mut self, pane: u32, side: Side) {
        self.rearrange(pane, |rest, id, moved| rest.beside(side, id, moved));
    }

    /// ペインを、同じグループの `to` の `side` の側へ動かす。
    pub fn place_beside(&mut self, pane: u32, to: u32, side: Side) {
        if pane != to && self.group_of(pane).is_some_and(|group| group.has(to)) {
            self.rearrange(pane, |mut rest, id, moved| {
                rest.put_beside(to, side, id, moved);
                rest
            });
        }
    }

    /// 分割の形はそのままで、グループの中の `index` 番目に動かす。間のペインは、1 つずつずれる。
    pub fn move_pane(&mut self, pane: u32, index: usize) {
        let Some(group) = self.group_of(pane) else { return };
        let mut order: Vec<_> = group.panes().into_iter().cloned().collect();
        let at = order.iter().position(|p| p.id == pane).unwrap_or_default();
        let moved = order.remove(at);
        order.insert(index.min(order.len()), moved);
        group.root.fill(&mut order.into_iter());
        self.focus(pane);
    }

    /// グループの中から取り出し、残りと合わせて組み直す。分割していなければ、何もしない。
    fn rearrange(&mut self, pane: u32, build: impl FnOnce(Node, u32, Node) -> Node) {
        let Some(at) = self.groups.iter().position(|g| g.panes().len() > 1 && g.has(pane)) else { return };
        let split = self.number();
        let Group { id, root, .. } = self.groups.remove(at);
        let mut taken = None;
        if let (Some(rest), Some(moved)) = (root.without(pane, &mut taken), taken) {
            self.groups.insert(at, Group { id, root: build(rest, split, Node::Pane(moved)), focused: pane });
            self.active = Some(id);
        }
    }

    /// ペインを閉じる。分割の相手が、その場所を占める。最後のペインならグループも消え、右隣、無ければ左隣を前に出す。
    pub fn close(&mut self, pane: u32) {
        self.take(pane);
    }

    /// ペインを使う。そのグループを前に出す。
    pub fn focus(&mut self, pane: u32) {
        if let Some(group) = self.group_of(pane) {
            group.focused = pane;
            self.active = Some(group.id);
        }
    }

    /// ペインに名前を付ける。空なら、中身が決める名前に戻す。
    pub fn set_title(&mut self, pane: u32, title: &str) {
        if let Some(Node::Pane(found)) = self.groups.iter_mut().find_map(|group| group.root.find(pane)) {
            let plain: String = title.chars().filter(|c| !c.is_control()).collect();
            found.title = plain.trim().chars().take(TITLE).collect();
        }
    }

    /// ペインが見せているものを変える。
    pub fn set_data(&mut self, pane: u32, data: Value) {
        if let Some(Node::Pane(found)) = self.groups.iter_mut().find_map(|group| group.root.find(pane)) {
            found.data = data;
        }
    }

    /// グループを、`index` 番目に動かす。
    pub fn move_group(&mut self, group: u32, index: usize) {
        let Some(at) = self.position(group) else { return };
        let group = self.groups.remove(at);
        self.groups.insert(index.min(self.groups.len()), group);
    }

    /// 前に出ているグループの、並んだペインの大きさをそろえる。
    pub fn equalize(&mut self) {
        if let Some(at) = self.active.and_then(|id| self.position(id)) {
            self.groups[at].root.level(None);
        }
    }

    /// 分割の境目を動かす。`ratio` は 1 つ目の割合。
    pub fn resize(&mut self, split: u32, ratio: f64) {
        if let Some(split) = self.groups.iter_mut().find_map(|group| group.root.split_mut(split)) {
            // 数でないもの（0 で割ったなど）は、clamp も通り抜ける。どこまで狭めてよいかは、大きさを知っている画面が決める
            split.ratio = if ratio.is_finite() { ratio.clamp(0.0, 1.0) } else { split.ratio };
        }
    }

    /// `pane` に一番近い分割の境目を動かし、`pane` のいる側を、分けた 2 つのうちの `share` にする。`side` があれば、その側にある境目。
    /// 無ければ、何もせずに false。
    pub fn resize_pane(&mut self, pane: u32, side: Option<Side>, share: f64) -> bool {
        let border = self.group_of(pane).and_then(|group| group.root.border(pane, side));
        if let Some((split, first)) = border {
            self.resize(split, if first { share } else { 1.0 - share });
        }
        border.is_some()
    }

    /// 全部のペイン。タブ列の順で、中は画面の順。
    pub fn panes(&self) -> Vec<&Pane> {
        self.groups.iter().flat_map(Group::panes).collect()
    }

    fn take(&mut self, pane: u32) -> Option<Pane> {
        let at = self.groups.iter().position(|g| g.has(pane))?;
        let Group { id, root, focused } = self.groups.remove(at);
        let mut taken = None;
        if let Some(root) = root.without(pane, &mut taken) {
            let mut rest = Group { id, root, focused };
            if focused == pane {
                rest.focused = rest.panes()[0].id;
            }
            self.groups.insert(at, rest);
        } else if self.active == Some(id) {
            self.active = self.groups.get(at).or(self.groups.last()).map(|g| g.id);
        }
        taken
    }

    fn insert(&mut self, at: usize, pane: Pane) {
        let group = Group { id: self.number(), focused: pane.id, root: Node::Pane(pane) };
        self.active = Some(group.id);
        self.groups.insert(at, group);
    }

    fn number(&mut self) -> u32 {
        self.last += 1;
        self.last
    }

    fn pane(&mut self, Content { kind, data }: Content) -> Pane {
        let taken: Vec<_> = self.panes().into_iter().filter(|p| p.kind == kind).map(|p| p.number).collect();
        let number = (1..).find(|n| !taken.contains(n)).unwrap_or_default();
        Pane { id: self.number(), kind, number, data, title: String::new() }
    }

    fn position(&self, group: u32) -> Option<usize> {
        self.groups.iter().position(|g| g.id == group)
    }

    fn group_of(&mut self, pane: u32) -> Option<&mut Group> {
        self.groups.iter_mut().find(|g| g.has(pane))
    }
}

impl Group {
    pub fn panes(&self) -> Vec<&Pane> {
        let mut panes = vec![];
        self.root.collect(&mut panes);
        panes
    }

    pub(crate) fn has(&self, pane: u32) -> bool {
        self.root.has(pane)
    }
}

impl Node {
    fn has(&self, pane: u32) -> bool {
        match self {
            Self::Pane(found) => found.id == pane,
            Self::Split(split) => split.children.iter().any(|child| child.has(pane)),
        }
    }

    /// 中にある `pane` に、一番近い境目。`side` があれば、その側にあるもの。返すのは、分割の番号と、`pane` が 1 つ目の側にいるか。
    fn border(&self, pane: u32, side: Option<Side>) -> Option<(u32, bool)> {
        let Self::Split(split) = self else { return None };
        let [first, second] = &*split.children;
        let is_first = first.has(pane);
        let here = match (split.direction, is_first) {
            (Direction::Right, true) => Side::Right,
            (Direction::Right, false) => Side::Left,
            (Direction::Down, true) => Side::Down,
            (Direction::Down, false) => Side::Up,
        };
        let nearer = if is_first { first } else { second }.border(pane, side);
        nearer.or(side.is_none_or(|side| side == here).then_some((split.id, is_first)))
    }

    /// `pane` を 2 つに分け、`side` の側に `new` を置く。`id` は、分割の番号。
    fn put_beside(&mut self, pane: u32, side: Side, id: u32, new: Self) {
        let Some(old) = self.find(pane) else { return };
        // 置き換えるまでの間だけの、仮のもの
        let hole = Self::Pane(Pane { id: 0, kind: String::new(), number: 0, data: Value::Null, title: String::new() });
        *old = std::mem::replace(old, hole).beside(side, id, new);
        self.level_around(pane, side.direction());
    }

    /// `side` の側に `new` を並べた分割。`id` は、分割の番号。
    fn beside(self, side: Side, id: u32, new: Self) -> Self {
        let children = if matches!(side, Side::Left | Side::Up) { [new, self] } else { [self, new] };
        let direction = side.direction();
        let mut split = Self::Split(Split { id, direction, ratio: 0.5, children: Box::new(children) });
        split.level(Some(direction));
        split
    }

    /// `pane` と `direction` に切れ目なく並んでいるものを、同じ大きさにする。返すのは、並びがここまで続いているか。
    fn level_around(&mut self, pane: u32, direction: Direction) -> bool {
        match self {
            Self::Pane(found) => found.id == pane,
            Self::Split(split) => {
                let inside = split.children.iter_mut().any(|child| child.level_around(pane, direction));
                let level = inside && split.direction == direction;
                if level {
                    self.level(Some(direction));
                }
                level
            }
        }
    }

    /// 並んでいるものを、同じ大きさにする。`only` があれば、ここからその向きに切れ目なく並んでいるものだけ。
    fn level(&mut self, only: Option<Direction>) {
        if let Self::Split(split) = self
            && only.is_none_or(|direction| split.direction == direction)
        {
            let [first, second] = split.children.each_ref().map(|child| child.along(split.direction));
            split.ratio = first / (first + second);
            split.children.iter_mut().for_each(|child| child.level(only));
        }
    }

    fn find(&mut self, pane: u32) -> Option<&mut Self> {
        match self {
            Self::Pane(found) if found.id != pane => None,
            Self::Pane(_) => Some(self),
            Self::Split(split) => split.children.iter_mut().find_map(|child| child.find(pane)),
        }
    }

    fn split_mut(&mut self, id: u32) -> Option<&mut Split> {
        match self {
            Self::Pane(_) => None,
            Self::Split(split) => {
                if split.id == id {
                    Some(split)
                } else {
                    split.children.iter_mut().find_map(|child| child.split_mut(id))
                }
            }
        }
    }

    fn collect<'a>(&'a self, panes: &mut Vec<&'a Pane>) {
        match self {
            Self::Pane(pane) => panes.push(pane),
            Self::Split(split) => split.children.iter().for_each(|child| child.collect(panes)),
        }
    }

    /// 画面の順に、中身を入れ替える。
    fn fill(&mut self, panes: &mut impl Iterator<Item = Pane>) {
        match self {
            Self::Pane(pane) => {
                if let Some(next) = panes.next() {
                    *pane = next;
                }
            }
            Self::Split(split) => split.children.iter_mut().for_each(|child| child.fill(panes)),
        }
    }

    /// `direction` に並んでいるペインの数。
    fn along(&self, direction: Direction) -> f64 {
        match self {
            Self::Split(split) if split.direction == direction => {
                split.children.iter().map(|c| c.along(direction)).sum()
            }
            _ => 1.0,
        }
    }

    /// `pane` を `taken` に出した残り。分割の相手が、その場所を占める。何も残らなければ None。
    fn without(self, pane: u32, taken: &mut Option<Pane>) -> Option<Self> {
        match self {
            Self::Pane(found) if found.id == pane => {
                *taken = Some(found);
                None
            }
            Self::Pane(_) => Some(self),
            Self::Split(Split { id, direction, ratio, children }) => {
                let [first, second] = *children;
                match (first.without(pane, taken), second.without(pane, taken)) {
                    (Some(first), Some(second)) => {
                        Some(Self::Split(Split { id, direction, ratio, children: Box::new([first, second]) }))
                    }
                    (first, second) => first.or(second),
                }
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// `[1] [(3 | 4!)]*` のように書く。* は前に出ているグループ、! は分割の中で最後に使っていたペイン。
    pub(crate) fn show(layout: &Layout) -> String {
        fn text(node: &Node, focused: u32) -> String {
            match node {
                Node::Pane(pane) => format!("{}{}", pane.id, if focused == pane.id { "!" } else { "" }),
                Node::Split(split) => {
                    let between = if split.direction == Direction::Right { "|" } else { "/" };
                    let [first, second] = &*split.children;
                    format!("({} {between} {})", text(first, focused), text(second, focused))
                }
            }
        }
        let groups = layout.groups.iter().map(|group| {
            assert!(group.has(group.focused), "無いペインを使っている");
            let text = text(&group.root, group.focused);
            let text = if group.panes().len() == 1 { text.trim_end_matches('!') } else { &text };
            format!("[{text}]{}", if layout.active == Some(group.id) { "*" } else { "" })
        });
        let shown = groups.collect::<Vec<_>>().join(" ");
        assert_eq!(shown.matches('*').count(), layout.groups.len().min(1), "前に出ているのは 1 つ: {shown}");
        shown
    }

    /// `count` 個のグループ（ペインは 1・3・5…）。最後のものが前。
    fn layout(count: usize) -> Layout {
        let mut l = Layout::default();
        (0..count).for_each(|_| l.add("t"));
        l
    }

    fn group_of(l: &mut Layout, pane: u32) -> u32 {
        l.group_of(pane).unwrap().id
    }

    #[test]
    fn groups_open_next_to_the_one_in_front_and_closing_moves_to_a_neighbor() {
        let mut l = layout(2);
        assert_eq!(show(&l), "[1] [3]*");
        l.focus(1);
        l.add("t");
        assert_eq!(show(&l), "[1] [5]* [3]");
        l.close(5);
        assert_eq!(show(&l), "[1] [3]*", "右隣");
        l.close(3);
        l.close(3);
        assert_eq!(show(&l), "[1]*", "右が無ければ左隣");
        l.add("t");
        l.close(1);
        assert_eq!(show(&l), "[7]*", "前に出ていないものを閉じても、変わらない");
        l.close(7);
        assert_eq!((show(&l).as_str(), l.active), ("", None));
        l.add("t");
        assert_eq!(show(&l), "[9]*", "番号は使い回さない");
    }

    #[test]
    fn a_split_pane_shares_its_space_and_closing_gives_it_back() {
        let mut l = layout(2);
        l.split(1, Side::Right, "t");
        assert_eq!(show(&l), "[(1 | 5!)]* [3]");
        l.split(5, Side::Up, "t");
        assert_eq!(show(&l), "[(1 | (7! / 5))]* [3]");
        l.split(1, Side::Left, "t");
        l.split(99, Side::Down, "t");
        assert_eq!(show(&l), "[((9! | 1) | (7 / 5))]* [3]");
        l.focus(3);
        l.close(7);
        assert_eq!(show(&l), "[((9! | 1) | 5)] [3]*");
        l.close(9);
        assert_eq!(show(&l), "[(1! | 5)] [3]*");
        l.split(1, Side::Down, "t");
        l.close(1);
        l.close(5);
        assert_eq!(show(&l), "[11]* [3]");
    }

    #[test]
    fn a_group_goes_beside_a_pane_of_another_with_its_splits() {
        let mut l = layout(3);
        let [a, b, c] = [1, 3, 5].map(|pane| group_of(&mut l, pane));
        l.split(3, Side::Down, "t");
        l.focus(3);
        l.focus(5);
        assert_eq!(show(&l), "[1] [(3! / 7)] [5]*");
        // 動かないもの
        for (group, pane) in [(b, 3), (c, 5), (99, 1), (a, 99)] {
            l.merge(group, pane, Side::Left);
            assert_eq!(show(&l), "[1] [(3! / 7)] [5]*");
        }
        l.merge(b, 5, Side::Left);
        assert_eq!(show(&l), "[1] [((3! / 7) | 5)]*");
        l.merge(a, 7, Side::Right);
        assert_eq!(show(&l), "[((3 / (7 | 1!)) | 5)]*");
    }

    #[test]
    fn a_pane_becomes_its_own_group_on_the_right() {
        let mut l = layout(2);
        l.detach(1);
        l.detach(99);
        assert_eq!(show(&l), "[1] [3]*", "分割していない");
        l.split(1, Side::Right, "t");
        l.detach(5);
        assert_eq!(show(&l), "[1] [5]* [3]");
        assert_eq!(l.panes().iter().map(|p| p.number).collect::<Vec<_>>(), [1, 3, 2]);
    }

    #[test]
    fn a_pane_moves_to_an_edge_of_its_group() {
        let mut l = layout(2);
        l.place(1, Side::Left);
        assert_eq!(show(&l), "[1] [3]*", "分割していない");
        l.split(1, Side::Right, "t");
        l.split(5, Side::Right, "t");
        l.focus(3);
        assert_eq!(show(&l), "[(1 | (5 | 7!))] [3]*");
        l.place(1, Side::Right);
        assert_eq!(show(&l), "[((5 | 7) | 1!)]* [3]");
        assert_eq!(ratios(&l.groups[0].root), [2.0 / 3.0, 0.5], "3 つとも同じ幅");
        l.place(7, Side::Up);
        assert_eq!(show(&l), "[(7! / (5 | 1))]* [3]");
        assert_eq!(ratios(&l.groups[0].root)[0], 0.5);
    }

    #[test]
    fn a_pane_moves_beside_another_or_changes_places_in_its_group() {
        let mut l = layout(2);
        l.split(1, Side::Right, "t");
        l.split(5, Side::Down, "t");
        l.focus(3);
        let before = "[(1 | (5 / 7!))] [3]*";
        // 動かないもの: 自分の隣、別のグループ、無いもの
        for (pane, to) in [(1, 1), (1, 3), (1, 99), (99, 1), (3, 3)] {
            l.place_beside(pane, to, Side::Left);
            assert_eq!(show(&l), before);
        }
        l.place_beside(1, 7, Side::Right);
        assert_eq!(show(&l), "[(5 / (7 | 1!))]* [3]");
        l.move_pane(1, 0);
        assert_eq!(show(&l), "[(1! / (5 | 7))]* [3]");
        l.move_pane(5, 99);
        assert_eq!(show(&l), "[(1 / (7 | 5!))]* [3]");
        l.move_pane(99, 0);
        l.move_pane(3, 5);
        assert_eq!(show(&l), "[(1 / (7 | 5!))] [3]*", "1 つだけのグループでは、順は変わらない");
        assert_eq!(l.panes().iter().map(|p| p.number).collect::<Vec<_>>(), [1, 4, 3, 2]);
    }

    #[test]
    fn groups_change_places_and_remember_the_pane_used_last() {
        let mut l = layout(3);
        let [first, last] = [1, 5].map(|pane| group_of(&mut l, pane));
        l.split(1, Side::Right, "t");
        l.focus(1);
        l.move_group(last, 0);
        assert_eq!(show(&l), "[5] [(1! | 7)]* [3]");
        l.focus(5);
        l.move_group(first, 99);
        l.move_group(99, 0);
        l.focus(99);
        assert_eq!(show(&l), "[5]* [3] [(1! | 7)]");
        l.close(5);
        l.close(3);
        assert_eq!(show(&l), "[(1! | 7)]*");
    }

    impl Group {
        fn splits(&self) -> Vec<u32> {
            fn ids(node: &Node) -> Vec<u32> {
                match node {
                    Node::Pane(_) => vec![],
                    Node::Split(split) => [vec![split.id], split.children.iter().flat_map(ids).collect()].concat(),
                }
            }
            ids(&self.root)
        }
    }

    fn ratios(node: &Node) -> Vec<f64> {
        match node {
            Node::Pane(_) => vec![],
            Node::Split(split) => [vec![split.ratio], split.children.iter().flat_map(ratios).collect()].concat(),
        }
    }

    #[test]
    fn what_is_in_the_same_row_gets_the_same_size_when_split() {
        let mut l = layout(1);
        // 分けた右をさらに分ける。1 | (3 | (5 | 7))
        for pane in [1, 3, 5] {
            l.split(pane, Side::Right, "t");
        }
        assert_eq!(show(&l), "[(1 | (3 | (5 | 7!)))]*");
        assert_eq!(ratios(&l.groups[0].root), [1.0 / 4.0, 1.0 / 3.0, 0.5]);
        // 縦に分けても、横の並びは変わらない。その中を横に分けたら、その中だけ
        let outer = l.groups[0].splits()[0];
        l.resize(outer, 0.4);
        l.split(3, Side::Down, "t");
        l.split(3, Side::Right, "t");
        assert_eq!(show(&l), "[(1 | (((3 | 11!) / 9) | (5 | 7)))]*");
        assert_eq!(ratios(&l.groups[0].root), [0.4, 1.0 / 3.0, 0.5, 0.5, 0.5]);
        l.split(7, Side::Left, "t");
        assert_eq!(ratios(&l.groups[0].root)[..2], [1.0 / 5.0, 1.0 / 4.0]);
    }

    #[test]
    fn a_border_stays_inside_and_only_the_group_in_front_is_evened_out() {
        let mut l = layout(2);
        l.split(1, Side::Right, "t");
        let Node::Split(Split { id, .. }) = l.groups[0].root else { panic!() };
        let mut ratio = |to| {
            l.resize(id, to);
            ratios(&l.groups[0].root)[0]
        };
        assert_eq!([-1.0, f64::NAN, 2.0, 0.3].map(&mut ratio), [0.0, 0.0, 1.0, 0.3]);
        l.split(3, Side::Right, "t");
        l.split(3, Side::Right, "t");
        l.split(3, Side::Down, "t");
        for split in l.groups[1].splits() {
            l.resize(split, 0.9);
        }
        l.equalize();
        // ((a / b) | c) | d: 横は 3 つで 3 分の 1 ずつ、縦は 2 つで半分ずつ
        assert_eq!(ratios(&l.groups[1].root), [2.0 / 3.0, 0.5, 0.5]);
        assert_eq!(ratios(&l.groups[0].root), [0.3]);
    }

    #[test]
    fn a_pane_takes_a_share_of_the_nearest_border_or_the_one_on_a_side() {
        let mut l = layout(2);
        l.split(1, Side::Right, "t");
        l.split(5, Side::Down, "t");
        l.split(7, Side::Right, "t");
        assert_eq!(show(&l), "[(1 | (5 / (7 | 9!)))]* [3]");
        // 外側の横、縦、内側の横の順
        for (pane, side, expected) in [
            (1, None, [0.75, 0.5, 0.5]),
            (5, None, [0.5, 0.75, 0.5]),
            (9, None, [0.5, 0.5, 0.25]),
            (9, Some(Side::Left), [0.5, 0.5, 0.25]),
            (9, Some(Side::Up), [0.5, 0.25, 0.5]),
            (7, Some(Side::Left), [0.25, 0.5, 0.5]),
            (7, Some(Side::Right), [0.5, 0.5, 0.75]),
        ] {
            let mut l = l.clone();
            assert!(l.resize_pane(pane, side, 0.75));
            assert_eq!(ratios(&l.groups[0].root), expected, "{pane} {side:?}");
        }
        let before = l.clone();
        // 動かないもの: その側に境目が無い、分割していない、無い
        for (pane, side) in [(9, Some(Side::Right)), (1, Some(Side::Up)), (3, None), (99, None)] {
            assert!(!l.resize_pane(pane, side, 0.75), "{pane} {side:?}");
        }
        assert_eq!(l, before);
    }

    #[test]
    fn panes_of_the_same_kind_take_the_smallest_free_number_in_the_task() {
        let mut l = Layout::default();
        l.add("t");
        l.add("d");
        l.add("t");
        l.close(1);
        l.split(5, Side::Right, "t");
        let numbers: Vec<_> = l.panes().iter().map(|p| (p.kind.as_str(), p.number)).collect();
        assert_eq!(numbers, [("d", 1), ("t", 2), ("t", 1)]);
    }

    #[test]
    fn what_a_pane_shows_stays_with_it_wherever_it_goes() {
        let page = |path: &str| Content { kind: "page".into(), data: serde_json::json!({ "path": path }) };
        let mut l = Layout::default();
        l.add(page("a"));
        l.split(1, Side::Right, page("b"));
        l.set_data(1, "c".into());
        l.set_data(99, "d".into());
        l.place(1, Side::Down);
        l.detach(3);
        let again: Layout = serde_json::from_str(&serde_json::to_string(&l).unwrap()).unwrap();
        assert_eq!(again, l);
        let shown: Vec<_> = again.panes().iter().map(|p| (p.id, p.data.clone())).collect();
        assert_eq!(shown, [(1, "c".into()), (3, page("b").data)]);
    }

    #[test]
    fn a_pane_keeps_the_name_the_user_gave_and_an_empty_one_brings_the_usual_back() {
        let mut l = Layout::default();
        l.add("x");
        let pane = l.panes()[0].id;
        let usual = serde_json::to_string(&l).unwrap();
        assert!(!usual.contains("title"), "付けていなければ、前と同じ形で保存する");
        l.set_title(pane, &format!(" a\nb{} ", "c".repeat(200)));
        let saved: Layout = serde_json::from_str(&serde_json::to_string(&l).unwrap()).unwrap();
        assert_eq!(saved.panes()[0].title, format!("ab{}", "c".repeat(98)));
        l.set_title(pane, " ");
        assert_eq!(serde_json::to_string(&l).unwrap(), usual);
    }
}
