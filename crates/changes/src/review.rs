//! レビューの記録: 行に付けたメモ、確認した差分、起点のブランチ、打ちかけのコミットメッセージ。

use std::{
    cmp::Reverse,
    collections::{BTreeMap, btree_map::Entry},
    sync::{Mutex, PoisonError},
};

use kernel::{StoreError, TaskId};
use serde::{Deserialize, Serialize};

use crate::ChangeError;

/// メモを付けた行と一緒に覚える、前と後の行の数。同じ中身の行（`}` など）を、これで見分ける
const NEAR: usize = 3;
/// 確認した差分の印を覚えておく数。古いものから捨てる（ファイルがまた変わって要らなくなったものが、混ざっている）
const VIEWED: usize = 2000;

/// 1 つのタスクの記録。この形のまま保存する。形を変えるときは、前の形も読めるようにする。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Review {
    /// 起点のブランチ。無ければ、プロジェクトの設定か、リモートの既定のブランチ
    pub base: Option<String>,
    /// 前に見たときの、今いるブランチ。同じフォルダで作業する、ほかのタスクが切り替えると、変わる
    pub branch: Option<String>,
    /// 打ちかけのコミットメッセージ
    pub draft: String,
    /// 確認した差分の印（`Patch::version`）。新しいものが後ろ。中身が変わると印も変わるので、確認していないものに戻る
    pub viewed: Vec<String>,
    pub notes: Vec<Note>,
    /// 最後に付けた番号
    last: u32,
}

/// 行に付けたメモ。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Note {
    pub id: u32,
    pub path: String,
    /// 前の側（消した行）に付けた
    pub old: bool,
    /// 付けた行（1 から。両端を含む）
    pub from: u32,
    pub to: u32,
    /// 付けた行の中身。ファイルが変わっても、これで今の場所を探す
    pub quote: String,
    /// そのすぐ前とすぐ後の行（`NEAR` まで）
    #[serde(default)]
    pub before: Vec<String>,
    #[serde(default)]
    pub after: Vec<String>,
    pub text: String,
    /// エージェントに渡した時刻（1970 年からの秒）。まだなら None
    pub sent: Option<u64>,
}

/// これから付けるメモ。項目の意味は `Note` と同じ。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct NewNote {
    pub path: String,
    #[serde(default)]
    pub old: bool,
    pub from: u32,
    pub to: u32,
    pub quote: String,
    #[serde(default)]
    pub before: Vec<String>,
    #[serde(default)]
    pub after: Vec<String>,
    pub text: String,
}

/// 記録にすること。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "do", rename_all = "kebab-case")]
pub enum ReviewAct {
    /// 起点のブランチを選ぶ。None なら、選んでいないことにする
    Base {
        name: Option<String>,
    },
    /// 今いるブランチを覚える
    Branch {
        name: String,
    },
    Draft {
        text: String,
    },
    /// 差分（`Patch::version`）を、確認したことにする、しない
    View {
        version: String,
        on: bool,
    },
    Note(NewNote),
    /// 直したものは、まだ渡していないものに戻る
    Edit {
        note: u32,
        text: String,
    },
    /// None なら全部
    Remove {
        notes: Option<Vec<u32>>,
    },
}

impl Review {
    /// メモの番号 → 今の行。読めなければ除き、大きすぎるなどで中身が無ければ元の行を使う。
    pub fn note_places(
        &self,
        mut read: impl FnMut(bool, &str) -> Result<Option<String>, ChangeError>,
    ) -> BTreeMap<u32, (u32, u32)> {
        let mut files = BTreeMap::new();
        let mut places = vec![None; self.notes.len()];
        // ファイルに 1 件しかなければ、追加のメモを入れる領域は確保しない。
        for (note, place) in self.notes.iter().zip(&mut places) {
            match files.entry((note.old, note.path.as_str())) {
                Entry::Vacant(entry) => {
                    entry.insert(((note, place), Vec::new()));
                }
                Entry::Occupied(mut entry) => entry.get_mut().1.push((note, place)),
            }
        }
        // 最初にメモが出てきた順に読み、同じ側の同じファイルは一度だけ行に分ける。
        for note in &self.notes {
            let Some((first, rest)) = files.remove(&(note.old, note.path.as_str())) else { continue };
            let notes = std::iter::once(first).chain(rest);
            match read(note.old, &note.path) {
                Ok(Some(text)) => Note::place_in(&text, notes),
                Ok(None) => {
                    for (note, place) in notes {
                        *place = Some((note.from, note.to));
                    }
                }
                Err(_) => continue,
            }
        }
        self.notes.iter().zip(places).filter_map(|(note, place)| Some((note.id, place?))).collect()
    }

