use serde::{Deserialize, Serialize};

/// 1 つのタスクの並び。番号は、タブ・区画・分割で重ならない。消した番号は使い回さない（前のタブの中身を引き継がないように）。
/// この形のまま保存する。項目を足すときは `#[serde(default)]` を付ける。付けないと、前に保存したタスクが開けなくなる。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Layout {
    /// 無ければ、タブが 1 つも無い
    pub root: Option<Node>,
    /// 今使っている区画。キーボードの操作の相手
    pub focused: Option<u32>,
    last: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Node {
    Pane(Pane),
    Split(Split),
}

/// タブの並んだ区画。空にはならない。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pane {
    pub id: u32,
    pub tabs: Vec<Tab>,
    /// 前に出ているタブ
    pub active: u32,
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

/// 区画のどの側か。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Left,
    Right,
    Up,
    Down,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tab {
    pub id: u32,
    /// 中身の種類
    pub kind: String,
    /// 同じ種類の中での番号（名前に付ける）。空いている一番小さいもの
    pub number: u32,
}

impl Layout {
    /// 前に出ているタブの次に足し、前に出す。`pane` が無ければ、今使っている区画に足す。
    pub fn add(&mut self, pane: Option<u32>, kind: &str) {
        let tab = self.tab(kind);
        let Some(pane) = pane.or(self.focused).and_then(|id| self.pane_mut(id)) else {
            // 区画が消えた直後に押された。残っている区画に足す
            let left = self.root.as_mut().map(Node::first);
            let id = match left {
                Some(pane) => pane.put(tab),
                None => {
                    let pane = self.pane(tab);
                    let id = pane.id;
                    self.root = Some(Node::Pane(pane));
                    id
                }
            };
            self.focused = Some(id);
            return;
        };
        self.focused = Some(pane.put(tab));
    }

    /// 区画を 2 つに分け、`side` の側に新しいタブを開く。
    pub fn split(&mut self, pane: u32, side: Side, kind: &str) {
        if self.pane_mut(pane).is_none() {
            return;
        }
        let tab = self.tab(kind);
        self.put_beside(pane, side, tab);
    }

    /// 区画を 2 つに分け、`side` の側に、`tab` だけの区画を置く。
    fn put_beside(&mut self, pane: u32, side: Side, tab: Tab) {
        let new = self.pane(tab);
        self.focused = Some(new.id);
        let id = self.number();
        let root = self.root.take();
        let mut new = Some(new);
        self.root = root.and_then(|root| {
            root.map(&mut |old| match new.take_if(|_| old.id == pane) {
                Some(new) => Some(match side {
                    Side::Left => split(id, Direction::Right, new, old),
                    Side::Right => split(id, Direction::Right, old, new),
                    Side::Up => split(id, Direction::Down, new, old),
                    Side::Down => split(id, Direction::Down, old, new),
                }),
                None => Some(Node::Pane(old)),
            })
        });
    }

    /// タブを、別の区画へ動かす。`side` があれば、`pane` をその側に分けて置く。無ければ、`pane` のタブに加える。
    pub fn move_to(&mut self, tab: u32, pane: u32, side: Option<Side>) {
        if self.pane_mut(pane).is_none() {
            return;
        }
        // 自分の区画へ入れる・1 つしか無い区画を自分で分けるのは、動かないのと同じ
        if self.pane_of(tab).is_none_or(|from| from.id == pane && (side.is_none() || from.tabs.len() == 1)) {
            return;
        }
        let Some(tab) = self.take(tab) else { return };
        match side {
            Some(side) => self.put_beside(pane, side, tab),
            None => self.focused = self.pane_mut(pane).map(|pane| pane.put(tab)),
        }
    }

    /// 並んだ区画の大きさをそろえる。
    pub fn equalize(&mut self) {
        if let Some(root) = &mut self.root {
            root.equalize();
        }
    }

    /// タブを閉じる。区画の最後のタブなら、区画も消す。
    pub fn close(&mut self, tab: u32) {
        self.take(tab);
    }

