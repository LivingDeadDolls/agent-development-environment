//! エージェントが読むスキルを、利用者のフォルダに置く。

use std::{
    fs,
    io::{self, ErrorKind, Write},
    os::unix::fs::symlink,
    path::{Path, PathBuf},
};

/// 置いてあるスキルの様子。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum State {
    Missing,
    /// 同梱のものと同じ
    Current,
    /// 前の版が置いたもの
    Old,
    /// 利用者が書き換えた
    Edited,
}

#[derive(Debug, PartialEq)]
pub enum SkillError {
    /// 利用者が書き換えたファイルなので、上書きしなかった
    Edited(PathBuf),
    /// リンクを置く所に、別のものがある
    Taken(PathBuf),
    Failed(String),
}

impl From<io::Error> for SkillError {
    fn from(e: io::Error) -> Self {
        Self::Failed(e.to_string())
    }
}

/// スキル 1 つ。
pub struct Skill {
    /// 実体のフォルダ
    folder: PathBuf,
    /// 実体へのリンクを置く所
    links: Vec<PathBuf>,
    /// 同梱の中身（印の行を含む）
    text: String,
}

impl Skill {
    /// `places` は、共通の場所を読まないエージェントの、スキルのフォルダ。そのエージェントを使っていなければ（親のフォルダが無ければ）、置かない。
    pub fn new(home: &Path, places: &[PathBuf], name: &str, text: &str) -> Self {
        let used = places.iter().filter(|place| place.parent().is_some_and(Path::is_dir));
        Self {
            folder: home.join(".agents/skills").join(name),
            links: used.map(|place| place.join(name)).collect(),
            text: format!("{}\n{}\n", text.trim_end(), mark(text.trim_end())),
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn file(&self) -> PathBuf {
        self.folder.join("SKILL.md")
    }

    pub fn state(&self) -> io::Result<State> {
        let found = match fs::read_to_string(self.file()) {
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(State::Missing),
            found => found?,
        };
        let linked = || self.links.iter().all(|link| self.points_here(link));
        let ours = found.trim_end().rsplit_once('\n').is_some_and(|(body, last)| last == mark(body));
        Ok(match () {
            () if found == self.text && linked() => State::Current,
            () if ours => State::Old,
            () => State::Edited,
        })
    }

    /// 置く。もうあれば、同梱のものにする。`force` なら、書き換えてあっても上書きする。
    pub fn install(&self, force: bool) -> Result<(), SkillError> {
        if self.state()? == State::Edited && !force {
            return Err(SkillError::Edited(self.file()));
        }
        // 途中まで置いて断らないように、先に見る
        if let Some(taken) = self.links.iter().find(|link| link.symlink_metadata().is_ok() && !self.points_here(link)) {
            return Err(SkillError::Taken(taken.clone()));
        }
        fs::create_dir_all(&self.folder)?;
        // 読まれている最中に、書きかけのものを見せない
        let mut new = tempfile::NamedTempFile::new_in(&self.folder)?;
        new.write_all(self.text.as_bytes())?;
        new.persist(self.file()).map_err(|e| e.error)?;
        for link in self.links.iter().filter(|link| !self.points_here(link)) {
            fs::create_dir_all(link.parent().unwrap_or(link))?;
            symlink(&self.folder, link)?;
        }
        Ok(())
    }

    /// 実体へのリンクか。スキルのフォルダごと、共通の場所へのリンクにしてあることもある。
    fn points_here(&self, link: &Path) -> bool {
        fs::read_link(link).is_ok_and(|to| to == self.folder)
            || link.canonicalize().is_ok_and(|to| self.folder.canonicalize().is_ok_and(|folder| to == folder))
    }
}

/// 最後の行に付ける印。中身から決まるので、書き換えると合わなくなる。
fn mark(body: &str) -> String {
    // FNV-1a。悪意は防がなくてよく、版が変わっても同じ値になればよい
    let hash = body
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325, |hash: u64, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3));
    format!("<!-- {hash:016x} -->")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_skill_is_placed_once_linked_and_renewed() {
        let home = tempfile::tempdir().unwrap();
        fs::create_dir_all(home.path().join(".a")).unwrap();
        let places = [".a/skills", ".unused/skills"].map(|place| home.path().join(place));
        let skill = |text: &str| Skill::new(home.path(), &places, "x-cli", text);
        assert_eq!(skill("one").state().unwrap(), State::Missing);
        skill("one").install(false).unwrap();
        assert_eq!(skill("one").state().unwrap(), State::Current);
        let link = home.path().join(".a/skills/x-cli");
        assert_eq!(fs::read_to_string(link.join("SKILL.md")).unwrap(), skill("one").text());
        assert!(!home.path().join(".unused").exists(), "使っていないエージェントのフォルダは作らない");
        assert_eq!(skill("two").state().unwrap(), State::Old);
        skill("two").install(false).unwrap();
        assert_eq!(skill("two").state().unwrap(), State::Current);
        // リンクだけが無くなっていたら、置き直せる
        fs::remove_file(&link).unwrap();
        assert_eq!(skill("two").state().unwrap(), State::Old);
        skill("two").install(false).unwrap();
        assert!(link.join("SKILL.md").exists());
    }

    #[test]
    fn installing_and_renewing_leave_other_files_and_links_alone() {
        let home = tempfile::tempdir().unwrap();
        let skill = |text| Skill::new(home.path(), &[], "x-cli", text);
        let folder = skill("one").folder;
        fs::create_dir_all(&folder).unwrap();
        let other = folder.join(".new");
        fs::write(&other, "mine").unwrap();
        skill("one").install(false).unwrap();
        assert_eq!(skill("one").state().unwrap(), State::Current);
        assert_eq!(fs::read_to_string(&other).unwrap(), "mine");

        let target = home.path().join("target");
        fs::rename(&other, &target).unwrap();
        symlink(&target, &other).unwrap();
        skill("two").install(false).unwrap();
        assert_eq!(skill("two").state().unwrap(), State::Current);
        assert_eq!(fs::read_link(&other).unwrap(), target);
        assert_eq!(fs::read_to_string(&target).unwrap(), "mine");
    }

    #[test]
    fn what_the_user_wrote_is_not_overwritten() {
        let home = tempfile::tempdir().unwrap();
        fs::create_dir_all(home.path().join(".a/skills")).unwrap();
        let places = [home.path().join(".a/skills")];
        let skill = Skill::new(home.path(), &places, "x-cli", "one");
        skill.install(false).unwrap();
        fs::write(skill.file(), skill.text().replace("one", "mine")).unwrap();
        assert_eq!(skill.state().unwrap(), State::Edited);
        assert_eq!(skill.install(false), Err(SkillError::Edited(skill.file())));
        assert!(fs::read_to_string(skill.file()).unwrap().contains("mine"));
        skill.install(true).unwrap();
        assert_eq!(skill.state().unwrap(), State::Current);

        // 同じ名前の、別のもの。消さずに断り、実体も置かない
        let other = Skill::new(home.path(), &places, "y-cli", "one");
        let taken = home.path().join(".a/skills/y-cli");
        fs::create_dir_all(&taken).unwrap();
        assert_eq!(other.install(true), Err(SkillError::Taken(taken.clone())));
        assert!(taken.is_dir() && other.state().unwrap() == State::Missing);
    }
}
