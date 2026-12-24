//! git から見た、変わったファイル。

use std::{
    path::Path,
    process::{Command, Stdio},
};

use files::Mark;

/// `folder` の中の、変わったファイル（`folder` から見たパス）。中がまるごと新しいフォルダは、末尾が `/`（`folder` そのものなら `/`）。
/// git で管理していないか、調べられなければ空（印が出ないだけなので、知らせない）。
pub fn changes(folder: &Path) -> Vec<(String, Mark)> {
    // 開発の道具を入れていない Mac で git を呼ぶと、入れるかを聞く画面が出る。要らないときは呼ばない
    if !folder.ancestors().any(|above| above.join(".git").exists()) {
        return vec![];
    }
    let args = ["status", "--porcelain=v1", "-z", "--untracked-files=normal", "--ignore-submodules=dirty", "--", "."];
    // ディスクの名前は、濁点の分かれた形のことがある。git の返すものと同じ形で比べるために、git に聞く
    let below = git(folder, &["rev-parse", "--show-prefix"]);
    let Some((below, out)) = below.zip(git(folder, &args)) else { return vec![] };
    read(&out, below.trim_end_matches('\n'))
}

/// 手元にあるものだけで答えさせる。リポジトリの設定に書かれたプログラム（fsmonitor・filter・足りない分の取り寄せ）は、
/// 見ているだけのときに動かさない（他人の用意したフォルダかもしれない）。
fn git(folder: &Path, args: &[&str]) -> Option<String> {
    // Finder から開いたアプリの PATH には、Homebrew が無い。利用者の設定にある Git LFS などが見つからないと、全体が失敗する
    let path = std::env::var("PATH").unwrap_or_else(|_| "/usr/bin:/bin".into());
    let path = format!("{path}:/opt/homebrew/bin:/usr/local/bin");
    let run = |empty: &[&str], args: &[&str]| {
        let mut git = Command::new("git");
        git.arg("-C").arg(folder).args(["-c", "core.fsmonitor=false", "-c", "core.quotepath=false"]);
        // `-c` では、名前に = のあるものを書けない
        git.env("GIT_CONFIG_COUNT", empty.len().to_string());
        for (i, name) in empty.iter().enumerate() {
            git.env(format!("GIT_CONFIG_KEY_{i}"), name).env(format!("GIT_CONFIG_VALUE_{i}"), "");
        }
        // 裏で動くので、ロックを取らない
        git.args(args).env("GIT_OPTIONAL_LOCKS", "0").env("GIT_NO_LAZY_FETCH", "1").env("GIT_ALLOW_PROTOCOL", "");
        git.env("PATH", &path);
        // git のフックの中から起動されたとき、そのリポジトリを見てしまわないように
        for name in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"] {
            git.env_remove(name);
        }
        let out = git.stdin(Stdio::null()).output().map_err(|e| log::warn!("could not run git: {e}")).ok()?;
        out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
    };
    let filters = r"^filter\..*\.(clean|process|required)$";
    // 範囲と名前が、交互に並ぶ。利用者自身のもの（global・system）は残す。リポジトリのものは、別のファイルに分けて書いてあっても、ここに出る
    let all = run(&[], &["config", "--show-scope", "-z", "--name-only", "--get-regexp", filters]).unwrap_or_default();
    let all: Vec<_> = all.split('\0').collect();
    let own = all.as_chunks().0.iter().filter(|[scope, _]| matches!(*scope, "local" | "worktree"));
    run(&own.map(|[_, name]| *name).collect::<Vec<_>>(), args)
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
        // 見ているフォルダの上から、まるごと新しい
        if path.ends_with('/') && below.starts_with(path) {
            return vec![("/".into(), mark)];
        }
        if let Some(path) = path.strip_prefix(below) {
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
        for name in ["core.fsmonitor", "filter.x.clean", "filter.a=b.clean"] {
            git(&["config", name, &program]);
        }
        git(&["config", "filter.x.required", "true"]);
        // 別のファイルに分けて書いてあるもの
        fs::write(root.join(".git/more"), format!("[filter \"y\"]\n\tclean = {program}\n")).unwrap();
        git(&["config", "include.path", "more"]);
        let rules = "* filter=x\nchanged filter=y\n*.rs filter=a=b\n";
        fs::write(root.join(".gitattributes"), rules).unwrap();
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
        assert_eq!(
            changes(&web.join("新しい")),
            [("/".to_owned(), Mark::Added)],
            "見ているフォルダごと、まだ管理していない"
        );
    }

    #[test]
    fn both_sides_of_a_status_are_read() {
        let status = "UU a\0AA b\0AM c\0R  new\0old\0 D d\0?? e/\0";
        let found: Vec<_> = read(status, "").into_iter().map(|(path, mark)| format!("{path} {mark:?}")).collect();
        assert_eq!(found, ["a Conflicted", "b Conflicted", "c Added", "new Added", "d Changed", "e/ Added"]);
        assert_eq!(read("?? apps/\0", "apps/web/"), [("/".to_owned(), Mark::Added)]);
    }
}
