//! プロジェクトにするリポジトリを、取ってくる・作る・探す。

use std::{
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
    time::Duration,
};

use crate::{
    GitWorktrees, discard,
    git::{git, git_until},
    set_aside,
};

/// 相手が何も言わないまま、待つ時間。
const SILENT: Duration = Duration::from_secs(120);
/// 空のコミットに待つ時間（署名の道具が、答えを待つことがある）。
const COMMIT: Duration = Duration::from_secs(30);
/// 中のリポジトリを探す深さ。
const DEEP: usize = 2;

/// 取ってこられなかった理由。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CloneError {
    /// 途中でやめた
    Stopped,
    /// 同じ名前のものが、もうある
    Exists,
    /// 認証できないか、リポジトリが無い（どちらなのかを、教えない相手が多い）
    Refused,
    /// つながらないか、返事が無い
    Unreachable,
    /// そのほかの理由（英語の説明。URL の秘密は除いてある）
    Failed(String),
}

/// `url` を取ってくるときの、フォルダの名前。
pub fn name_of(url: &str) -> Option<&str> {
    let last = url.trim().trim_end_matches('/').rsplit(['/', ':']).next()?;
    Some(last.strip_suffix(".git").unwrap_or(last)).filter(|name| !name.is_empty() && !name.starts_with('.'))
}

/// `url` のリポジトリを、まだ無い `folder` に取ってくる。`tell` には、済んだ割合（%）が渡る。失敗したら、何も残さない。
pub fn clone(url: &str, folder: &Path, stop: &AtomicBool, tell: impl Fn(u8)) -> Result<(), CloneError> {
    if folder.symlink_metadata().is_ok() {
        return Err(CloneError::Exists);
    }
    let parent = folder.parent().unwrap_or(folder);
    std::fs::create_dir_all(parent).map_err(|e| CloneError::Failed(e.to_string()))?;
    let take = |url: &str| {
        let (into, mut done) = (folder.display().to_string(), 0);
        let hear = |line: &str| {
            if let Some(now) = progress(line).filter(|now| *now > done) {
                done = now;
                tell(now);
            }
        };
        let took = git_until(parent, &["clone", "--progress", "--", url, &into], stop, Some(SILENT), hear);
        if took != Ok(true) && folder.exists() {
            // 上で、まだ無いことを確かめた
            let _ = set_aside(folder).map(|aside| discard(&aside));
        }
        match took {
            Ok(true) => Ok(()),
            Ok(false) if crate::git::stopped(stop) => Err(CloneError::Stopped),
            Ok(false) => Err(CloneError::Unreachable),
            Err(detail) => Err(reason(detail)),
        }
    };
    let url = url.trim();
    // 鍵（SSH）とトークン（HTTPS）の、片方しか用意していないことがある
    match (take(url), other_form(url)) {
        (Err(CloneError::Refused), Some(other)) => {
            take(&other).map_err(|e| if e == CloneError::Stopped { e } else { CloneError::Refused })
        }
        (took, _) => took,
    }
}

/// git の進み具合の 1 行（`Receiving objects:  45% (…`）を、全体の割合にする。取ってくるのが、いちばん長い。
fn progress(line: &str) -> Option<u8> {
    let parts = [("Receiving objects:", 0, 80), ("Resolving deltas:", 80, 10), ("Updating files:", 90, 10)];
    let (start, share, rest) =
        parts.into_iter().find_map(|(name, start, share)| Some((start, share, line.strip_prefix(name)?)))?;
    let percent: u32 = rest.trim_start().split('%').next()?.parse().ok()?;
    u8::try_from(start + share * percent.min(100) / 100).ok()
}

/// 同じリポジトリの、もう 1 つの指し方（SSH と HTTPS）。利用者の名前やポートを書いてあるものは、変えない。
fn other_form(url: &str) -> Option<String> {
    let plain = |host: &&str| !host.contains(['@', ':', '/']);
    if let Some(rest) = url.strip_prefix("https://") {
        let (host, path) = rest.split_once('/')?;
        return plain(&host).then(|| format!("git@{host}:{path}"));
    }
    let (host, path) = match url.strip_prefix("ssh://") {
        Some(rest) => rest.split_once('/')?,
        None => url.split_once(':')?,
    };
    host.strip_prefix("git@").filter(plain).map(|host| format!("https://{host}/{path}"))
}

fn reason(detail: String) -> CloneError {
    let said = detail.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|word| said.contains(word));
    if has(&[
        "could not resolve",
        "to connect",
        "couldn't connect",
        "timed out",
        "connection refused",
        "connection reset",
        "early eof",
        "unreachable",
    ]) {
        CloneError::Unreachable
    } else if has(&[
        "authentication failed",
        "could not read username",
        "could not read password",
        "permission denied",
        "host key verification failed",
        "not found",
        "access denied",
        "does not exist",
        "does not appear to be a git repository",
        "error: 403",
    ]) {
        CloneError::Refused
    } else {
        CloneError::Failed(detail)
    }
}

