//! git から見た、変わったファイル。

use std::{
    path::Path,
    process::{Command, Stdio},
};

use files::Mark;

/// `folder` の中の、変わったファイル（`folder` から見たパス）。中がまるごと新しいフォルダは、末尾が `/`。
/// git で管理していないか、調べられなければ空（印が出ないだけなので、知らせない）。
pub fn changes(folder: &Path) -> Vec<(String, Mark)> {
    // 開発の道具を入れていない Mac で git を呼ぶと、入れるかを聞く画面が出る。要らないときは呼ばない
    let Some(top) = folder.ancestors().find(|above| above.join(".git").exists()) else { return vec![] };
    let args = ["status", "--porcelain=v1", "-z", "--untracked-files=normal", "--ignore-submodules=dirty", "--", "."];
    let Some(out) = git(folder, &args) else { return vec![] };
    let below = folder.strip_prefix(top).map(|path| path.display().to_string()).unwrap_or_default();
    read(&out, &if below.is_empty() { below } else { below + "/" })
}

/// 手元にあるものだけで答えさせる。リポジトリの設定に書かれたプログラム（fsmonitor・filter・足りない分の取り寄せ）は、
/// 見ているだけのときに動かさない（他人の用意したフォルダかもしれない）。
fn git(folder: &Path, args: &[&str]) -> Option<String> {
    let run = |set: &[String], args: &[&str]| {
        let mut git = Command::new("git");
        git.arg("-C").arg(folder).args(["-c", "core.fsmonitor=false", "-c", "core.quotepath=false"]);
        git.args(set.iter().flat_map(|set| ["-c", set]));
        // 裏で動くので、ロックを取らない
        git.args(args).env("GIT_OPTIONAL_LOCKS", "0").env("GIT_NO_LAZY_FETCH", "1").env("GIT_ALLOW_PROTOCOL", "");
        // git のフックの中から起動されたとき、そのリポジトリを見てしまわないように
        for name in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"] {
            git.env_remove(name);
        }
        let out = git.stdin(Stdio::null()).output().map_err(|e| log::warn!("could not run git: {e}")).ok()?;
        out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
    };
    let own =
        run(&[], &["config", "--local", "--name-only", "--get-regexp", r"^filter\..*\.(clean|process|required)$"]);
    let off: Vec<_> = own.iter().flat_map(|names| names.lines()).map(|name| format!("{name}=")).collect();
    run(&off, args)
}

/// `git status --porcelain=v1 -z` の結果。パスは、いつもリポジトリの一番上から。`below` は、見ているフォルダまで（末尾は `/`）。
fn read(status: &str, below: &str) -> Vec<(String, Mark)> {
    let mut all = vec![];
    let mut records = status.split('\0');
    while let Some(record) = records.next() {
        let Some((state, path)) = record.split_at_checked(3) else { continue };
        let state = &state[..2];
        // 名前を変えたものは、次に、元の名前が続く
        if state.contains(['R', 'C']) {
            records.next();
        }
        let mark = match state {
            "DD" | "AU" | "UD" | "UA" | "DU" | "AA" | "UU" => Mark::Conflicted,
            "??" => Mark::Added,
            _ if state.contains(['A', 'R', 'C']) => Mark::Added,
            _ => Mark::Changed,
        };
        if let Some(path) = path.strip_prefix(below).filter(|path| !path.is_empty()) {
            all.push((path.to_owned(), mark));
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use std::{collections::BTreeMap, fs};

    use super::*;

    #[test]
    fn changed_files_are_told_as_seen_from_the_folder_without_running_what_the_repository_says() {
        let root = tempfile::tempdir().unwrap();
        let root = root.path().canonicalize().unwrap();
        let web = root.join("アプリ/web");
        fs::create_dir_all(web.join("src")).unwrap();
        assert_eq!(changes(&web), [], "git で管理していない");
        let git = |args: &[&str]| {
            let who = ["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false"];
            let ended = Command::new("git").arg("-C").arg(&root).args(who).args(args).output().unwrap();
            assert!(ended.status.success(), "{ended:?}");
        };
        for name in ["same", "changed", "gone", "old", "src/日本語 1.rs"] {
            fs::write(web.join(name), format!("{name}\n").repeat(9)).unwrap();
        }
        fs::write(root.join("outside"), "a").unwrap();
        git(&["init", "-q"]);
        git(&["add", "."]);
        git(&["commit", "-qm", "first"]);
        for name in ["changed", "src/日本語 1.rs", "../../outside"] {
            fs::write(web.join(name), "b").unwrap();
        }
        fs::remove_file(web.join("gone")).unwrap();
        fs::create_dir(web.join("新しい")).unwrap();
        fs::write(web.join("新しい/x"), "").unwrap();
        git(&["mv", "アプリ/web/old", "アプリ/web/new"]);
        // 見ただけで動くと、印のファイルができる
        let mark = root.join("ran");
        let program = format!("sh -c 'touch {}; cat'", mark.display());
        for name in ["core.fsmonitor", "filter.x.clean"] {
            git(&["config", name, &program]);
        }
        git(&["config", "filter.x.required", "true"]);
        fs::write(root.join(".gitattributes"), "* filter=x\n").unwrap();
        let found: BTreeMap<_, _> = changes(&web).into_iter().collect();
        let expected = [
            ("changed", Mark::Changed),
            ("gone", Mark::Changed),
            ("new", Mark::Added),
            ("src/日本語 1.rs", Mark::Changed),
            ("新しい/", Mark::Added),
        ];
        assert_eq!(found, expected.map(|(path, mark)| (path.to_owned(), mark)).into());
        assert!(!mark.exists());
    }

    #[test]
    fn both_sides_of_a_status_are_read() {
        let status = "UU a\0AA b\0AM c\0R  new\0old\0 D d\0?? e/\0";
        let found: Vec<_> = read(status, "").into_iter().map(|(path, mark)| format!("{path} {mark:?}")).collect();
        assert_eq!(found, ["a Conflicted", "b Conflicted", "c Added", "new Added", "d Changed", "e/ Added"]);
    }
}
