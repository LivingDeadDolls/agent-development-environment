//! ファイルを開いて、直したものを保存する。

use std::{path::Path, sync::PoisonError};

use serde::Serialize;

use crate::{
    Contents, FileError, Files,
    place::inside,
    text::{Decoded, Format, decode, encode, version},
};

/// これより大きいファイルは、まとめて画面に渡さない
const MOST: u64 = 10 * 1024 * 1024;

/// 開いたファイル。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Document {
    /// 文字のファイルでないか、大きすぎれば None
    pub text: Option<String>,
    pub format: Option<Format>,
    /// 中身の版。保存するときに渡す
    pub version: String,
    /// バイト数
    pub size: u64,
    /// 直せない理由
    pub locked: Option<Locked>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Locked {
    /// 文字のファイルではない
    Binary,
    Large,
    /// 作業フォルダの外にある（リンクをたどった先も）
    Outside,
    /// 圧縮ファイルの中にある
    Packed,
    /// 書き込む許可が無い
    Denied,
    /// 保存すると、直していない所まで変わる
    Encoding,
}

impl Document {
    /// 圧縮ファイルの中のもの。見るだけで、直せない。
    pub fn packed(bytes: &[u8]) -> Self {
        let decoded = decode(bytes);
        let locked = Some(if decoded.is_some() { Locked::Packed } else { Locked::Binary });
        let (text, format) = decoded.map(|decoded| (decoded.text, decoded.format)).unzip();
        Self { text, format, version: version(bytes), size: bytes.len() as u64, locked }
    }
}

impl Files {
    /// `path` が絶対パスなら、作業フォルダの外のファイル。見るだけで、直せない。
    pub fn read(&self, root: &Path, path: &str) -> Result<Document, FileError> {
        let at = if Path::new(path).is_absolute() { path.into() } else { inside(root, path)? };
        let failed = |e| FileError::new(path, &e);
        let Contents { bytes, size, writable } = self.disk.read(&at, MOST).map_err(failed)?;
        let Some(bytes) = bytes else {
            return Ok(Document {
                text: None,
                format: None,
                // 書き足されていくもの（記録など）の、変わったことが分かるように
                version: size.to_string(),
                size,
                locked: Some(Locked::Large),
            });
        };
        let within = self.disk.real(&at).map_err(failed)?.starts_with(self.disk.real(root).map_err(failed)?);
        let version = version(&bytes);
        let Some(Decoded { text, format, faithful }) = decode(&bytes) else {
            return Ok(Document { text: None, format: None, version, size, locked: Some(Locked::Binary) });
        };
        let reasons = [(!within, Locked::Outside), (!writable, Locked::Denied), (!faithful, Locked::Encoding)];
        let locked = reasons.into_iter().find_map(|(on, reason)| on.then_some(reason));
        Ok(Document { text: Some(text), format: Some(format), version, size, locked })
    }

    /// 直したものを保存し、新しい版を返す。`base` は、直し始めたときの版。外で書き換えられていたら、上書きせずに断る（`Changed`）。
    /// `base` が無ければ、新しいファイルを作る。もうあれば断る（`Taken`）。
    pub fn save(
        &self,
        root: &Path,
        path: &str,
        text: &str,
        format: &Format,
        base: Option<&str>,
    ) -> Result<String, FileError> {
        let unwritable = |letter| FileError::Unwritable { letter, encoding: format.encoding.clone() };
        let bytes = encode(text, format).map_err(unwritable)?;
        let failed = |e| FileError::new(path, &e);
        let new = version(&bytes);
        let _turn = self.saving.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(base) = base else {
            self.disk.create(&self.room(root, path)?, &bytes).map_err(failed)?;
            return Ok(new);
        };
        let at = self.target(root, path)?;
        let now = self.disk.read(&at, u64::MAX).map_err(failed)?.bytes.map(|now| version(&now)).unwrap_or_default();
        // エージェントが、同じ直しを先に書いていることがある
        if now == new {
            return Ok(new);
        }
        if now != base {
            return Err(FileError::Changed(path.into()));
        }
        self.disk.replace(&at, &bytes).map_err(failed)?;
        Ok(new)
    }
}
