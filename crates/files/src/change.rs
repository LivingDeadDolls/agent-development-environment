//! ファイルとフォルダを、作る・名前を変える・動かす・写す・消す。どれも、元に戻せる。

use std::{
    path::{Path, PathBuf},
    sync::PoisonError,
};

use crate::{FileError, Files, place::below};

/// 元に戻せる操作の数。
const MOST: usize = 100;

/// 1 回の操作の、戻し方。
pub(crate) enum Undo {
    /// 作った空のもの（途中で作った一番上のフォルダと、作ったもの）。後から中身が入っていたら、戻さない
    Unmake { top: PathBuf, made: PathBuf },
    /// 写したもの。ごみ箱に入れる
    Remove(Vec<PathBuf>),
    /// 動かしたもの（今ある所、元の所）
    Return(Vec<(PathBuf, PathBuf)>),
}

/// 動かした結果。途中で止まっても、そこまでの分は動いている。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Moved {
    /// 作業フォルダの中で動いたもの（前のパスと、後のパス）
    pub moved: Vec<(String, String)>,
    pub failed: Option<FileError>,
}

impl Files {
    /// 空のファイルかフォルダを作る。途中のフォルダも作る。
    pub fn create(&self, root: &Path, path: &str, folder: bool) -> Result<(), FileError> {
        let at = self.room(root, path)?;
        // 途中のフォルダも作ったなら、戻すときは、一番上のものごと
        let top = at.ancestors().take_while(|above| self.disk.real(above).is_err()).last().unwrap_or(&at).to_owned();
        let made = if folder { self.disk.create_folder(&at) } else { self.disk.create(&at, b"") };
        made.map_err(|e| FileError::new(path, &e))?;
        self.remember(root, Undo::Unmake { top, made: at });
        Ok(())
    }

    /// 中身のある新しいファイルを作る（貼り付けた画像など）。途中のフォルダも作る。
    pub fn add(&self, root: &Path, path: &str, bytes: &[u8]) -> Result<(), FileError> {
        let at = self.room(root, path)?;
        self.disk.create(&at, bytes).map_err(|e| FileError::new(path, &e))?;
        self.remember(root, Undo::Remove(vec![at]));
        Ok(())
    }

    /// 名前か場所を変える。
    pub fn rename(&self, root: &Path, from: &str, to: &str) -> Result<(), FileError> {
        let (now, new) = (self.entry(root, from)?, self.room(root, to)?);
        self.disk.rename(&now, &new).map_err(|e| moving_error(from, to, &e))?;
        self.remember(root, Undo::Return(vec![(new, now)]));
        Ok(())
    }

    /// `folder`（空なら作業フォルダそのもの）の中へ動かす。同じ名前のものがあれば、そこで止まる。
    pub fn shift(&self, root: &Path, paths: &[String], folder: &str) -> Moved {
        let (mut moved, mut undo) = (vec![], vec![]);
        let one = |path: &String, to: &str| {
            let (now, new) = (self.entry(root, path)?, self.room(root, to)?);
            self.disk.rename(&now, &new).map_err(|e| moving_error(path, to, &e))?;
            Ok((new, now))
        };
        let mut failed = None;
        for path in paths {
            let to = below(folder, name_of(path));
            if to == *path {
                continue;
            }
            match one(path, &to) {
                Ok(back) => {
                    moved.push((path.clone(), to));
                    undo.push(back);
                }
                Err(e) => {
                    failed = Some(e);
                    break;
                }
            }
        }
        // 途中で止まっても、動かした分は戻せる
        if !undo.is_empty() {
            self.remember(root, Undo::Return(undo));
        }
        Moved { moved, failed }
    }

    /// `folder` の中へ写し、写した先のパスを返す。同じ名前のものがあれば、別の名前を付ける。`paths` は、外のもの（絶対パス）でもよい。
    pub fn copy(&self, root: &Path, paths: &[String], folder: &str) -> Result<Vec<String>, FileError> {
        let (mut copied, mut made) = (vec![], vec![]);
        let mut done = Ok(());
        for path in paths {
            let from = if Path::new(path).is_absolute() { Ok(path.into()) } else { self.entry(root, path) };
            let one = from.and_then(|from| self.copy_one(root, path, &from, folder));
            match one {
                Ok((to, at)) => {
                    copied.push(to);
                    made.push(at);
                }
                Err(e) => {
                    done = Err(e);
                    break;
                }
            }
        }
        if !made.is_empty() {
            self.remember(root, Undo::Remove(made));
        }
        done.map(|()| copied)
    }