    fn take(&mut self, tab: u32) -> Option<Tab> {
        let pane = self.pane_of(tab)?;
        let at = pane.tabs.iter().position(|t| t.id == tab)?;
        let taken = pane.tabs.remove(at);
        let id = pane.id;
        // 右隣、無ければ左隣
        let next = pane.tabs.get(at).or(pane.tabs.last()).map(|t| t.id);
        match next {
            Some(next) if pane.active == tab => pane.active = next,
            Some(_) => {}
            None => {
                self.root = self.root.take().and_then(|root| root.without(id));
                if self.focused == Some(id) {
                    self.focused = self.root.as_mut().map(|root| root.first().id);
                }
            }
        }
        Some(taken)
    }

    /// タブを前に出し、その区画を使う。
    pub fn select(&mut self, tab: u32) {
        let Some(pane) = self.pane_of(tab) else { return };
        pane.active = tab;
        self.focused = Some(pane.id);
    }

    /// 同じ区画の中で、`index` 番目に動かす。
    pub fn move_tab(&mut self, tab: u32, index: usize) {
        let Some(pane) = self.pane_of(tab) else { return };
        let at = pane.tabs.iter().position(|t| t.id == tab).unwrap_or_default();
        let tab = pane.tabs.remove(at);
        pane.tabs.insert(index.min(pane.tabs.len()), tab);
    }

    /// 分割の境目を動かす。`ratio` は 1 つ目の割合。
    pub fn resize(&mut self, split: u32, ratio: f64) {
        if let Some(split) = self.root.as_mut().and_then(|root| root.split_mut(split)) {
            // 数でないもの（0 で割ったなど）は、clamp も通り抜ける。どこまで狭めてよいかは、大きさを知っている画面が決める
            split.ratio = if ratio.is_finite() { ratio.clamp(0.0, 1.0) } else { split.ratio };
        }
    }

    pub fn tabs(&self) -> Vec<&Tab> {
        let mut tabs = vec![];
        if let Some(root) = &self.root {
            root.collect(&mut tabs);
        }
        tabs
    }

    fn number(&mut self) -> u32 {
        self.last += 1;
        self.last
    }

    fn tab(&mut self, kind: &str) -> Tab {
        let taken: Vec<_> = self.tabs().into_iter().filter(|t| t.kind == kind).map(|t| t.number).collect();
        let number = (1..).find(|n| !taken.contains(n)).unwrap_or_default();
        Tab { id: self.number(), kind: kind.into(), number }
    }

    fn pane(&mut self, tab: Tab) -> Pane {
        Pane { id: self.number(), active: tab.id, tabs: vec![tab] }
    }

    fn pane_mut(&mut self, id: u32) -> Option<&mut Pane> {
        self.root.as_mut()?.find(&|pane| pane.id == id)
    }

    fn pane_of(&mut self, tab: u32) -> Option<&mut Pane> {
        self.root.as_mut()?.find(&|pane| pane.tabs.iter().any(|t| t.id == tab))
    }
}

fn split(id: u32, direction: Direction, first: Pane, second: Pane) -> Node {
    Node::Split(Split { id, direction, ratio: 0.5, children: Box::new([Node::Pane(first), Node::Pane(second)]) })
}

impl Pane {
    /// 前に出ているタブの次に足し、前に出す。区画の番号を返す。
    fn put(&mut self, tab: Tab) -> u32 {
        let at = self.tabs.iter().position(|t| t.id == self.active).map_or(self.tabs.len(), |at| at + 1);
        self.active = tab.id;
        self.tabs.insert(at, tab);
        self.id
    }
}

impl Node {
    fn find(&mut self, matches: &dyn Fn(&Pane) -> bool) -> Option<&mut Pane> {
        match self {
            Self::Pane(pane) => matches(pane).then_some(pane),
            Self::Split(split) => split.children.iter_mut().find_map(|child| child.find(matches)),
        }
    }