    /// 付けたメモの番号を返す。
    pub fn apply(&mut self, act: ReviewAct) -> Option<u32> {
        match act {
            ReviewAct::Base { name } => self.base = name.filter(|name| !name.is_empty()),
            ReviewAct::Branch { name } => self.branch = Some(name),
            ReviewAct::Draft { text } => self.draft = text,
            ReviewAct::View { version, on } => {
                self.viewed.retain(|one| *one != version);
                if on {
                    self.viewed.push(version);
                    self.viewed.drain(..self.viewed.len().saturating_sub(VIEWED));
                }
            }
            ReviewAct::Note(NewNote { path, old, from, to, quote, before, after, text }) => {
                self.last += 1;
                self.notes.push(Note { id: self.last, path, old, from, to, quote, before, after, text, sent: None });
                return Some(self.last);
            }
            ReviewAct::Edit { note, text } => {
                if let Some(note) = self.notes.iter_mut().find(|one| one.id == note).filter(|one| one.text != text) {
                    note.text = text;
                    note.sent = None;
                }
            }
            ReviewAct::Remove { notes } => {
                self.notes.retain(|one| notes.as_ref().is_some_and(|gone| !gone.contains(&one.id)));
            }
        }
        None
    }
}

impl NewNote {
    /// 中身が `whole` のファイルの行に付けるもの。範囲が、ファイルに入っていなければ None。
    pub fn on(whole: &str, path: String, from: u32, to: u32, text: String) -> Option<Self> {
        let start = (from as usize).checked_sub(1)?;
        let more = to.checked_sub(from)? as usize;
        let mut lines = whole.lines();
        if start > NEAR {
            lines.nth(start - NEAR - 1)?;
        }
        let near = start.min(NEAR);
        let before = lines.clone().take(near);
        let first = lines.nth(near)?;
        let quote = if more == 0 {
            first.to_owned()
        } else {
            // 両端の行が見つかってから、間の改行を LF にそろえて写す。
            let last = lines.nth(more - 1)?;
            let range = whole.substr_range(first)?.start..whole.substr_range(last)?.end;
            whole[range].replace("\r\n", "\n")
        };
        let before = before.map(str::to_owned).collect();
        let after = lines.take(NEAR).map(str::to_owned).collect();
        Some(Self { path, old: false, from, to, quote, before, after, text })
    }
}

impl Note {
    /// 今の中身 `text` での行。付けたときの行が動いていても、中身で追う。いくつもあれば、前後の行が一番よく合うもので、
    /// それも同じなら、付けた所に一番近いもの。書き換えられて、見つからなければ None。
    pub fn place(&self, text: &str) -> Option<(u32, u32)> {
        let mut place = None;
        Self::place_in(text, [(self, &mut place)]);
        place
    }

