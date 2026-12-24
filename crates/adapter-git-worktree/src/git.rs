//! `git` コマンドの呼び出しと、よく聞くこと。

use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

/// 最新のものを取りに行って、待つ時間。
const FETCH: Duration = Duration::from_secs(10);

fn command(folder: &Path, args: &[&str]) -> Command {
    let mut git = Command::new("git");
    git.arg("-C").arg(folder);
    // fsmonitor: リポジトリの設定に書かれたプログラムを動かさない。
    // showUntrackedFiles: 切ってあるリポジトリでも、まだ足していないファイルを見落とさない
    git.args(["-c", "core.fsmonitor=false", "-c", "status.showUntrackedFiles=normal"]).args(args);
    // git のフックの中から起動されたとき、そのリポジトリを操作してしまわないように
    for name in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"] {
        git.env_remove(name);
    }
    // Finder から開いたアプリの PATH には、Homebrew が無い。Git LFS などが見つからないと、ファイルを取り出せない
    let path = std::env::var("PATH").unwrap_or_else(|_| "/usr/bin:/bin".into());
    git.env("PATH", format!("{path}:/opt/homebrew/bin:/usr/local/bin"));
    // 画面の無い所で、パスワードを聞いて待たない
    git.env("GIT_TERMINAL_PROMPT", "0").stdin(Stdio::null());
    git
}

/// 失敗したら、標準エラーの中身を返す。
pub fn git(folder: &Path, args: &[&str]) -> Result<String, String> {
    read(command(folder, args))
}

/// 手元にあるものだけで答える `git`。他人の用意したリポジトリは、足りないものがあると、設定に書いたプログラムで取りに行かせる。
/// 利用者が何も頼んでいないうちに呼ぶものに使う（正規の partial clone で worktree を作るときは、取りに行く必要がある）。
pub fn git_offline(folder: &Path, args: &[&str]) -> Result<String, String> {
    let mut git = command(folder, args);
    // 2 つ目は、1 つ目を知らない古い git（2.39.3 など）のため。どこからも取らせない
    git.env("GIT_NO_LAZY_FETCH", "1").env("GIT_ALLOW_PROTOCOL", "");
    read(git)
}

fn read(mut git: Command) -> Result<String, String> {
    let out = git.output().map_err(|e| e.to_string())?;
    let text = |bytes: Vec<u8>| String::from_utf8_lossy(&bytes).trim_end().to_string();
    if out.status.success() { Ok(text(out.stdout)) } else { Err(text(out.stderr)) }
}

/// 今選んでいるブランチ。画面に出すために何度も聞くので、`git` を動かさずに、記録（HEAD）を読む。
pub fn current_branch(folder: &Path) -> Option<String> {
    let git = folder.ancestors().map(|above| above.join(".git")).find(|git| git.exists())?;
    // worktree では、記録の場所を書いたファイル
    let place = if git.is_file() {
        let text = std::fs::read_to_string(&git).ok()?;
        git.parent()?.join(text.strip_prefix("gitdir:")?.trim())
    } else {
        git
    };
    let head = std::fs::read_to_string(place.join("HEAD")).ok()?;
    head.trim().strip_prefix("ref: refs/heads/").map(str::to_owned)
}

pub fn exists(folder: &Path, reference: &str) -> bool {
    git(folder, &["show-ref", "--verify", "--quiet", reference]).is_ok()
}

/// origin の既定のブランチ（手元に取ってある分の名前）。origin が無ければ None。
pub fn default_branch(folder: &Path) -> Option<String> {
    let head = git(folder, &["symbolic-ref", "--quiet", "refs/remotes/origin/HEAD"]).ok();
    let head = head.and_then(|head| head.strip_prefix("refs/remotes/origin/").map(str::to_owned));
    // `git clone` していないリポジトリには、HEAD の記録が無い
    let mut names = head.into_iter().chain(["main".into(), "master".into()]);
    names.find(|name| exists(folder, &remote(name)))
}

/// origin のブランチの、手元に取ってある分。
pub fn remote(branch: &str) -> String {
    format!("refs/remotes/origin/{branch}")
}

/// origin のブランチ 1 つの、最新のものを取る。取れたら true。
pub fn fetch(folder: &Path, branch: &str) -> bool {
    let what = format!("+refs/heads/{branch}:{}", remote(branch));
    let mut git = command(folder, &["fetch", "--quiet", "--no-tags", "origin", &what]);
    // 出力は受け取らない。途中で止めたとき、ssh などが残ってつかんでいると、読み終わらない
    let Ok(mut running) = git.stdout(Stdio::null()).stderr(Stdio::null()).spawn() else { return false };
    let start = Instant::now();
    while start.elapsed() < FETCH {
        match running.try_wait() {
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            ended => return ended.is_ok_and(|status| status.is_some_and(|status| status.success())),
        }
    }
    let _ = running.kill();
    let _ = running.wait();
    false
}

/// 登録されている worktree 1 つ。
pub struct Tree {
    /// git が返したとおりのパス
    pub path: String,
    /// 比べるためのパス
    pub real: PathBuf,
    /// `refs/heads/…`。どのブランチにもいなければ None
    pub branch: Option<String>,
    pub locked: bool,
}

/// 登録されている worktree。先頭は本体。
pub fn trees(folder: &Path) -> Result<Vec<Tree>, String> {
    let list = git(folder, &["worktree", "list", "--porcelain"])?;
    let read = |entry: &str| {
        let after = |name: &str| entry.lines().find_map(|line| line.strip_prefix(name)).map(str::to_owned);
        let path = after("worktree ")?;
        let locked = entry.lines().any(|line| line == "locked" || line.starts_with("locked "));
        Some(Tree { real: real(Path::new(&path)), path, branch: after("branch "), locked })
    };
    Ok(list.split("\n\n").filter_map(read).collect())
}

/// リンクをたどり、ディスク上の書き方（濁点の形・大文字小文字）にそろえたパス。無い所は、ある所までをそろえる。
pub fn real(path: &Path) -> PathBuf {
    let found = path.ancestors().find_map(|a| Some((a.canonicalize().ok()?, path.strip_prefix(a).ok()?)));
    match found {
        Some((base, rest)) if rest.as_os_str().is_empty() => base,
        Some((base, rest)) => base.join(rest),
        None => path.into(),
    }
}