/// `folder` を、空のリポジトリにする。すぐに worktree を作れるように、空のコミットも 1 つ作る
/// （作れなければ、無いまま。名前とメールアドレスを、まだ決めていないなど）。
pub fn init(folder: &Path) -> Result<(), String> {
    let named = git(folder, &["config", "--get", "init.defaultBranch"]).is_ok();
    git(folder, if named { &["init", "--quiet"] } else { &["init", "--quiet", "--initial-branch=main"] })?;
    let commit = ["commit", "--quiet", "--allow-empty", "--message=Initial commit"];
    if git_until(folder, &commit, &AtomicBool::new(false), Some(COMMIT), |_| {}) != Ok(true) {
        log::warn!("could not make the first commit of a new project");
    }
    Ok(())
}

/// ほかのリポジトリの worktree か（`.git` が、登録の置き場所を指すファイル）。
fn is_linked(folder: &Path) -> bool {
    std::fs::read_to_string(folder.join(".git")).is_ok_and(|link| link.contains("/worktrees/"))
}

/// `folder` 自身が、リポジトリか、リポジトリで管理しているフォルダか。ホームのような上のフォルダがリポジトリでも、
/// その中の管理していないフォルダなら違う。
pub fn is_managed(folder: &Path) -> bool {
    folder.join(".git").exists() || GitWorktrees::is_single(folder)
}

/// `folder` の中にあるリポジトリ。名前の順。隠しフォルダと、リポジトリの中と、ほかのリポジトリの worktree は見ない。
pub fn repositories(folder: &Path) -> Vec<PathBuf> {
    let mut found = working_trees(folder);
    found.retain(|one| !is_linked(one));
    found
}

/// `folder` の中にある、リポジトリと worktree。ほかは `repositories` と同じ。
pub fn working_trees(folder: &Path) -> Vec<PathBuf> {
    fn look(folder: &Path, deep: usize, found: &mut Vec<PathBuf>) {
        let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
        // リンクは、ぐるぐる回ることがあるので、たどらない
        let folders = entries.filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()));
        let mut inside: Vec<_> = folders.map(|entry| entry.path()).collect();
        inside.sort();
        for path in inside {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            if name.starts_with('.') || name == "node_modules" {
                continue;
            }
            if path.join(".git").exists() {
                found.push(path);
            } else if deep > 1 {
                look(&path, deep - 1, found);
            }
        }
    }
    let mut found = vec![];
    look(folder, DEEP, &mut found);
    found
}

#[cfg(test)]
mod tests {
    use std::{
        cell::RefCell,
        io::{Read, Write},
        sync::atomic::Ordering,
    };

    use super::*;

    static GO: AtomicBool = AtomicBool::new(false);

    fn repository(folder: &Path) {
        std::fs::create_dir_all(folder).unwrap();
        for args in [
            &["init", "-q", "-b", "main"][..],
            &["config", "user.name", "t"],
            &["config", "user.email", "t@example.com"],
            &["config", "commit.gpgsign", "false"],
            &["commit", "-q", "--allow-empty", "-m", "first"],
        ] {
            git(folder, args).unwrap();
        }
    }

    #[test]
    fn a_repository_is_taken_into_a_folder_that_is_not_there_yet() {
        let root = tempfile::tempdir().unwrap();
        let from = root.path().join("from/web.git");
        repository(&from);
        let from = from.to_str().unwrap();
        let into = root.path().join("new place/web");
        clone(from, &into, &GO, |_| {}).unwrap();
        assert!(git(&into, &["rev-parse", "--verify", "refs/remotes/origin/main"]).is_ok());
        assert_eq!(clone(from, &into, &GO, |_| {}), Err(CloneError::Exists));
        let gone = root.path().join("gone");
        for (url, why) in [("/no/such/repository", CloneError::Refused), ("--upload-pack=x", CloneError::Refused)] {
            assert_eq!(clone(url, &gone, &GO, |_| {}), Err(why), "{url}");
            assert!(!gone.exists());
        }
        // 名前の無い相手
        let nowhere = clone("https://no-such-host.invalid/a/b", &gone, &GO, |_| {});
        assert_eq!(nowhere, Err(CloneError::Unreachable));
    }

    #[test]
    fn a_repository_that_asks_for_a_password_is_refused_without_waiting() {
        let root = tempfile::tempdir().unwrap();
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/a/b.git", server.local_addr().unwrap());
        std::thread::spawn(move || {
            for mut one in server.incoming().flatten() {
                let _ = one.read(&mut [0; 4096]);
                let asks = "HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Basic realm=\"x\"\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                let _ = one.write_all(asks.as_bytes());
            }
        });
        let into = root.path().join("b");
        assert_eq!(clone(&url, &into, &GO, |_| {}), Err(CloneError::Refused));
        assert!(!into.exists());
    }