    fn place_in<'a>(text: &str, notes: impl IntoIterator<Item = (&'a Note, &'a mut Option<(u32, u32)>)>) {
        struct Search<'a> {
            note: &'a Note,
            quote: Vec<&'a str>,
            place: &'a mut Option<(u32, u32)>,
            best: Option<(usize, Reverse<u32>, u32)>,
        }

        let lines: Vec<_> = text.lines().map(str::trim_end).collect();
        let pending = notes.into_iter().filter_map(|(note, place)| {
            // 空の 1 行も、1 行として探す
            let quote: Vec<_> = note.quote.split('\n').map(str::trim_end).collect();
            // 元の位置で前後もすべて合えば、これよりよい候補はない。
            if let Some(i) = (note.from as usize).checked_sub(1)
                && lines.get(i..i + quote.len()) == Some(quote.as_slice())
                && note.near(&lines, i, quote.len()) == note.before.len() + note.after.len()
            {
                *place = Some((note.from, note.from + quote.len() as u32 - 1));
                None
            } else {
                Some(Search { note, quote, place, best: None })
            }
        });

        // 前後の一致数、元の位置からの近さ、それでも同じなら後の行を優先する。
        let score = |search: &Search, i: usize| {
            let line = i as u32 + 1;
            (search.note.near(&lines, i, search.quote.len()), Reverse(line.abs_diff(search.note.from)), line)
        };
        let direct = |search: Search| {
            let found = lines.windows(search.quote.len()).enumerate().filter(|(_, part)| *part == search.quote);
            let best = found.map(|(i, _)| score(&search, i)).max();
            *search.place = best.map(|(_, _, start)| (start, start + search.quote.len() as u32 - 1));
        };
        // 少数なら直接探す。件数の上限だけで決まれば、探す分を集める領域も要らない。
        const GROUP: usize = 16;
        if pending.size_hint().1.is_some_and(|n| n < GROUP) {
            return pending.for_each(direct);
        }
        let mut pending: Vec<_> = pending.collect();
        if pending.len() < GROUP {
            return pending.into_iter().for_each(direct);
        }
        // 多いときは引用の先頭行でメモをまとめ、ファイルを一度だけなぞる。
        let mut by_first = std::collections::HashMap::new();
        for search in &mut pending {
            by_first.entry(search.quote[0]).or_insert_with(Vec::new).push(search);
        }
        for (i, line) in lines.iter().enumerate() {
            let Some(group) = by_first.get_mut(line) else { continue };
            for search in group {
                if lines.get(i..i + search.quote.len()) == Some(search.quote.as_slice()) {
                    search.best = search.best.max(Some(score(search, i)));
                }
            }
        }
        for search in pending {
            *search.place = search.best.map(|(_, _, start)| (start, start + search.quote.len() as u32 - 1));
        }
    }

    fn near(&self, lines: &[&str], start: usize, len: usize) -> usize {
        let same = |line: Option<&&str>, near: &String| line.is_some_and(|line| *line == near.trim_end());
        let before = self
            .before
            .iter()
            .rev()
            .zip(1..)
            .filter(|(near, n)| same(start.checked_sub(*n).and_then(|at| lines.get(at)), near));
        let after = self.after.iter().enumerate();
        before.count() + after.filter(|(n, near)| same(lines.get(start + len + n), near)).count()
    }
}

/// 記録の保存先。
pub trait ReviewRepository: Send + Sync {
    /// まだ保存していなければ None。
    fn load(&self, task: TaskId) -> Result<Option<Review>, StoreError>;
    /// もう無いタスクなら、何もしない。
    fn save(&self, task: TaskId, review: &Review) -> Result<(), StoreError>;
}

pub struct Reviews {
    repository: Box<dyn ReviewRepository>,
    /// 読んでから保存するまでの間に、ほかの変更が割り込まないようにする
    turn: Mutex<()>,
}

impl Reviews {
    pub fn new(repository: Box<dyn ReviewRepository>) -> Self {
        Self { repository, turn: Mutex::default() }
    }

    pub fn get(&self, task: TaskId) -> Result<Review, StoreError> {
        Ok(self.repository.load(task)?.unwrap_or_default())
    }

