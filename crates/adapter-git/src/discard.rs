//! 変更を破棄する。破棄したものは、控え（`shelf.rs`）から、元に戻せる。
//!
//! 破棄するものは、写してから消すのではなく、控えへ動かす。写した後に書き換わった分（エージェントが同時に直している）が、どこにも残らない
//! ため。元の中身は、git に別の所へ書かせ、でき上がったものを、あるファイルを上書きしない形で置く（`git restore` は、黙って上書きする）。

use std::{collections::HashSet, fs};

use changes::{Area, ChangeError, File, Kind};

use crate::{
    act::Hand,
    shelf::{Held, Item, clear, copy, said, shift},
};

/// 書く所にもうあるときの、git の文の終わり
const TAKEN: &str = " already exists, no checkout";

impl Hand<'_> {
    /// ステージしていない変更を破棄し、控えの番号を返す。まだ管理していないファイルは、無くなる。
    pub(crate) fn discard(&self, paths: Option<&[String]>) -> Result<String, ChangeError> {
        // ほかの git が終わるのを待つ間に、破棄するものも変わる
        self.patiently(|| self.discard_once(paths))
    }

    fn discard_once(&self, paths: Option<&[String]>) -> Result<String, ChangeError> {
        // ロックがある間に控えを取ると、取った後で書き換わり、そのすぐ後にロックが外れたとき、書き換わった分が消える
        let lock = self.at.git.join("index.lock");
        if lock.exists() {
            return Err(ChangeError::Locked(lock.display().to_string()));
        }
        let mut files = self.pick(paths, &[Area::Unstaged, Area::Untracked])?;
        // 中のリポジトリの、どのコミットを使うかの違い。こちらの控えでは戻せない
        files.retain(|file| !file.submodule);
        if files.is_empty() {
            return Err(ChangeError::Moved);
        }
        // 消したファイルと同じ名前のフォルダができていると、ファイルを置けない（一覧には、消したことだけが出る）
        let folder = |file: &&File| self.at.top.join(&file.path).symlink_metadata().is_ok_and(|info| info.is_dir());
        if let Some(file) = files.iter().find(folder) {
            return Err(ChangeError::Overlaps(format!("{}/", file.path)));
        }
        // 入っていたフォルダが、ファイルに替わっているときも、置けない。それも破棄するなら、控えに入る
        let blocked = files.iter().filter_map(|file| self.at.blocked(&file.path));
        if let Some(above) = blocked.into_iter().find(|above| !files.iter().any(|file| file.path == *above)) {
            return Err(ChangeError::Overlaps(above));
        }
        // `git add -N` しただけのもの（`listed`）には、戻す中身がまだ無い。その名前に変えたことになっていれば、前の名前のものを戻す
        let (mut old, mut listed, mut new): (Vec<&str>, Vec<_>, Vec<_>) = Default::default();
        for File { area, path, kind, old: before, .. } in &files {
            let moved = matches!(kind, Kind::Renamed | Kind::Copied);
            match area {
                Area::Untracked => new.push(path.as_str()),
                _ if moved || *kind == Kind::Added => listed.push(path.as_str()),
                _ => old.push(path),
            }
            old.extend(before.as_deref().filter(|_| *kind == Kind::Renamed));
        }
        // git にロックを取らせることを、先にする
        self.with_once(&["rm", "--cached", "-qf"], &listed)?;
        self.at.tidy();
        let held = self.at.hold()?;
        let kept = self.at.take(&[&old[..], &listed, &new].concat())?;
        self.lay(&old, None, &kept)?;
        // できなくても、破棄は済んでいる
        if !old.is_empty() {
            let refreshed = self.refresh(&old, &held);
            drop(held);
            let read = ["update-index", "-q", "--ignore-submodules", "--unmerged", "--refresh"];
            if let Err(e) = refreshed.and_then(|()| self.once(&read, b"")) {
                ::log::warn!("could not refresh what was put back: {e:?}");
            }
        }
        listed.iter().chain(&new).for_each(|path| self.at.prune(path));
        Ok(kept)
    }

    /// 控え（`kept`）へ動かした後に、git にある中身を置く。`stage` は、ぶつかったファイルの、どちらの側か。
    /// その間に作られたものがあれば、上書きせずに断り、動かしたものは、できるだけ元の所に戻す。
    pub(crate) fn lay(&self, paths: &[&str], stage: Option<&str>, kept: &str) -> Result<(), ChangeError> {
        if paths.is_empty() {
            return Ok(());
        }
        self.lay_made(paths, stage, kept).inspect_err(|_| self.at.put_back(kept))
    }

    fn lay_made(&self, paths: &[&str], stage: Option<&str>, kept: &str) -> Result<(), ChangeError> {
        // git は、ファイルを作ってから中身を書く。その間にエージェントが書いたものは、上から書かれて壊れるので、作業フォルダには直に書かせない
        let made = tempfile::tempdir_in(self.at.shelf().join(kept)).map_err(said)?;
        let folder = format!("{}/", made.path().display());
        let prefix = format!("--prefix={folder}");
        let stage = stage.map(|stage| format!("--stage={stage}"));
        // 一部だけを取り出している（sparse-checkout）ときの、範囲の外のものも置く
        let how = ["checkout-index", "-z", "--stdin", "--ignore-skip-worktree-bits", &prefix];
        let how: Vec<_> = how.into_iter().chain(stage.as_deref()).collect();
        let mut refused: Vec<String> = match self.once(&how, paths.join("\0").as_bytes()) {
            Ok(_) => vec![],
            // 大文字小文字だけが違う名前は、ふつうのディスクでは、git の書く所でもぶつかる。ほかは置く
            Err(ChangeError::Failed(said)) if said.contains(TAKEN) => {
                let names = said.lines().filter_map(|line| line.strip_suffix(TAKEN)?.strip_prefix(&folder));
                names.map(str::to_owned).collect()
            }
            Err(e) => return Err(e),
        };
        for path in paths {
            if refused.iter().any(|one| one == path) {
                continue;
            }
            if let Some(above) = self.at.blocked(path) {
                refused.push(above);
                continue;
            }
            let at = self.at.top.join(path);
            fs::create_dir_all(at.parent().unwrap_or(&at)).map_err(said)?;
            match self.at.put(path, |to| shift(&made.path().join(path), to)) {
                Err(ChangeError::Overlaps(path)) => refused.push(path),
                done => done?,
            }
        }
        if refused.is_empty() { Ok(()) } else { Err(ChangeError::Overlaps(refused.join("\n"))) }
    }

    /// 改行の変換などで大きさが変わると、git は中身を比べずに「変更あり」とみなす。
    /// ステージの番号と種類をそのまま入れ直し、古い大きさと時刻だけを忘れさせる。
    fn refresh(&self, paths: &[&str], held: &Held) -> Result<(), ChangeError> {
        let known: HashSet<_> = paths.iter().copied().collect();
        let staged = self.at.look.bytes(&["ls-files", "--stage", "-z"]).map_err(ChangeError::Failed)?;
        let mut entries = vec![];
        for entry in staged.split(|byte| *byte == 0) {
            let Ok(line) = str::from_utf8(entry) else { continue };
            if let Some((info, path)) = line.split_once('\t')
                && info.ends_with(" 0")
                && known.contains(path)
            {
                entries.extend_from_slice(entry);
                entries.push(0);
            }
        }
        // 本物のロックは、ステージを読んでから写しと入れ替えるまで、手放さない
        let index = self.at.git.join("index");
        let folder = tempfile::tempdir_in(&self.at.git).map_err(said)?;
        let copy = folder.path().join("index");
        fs::copy(&index, &copy).map_err(said)?;
        let time = index.metadata().and_then(|info| info.modified()).map_err(said)?;
        fs::File::options().write(true).open(&copy).and_then(|file| file.set_modified(time)).map_err(said)?;
        let set = ["update-index", "-z", "--index-info"];
        self.at.look.given_index(&copy, &set, &entries).map_err(ChangeError::Failed)?;
        if !held.owns() {
            return Err(ChangeError::Moved);
        }
        fs::rename(copy, index).map_err(said)
    }

    /// 破棄したものを、元に戻す。その後に変えたものは、別の控えに残す。
    pub(crate) fn restore(&self, id: &str) -> Result<(), ChangeError> {
        self.patiently(|| self.restore_once(id))
    }

    fn restore_once(&self, id: &str) -> Result<(), ChangeError> {
        let (folder, items) = self.at.kept(id)?;
        let files = || items.iter().filter(|item| item.file.is_some());
        let known = |path: &str| items.iter().any(|item| item.path == path);
        // 置けないものがあれば、何も動かさずに断る。中身のあるフォルダは、`npm install` で、リンクが本物のフォルダになったときなど
        if let Some(above) = files().filter_map(|item| self.at.blocked(&item.path)).find(|above| !known(above)) {
            return Err(ChangeError::Overlaps(above));
        }
        if let Some(item) = files().find(|item| self.at.holds_more(&item.path, &known)) {
            return Err(ChangeError::Overlaps(format!("{}/", item.path)));
        }
        let held = self.at.hold()?;
        let newer = self.at.take(&items.iter().map(|item| item.path.as_str()).collect::<Vec<_>>())?;
        let put = |Item { path, file }: &Item| {
            let Some(file) = file else {
                self.at.prune(path);
                return Ok(());
            };
            let at = self.at.top.join(path);
            // 中のものを動かした後の、空のフォルダ
            clear(&at);
            fs::create_dir_all(at.parent().unwrap_or(&at)).map_err(said)?;
            self.at.put(path, |made| copy(&folder.join(file), made))
        };
        items.iter().try_for_each(put).inspect_err(|_| self.at.put_back(&newer))?;
        drop(held);
        self.at.forget(id);
        Ok(())
    }
}
