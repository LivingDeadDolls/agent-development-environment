//! 名前で探す。打った文字との合い方で、順を決める。

use std::{cmp::Reverse, collections::HashMap, ops::Range};

use serde::Serialize;
use unicode_normalization::{UnicodeNormalization, char::canonical_combining_class};

use crate::Symbol;

/// 返す数。
const MOST: usize = 100;
/// 最近開いたものは、同じ合い方のものの中で、前に出す。
const RECENT: i32 = 60;
/// git が無視しているものは、後ろに回す。名前がそのまま合うなら、ほかの弱い合い方よりは前。
const IGNORED: i32 = 300;

/// 探される名前。
#[derive(Debug, Clone)]
pub struct Name {
    /// ファイルなら、作業フォルダから見たパス
    pub text: String,
    /// git が無視している
    pub ignored: bool,
    /// 大文字と小文字・全角と半角・濁点の書き方をそろえたもの
    even: String,
    /// `even` の中の、最後の `/` の次
    last: usize,
}

/// 見つかったもの。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Found {
    /// 渡した名前の、何番目か
    #[serde(skip)]
    pub at: usize,
    pub text: String,
    pub ignored: bool,
    /// 合った文字の範囲（`text` の UTF-16 の番号。画面で太くする）
    pub marks: Vec<(usize, usize)>,
}

/// 名前で見つけたファイル。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FoundFiles {
    pub found: Vec<Found>,
    /// まだ集めている途中。少し待って、もう一度聞くと、増えることがある
    pub more: bool,
}

/// 名前で見つけた、関数など。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FoundSymbol {
    pub path: String,
    #[serde(flatten)]
    pub symbol: Symbol,
    /// 合った文字の範囲（`name` の UTF-16 の番号）
    pub marks: Vec<(usize, usize)>,
}

impl Name {
    pub fn new(text: String, ignored: bool) -> Self {
        let even =
            if text.is_ascii() { text.to_ascii_lowercase() } else { even(&text).map(|(even, _)| even).collect() };
        let last = even.rfind('/').map_or(0, |at| at + 1);
        Self { text, ignored, even, last }
    }

    /// 語の頭か。`fooBar` の `B` も（そろえた後には大文字が無いので、元の文字で見る）。
    fn head(&self, at: usize) -> bool {
        let camel = || {
            let own = self.text.as_bytes();
            own.len() == self.even.len() && own[at].is_ascii_uppercase() && !own[at - 1].is_ascii_uppercase()
        };
        self.even[..at].chars().next_back().is_none_or(|c| !c.is_alphanumeric()) || camel()
    }

    /// 合い方の点（大きいほど良い）と、合った場所（`even` の中）。合わなければ None。
    fn hit(&self, term: &str) -> Option<(i32, Vec<Range<usize>>)> {
        let name = &self.even[self.last..];
        let one = |points: i32, at: usize| Some((points, vec![at..at + term.len()]));
        match name.strip_prefix(term) {
            Some("") => return one(1000, self.last),
            // 拡張子の前までの全部
            Some(rest) if rest.starts_with('.') => return one(950, self.last),
            Some(_) => return one(900, self.last),
            None => {}
        }
        for (text, points, from) in [(name, 700, self.last), (&*self.even, 500, 0)] {
            let mut all = text.match_indices(term).map(|(at, _)| from + at).peekable();
            if let Some(first) = all.peek().copied() {
                return all.find(|at| self.head(*at)).map_or_else(|| one(points, first), |at| one(points + 100, at));
            }
        }
        [(300, self.last), (100, 0)].into_iter().find_map(|(points, from)| {
            let (more, ranges) = self.scattered(term, from)?;
            Some((points + more, ranges))
        })
    }