    fn first(&mut self) -> &mut Pane {
        match self {
            Self::Pane(pane) => pane,
            Self::Split(split) => split.children[0].first(),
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

    fn collect<'a>(&'a self, tabs: &mut Vec<&'a Tab>) {
        match self {
            Self::Pane(pane) => tabs.extend(&pane.tabs),
            Self::Split(split) => split.children.iter().for_each(|child| child.collect(tabs)),
        }
    }

    /// `direction` に並んでいる区画の数。
    fn along(&self, direction: Direction) -> f64 {
        match self {
            Self::Split(split) if split.direction == direction => {
                split.children.iter().map(|c| c.along(direction)).sum()
            }
            _ => 1.0,
        }
    }

    fn equalize(&mut self) {
        if let Self::Split(split) = self {
            let [first, second] = split.children.each_ref().map(|child| child.along(split.direction));
            split.ratio = first / (first + second);
            split.children.iter_mut().for_each(Self::equalize);
        }
    }

    fn without(self, id: u32) -> Option<Self> {
        self.map(&mut |pane| (pane.id != id).then_some(Self::Pane(pane)))
    }

    /// 区画を 1 つずつ置き換える。None にしたものは消え、分割の相手がその場所を占める。
    fn map(self, act: &mut dyn FnMut(Pane) -> Option<Self>) -> Option<Self> {
        match self {
            Self::Pane(pane) => act(pane),
            Self::Split(Split { id, direction, ratio, children }) => {
                let [first, second] = *children;
                match (first.map(act), second.map(act)) {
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
mod tests {
    use super::*;

    /// `[1* 2 | 3*]` のように書く。* は前に出ているタブ、! は使っている区画。
    fn show(layout: &Layout) -> String {
        fn text(node: &Node, focused: Option<u32>) -> String {
            match node {
                Node::Pane(pane) => {
                    let tabs =
                        pane.tabs.iter().map(|t| format!("{}{}", t.id, if t.id == pane.active { "*" } else { "" }));
                    let mark = if focused == Some(pane.id) { "!" } else { "" };
                    format!("[{}]{mark}", tabs.collect::<Vec<_>>().join(" "))
                }
                Node::Split(split) => {
                    let between = if split.direction == Direction::Right { "|" } else { "/" };
                    let [first, second] = &*split.children;
                    format!("({} {between} {})", text(first, focused), text(second, focused))
                }
            }
        }
        layout.root.as_ref().map_or("-".into(), |root| text(root, layout.focused))
    }

    fn pane_of(layout: &mut Layout, tab: u32) -> u32 {
        layout.pane_of(tab).unwrap().id
    }

    #[test]
    fn tabs_open_next_to_the_one_in_front_and_closing_moves_to_a_neighbor() {
        let mut l = Layout::default();
        l.add(None, "t");
        assert_eq!(show(&l), "[1*]!");
        l.add(None, "t");
        l.select(1);
        l.add(None, "t");
        assert_eq!(show(&l), "[1 4* 3]!");
        l.close(4);
        assert_eq!(show(&l), "[1 3*]!");
        l.close(3);
        l.close(3);
        assert_eq!(show(&l), "[1*]!");
        l.close(1);
        assert_eq!((show(&l).as_str(), l.focused), ("-", None));
        l.add(Some(99), "t");
        assert_eq!(show(&l), "[5*]!", "番号は使い回さない");
    }

    #[test]
    fn splitting_and_closing_the_last_tab_gives_the_space_back() {
        let mut l = Layout::default();
        l.add(None, "t");
        let first = pane_of(&mut l, 1);
        l.split(first, Side::Right, "t");
        assert_eq!(show(&l), "([1*] | [3*]!)");
        l.split(first, Side::Down, "t");
        assert_eq!(show(&l), "(([1*] / [6*]!) | [3*])");
        l.split(99, Side::Down, "t");
        l.close(1);
        assert_eq!(show(&l), "([6*]! | [3*])");
        l.close(6);
        assert_eq!(show(&l), "[3*]!");
        let last = pane_of(&mut l, 3);
        l.split(last, Side::Left, "t");
        l.split(last, Side::Up, "t");
        assert_eq!(show(&l), "([9*] | ([12*]! / [3*]))");
    }

    #[test]
    fn a_tab_moves_within_its_pane_and_a_border_stays_inside() {
        let mut l = Layout::default();
        (0..3).for_each(|_| l.add(None, "t"));
        assert_eq!(show(&l), "[1 3 4*]!");
        l.move_tab(4, 0);
        assert_eq!(show(&l), "[4* 1 3]!");
        l.move_tab(4, 99);
        assert_eq!(show(&l), "[1 3 4*]!");
        let pane = pane_of(&mut l, 1);
        l.split(pane, Side::Right, "t");
        let Some(Node::Split(split)) = &l.root else { panic!() };
        let id = split.id;
        let mut ratio = |to| {
            l.resize(id, to);
            l.root.as_mut().unwrap().split_mut(id).unwrap().ratio
        };
        assert_eq!([0.3, -1.0, f64::NAN, 2.0].map(&mut ratio), [0.3, 0.0, 0.0, 1.0]);
    }

    /// 落ちたら、期待する文字列を直すのではなく、前の形も読めるようにする（利用者の手元に、この形で残っている）。
    #[test]
    fn layouts_saved_by_earlier_versions_can_still_be_read() {
        let saved = r#"{"root":{"split":{"id":5,"direction":"right","ratio":0.6,"children":[
            {"pane":{"id":2,"tabs":[{"id":1,"kind":"terminal","number":1}],"active":1}},
            {"pane":{"id":4,"tabs":[{"id":3,"kind":"terminal","number":2}],"active":3}}]}},"focused":2,"last":5}"#;
        let mut l: Layout = serde_json::from_str(saved).unwrap();
        assert_eq!(show(&l), "([1*]! | [3*])");
        l.add(None, "t");
        assert_eq!(show(&l), "([1 6*]! | [3*])");
    }

    #[test]
    fn a_tab_moves_into_another_pane_or_beside_it() {
        let mut l = Layout::default();
        l.add(None, "t");
        l.add(None, "t");
        let first = pane_of(&mut l, 1);
        l.split(first, Side::Right, "t");
        assert_eq!(show(&l), "([1 3*] | [4*]!)");
        let second = pane_of(&mut l, 4);
        // 動かないもの
        for (tab, pane, side) in [(4, second, Some(Side::Up)), (1, first, None), (1, 99, None), (99, first, None)] {
            l.move_to(tab, pane, side);
            assert_eq!(show(&l), "([1 3*] | [4*]!)");
        }
        l.move_to(1, second, None);
        assert_eq!(show(&l), "([3*] | [4 1*]!)");
        l.move_to(1, second, Some(Side::Up));
        assert_eq!(show(&l), "([3*] | ([1*]! / [4*]))");
        // 最後の 1 つが出ていった区画は、消える
        l.move_to(3, second, Some(Side::Left));
        assert_eq!(show(&l), "([1*] / ([3*]! | [4*]))");
        let third = pane_of(&mut l, 3);
        l.move_to(1, third, None);
        assert_eq!(show(&l), "([3 1*]! | [4*])");
    }

    #[test]
    fn panes_in_a_row_get_the_same_size() {
        let mut l = Layout::default();
        l.add(None, "t");
        let first = pane_of(&mut l, 1);
        l.split(first, Side::Right, "t");
        l.split(first, Side::Right, "t");
        l.split(first, Side::Down, "t");
        l.equalize();
        fn ratios(node: &Node) -> Vec<f64> {
            match node {
                Node::Pane(_) => vec![],
                Node::Split(split) => [vec![split.ratio], split.children.iter().flat_map(ratios).collect()].concat(),
            }
        }
        // ((a / b) | c) | d: 横は 3 つで 3 分の 1 ずつ、縦は 2 つで半分ずつ
        assert_eq!(ratios(l.root.as_ref().unwrap()), [2.0 / 3.0, 0.5, 0.5]);
    }

    #[test]
    fn tabs_of_the_same_kind_take_the_smallest_free_number() {
        let mut l = Layout::default();
        l.add(None, "t");
        l.add(None, "d");
        l.add(None, "t");
        l.close(1);
        l.add(None, "t");
        let numbers: Vec<_> = l.tabs().iter().map(|t| (t.kind.as_str(), t.number)).collect();
        assert_eq!(numbers, [("d", 1), ("t", 2), ("t", 1)]);
    }
}
