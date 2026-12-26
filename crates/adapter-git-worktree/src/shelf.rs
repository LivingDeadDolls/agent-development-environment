//! 登録と一緒に、破棄した変更の控えまで消えないようにする（adapter-git の shelf.rs）。

use std::{
    fs, io,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
};

use crate::git::{Tree, git, real};

/// 作業フォルダを手で消していても、残っている登録から控えを探す。
fn source(common: &Path, tree: &Tree) -> io::Result<PathBuf> {
    for entry in fs::read_dir(common.join("worktrees"))? {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        let record = entry.path();
        let Ok(link) = fs::read_to_string(record.join("gitdir")) else { continue };
        let file = record.join(link.trim_end_matches('\n'));
        if file.parent().is_some_and(|folder| real(folder) == tree.real) {
            return Ok(record.join("discarded"));
        }
    }
    Err(io::ErrorKind::NotFound.into())
}

/// 昔は worktree ごとに時刻を番号にしていた。他の控えと重なったら、次の空き番号を使う。
fn reserve(home: &Path, common: &Path, mut id: u64) -> io::Result<(u64, PathBuf)> {
    loop {
        let to = common.join(id.to_string());
        if !home.join(id.to_string()).try_exists()? {
            match fs::create_dir(&to) {
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
                made => return made.map(|()| (id, to)),
            }
        }
        id = id.checked_add(1).ok_or(io::ErrorKind::InvalidData)?;
    }
}

/// 旧版の控えは登録の中にある。新しい控えは共通の場所にあり、登録の中には一覧へのハードリンクだけがある。
/// プロジェクト自身が worktree なら、そちらにリンクを引き継ぐ。本体なら、登録が外れるだけで見えるようになる。
pub fn pass_on(project: &Path, tree: &Tree, unregister: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
    let dirs = git(project, &["rev-parse", "--path-format=absolute", "--git-dir", "--git-common-dir"])?;
    let [home, common] = dirs.lines().collect::<Vec<_>>()[..] else {
        return Err(io::ErrorKind::InvalidData.to_string());
    };
    let source = source(Path::new(common), tree).map_err(|e| e.to_string())?;
    let (home, common) = (Path::new(home).join("discarded"), Path::new(common).join("discarded"));
    let mut moved = vec![];
    let mut linked = vec![];
    let mut removed = vec![];
    let mut prepare = || -> io::Result<()> {
        match source.symlink_metadata() {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
            Ok(info) if info.permissions().readonly() => return Err(io::ErrorKind::PermissionDenied.into()),
            Ok(info) if info.is_dir() => {}
            _ => return Err(io::ErrorKind::NotADirectory.into()),
        }
        fs::create_dir_all(&common)?;
        fs::create_dir_all(&home)?;
        for entry in fs::read_dir(&source)?.collect::<io::Result<Vec<_>>>()? {
            let legacy = entry.file_type()?.is_dir();
            let name = entry.file_name();
            let mut id: u64 = name.to_string_lossy().parse().map_err(|_| io::ErrorKind::InvalidData)?;
            let mut folder = if legacy { entry.path() } else { common.join(&name) };
            if !legacy {
                // 番号が同じだけで、別の worktree の控えを引き継がない
                let marker = entry.path().symlink_metadata()?;
                let list = folder.join("list.json").symlink_metadata()?;
                if !marker.is_file() || !list.is_file() || list.dev() != marker.dev() || list.ino() != marker.ino() {
                    return Err(io::ErrorKind::InvalidData.into());
                }
            }
            if legacy || home != common && home.join(&name).try_exists()? {
                let (next, to) = reserve(&home, &common, id)?;
                fs::rename(&folder, &to).inspect_err(|_| drop(fs::remove_dir(&to)))?;
                moved.push((folder, to.clone()));
                folder = to;
                id = next;
            }
            if home != common {
                let link = home.join(id.to_string());
                fs::hard_link(folder.join("list.json"), &link)?;
                linked.push(link);
            }
            // 外せないリンクを git に残すと、HEAD や index を消してから登録の削除に失敗する
            if !legacy {
                fs::remove_file(entry.path())?;
                removed.push((entry.path(), folder.join("list.json")));
            }
        }
        Ok(())
    };
    let done = prepare().map_err(|e| e.to_string()).and_then(|()| unregister());
    // すでに登録が壊れていたら、引き継ぎ先から戻せるままにする
    if done.is_err() && source.parent().is_some_and(|record| record.join("HEAD").exists()) {
        for (link, list) in removed {
            if let Err(e) = fs::hard_link(&list, &link) {
                log::error!("could not put a shelf link back at {}: {e}", link.display());
            }
        }
        for link in linked {
            let _ = fs::remove_file(link);
        }
        for (from, to) in moved.into_iter().rev() {
            if let Err(e) = fs::rename(&to, &from) {
                log::error!("could not put a shelf back from {}: {e}", to.display());
            }
        }
    }
    done
}