    /// 飛び飛びに合うとき。続いている所と、語の頭に合う所を、良いとみなす。`from` より前は見ない。点は 0 から 99。
    fn scattered(&self, term: &str, from: usize) -> Option<(i32, Vec<Range<usize>>)> {
        // ほとんどの名前は、ここで外れる
        let mut left = self.even[from..].chars();
        if !term.chars().all(|c| left.any(|own| own == c)) {
            return None;
        }
        let letters: Vec<(usize, char)> = self.even[from..].char_indices().map(|(at, c)| (from + at, c)).collect();
        // best[i]: 今の文字を i 番目に合わせたときの、一番良い点。back は、文字ごとの、1 つ前の文字の場所
        let mut best: Vec<Option<i32>> = vec![Some(0); letters.len()];
        let mut back: Vec<Vec<usize>> = vec![];
        for c in term.chars() {
            let first = back.is_empty();
            let (mut now, mut origin) = (vec![None; letters.len()], vec![0; letters.len()]);
            // ここまでで一番良い、1 つ前の文字の点と場所
            let mut lead: Option<(i32, usize)> = first.then_some((0, 0));
            for (i, (at, own)) in letters.iter().enumerate() {
                if *own == c {
                    let next = (i > 0 && !first).then(|| Some((best[i - 1]? + 10, i - 1))).flatten();
                    let apart = lead.map(|(points, before)| (points - if first { 0 } else { 3 }, before));
                    if let Some((points, before)) = next.max(apart) {
                        (now[i], origin[i]) = (Some(points + if self.head(*at) { 12 } else { 0 }), before);
                    }
                }
                if let Some(points) = best[i].filter(|points| !first && lead.is_none_or(|(most, _)| *points > most)) {
                    lead = Some((points, i));
                }
            }
            best = now;
            back.push(origin);
        }
        let all = best.iter().enumerate().filter_map(|(i, points)| Some(((*points)?, Reverse(i))));
        let (points, Reverse(mut i)) = all.max()?;
        let mut ranges: Vec<Range<usize>> = vec![];
        for origin in back.iter().rev() {
            let (at, c) = letters[i];
            match ranges.last_mut() {
                Some(next) if next.start == at + c.len_utf8() => next.start = at,
                _ => ranges.push(at..at + c.len_utf8()),
            }
            i = origin[i];
        }
        // 1 文字の一番良い点は、語の頭で、続いているときの 22
        let full = 22 * term.chars().count() as i32;
        Some(((points * 99 / full).clamp(0, 99), ranges))
    }
}

/// 名前を、打った文字に合うものだけにして、良い順に並べる。空白で区切った語は、全部が合うもの。
/// 何も打っていなければ、最近開いたもの（`recent`。新しい順）。それも無ければ、浅い所のもの。
pub fn find(names: &[&[Name]], recent: &[String], query: &str) -> Vec<Found> {
    let terms: Vec<String> = query.split_whitespace().map(|term| even(term).map(|(even, _)| even).collect()).collect();
    let order: HashMap<&str, usize> = recent.iter().enumerate().map(|(i, path)| (path.as_str(), i)).collect();
    let score = |name: &Name| -> Option<i32> {
        let points = terms.iter().map(|term| Some(name.hit(term)?.0)).sum::<Option<i32>>()?;
        let recent = if order.contains_key(name.text.as_str()) { RECENT } else { 0 };
        Some(points / terms.len().max(1) as i32 + recent - if name.ignored { IGNORED } else { 0 })
    };
    let all = names.iter().flat_map(|part| part.iter()).enumerate();
    let mut hits: Vec<(i32, usize, &Name)> = all.filter_map(|(at, name)| Some((score(name)?, at, name))).collect();
    if terms.is_empty() && hits.iter().any(|(_, _, name)| order.contains_key(name.text.as_str())) {
        hits.retain(|(_, _, name)| order.contains_key(name.text.as_str()));
    }
    let rank = |(points, _, name): &(i32, usize, &Name)| {
        let (length, depth) = (name.even.len() - name.last, name.even.matches('/').count());
        let recent = order.get(name.text.as_str()).copied().unwrap_or(usize::MAX);
        (Reverse(*points), recent, if terms.is_empty() { (depth, 0) } else { (length, depth) })
    };
    let by =
        |a: &(i32, usize, &Name), b: &(i32, usize, &Name)| rank(a).cmp(&rank(b)).then_with(|| a.2.text.cmp(&b.2.text));
    if hits.len() > MOST {
        hits.select_nth_unstable_by(MOST, by);
        hits.truncate(MOST);
    }
    hits.sort_by(by);
    let found = |(_, at, name): (i32, usize, &Name)| Found {
        at,
        text: name.text.clone(),
        ignored: name.ignored,
        marks: marks(name, &terms),
    };
    hits.into_iter().map(found).collect()
}

/// 合った文字の範囲。
fn marks(name: &Name, terms: &[String]) -> Vec<(usize, usize)> {
    let hits: Vec<_> = terms.iter().filter_map(|term| name.hit(term)).flat_map(|(_, ranges)| ranges).collect();
    let mut all: Vec<(usize, usize)> = vec![];
    let (mut at, mut wide) = (0, 0);
    for (even, own) in even(&name.text) {
        let size: usize = own.chars().map(char::len_utf16).sum();
        if hits.iter().any(|hit| hit.start < at + even.len() && at < hit.end) {
            match all.last_mut() {
                Some(last) if last.1 == wide => last.1 += size,
                _ => all.push((wide, wide + size)),
            }
        }
        (at, wide) = (at + even.len(), wide + size);
    }
    all
}

