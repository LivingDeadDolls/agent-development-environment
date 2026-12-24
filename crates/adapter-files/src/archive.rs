//! ZIP と EPUB の中を見る。取り出してディスクに書くことは、しない。

use std::{
    fs::File,
    io::{BufReader, Read},
    path::Path,
    sync::LazyLock,
};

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

/// 中のものの一覧（書いてある順）と、入れきれなかった数。
pub fn entries(file: &Path) -> Result<(Vec<ArchiveEntry>, usize), ArchiveError> {
    let mut archive = open(file)?;
    let count = archive.len();
    let mut all = vec![];
    for i in 0..count.min(MOST) {
        // 中身は読まないので、パスワードは要らない
        let one = archive.by_index_raw(i)?;
        let name = one.name()?.into_owned();
        all.push(ArchiveEntry { name, folder: one.is_dir(), size: one.size(), locked: one.encrypted() });
    }
    Ok((all, count.saturating_sub(MOST)))
}

/// 中の 1 つの、中身。
pub fn entry(file: &Path, name: &str, password: Option<&str>) -> Result<Vec<u8>, ArchiveError> {
    let mut archive = open(file)?;
    match password {
        Some(password) => read(archive.by_name_decrypt(name, password.as_bytes())?),
        None => read(archive.by_name(name)?),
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
