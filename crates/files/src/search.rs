//! ファイルの中身を探すときの、頼み方と結果の形。

use std::ops::Range;

use serde::{Deserialize, Serialize};

/// 1 行のうち、見せる長さ（文字の数）。1 行に詰めたファイルでも、画面が重くならないように
const WIDE: usize = 240;
/// 長い行を切るとき、合った所の前に残す長さ
const BEFORE: usize = 40;

/// 探すもの。
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Query {
    pub text: String,
    /// 大文字と小文字を区別する
    pub exact: bool,
    /// 単語として合うものだけ
    pub word: bool,
    /// `text` は正規表現
    pub regex: bool,
    /// 探すファイルと、除くファイル。`,` で区切った名前か、`*.ts`・`src/**` の形。空なら、決めない
    pub include: String,
    pub exclude: String,
    /// 探すフォルダ（作業フォルダから見たパス）。空なら、全部
    pub folder: String,
    /// git が無視しているものも探す
    pub ignored: bool,
}

/// 合った行。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Hit {
    /// 1 から
    pub line: u32,
    /// 1 つ目の合った所の桁（1 から。UTF-16 の番号）
    pub column: u32,
    /// 見せる文字。長い行は、合った所の周りだけ
    pub text: String,
    /// `text` の中の、合った所（UTF-16 の番号）
    pub marks: Vec<(usize, usize)>,
}

/// ファイル 1 つの分。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Hits {
    pub path: String,
    pub hits: Vec<Hit>,
}

/// 探し終えたときの知らせ。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Searched {
    /// 名前が合ったファイル
    pub names: Vec<String>,
    /// 多すぎて、途中でやめた
    pub more: bool,
}

/// 見せる分だけにする。`line` は 1 行の全部、`found` は合った所（バイトの番号）。
pub fn cut(number: u32, line: &str, found: &[Range<usize>]) -> Hit {
    let line = line.trim_end_matches(['\n', '\r']);
    let first = found.first().map_or(0, |hit| hit.start.min(line.len()));
    let wide = |text: &str| text.encode_utf16().count();
    // 字下げは見せない。長い行なら、合った所の少し前から
    let indent = line.len() - line.trim_start().len();
    let near = line[..first].char_indices().rev().nth(BEFORE).map_or(0, |(at, _)| at);
    let long = line.char_indices().nth(WIDE).is_some();
    let start = if long && near > indent { near } else { indent.min(first) };
    let end = line[start..].char_indices().nth(WIDE).map_or(line.len(), |(at, _)| start + at);
    let shown = |hit: &Range<usize>| {
        let (from, to) = (hit.start.clamp(start, end), hit.end.clamp(start, end));
        (from < to).then(|| (wide(&line[start..from]), wide(&line[start..to])))
    };
    Hit {
        line: number,
        column: wide(&line[..first]) as u32 + 1,
        text: line[start..end].into(),
        marks: found.iter().filter_map(shown).collect(),
    }
}

/// `,` で区切ったものを、作業フォルダから見たパスに当てる形にする。`src` だけなら、どこにあってもよい、その名前のファイルとフォルダの中の全部。
/// `./` で始めると、一番上のものだけ。
pub fn globs(text: &str) -> Vec<String> {
    let one = |part: &str| {
        let part = part.trim_end_matches('/');
        let from = part.strip_prefix("./").or_else(|| part.strip_prefix('/'));
        let part = from.map_or_else(|| format!("**/{part}"), str::to_owned);
        [part.clone(), format!("{part}/**")]
    };
    text.split(',').map(str::trim).filter(|part| !part.is_empty()).flat_map(one).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_cut_around_what_was_found() {
        let hit = cut(3, "    let 名前 = 名前();\r\n", &[8..14, 17..23]);
        let expected = Hit { line: 3, column: 9, text: "let 名前 = 名前();".into(), marks: vec![(4, 6), (9, 11)] };
        assert_eq!(hit, expected);
        // 空白そのものを探したときは、字下げも見せる
        assert_eq!(cut(1, "  a", &[0..2]).marks, [(0, 2)]);
        assert_eq!(cut(1, "", &[0..0]), Hit { line: 1, column: 1, text: String::new(), marks: vec![] });

        let long = format!("{}x{}", "あ".repeat(5000), "い".repeat(5000));
        let hit = cut(1, &long, &[15000..15001, 29000..29001]);
        assert_eq!((hit.text.chars().count(), hit.column, &hit.marks[..]), (WIDE, 5001, &[(41, 42)][..]));
    }

    #[test]
    fn a_plain_name_means_files_and_folders_of_that_name_anywhere() {
        assert_eq!(globs(" *.ts, src/ ,,./docs/*.md"), [
            "**/*.ts",
            "**/*.ts/**",
            "**/src",
            "**/src/**",
            "docs/*.md",
            "docs/*.md/**"
        ]);
        assert_eq!(globs(" , "), [""; 0]);
    }
}
