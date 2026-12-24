//! ファイルのバイト列と、画面で直す文字の行き来。直していない所は、保存しても 1 バイトも変わらないようにする。

use std::{
    borrow::Cow,
    hash::{DefaultHasher, Hasher},
};

use chardetng::{EncodingDetector, Iso2022JpDetection, Utf8Detection};
use encoding_rs::{EncoderResult, Encoding, UTF_8, UTF_16BE, UTF_16LE};
use serde::{Deserialize, Serialize};

/// ここまでに 0 のバイトがあれば、文字のファイルではない（git と同じ見分け方）
const HEAD: usize = 8000;

/// ファイルの形。保存するときに、同じ形に戻す。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Format {
    /// 文字コードの名前（`UTF-8`・`Shift_JIS` など）
    pub encoding: String,
    /// 先頭に、文字コードの印（BOM）がある
    pub bom: bool,
    /// 改行が、全部 CRLF。混ざっているときは false で、CR は文字のまま渡す
    pub crlf: bool,
}

/// 文字にしたもの。
#[derive(Debug, PartialEq, Eq)]
pub struct Decoded {
    pub text: String,
    pub format: Format,
    /// 直さずに保存すれば、元と同じバイト列になる。ならないものは、直させない
    pub faithful: bool,
}

/// 中身の版。同じ中身なら、いつ誰が書いても同じになる。
pub fn version(bytes: &[u8]) -> String {
    let mut hasher = DefaultHasher::new();
    hasher.write(bytes);
    format!("{:016x}", hasher.finish())
}

/// 文字のファイルでなければ None。
pub fn decode(bytes: &[u8]) -> Option<Decoded> {
    let (encoding, mark) = match Encoding::for_bom(bytes) {
        Some(found) => found,
        None => (guess(bytes, true)?, 0),
    };
    let (text, _) = encoding.decode_without_bom_handling(&bytes[mark..]);
    // UTF-8 でないものは推測なので、文字のファイルに出てこない制御文字があれば、文字ではなかったとみなす
    let odd = |c: char| c.is_control() && !"\t\n\r\u{c}\u{1b}".contains(c);
    if encoding != UTF_8 && mark == 0 && text.contains(odd) {
        return None;
    }
    let pairs = text.matches("\r\n").count();
    let crlf = pairs > 0 && b"\r\n".iter().all(|end| text.bytes().filter(|byte| byte == end).count() == pairs);
    let text = if crlf { text.replace("\r\n", "\n") } else { text.into_owned() };
    let format = Format { encoding: encoding.name().into(), bom: mark > 0, crlf };
    let faithful = encode(&text, &format).is_ok_and(|again| again == bytes);
    Some(Decoded { text, format, faithful })
}

/// 大きいファイルを、行ごとに読むときの、文字コード。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Coding(&'static Encoding);

impl Coding {
    /// 初めの部分から決める。文字のファイルでないか、行ごとに分けられない文字コード（UTF-16）なら None。
    pub fn of(head: &[u8]) -> Option<Self> {
        // 途中で切れた文字は、間違いとみなさない
        let cut = std::str::from_utf8(head).err().filter(|e| e.error_len().is_none()).map(|e| e.valid_up_to());
        let encoding = match Encoding::for_bom(head) {
            Some((found, _)) => found,
            None => guess(&head[..cut.unwrap_or(head.len())], false)?,
        };
        (encoding != UTF_16LE && encoding != UTF_16BE).then_some(Self(encoding))
    }

    pub fn decode(self, line: &[u8]) -> String {
        self.0.decode_with_bom_removal(line).0.into_owned()
    }
}

/// 探すための文字。文字のファイルでなければ None。改行は元のまま。ほとんどのファイルは、写さずに済む。
pub fn plain(bytes: &[u8]) -> Option<Cow<'_, str>> {
    let (encoding, mark) = match Encoding::for_bom(bytes) {
        Some(found) => found,
        None => (guess(bytes, true)?, 0),
    };
    Some(encoding.decode_without_bom_handling(&bytes[mark..]).0)
}

/// `whole` でなければ、途中で切れている（最後の文字が半分でも、間違いとみなさない）。
fn guess(bytes: &[u8], whole: bool) -> Option<&'static Encoding> {
    if bytes[..bytes.len().min(HEAD)].contains(&0) {
        return None;
    }
    if std::str::from_utf8(bytes).is_ok() {
        return Some(UTF_8);
    }
    let mut detector = EncodingDetector::new(Iso2022JpDetection::Deny);
    detector.feed(bytes, whole);
    Some(detector.guess(None, Utf8Detection::Deny))
}

