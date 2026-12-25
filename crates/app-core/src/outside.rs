//! このアプリの外のターミナルでも CLI を使えるように、PATH の通った所にリンクを置く。

use std::{io, os::unix::fs::symlink, path::Path};

use kernel::{Arg, Message};
use serde::Serialize;

use crate::{Core, phrases};

/// どのシェルの PATH にも、初めから入っている所（/etc/paths）。
const PLACE: &str = "/usr/local/bin";

/// 外のターミナルのためのリンク。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CommandLink {
    /// 置く所
    pub path: String,
    /// もう置いてある
    pub ready: bool,
    /// 別のものがあるので、置けない
    pub taken: bool,
}

/// `path` が、`program` へのリンクか。何も無ければ None。
fn leads(path: &Path, program: &Path) -> Option<bool> {
    match path.read_link() {
        Ok(to) => Some(to == program),
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        // リンクではないもの
        Err(_) => Some(false),
    }
}

/// リンクを置くか、外す。書き込めない所なら、管理者として行う（macOS がパスワードを聞く）。取りやめたら、何も変えない。
fn change(path: &Path, program: &Path, on: bool) -> Result<(), String> {
    match (leads(path, program), on) {
        (Some(true), true) | (None, false) => return Ok(()),
        (Some(false), _) => return Err("something else is there".into()),
        _ => {}
    }
    let done = if on { symlink(program, path) } else { std::fs::remove_file(path) };
    done.or_else(|_| {
        let quote = |path: &Path| format!("'{}'", path.display().to_string().replace('\'', r"'\''"));
        let (at, folder) = (quote(path), quote(path.parent().unwrap_or(path)));
        let script =
            if on { format!("mkdir -p {folder} && ln -s {} {at}", quote(program)) } else { format!("rm {at}") };
        adapter_macos::as_admin(&script)
    })
}

impl Core {
    pub fn command_link(&self) -> CommandLink {
        let (path, program) = self.control.link(Path::new(PLACE));
        let now = leads(&path, &program);
        CommandLink { path: path.display().to_string(), ready: now == Some(true), taken: now == Some(false) }
    }

    /// 置くか、外して、その後の様子を返す。
    pub fn set_command_link(&self, on: bool) -> Result<CommandLink, Message> {
        let (path, program) = self.control.link(Path::new(PLACE));
        change(&path, &program, on).map_err(|problem| {
            log::error!("cannot change the link to the command: {problem}");
            phrases::error_command_link(Arg::Text(path.display().to_string()))
        })?;
        Ok(self.command_link())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_link_of_this_app_is_made_and_removed() {
        let root = tempfile::tempdir().unwrap();
        let [path, program, other] = ["name", "program", "other"].map(|name| root.path().join(name));
        for on in [true, true, false, false, true] {
            change(&path, &program, on).unwrap();
            assert_eq!(leads(&path, &program), on.then_some(true));
        }
        // 別のアプリのもの、ふつうのファイル
        for on in [true, false] {
            assert!(change(&path, &other, on).is_err());
        }
        std::fs::remove_file(&path).unwrap();
        std::fs::write(&path, "mine").unwrap();
        for on in [true, false] {
            assert!(change(&path, &program, on).is_err());
        }
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "mine");
    }
}
