//! worktree を作ったときと消す前に動かす、リポジトリのファイル。ほかの人が書いたものかもしれないので、許可した中身だけを動かす。

use std::{
    collections::BTreeMap,
    io,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};

use sha2::{Digest, Sha256};

use crate::git::git_offline;

/// 作ったときに動かすもの。リポジトリの一番上に置く。
pub const SETUP: &str = ".worktreesetup";
/// 消す前に動かすもの。
pub const CLEANUP: &str = ".worktreecleanup";

/// リポジトリのファイル 1 つ。
pub struct Script {
    pub name: &'static str,
    /// 動かすフォルダ（リポジトリの一番上）
    pub folder: PathBuf,
    /// 今の中身を許可してある
    pub allowed: bool,
    /// 利用者に見せる中身
    pub content: String,
    /// 許可の名前
    mark: String,
    repository: String,
}

impl Script {
    /// 途中で失敗したら、そこで止める。
    pub fn command(&self) -> String {
        format!("sh -e {}", self.name)
    }
}

/// タブの中で動かすもの。
pub struct Setup {
    /// タブの名前
    pub title: String,
    pub folder: PathBuf,
    /// 空なら、許可するかを聞くだけ
    pub command: String,
    /// 中身を見せるもの。答えたら、許可したと覚える
    pub files: Vec<Script>,
    /// 動かす前に聞く文。None なら、聞かない
    pub ask: Option<String>,
}

/// 許可の置き場所。中身が変わると別の名前になる、空のファイルを並べる。
pub struct Scripts(pub PathBuf);

/// 許可の名前。tab.sh の `names` と同じ。
fn mark(repository: &str, name: &str, content: &[u8]) -> String {
    let sum = Sha256::new().chain_update(format!("{repository}\n{name}\n")).chain_update(content).finalize();
    sum.iter().map(|byte| format!("{byte:02x}")).collect()
}

impl Scripts {
    fn allowed(&self) -> PathBuf {
        self.0.join("allowed")
    }

    /// worktree の中のフォルダから見つける。無ければ None。
    pub fn find(&self, folder: &Path, name: &'static str) -> Option<Script> {
        // worktree の中のフォルダがプロジェクトでも、ファイルは、リポジトリの一番上にある
        let ask = |what| git_offline(folder, &["rev-parse", "--path-format=absolute", what]).ok();
        let folder = PathBuf::from(ask("--show-toplevel")?);
        // どの worktree でも同じ
        let repository = ask("--git-common-dir")?;
        let file = folder.join(name);
        if !file.is_file() {
            return None;
        }
        let content = std::fs::read(file).inspect_err(|e| log::error!("cannot read {name}: {e}")).ok()?;
        let mark = mark(&repository, name, &content);
        let allowed = self.allowed().join(&mark).exists();
        let content = String::from_utf8_lossy(&content).into_owned();
        Some(Script { name, folder, allowed, content, mark, repository })
    }

    /// 見つけたときの中身を、許可したと覚える。
    pub fn allow(&self, script: &Script) -> io::Result<()> {
        std::fs::create_dir_all(self.allowed())?;
        std::fs::write(self.allowed().join(&script.mark), "")
    }

    /// タブで、`shell` の代わりに起動するものと、足す環境変数。終わると `shell` に替わる。
    pub fn in_tab(&self, setup: &Setup, shell: &str) -> io::Result<(String, BTreeMap<String, String>)> {
        let allowed = self.allowed();
        std::fs::create_dir_all(&allowed)?;
        let program = self.0.join("tab.sh");
        // 動いている最中に読まれることがあるので、書き終えてから名前を付け替える
        let new = self.0.join(".new");
        std::fs::write(&new, include_str!("tab.sh"))?;
        std::fs::set_permissions(&new, PermissionsExt::from_mode(0o755))?;
        std::fs::rename(&new, &program)?;
        let text = |path: &Path| path.display().to_string();
        let files: Vec<_> = setup.files.iter().map(|script| script.name).collect();
        let repository = setup.files.first().map(|script| script.repository.clone());
        let env = [
            ("SETUP_SHELL", shell.to_owned()),
            ("SETUP_TITLE", setup.title.clone()),
            ("SETUP_FOLDER", text(&setup.folder)),
            ("SETUP_COMMAND", setup.command.clone()),
            ("SETUP_FILES", files.join(" ")),
            ("SETUP_ASK", setup.ask.clone().unwrap_or_default()),
            ("SETUP_REPOSITORY", repository.unwrap_or_default()),
            ("SETUP_ALLOWED", text(&allowed)),
        ];
        Ok((text(&program), env.map(|(name, value)| (name.into(), value)).into()))
    }
}

#[cfg(test)]
mod tests {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };

    use super::*;

    #[test]
    fn a_file_in_the_repository_is_run_only_as_it_was_when_it_was_allowed() {
        let root = tempfile::tempdir().unwrap();
        let scripts = Scripts(root.path().join("it's data"));
        let web = root.path().canonicalize().unwrap().join("web app");
        let inside = web.join("packages/a");
        std::fs::create_dir_all(&inside).unwrap();
        assert!(Command::new("git").args(["init", "-q"]).current_dir(&web).status().unwrap().success());
        assert!(scripts.find(&inside, SETUP).is_none());
        // 答えを渡して、タブの中の仕事だけを動かす
        let run = |answer: &str, ask: bool| {
            let files: Vec<_> = [SETUP, CLEANUP].into_iter().filter_map(|name| scripts.find(&inside, name)).collect();
            let setup = Setup {
                title: "Setup".into(),
                folder: files[0].folder.clone(),
                command: files[0].command(),
                files,
                ask: ask.then(|| "ok?".into()),
            };
            let (program, env) = scripts.in_tab(&setup, "/bin/sh").unwrap();
            let mut tab = Command::new(program);
            tab.arg("job").envs(env).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
            let mut tab = tab.spawn().unwrap();
            // 聞かないときは、読まずに終わる
            let _ = tab.stdin.take().unwrap().write_all(answer.as_bytes());
            String::from_utf8(tab.wait_with_output().unwrap().stdout).unwrap()
        };
        let allowed = |name| scripts.find(&inside, name).unwrap().allowed;
        std::fs::write(web.join(SETUP), "touch made\nfalse\ntouch never\n").unwrap();
        std::fs::write(web.join(CLEANUP), "true\n").unwrap();
        for refused in ["", "no\n"] {
            let said = run(refused, true);
            assert!(said.contains("touch made") && said.contains("ok?") && said.contains("state=blocked"), "{said}");
            assert!(!web.join("made").exists() && !allowed(SETUP) && !allowed(CLEANUP));
        }
        assert!(run("\n", true).contains("state=error"), "途中で失敗したら、そこで止まる");
        assert!(web.join("made").exists() && !web.join("never").exists());
        assert!(allowed(SETUP) && allowed(CLEANUP));
        std::fs::write(web.join(SETUP), "true\n").unwrap();
        assert!(!allowed(SETUP) && allowed(CLEANUP), "中身が変わったものだけ、許可が外れる");
        let said = run("", false);
        assert!(said.contains("state=done") && !said.contains("ok?"), "{said}");
    }
}