/// 元の形のバイト列に戻す。その文字コードに無い文字があれば、その文字を返す。
pub fn encode(text: &str, format: &Format) -> Result<Vec<u8>, char> {
    let text = if format.crlf { Cow::Owned(text.replace("\r\n", "\n").replace('\n', "\r\n")) } else { text.into() };
    let encoding = Encoding::for_label(format.encoding.as_bytes()).unwrap_or(UTF_8);
    // encoding_rs は、Web の決まりに合わせて、UTF-16 には書き出さない
    let units = |pack: fn(u16) -> [u8; 2]| text.encode_utf16().flat_map(pack).collect::<Vec<_>>();
    let (mark, body): (&[u8], _) = if encoding == UTF_16LE {
        (b"\xff\xfe", units(u16::to_le_bytes))
    } else if encoding == UTF_16BE {
        (b"\xfe\xff", units(u16::to_be_bytes))
    } else {
        (b"\xef\xbb\xbf", narrow(&text, encoding)?)
    };
    Ok(if format.bom { [mark, &body].concat() } else { body })
}

fn narrow(text: &str, encoding: &'static Encoding) -> Result<Vec<u8>, char> {
    let mut encoder = encoding.new_encoder();
    let most = encoder.max_buffer_length_from_utf8_without_replacement(text.len()).unwrap_or(text.len() * 4);
    let mut bytes = Vec::with_capacity(most);
    match encoder.encode_from_utf8_to_vec_without_replacement(text, &mut bytes, true).0 {
        EncoderResult::Unmappable(letter) => Err(letter),
        _ => Ok(bytes),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn format(encoding: &str, bom: bool, crlf: bool) -> Format {
        Format { encoding: encoding.into(), bom, crlf }
    }

    /// `text` を、その形のファイルにして、読み、同じ形と分かり、元に戻るか。
    fn read_back(text: &str, format: Format) {
        let bytes = encode(text, &format).unwrap();
        let read = decode(&bytes).expect(&format.encoding);
        assert_eq!(read, Decoded { text: text.into(), format, faithful: true });
    }

    #[test]
    fn a_file_keeps_its_encoding_line_ends_and_mark() {
        let text = "設定ファイルの説明です。\n名前 = 値\n";
        for crlf in [false, true] {
            read_back("plain\n\nascii", format("UTF-8", false, crlf));
            read_back(text, format("UTF-8", false, crlf));
            read_back(text, format("UTF-8", true, crlf));
            read_back(text, format("Shift_JIS", false, crlf));
            read_back(text, format("EUC-JP", false, crlf));
            read_back(text, format("UTF-16LE", true, crlf));
            read_back(text, format("UTF-16BE", true, crlf));
        }
        read_back("", format("UTF-8", false, false));
        read_back("最後に改行が無い", format("UTF-8", false, false));
        read_back("café crème, déjà vu\n", format("windows-1252", false, false));
    }

    #[test]
    fn mixed_line_ends_stay_where_they_are() {
        for text in ["a\r\nb\nc\r\n", "a\rb\r", "a\r\r\nb"] {
            let read = decode(text.as_bytes()).unwrap();
            assert_eq!((read.text.as_str(), read.format.crlf, read.faithful), (text, false, true), "{text:?}");
        }
        // 貼り付けたものに CRLF が入っていても、二重にならない
        assert_eq!(encode("a\r\nb\n", &format("UTF-8", false, true)).unwrap(), b"a\r\nb\r\n");
    }

    #[test]
    fn what_could_not_be_written_back_is_told() {
        // 同じ文字に 2 通りの書き方がある、機種依存文字の片方
        let nec = [&b"\x93\xfa\x96\x7b\x8c\xea\x82\xcc\x83\x65\x83\x58\x83\x67 \xed\x40\n"[..]].concat();
        let read = decode(&nec).unwrap();
        assert_eq!((read.format.encoding.as_str(), read.faithful), ("Shift_JIS", false), "{read:?}");
        assert_eq!(encode("日本語 😀", &format("Shift_JIS", false, false)), Err('😀'));
        for bytes in [&b"\x89PNG\r\n\x1a\n\0\0\0\r"[..], b"\xff\x01\x02\x03\xfe\x05"] {
            assert_eq!(decode(bytes), None, "文字ではない");
        }
    }

    #[test]
    fn the_version_depends_only_on_the_content() {
        assert_eq!(version(b"a"), version(b"a"));
        assert_ne!(version(b"a"), version(b"a\n"));
    }
}