    #[test]
    fn taking_can_be_stopped_and_leaves_nothing_behind() {
        let root = tempfile::tempdir().unwrap();
        // 返事をしない相手
        let silent = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/a/b.git", silent.local_addr().unwrap());
        let stop = AtomicBool::new(false);
        let into = root.path().join("b");
        std::thread::scope(|scope| {
            let taking = scope.spawn(|| clone(&url, &into, &stop, |_| {}));
            let _open = silent.accept().unwrap();
            stop.store(true, Ordering::Relaxed);
            assert_eq!(taking.join().unwrap(), Err(CloneError::Stopped));
        });
        assert!(!into.exists());
    }

    #[test]
    fn how_far_it_is_and_why_it_failed_are_read_from_what_git_says() {
        for (line, expected) in [
            ("Receiving objects:  50% (5/10), 1.00 MiB | 2.00 MiB/s", Some(40)),
            ("Receiving objects: 100% (10/10), done.", Some(80)),
            ("Resolving deltas:  10% (1/10)", Some(81)),
            ("Updating files: 100% (3/3), done.", Some(100)),
            ("remote: Counting objects:  50% (5/10)", None),
            ("Cloning into 'web'...", None),
        ] {
            assert_eq!(progress(line), expected, "{line}");
        }
        for (said, expected) in [
            ("fatal: could not read Username for 'https://x': terminal prompts disabled", CloneError::Refused),
            ("remote: Repository not found.\nfatal: Authentication failed", CloneError::Refused),
            ("git@x: Permission denied (publickey).", CloneError::Refused),
            ("Host key verification failed.", CloneError::Refused),
            ("ssh: connect to host x port 22: Operation timed out", CloneError::Unreachable),
            ("fatal: unable to access 'https://x/': Could not resolve host: x", CloneError::Unreachable),
            ("error: RPC failed\nfatal: early EOF", CloneError::Unreachable),
            ("fatal: disk full", CloneError::Failed("fatal: disk full".into())),
        ] {
            assert_eq!(reason(said.into()), expected, "{said}");
        }
    }

    #[test]
    fn a_repository_is_named_and_can_be_reached_in_another_way() {
        for (url, name, other) in [
            ("https://example.com/a/web.git", Some("web"), Some("git@example.com:a/web.git")),
            ("https://example.com/a/web/", Some("web"), Some("git@example.com:a/web/")),
            ("git@example.com:a/web.git", Some("web"), Some("https://example.com/a/web.git")),
            ("ssh://git@example.com/a/web", Some("web"), Some("https://example.com/a/web")),
            // 秘密やポートを書いてあるものは、そのまま
            ("https://t:secret@example.com/a/web", Some("web"), None),
            ("ssh://git@example.com:2222/a/web", Some("web"), None),
            ("me@example.com:web.git", Some("web"), None),
            ("/work/web", Some("web"), None),
            ("", None, None),
        ] {
            assert_eq!((name_of(url), other_form(url).as_deref()), (name, other), "{url}");
        }
    }

    #[test]
    fn secrets_in_an_address_are_never_repeated() {
        let root = tempfile::tempdir().unwrap();
        let heard = RefCell::new(vec![]);
        let url = "https://me:secret@no-such-host.invalid/a/b";
        let hear = |line: &str| heard.borrow_mut().push(line.to_owned());
        let failed = git_until(root.path(), &["clone", "--progress", "--", url, "b"], &GO, Some(SILENT), hear);
        let all = format!("{failed:?}{heard:?}");
        assert!(all.contains("no-such-host.invalid") && !all.contains("secret"), "{all}");
        for (text, safe) in [
            ("'https://a:b@c@x.y/z' and ssh://git@h/p", "'https://x.y/z' and ssh://h/p"),
            ("https://x.y/a@b", "https://x.y/a@b"),
            ("mail a@b.c", "mail a@b.c"),
        ] {
            assert_eq!(crate::git::without_secrets(text), safe);
        }
    }

    #[test]
    fn a_new_folder_becomes_a_repository_where_worktrees_can_be_made() {
        let root = tempfile::tempdir().unwrap();
        init(root.path()).unwrap();
        assert!(root.path().join(".git").exists());
        // 名前を決めていない Mac では、コミットは無いまま
        if git(root.path(), &["config", "user.email"]).is_ok() {
            assert!(git(root.path(), &["rev-parse", "--verify", "HEAD"]).is_ok());
        }
    }

    #[test]
    fn repositories_are_found_two_levels_down_but_not_inside_each_other() {
        let root = tempfile::tempdir().unwrap();
        let at = |path: &str| root.path().join(path);
        for path in ["b", "a", "a/inner", "group/c", "group/deep/d", ".hidden/e", "node_modules/f", "plain"] {
            std::fs::create_dir_all(at(path).join(if path == "plain" { "x" } else { ".git" })).unwrap();
        }
        std::os::unix::fs::symlink(root.path(), at("loop")).unwrap();
        assert_eq!(repositories(root.path()), [at("a"), at("b"), at("group/c")]);
        assert_eq!(repositories(&at("missing")), Vec::<PathBuf>::new());
    }
}
