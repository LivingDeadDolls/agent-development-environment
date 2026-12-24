//! ファイルの読み書き、作る・動かす・写す・消す。

use std::{
    ffi::CString,
    fs::{self, File, OpenOptions},
    io::{self, Error, ErrorKind, Write},
    os::unix::{ffi::OsStrExt, fs::MetadataExt},
    path::{Path, PathBuf},
};

use files::{Contents, Disk};
use objc2_foundation::{NSError, NSFileManager, NSString, NSURL};

use crate::LocalDisk;

impl Disk for LocalDisk {
    fn real(&self, path: &Path) -> io::Result<PathBuf> {
        path.canonicalize()
    }

    fn read(&self, file: &Path, most: u64) -> io::Result<Contents> {
        let info = file.metadata()?;
        // パイプなどは、読むと終わらない
        if !info.is_file() {
            return Err(Error::new(ErrorKind::InvalidInput, "not a regular file"));
        }
        let bytes = if info.len() > most { None } else { Some(fs::read(file)?) };
        // 追記のために開くだけなら、何も変わらない。権限の印だけでは、持ち主や、ロックしてあることが分からない
        let writable = OpenOptions::new().append(true).open(file).is_ok();
        Ok(Contents { bytes, size: info.len(), writable })
    }

    fn replace(&self, file: &Path, bytes: &[u8]) -> io::Result<()> {
        let old = file.metadata()?;
        // ハードリンクを入れ替えると、つながりが切れる
        if old.nlink() == 1 {
            match swap(file, bytes, old.uid()) {
                // 書き込めるのはファイルだけで、フォルダには作れない
                Err(e) if matches!(e.kind(), ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem) => {}
                done => return done,
            }
        }
        overwrite(file, bytes)
    }

    fn create(&self, file: &Path, bytes: &[u8]) -> io::Result<()> {
        make_above(file)?;
        File::create_new(file)?.write_all(bytes)
    }

    fn create_folder(&self, folder: &Path) -> io::Result<()> {
        make_above(folder)?;
        fs::create_dir(folder)
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        make_above(to)?;
        // 大文字と小文字だけを変えるとき、`to` は、もうある自分自身
        if only_case_differs(from, to) {
            return fs::rename(from, to);
        }
        let [old, new] = [from, to].map(|path| CString::new(path.as_os_str().as_bytes()));
        let (old, new) = (old?, new?);
        // 確かめてから動かすと、その間に作られたものを上書きしてしまう
        // SAFETY: どちらも、0 で終わる文字列で、呼んでいる間は生きている
        if unsafe { libc::renamex_np(old.as_ptr(), new.as_ptr(), libc::RENAME_EXCL) } == 0 {
            return Ok(());
        }
        let e = Error::last_os_error();
        // この方法を使えないディスク（exFAT など）
        if e.raw_os_error() != Some(libc::ENOTSUP) {
            return Err(e);
        }
        if to.symlink_metadata().is_ok() { Err(ErrorKind::AlreadyExists.into()) } else { fs::rename(from, to) }
    }

    fn copy(&self, from: &Path, to: &Path) -> io::Result<()> {
        make_above(to)?;
        // 自分の中へ写させると、写したものをまた写し続けて、終わらない
        let within = |to: &Path| Some(to.parent()?.canonicalize().ok()?.starts_with(from.canonicalize().ok()?));
        if !from.is_symlink() && within(to) == Some(true) {
            return Err(Error::new(ErrorKind::InvalidInput, "cannot copy a folder into itself"));
        }
        NSFileManager::defaultManager().copyItemAtURL_toURL_error(&url(from), &url(to)).map_err(|e| failed(&e))
    }

    fn unused(&self, top: &Path, made: &Path) -> bool {
        // Finder で開いただけで、置かれるもの
        let left = |folder: &Path| {
            let all = fs::read_dir(folder).into_iter().flatten().flatten();
            all.filter(|entry| entry.file_name() != ".DS_Store").count()
        };
        let info = made.symlink_metadata();
        let empty = info.is_ok_and(|info| if info.is_dir() { left(made) == 0 } else { info.len() == 0 });
        let above = made.ancestors().skip(1).take_while(|above| above.starts_with(top));
        empty && above.map(left).all(|count| count == 1)
    }

    fn trash(&self, path: &Path) -> io::Result<PathBuf> {
        let mut kept = None;
        let manager = NSFileManager::defaultManager();
        manager.trashItemAtURL_resultingItemURL_error(&url(path), Some(&mut kept)).map_err(|e| failed(&e))?;
        let kept = kept.and_then(|url| url.path()).ok_or_else(|| Error::other("no place in the trash was given"))?;
        Ok(kept.to_string().into())
    }
}

/// 隣に、元の写し（権限・拡張属性・作った日も付いてくる）を作って中身を書き、名前を入れ替える。
fn swap(file: &Path, bytes: &[u8], owner: u32) -> io::Result<()> {
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    let new = file.with_file_name(format!(".{name}.~saving"));
    // 前に途中で落ちたもの
    let _ = fs::remove_file(&new);
    let write = || {
        fs::copy(file, &new)?;
        let mut copy = OpenOptions::new().write(true).truncate(true).open(&new)?;
        // ほかの人のファイルを入れ替えると、自分のものになってしまう
        if copy.metadata()?.uid() != owner {
            return Err(ErrorKind::PermissionDenied.into());
        }
        copy.write_all(bytes)?;
        sync(&copy)?;
        fs::rename(&new, file)
    };
    write().inspect_err(|_| drop(fs::remove_file(&new)))
}

/// その場で書き換える。途中で失敗したら、前の中身に戻す。
fn overwrite(file: &Path, bytes: &[u8]) -> io::Result<()> {
    let before = fs::read(file)?;
    let write = |bytes: &[u8]| {
        // 先に空にすると、書き始められなかったときに、何も残らない
        let mut file = OpenOptions::new().write(true).open(file)?;
        file.write_all(bytes)?;
        file.set_len(bytes.len() as u64)?;
        sync(&file)
    };
    write(bytes).inspect_err(|_| drop(write(&before)))
}

/// ディスクに書き終えるのを待つ。電源が落ちたときに、空のファイルが残らないように。
fn sync(file: &File) -> io::Result<()> {
    match file.sync_all() {
        // ネットワークの先など、待つ手段が無い所がある
        Err(e) if matches!(e.raw_os_error(), Some(libc::ENOTSUP | libc::ENOTTY | libc::EINVAL)) => Ok(()),
        done => done,
    }
}

fn make_above(path: &Path) -> io::Result<()> {
    path.parent().map_or(Ok(()), fs::create_dir_all)
}

fn only_case_differs(from: &Path, to: &Path) -> bool {
    let [a, b] = [from, to].map(|path| path.to_string_lossy().to_lowercase());
    let same = || {
        let place = |path: &Path| path.symlink_metadata().ok().map(|info| (info.dev(), info.ino()));
        place(from).is_some_and(|found| place(to) == Some(found))
    };
    a == b && same()
}

fn url(path: &Path) -> objc2::rc::Retained<NSURL> {
    NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()))
}

/// Foundation の失敗。番号は、`NSFileWriteFileExistsError` など（FoundationErrors.h）。
fn failed(e: &NSError) -> Error {
    let kind = match e.code() {
        516 => ErrorKind::AlreadyExists,
        4 | 260 => ErrorKind::NotFound,
        257 | 513 | 642 => ErrorKind::PermissionDenied,
        640 => ErrorKind::StorageFull,
        _ => ErrorKind::Other,
    };
    Error::new(kind, e.localizedDescription().to_string())
}
