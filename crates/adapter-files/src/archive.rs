//! ZIP と EPUB の中を見る。取り出してディスクに書くことは、しない。

use std::{
    fs::File,
    io::{BufReader, Read},
    path::Path,
    sync::LazyLock,
};

use files::plain;
use regex::Regex;
use serde::Serialize;
use zip::{ZipArchive, read::ZipFile, result::ZipError};

/// 一覧に出す数
const MOST: usize = 10_000;
/// 1 つの中身として読む大きさ（展開した後）。小さく詰めた大きいもので、メモリを使い切らないように
const LARGE: u64 = 32 << 20;

/// 中の 1 つ。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ArchiveEntry {
    pub name: String,
    pub folder: bool,
    /// 展開した後のバイト数
    pub size: u64,
    /// パスワードが要る
    pub locked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArchiveError {
    /// 開発者向けの説明
    Broken(String),
    /// パスワードが要るか、違う
    Password,
    Missing,
    Large,
}

impl From<ZipError> for ArchiveError {
    fn from(e: ZipError) -> Self {
        match e {
            ZipError::UnsupportedArchive(ZipError::PASSWORD_REQUIRED) | ZipError::InvalidPassword => Self::Password,
            ZipError::FileNotFound => Self::Missing,
            e => Self::Broken(e.to_string()),
        }
    }
}

type Archive = ZipArchive<BufReader<File>>;

fn open(file: &Path) -> Result<Archive, ArchiveError> {
    let broken = |e: std::io::Error| ArchiveError::Broken(e.to_string());
    Ok(ZipArchive::new(BufReader::new(File::open(file).map_err(broken)?))?)
}

/// 中のものの名前（書いてある順）。UTF-8 でないもの（日本語の Windows で作ったものなど）は、全部をまとめて、文字コードを推測する。
fn names(archive: &mut Archive) -> Result<Vec<String>, ArchiveError> {
    let mut raw = vec![];
    for i in 0..archive.len().min(MOST) {
        // 中身は読まないので、パスワードは要らない
        raw.push(archive.by_index_raw(i)?.name_raw().to_vec());
    }
    let odd: Vec<_> = raw.iter().filter(|name| std::str::from_utf8(name).is_err()).cloned().collect();
    let guessed = plain(&odd.join(&b'\n')).map(|text| text.split('\n').map(str::to_owned).collect::<Vec<_>>());
    let mut guessed = guessed.filter(|all| all.len() == odd.len()).unwrap_or_default().into_iter();
    let lossy = |name: &[u8]| String::from_utf8_lossy(name).into_owned();
    Ok(raw
        .into_iter()
        .map(|name| String::from_utf8(name).unwrap_or_else(|e| guessed.next().unwrap_or_else(|| lossy(e.as_bytes()))))
        .collect())
}

/// 中のものの一覧（書いてある順）と、入れきれなかった数。
pub fn entries(file: &Path) -> Result<(Vec<ArchiveEntry>, usize), ArchiveError> {
    let mut archive = open(file)?;
    let mut all = vec![];
    for (i, name) in names(&mut archive)?.into_iter().enumerate() {
        let one = archive.by_index_raw(i)?;
        all.push(ArchiveEntry { folder: name.ends_with('/'), name, size: one.size(), locked: one.encrypted() });
    }
    Ok((all, archive.len().saturating_sub(MOST)))
}

/// 中の 1 つの、中身。`name` は、一覧に出る名前。
pub fn entry(file: &Path, name: &str, password: Option<&str>) -> Result<Vec<u8>, ArchiveError> {
    let mut archive = open(file)?;
    let i = match archive.index_for_name(name) {
        Some(i) => i,
        None => names(&mut archive)?.iter().position(|one| one == name).ok_or(ArchiveError::Missing)?,
    };
    match password {
        Some(password) => read(archive.by_index_decrypt(i, password.as_bytes())?),
        None => read(archive.by_index(i)?),
    }
}

fn read<R: Read + std::io::Seek>(entry: ZipFile<'_, R>) -> Result<Vec<u8>, ArchiveError> {
    let locked = entry.encrypted();
    let mut bytes = vec![];
    // 書いてある大きさは、信用しない
    let read = entry.take(LARGE + 1).read_to_end(&mut bytes);
    // 弱い暗号では、違うパスワードでも読み始められ、中身が合わずに終わることがある
    read.map_err(|e| if locked { ArchiveError::Password } else { ArchiveError::Broken(e.to_string()) })?;
    if bytes.len() as u64 > LARGE { Err(ArchiveError::Large) } else { Ok(bytes) }
}

