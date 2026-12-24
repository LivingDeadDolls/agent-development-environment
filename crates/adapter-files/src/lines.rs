//! 大きい文字のファイルを、見える分だけ読む。

use std::{
    fs::File,
    io::{self, BufRead, BufReader, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    time::SystemTime,
};

use files::Coding;
use serde::Serialize;

/// 行の始まりを、これだけおきに覚える
const EVERY: usize = 128;
/// 1 行のうち、返す長さ（バイト）
const WIDE: usize = 4096;
/// 一度に読む大きさ
const CHUNK: usize = 1 << 20;

/// 行の始まりの場所を覚えたもの。書き換えられたら、作り直す（`fresh`）。
#[derive(Debug)]
pub struct Lines {
    pub file: PathBuf,
    stamp: Stamp,
    /// `EVERY` 行ごとの、始まりの場所
    starts: Vec<u64>,
    coding: Coding,
    count: usize,
}

type Stamp = (u64, Option<SystemTime>);

fn stamp(file: &Path) -> io::Result<Stamp> {
    let info = file.metadata()?;
    Ok((info.len(), info.modified().ok()))
}

/// 続いた行。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Portion {
    pub lines: Vec<String>,
    /// ファイル全部の行の数
    pub count: usize,
}

impl Lines {
    /// 全体を 1 度だけ読んで、行を数える。文字のファイルでなければ失敗（InvalidData）。
    pub fn open(file: &Path) -> io::Result<Self> {
        let stamp = stamp(file)?;
        let mut from = File::open(file)?;
        let (mut starts, mut count, mut at) = (vec![0], 1, 0u64);
        let mut coding = Coding::of(b"");
        let mut chunk = vec![0; CHUNK];
        loop {
            let size = from.read(&mut chunk)?;
            if size == 0 {
                break;
            }
            if at == 0 {
                coding = Coding::of(&chunk[..size]);
                if coding.is_none() {
                    break;
                }
            }
            for (i, _) in chunk[..size].iter().enumerate().filter(|(_, byte)| **byte == b'\n') {
                let next = at + i as u64 + 1;
                // 最後の改行の後は、行とみなさない
                if next < stamp.0 {
                    if count % EVERY == 0 {
                        starts.push(next);
                    }
                    count += 1;
                }
            }
            at += size as u64;
        }
        let coding = coding.ok_or(io::ErrorKind::InvalidData)?;
        Ok(Self { file: file.into(), stamp, starts, coding, count })
    }

    /// `file` の、今の中身のものか。
    pub fn fresh(&self, file: &Path) -> bool {
        self.file == file && stamp(file).is_ok_and(|now| now == self.stamp)
    }

    /// `from`（0 から）からの行。
    pub fn read(&self, from: usize, count: usize) -> io::Result<Portion> {
        let mut lines = vec![];
        if from < self.count {
            let mut file = BufReader::new(File::open(&self.file)?);
            file.seek(SeekFrom::Start(self.starts[from / EVERY]))?;
            for _ in 0..from % EVERY {
                line(&mut file, 0, self.coding)?;
            }
            for _ in from..self.count.min(from + count) {
                lines.push(line(&mut file, WIDE, self.coding)?);
            }
        }
        Ok(Portion { lines, count: self.count })
    }
}

/// 次の行。`most` バイトより後ろは、読み捨てる（1 行だけの大きいファイルで、メモリを使い切らないように）。
fn line(file: &mut impl BufRead, most: usize, coding: Coding) -> io::Result<String> {
    let mut kept = vec![];
    loop {
        let buffer = file.fill_buf()?;
        let end = buffer.iter().position(|byte| *byte == b'\n');
        let own = &buffer[..end.unwrap_or(buffer.len())];
        kept.extend_from_slice(&own[..own.len().min(most.saturating_sub(kept.len()))]);
        let read = own.len() + usize::from(end.is_some());
        file.consume(read);
        if end.is_some() || read == 0 {
            break;
        }
    }
    if kept.last() == Some(&b'\r') {
        kept.pop();
    }
    // 途中で切ると、文字の途中になることがある
    Ok(coding.decode(&kept).trim_end_matches('\u{fffd}').to_owned())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn any_part_of_a_long_file_can_be_read() {
        let folder = tempfile::tempdir().unwrap();
        let at = folder.path().join("a.log");
        let text = |count: usize| (0..count).map(|i| format!("{i} 行目\r\n")).collect::<String>();
        fs::write(&at, text(1000)).unwrap();
        let lines = Lines::open(&at).unwrap();
        assert_eq!(lines.count, 1000);
        for from in [0, 127, 128, 129, 998] {
            assert_eq!(lines.read(from, 2).unwrap().lines, [from, from + 1].map(|i| format!("{i} 行目")));
        }
        assert_eq!((lines.read(999, 9).unwrap().lines.len(), lines.read(1000, 9).unwrap().lines.len()), (1, 0));
        assert!(lines.fresh(&at));
        fs::write(&at, text(3)).unwrap();
        assert!(!lines.fresh(&at));
    }

    #[test]
    fn a_very_long_line_is_cut_and_what_is_not_text_is_refused() {
        let folder = tempfile::tempdir().unwrap();
        let at = |name: &str| folder.path().join(name);
        fs::write(at("one"), format!("{}\nend", "あ".repeat(CHUNK))).unwrap();
        let lines = Lines::open(&at("one")).unwrap();
        let read = lines.read(0, 5).unwrap();
        assert_eq!((read.count, read.lines[0].len() <= WIDE, read.lines[1].as_str()), (2, true, "end"));
        assert!(read.lines[0].chars().all(|c| c == 'あ'));
        fs::write(at("empty"), "").unwrap();
        assert_eq!(Lines::open(&at("empty")).unwrap().read(0, 5).unwrap().lines, [""]);
        // Shift_JIS のファイルも、読む単位の途中で文字が切れていても、読める
        let (text, ..) = encoding_rs::SHIFT_JIS.encode("日本語の記録\n");
        fs::write(at("sjis"), text.repeat(CHUNK / text.len() + 9)).unwrap();
        let lines = Lines::open(&at("sjis")).unwrap();
        assert_eq!(lines.read(CHUNK / text.len(), 2).unwrap().lines, ["日本語の記録", "日本語の記録"]);
        fs::write(at("utf8"), format!("a{}", "あ".repeat(CHUNK))).unwrap();
        assert!(Lines::open(&at("utf8")).unwrap().read(0, 1).unwrap().lines[0].starts_with("aああ"));
        fs::write(at("binary"), [1, 0, 2]).unwrap();
        assert_eq!(Lines::open(&at("binary")).unwrap_err().kind(), io::ErrorKind::InvalidData);
    }
}