    fn copy_one(&self, root: &Path, path: &str, from: &Path, folder: &str) -> Result<(String, PathBuf), FileError> {
        for number in 0.. {
            let to = below(folder, &numbered(name_of(path), number));
            let at = self.room(root, &to)?;
            match self.disk.copy(from, &at) {
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                done => return done.map(|()| (to, at)).map_err(|e| FileError::new(path, &e)),
            }
        }
        unreachable!("one of the numbers is free")
    }

    /// ごみ箱に入れる。
    pub fn trash(&self, root: &Path, paths: &[String]) -> Result<(), FileError> {
        let mut undo = vec![];
        let mut done = Ok(());
        for path in paths {
            let gone = self.entry(root, path).and_then(|at| {
                let kept = self.disk.trash(&at).map_err(|e| FileError::new(path, &e))?;
                Ok((kept, at))
            });
            match gone {
                Ok(back) => undo.push(back),
                Err(e) => {
                    done = Err(e);
                    break;
                }
            }
        }
        if !undo.is_empty() {
            self.remember(root, Undo::Return(undo));
        }
        done
    }

    /// この作業フォルダでした最後の操作を、元に戻す。戻すものが無ければ None。
    pub fn undo(&self, root: &Path) -> Option<Moved> {
        let mut done = self.done.lock().unwrap_or_else(PoisonError::into_inner);
        let last = done.iter().rposition(|(place, _)| place == root)?;
        let (_, undo) = done.remove(last);
        drop(done);
        let real = self.disk.real(root).unwrap_or_else(|_| root.into());
        // 作業フォルダから見たパス。リンクをたどる前と後の、どちらの書き方のこともある
        let within = |at: &Path| {
            let rest = at.strip_prefix(root).or_else(|_| at.strip_prefix(&real));
            rest.ok().map(|rest| rest.to_string_lossy().into_owned())
        };
        let named = |at: &Path| within(at).unwrap_or_else(|| at.display().to_string());
        let mut back = vec![];
        let failed = match undo {
            // 後から書いた中身や、足されたものまで消さない
            Undo::Unmake { top, made } if !self.disk.unused(&top, &made) => Some(FileError::Used(named(&made))),
            Undo::Unmake { top, .. } => self.discard(&[top], named),
            Undo::Remove(made) => self.discard(&made, named),
            // 後から動かしたものから戻す
            Undo::Return(mut moved) => loop {
                let Some((now, before)) = moved.pop() else { break None };
                if let Err(e) = self.disk.rename(&now, &before) {
                    let failed = FileError::new(&named(&before), &e);
                    // 邪魔なものをどければ、もう一度できる
                    moved.push((now, before));
                    self.remember(root, Undo::Return(moved));
                    break Some(failed);
                }
                back.extend(within(&now).zip(within(&before)));
            },
        };
        Some(Moved { moved: back, failed })
    }

    fn discard(&self, made: &[PathBuf], named: impl Fn(&Path) -> String) -> Option<FileError> {
        made.iter().find_map(|at| self.disk.trash(at).err().map(|e| FileError::new(&named(at), &e)))
    }

    fn remember(&self, root: &Path, undo: Undo) {
        let mut done = self.done.lock().unwrap_or_else(PoisonError::into_inner);
        done.push((root.into(), undo));
        if done.len() > MOST {
            done.remove(0);
        }
    }
}

/// ぶつかったのは、動かす先のほう。
fn moving_error(from: &str, to: &str, e: &std::io::Error) -> FileError {
    let at = if e.kind() == std::io::ErrorKind::AlreadyExists { to } else { from };
    FileError::new(at, e)
}

fn name_of(path: &str) -> &str {
    path.trim_end_matches('/').rsplit('/').next().unwrap_or(path)
}

/// 写しの名前。0 なら元のまま、1 から `a copy.rs`、`a copy 2.rs`…
fn numbered(name: &str, number: usize) -> String {
    // 先頭の . は、拡張子の区切りではない
    let dot = name.rfind('.').filter(|dot| *dot > 0).unwrap_or(name.len());
    let (stem, extension) = name.split_at(dot);
    match number {
        0 => name.into(),
        1 => format!("{stem} copy{extension}"),
        n => format!("{stem} copy {n}{extension}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_keeps_its_extension() {
        let names = |name: &str| [0, 1, 2].map(|n| numbered(name, n)).join(" | ");
        assert_eq!(names("a.test.ts"), "a.test.ts | a.test copy.ts | a.test copy 2.ts");
        assert_eq!(names(".env"), ".env | .env copy | .env copy 2");
        assert_eq!([name_of("a/b.rs"), name_of("/x/y/"), name_of("z")], ["b.rs", "y", "z"]);
    }
}