/// 1 文字ずつ、そろえた形と、元の形。濁点の分かれた文字（か + ゛）は、合わせて 1 文字とみなす。
fn even(text: &str) -> impl Iterator<Item = (String, &str)> {
    let mut rest = text;
    std::iter::from_fn(move || {
        let first = rest.chars().next()?.len_utf8();
        // 半角の濁点は、前の文字に付くものとされていない
        let joins = |c: &char| canonical_combining_class(*c) != 0 || matches!(c, '\u{ff9e}' | '\u{ff9f}');
        let more: usize = rest[first..].chars().take_while(joins).map(char::len_utf8).sum();
        let (own, after) = rest.split_at(first + more);
        rest = after;
        Some((own.nfkc().flat_map(char::to_lowercase).collect(), own))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 末尾が ` -` なら、git が無視しているもの。
    fn names(all: &[&str]) -> Vec<Name> {
        all.iter().map(|name| Name::new(name.trim_end_matches(" -").into(), name.ends_with(" -"))).collect()
    }
    fn found(all: &[&str], recent: &[&str], query: &str) -> Vec<String> {
        let recent: Vec<_> = recent.iter().map(|path| (*path).to_owned()).collect();
        find(&[&names(all)], &recent, query).into_iter().map(|found| found.text).collect()
    }

    #[test]
    fn the_closer_the_name_the_earlier_it_comes() {
        let expected = [
            "src/panel.ts",
            "src/panels.ts",
            // 大文字の始まりと、空白の後は、どちらも語の頭。短いほうが先
            "src/SidePanel.svelte",
            "docs/my panel notes.md",
            "xpanel.ts",
            "src/panel/view.ts",
            "src/p/a/n/e/l.ts",
        ];
        let mut all = [&expected[..], &["src/pan.rs"]].concat();
        all.reverse();
        assert_eq!(found(&all, &[], "Panel"), expected);
        assert_eq!(found(&all, &[], "panel src")[0], "src/panel.ts", "語の順は問わない");
        assert_eq!(found(&all, &[], "panel none"), [""; 0], "語は、全部が合うもの");
    }

    #[test]
    fn letters_may_be_skipped_and_the_heads_of_words_count_more() {
        let pane = "src/features/file/FilePane.svelte";
        let all = ["src/file_panel_view.rs", pane, "src/flip.rs", "f/p/readme.md"];
        assert_eq!(found(&all, &[], "fp")[..3], [pane, "src/file_panel_view.rs", "src/flip.rs"]);
        assert_eq!(found(&all, &[], "feafilepane"), [pane]);
        assert_eq!(found(&all, &[], "pf"), [""; 0], "順が逆なら、合わない");
        let one = &find(&[&names(&all)], &[], "fipa")[0];
        assert_eq!((&*one.text, &one.marks[..]), (pane, &[(18, 20), (22, 24)][..]));
    }

    #[test]
    fn recent_ones_come_first_and_ignored_ones_last() {
        let all = ["a/index.ts", "b/index.ts", "dist/index.ts -", "src/reindex.ts", ".env -", ".env.example", "x"];
        let index = ["b/index.ts", "a/index.ts", "src/reindex.ts", "dist/index.ts"];
        assert_eq!(found(&all, &["b/index.ts"], "index"), index);
        assert_eq!(found(&all, &["b/index.ts", "gone.ts", "a/index.ts"], ""), ["b/index.ts", "a/index.ts"]);
        for recent in [&[][..], &["gone.ts"]] {
            assert_eq!(found(&all, recent, "")[..3], [".env.example", "x", "a/index.ts"], "まだ何も開いていない");
        }
        assert_eq!(found(&all, &[], ".env"), [".env.example", ".env"]);
    }

    #[test]
    fn widths_cases_and_split_marks_do_not_matter() {
        let split = "docs/ガイド.md".nfd().collect::<String>();
        let all = ["docs/ＡＢＣ.md", &split, "メモ/ﾊﾟﾈﾙ.txt"];
        assert_eq!(found(&all, &[], "abc"), ["docs/ＡＢＣ.md"]);
        assert_eq!(found(&all, &[], "パネル"), ["メモ/ﾊﾟﾈﾙ.txt"]);
        // 太くする所は、元の書き方での番号
        let one = &find(&[&names(&all)], &[], "ガイ")[0];
        assert_eq!((&one.text, &one.marks[..]), (&split, &[(5, 8)][..]));
        assert_eq!(find(&[&names(&["😀/ab.md"])], &[], "ab")[0].marks, [(3, 5)]);
    }

    #[test]
    fn only_so_many_are_returned() {
        let all: Vec<_> = (0..500).map(|i| Name::new(format!("src/{i}.ts"), false)).collect();
        assert_eq!(find(&[&all[..200], &all[200..]], &[], "ts").len(), MOST);
        assert_eq!(find(&[&all[..200], &all[200..]], &[], "499")[0].at, 499);
    }
}