    /// 変えて保存し、`act` の返したものを返す。
    pub fn change<T>(&self, task: TaskId, act: impl FnOnce(&mut Review) -> T) -> Result<T, StoreError> {
        let _turn = self.turn.lock().unwrap_or_else(PoisonError::into_inner);
        let before = self.get(task)?;
        let mut review = before.clone();
        let done = act(&mut review);
        if review != before {
            self.repository.save(task, &review)?;
        }
        Ok(done)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    fn note(from: u32, to: u32, quote: &str) -> Note {
        let (path, quote, text) = ("a".into(), quote.into(), "x".into());
        Note { id: 1, path, old: false, from, to, quote, before: vec![], after: vec![], text, sent: None }
    }

    /// `text` の行に付けたメモ。
    fn on(text: &str, from: u32, to: u32) -> Option<Note> {
        let mut review = Review::default();
        review.apply(ReviewAct::Note(NewNote::on(text, "a".into(), from, to, "x".into())?));
        review.notes.pop()
    }

    #[test]
    fn a_note_keeps_the_selected_lines_and_only_three_on_either_side() {
        let text = "0\na\r\n\r\nc \n🦀\r\n\nβ\nd\ne\nf\n9";
        let mut expected = note(5, 7, "🦀\n\nβ");
        expected.before = vec!["a".into(), "".into(), "c ".into()];
        expected.after = vec!["d".into(), "e".into(), "f".into()];
        assert_eq!(on(text, 5, 7), Some(expected));
        assert_eq!(on(text, 1, 2).unwrap().after, ["", "c ", "🦀"]);
        assert_eq!(on(text, 10, 11).unwrap().before, ["β", "d", "e"]);
        assert_eq!(on("\r\n\n", 1, 2), Some(note(1, 2, "\n")));
        assert_eq!(on("a\r\r\nb\r", 1, 2), Some(note(1, 2, "a\r\nb\r")));
    }

    #[test]
    fn a_note_requires_the_entire_range_to_exist() {
        assert_eq!(on("", 1, 1), None);
        for (from, to) in [(1, 3), (3, 3), (1, u32::MAX), (u32::MAX, u32::MAX), (u32::MAX, 1)] {
            assert_eq!(on("one\ntwo\n", from, to), None);
        }
    }

    #[test]
    fn a_note_follows_its_lines_when_the_file_changes() {
        let text = "fn a() {\n    x\n}\n\nfn b() {\n    x\n}\n";
        let quoted = |text: &str, from, to| on(text, from, to).map(|note| note.quote);
        assert_eq!(quoted(text, 5, 6).as_deref(), Some("fn b() {\n    x"));
        let own = note(5, 6, "fn b() {\n    x");
        assert_eq!(own.place(text), Some((5, 6)));
        assert_eq!(own.place(&format!("// 1\n// 2\n{text}")), Some((7, 8)), "上に行が足された");
        assert_eq!(own.place("fn b() {  \r\n    x\r\n"), Some((1, 2)), "行の終わりの空白だけの違い");
        assert_eq!(own.place("fn b() {\n    y\n"), None, "書き換えられた");
        // 同じ行がいくつもあれば、近いほう
        assert_eq!([note(2, 2, "    x"), note(6, 6, "    x")].map(|n| n.place(text)), [Some((2, 2)), Some((6, 6))]);
        assert_eq!([quoted(text, 0, 1), quoted(text, 7, 99), quoted(text, 3, 2)], [None, None, None]);
        assert_eq!(quoted("\n", 1, 1).as_deref(), Some(""), "空の行にも付けられる");
        assert_eq!(note(1, 1, "").place("a\n\nb\n"), Some((2, 2)));
        assert_eq!(note(1, 2, "\n").place("a\n\n\nb\n"), Some((2, 3)));
        assert_eq!(note(1, 1, "x").place(""), None);
    }

    #[test]
    fn a_note_on_a_common_line_is_told_apart_by_the_lines_around_it() {
        let part = |name: &str| format!("fn {name}() {{\n    {name}();\n}}\n\n");
        let text = ["a", "b", "c"].map(part).concat();
        let own = on(&text, 7, 7).unwrap();
        assert_eq!((own.quote.as_str(), own.before.len(), own.after.len()), ("}", 3, 3));
        assert_eq!(own.place(&format!("1\n2\n3\n{text}")), Some((10, 10)), "近いのは、上の関数の }}");
        assert_eq!(own.place(&["b", "c"].map(part).concat()), Some((3, 3)), "上の関数が消えた");
        assert_eq!(on(&text, 1, 1).unwrap().before.len(), 0);
        assert_eq!(on(&text, 11, 12).unwrap().after.len(), 0);
        // 前の版で付けたもの
        assert_eq!(note(7, 7, "}").place(&text), Some((7, 7)));
    }

    #[test]
    fn the_original_line_must_still_compete_on_context_and_a_tie_goes_to_the_later_line() {
        let own = on("a\nx\nb", 2, 2).unwrap();
        assert_eq!(own.place("c\nx\nd\na\nx\nb"), Some((5, 5)));
        assert_eq!(own.place("x\nd\nx"), Some((3, 3)));
        assert_eq!(note(1, 1, "x\n").place("x\n\n"), Some((1, 2)));
    }

    #[test]
    fn notes_share_one_read_per_file_and_side_in_order_of_first_use() {
        let at = |id, path: &str, old, quote| Note { id, path: path.into(), old, ..note(2, 3, quote) };
        let notes = vec![
            at(1, "z", false, "café\r\n"),
            at(2, "a", true, "x"),
            at(3, "z", true, "old"),
            at(4, "z", false, ""),
            at(5, "a", false, "x"),
            at(6, "a", true, "y"),
            at(7, "z", false, "gone"),
        ];
        let review = Review { notes, ..Review::default() };
        let mut reads = vec![];
        let places = review.note_places(|old, path| {
            reads.push((old, path.to_owned()));
            match (old, path) {
                (false, "z") => Ok(Some("α\r\nβ\r\ncafé\u{3000}\r\n\t\r\n".into())),
                (true, "z") => Ok(Some("old".into())),
                (true, "a") => Err(ChangeError::Moved),
                (false, "a") => Ok(None),
                _ => unreachable!(),
            }
        });
        assert_eq!(reads, [(false, "z".into()), (true, "a".into()), (true, "z".into()), (false, "a".into())]);
        assert_eq!(places, BTreeMap::from([(1, (3, 4)), (3, (1, 1)), (4, (4, 4)), (5, (2, 3))]));
    }

    fn new(text: &str) -> ReviewAct {
        ReviewAct::Note(NewNote::on("q", "a".into(), 1, 1, text.into()).unwrap())
    }

    #[test]
    fn a_corrected_note_is_given_again_and_a_changed_difference_is_not_viewed() {
        let mut review = Review::default();
        assert_eq!([review.apply(new("x")), review.apply(new("y"))], [Some(1), Some(2)]);
        review.notes.iter_mut().for_each(|note| note.sent = Some(1));
        review.apply(ReviewAct::Edit { note: 1, text: "x".into() });
        review.apply(ReviewAct::Edit { note: 2, text: "z".into() });
        assert_eq!(review.notes.iter().map(|note| note.sent).collect::<Vec<_>>(), [Some(1), None]);
        review.apply(ReviewAct::Remove { notes: Some(vec![1]) });
        assert_eq!(review.notes.iter().map(|note| note.id).collect::<Vec<_>>(), [2]);
        review.apply(ReviewAct::Remove { notes: None });
        assert_eq!((review.notes.len(), review.apply(new("x"))), (0, Some(3)), "番号は使い回さない");

        let view = |version: &str, on| ReviewAct::View { version: version.into(), on };
        for (version, on) in [("1", true), ("2", true), ("1", true), ("2", false), ("3", false)] {
            review.apply(view(version, on));
        }
        assert_eq!(review.viewed, ["1"]);
        for n in 0..VIEWED {
            review.apply(view(&format!("n{n}"), true));
        }
        assert_eq!((review.viewed.len(), review.viewed[0].as_str()), (VIEWED, "n0"));
    }

    #[derive(Clone, Default)]
    struct Memory(Arc<Mutex<(BTreeMap<TaskId, Review>, usize)>>);

    impl ReviewRepository for Memory {
        fn load(&self, task: TaskId) -> Result<Option<Review>, StoreError> {
            Ok(self.0.lock().unwrap().0.get(&task).cloned())
        }
        fn save(&self, task: TaskId, review: &Review) -> Result<(), StoreError> {
            let mut saved = self.0.lock().unwrap();
            saved.0.insert(task, review.clone());
            saved.1 += 1;
            Ok(())
        }
    }

    #[test]
    fn nothing_is_written_when_nothing_changes() {
        let memory = Memory::default();
        let reviews = Reviews::new(Box::new(memory.clone()));
        assert_eq!(reviews.change(TaskId(1), |review| review.apply(new("x"))), Ok(Some(1)));
        reviews.change(TaskId(1), |_| {}).unwrap();
        assert_eq!(memory.0.lock().unwrap().1, 1);
        assert_eq!(
            (reviews.get(TaskId(1)).unwrap().notes.len(), reviews.get(TaskId(2)).unwrap()),
            (1, Review::default())
        );
    }
}