fn attribute(tag: &str, name: &str) -> Option<String> {
    let found = Regex::new(&format!(r#"\s{name}\s*=\s*["']([^"']*)["']"#)).ok()?.captures(tag)?;
    Some(found[1].replace("&amp;", "&"))
}

/// EPUB の章（読む順。中のパス）。
pub fn chapters(file: &Path) -> Result<Vec<String>, ArchiveError> {
    static TAGS: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?s)<(?:\w+:)?(rootfile|item|itemref)\s[^>]*>").expect("valid"));
    let text = |name: &str| entry(file, name, None).map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
    let tags = |text: &str, kind: &str| -> Vec<String> {
        TAGS.captures_iter(text).filter(|found| &found[1] == kind).map(|found| found[0].to_owned()).collect()
    };
    let container = text("META-INF/container.xml")?;
    let book = tags(&container, "rootfile").first().and_then(|tag| attribute(tag, "full-path"));
    let book = book.ok_or(ArchiveError::Broken("no rootfile".into()))?;
    let folder = book.rsplit_once('/').map_or(String::new(), |(folder, _)| format!("{folder}/"));
    let listed = text(&book)?;
    let items: Vec<_> =
        tags(&listed, "item").iter().filter_map(|tag| Some((attribute(tag, "id")?, attribute(tag, "href")?))).collect();
    let found = |tag: String| {
        let id = attribute(&tag, "idref")?;
        let (_, href) = items.iter().find(|(own, _)| *own == id)?;
        Some(format!("{folder}{}", decoded(href)))
    };
    Ok(tags(&listed, "itemref").into_iter().filter_map(found).collect())
}

/// URL の %XX を、文字に戻す。
fn decoded(text: &str) -> String {
    let mut bytes = vec![];
    let mut rest = text.as_bytes();
    while let [first, after @ ..] = rest {
        let digits = after.get(..2).and_then(|two| std::str::from_utf8(two).ok());
        match digits.filter(|_| *first == b'%').and_then(|two| u8::from_str_radix(two, 16).ok()) {
            Some(byte) => (bytes.push(byte), rest = &after[2..]),
            None => (bytes.push(*first), rest = after),
        };
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use zip::{AesMode, ZipWriter, write::SimpleFileOptions};

    use super::*;

    fn archive(files: &[(&str, &str, Option<&str>)]) -> tempfile::NamedTempFile {
        let file = tempfile::NamedTempFile::new().unwrap();
        let mut zip = ZipWriter::new(file.reopen().unwrap());
        for (name, text, password) in files {
            let plain = SimpleFileOptions::default();
            match password {
                Some(password) => zip.start_file(*name, plain.with_aes_encryption(AesMode::Aes256, password)).unwrap(),
                None if name.ends_with('/') => zip.add_directory(*name, plain).unwrap(),
                None => zip.start_file(*name, plain).unwrap(),
            }
            if !text.is_empty() {
                zip.write_all(text.as_bytes()).unwrap();
            }
        }
        zip.finish().unwrap();
        file
    }

    #[test]
    fn what_is_in_an_archive_can_be_seen_without_taking_it_out() {
        let file = archive(&[("docs/", "", None), ("docs/日本語.txt", "中身", None), ("key", "secret", Some("pass"))]);
        let (all, more) = entries(file.path()).unwrap();
        let entry_of = |name: &str, folder, size, locked| ArchiveEntry { name: name.into(), folder, size, locked };
        assert_eq!(
            (&all[0], &all[1], more),
            (&entry_of("docs/", true, 0, false), &entry_of("docs/日本語.txt", false, 6, false), 0)
        );
        assert!(all[2].locked);
        assert_eq!(entry(file.path(), "docs/日本語.txt", None), Ok("中身".as_bytes().to_vec()));
        assert_eq!(entry(file.path(), "key", None), Err(ArchiveError::Password));
        assert_eq!(entry(file.path(), "key", Some("no")), Err(ArchiveError::Password));
        assert_eq!(entry(file.path(), "key", Some("pass")), Ok(b"secret".to_vec()));
        assert_eq!(entry(file.path(), "none", None), Err(ArchiveError::Missing));
        let broken = tempfile::NamedTempFile::new().unwrap();
        assert!(matches!(entries(broken.path()), Err(ArchiveError::Broken(_))));
    }

    #[test]
    fn names_written_on_a_japanese_windows_are_readable() {
        // 同じ長さの名前で作り、名前のバイト列だけを、Shift_JIS のものに置き換える
        let (names, texts) = (["報告書の一覧.txt", "資料/見積書.txt"], ["一つ目", "二つ目"]);
        let coded = names.map(|name| encoding_rs::SHIFT_JIS.encode(name).0.into_owned());
        let plain = coded.clone().map(|name| "x".repeat(name.len() - 1));
        let files = [0, 1].map(|i| (format!("{i}{}", plain[i]), texts[i]));
        let file = archive(&[(&files[0].0, files[0].1, None), (&files[1].0, files[1].1, None)]);
        let mut bytes = std::fs::read(file.path()).unwrap();
        for ((name, _), coded) in files.iter().zip(&coded) {
            while let Some(at) = bytes.windows(name.len()).position(|part| part == name.as_bytes()) {
                bytes[at..at + name.len()].copy_from_slice(coded);
            }
        }
        std::fs::write(file.path(), bytes).unwrap();
        let (all, _) = entries(file.path()).unwrap();
        assert_eq!(all.iter().map(|entry| entry.name.as_str()).collect::<Vec<_>>(), names);
        for (name, text) in names.iter().zip(texts) {
            assert_eq!(entry(file.path(), name, None), Ok(text.as_bytes().to_vec()));
        }
    }

    #[test]
    fn something_packed_small_but_huge_is_not_read_to_the_end() {
        let huge = "0".repeat(LARGE as usize + 10);
        let file = archive(&[("bomb", &huge, None)]);
        assert_eq!(entry(file.path(), "bomb", None), Err(ArchiveError::Large));
    }

    #[test]
    fn the_chapters_of_a_book_come_in_reading_order() {
        let file = archive(&[
            (
                "META-INF/container.xml",
                "<container><rootfiles><rootfile full-path=\"OEBPS/book.opf\"/></rootfiles></container>",
                None,
            ),
            (
                "OEBPS/book.opf",
                "<package><manifest><item id='b' href='b%20c.xhtml'/><item href=\"a.xhtml\" id=\"a\"/><item id='css' href='x.css'/></manifest><spine><itemref idref=\"a\"/><itemref idref='b'/><itemref idref='none'/></spine></package>",
                None,
            ),
        ]);
        assert_eq!(chapters(file.path()).unwrap(), ["OEBPS/a.xhtml", "OEBPS/b c.xhtml"]);
        assert_eq!(chapters(archive(&[("a", "", None)]).path()), Err(ArchiveError::Missing));
    }
}
