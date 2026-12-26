//! `git` コマンドの呼び出しと、よく聞くこと。

use std::{
    collections::VecDeque,
    io::{BufReader, Read},
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::channel,
    },
    thread,
    time::{Duration, Instant},
};

/// 最新のものを取りに行って、待つ時間。
const FETCH: Duration = Duration::from_secs(10);
/// 全部のブランチを取りに行って、待つ時間。
const FETCH_ALL: Duration = Duration::from_secs(20);
/// 終わったか、やめさせられたかを見る間隔。
pub const LOOK: Duration = Duration::from_millis(20);
/// やめるように頼んでから、止めるまでの時間。
const ENDING: Duration = Duration::from_secs(3);
/// 失敗の理由として残す行の数。
const REASON: usize = 20;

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
    git_bytes(folder, args).map(|out| text(&out))
}

/// リンクの中身などは、末尾の改行も含めて読む。
pub fn git_bytes(folder: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    read(command(folder, args))
}

/// 手元にあるものだけで答える `git`。他人の用意したリポジトリは、足りないものがあると、設定に書いたプログラムで取りに行かせる。
/// 利用者が何も頼んでいないうちに呼ぶものに使う（正規の partial clone で worktree を作るときは、取りに行く必要がある）。
pub fn git_offline(folder: &Path, args: &[&str]) -> Result<String, String> {
    let mut git = command(folder, args);
    // 2 つ目は、1 つ目を知らない古い git（2.39.3 など）のため。どこからも取らせない
    git.env("GIT_NO_LAZY_FETCH", "1").env("GIT_ALLOW_PROTOCOL", "");
    read(git).map(|out| text(&out))
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).trim_end().to_string()
}

fn read(mut git: Command) -> Result<Vec<u8>, String> {
    let out = git.output().map_err(|e| e.to_string())?;
    if out.status.success() { Ok(out.stdout) } else { Err(text(&out.stderr)) }
}

/// ファイルを並べて取り出すための引数（1 つずつの半分ほどの時間で済む）。利用者が数を決めていれば、そのまま。
pub fn parallel(folder: &Path) -> Vec<&'static str> {
    let chosen = git(folder, &["config", "--get", "checkout.workers"]).is_ok();
    if chosen { vec![] } else { vec!["-c", "checkout.workers=4"] }
}

/// `git hook run` のある版（2.36 から）か。
pub fn runs_hooks(folder: &Path) -> bool {
    let version = git(folder, &["version"]).unwrap_or_default();
    let mut numbers = version.split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse::<u32>().ok());
    (numbers.next(), numbers.next()) >= (Some(2), Some(36))
}

pub fn stopped(stop: &AtomicBool) -> bool {
    stop.load(Ordering::Relaxed)
}

/// 途中でやめられる `git`。`stop` が立つか、何も言わないまま `limit` を過ぎたら、やめさせて false。
/// `hear` には、標準エラーの 1 行ごと（進み具合は、同じ行に書き直すたび）が渡る。失敗したら、その終わりのほう。
pub fn git_until(
    folder: &Path,
    args: &[&str],
    stop: &AtomicBool,
    limit: Option<Duration>,
    mut hear: impl FnMut(&str),
) -> Result<bool, String> {
    let mut git = command(folder, args);
    // ssh などが、使っているターミナルや、出ていない画面で、答えを待ち続けないように。失敗する
    if std::env::var_os("SSH_ASKPASS").is_none() {
        git.env("SSH_ASKPASS", "/usr/bin/false").env("SSH_ASKPASS_REQUIRE", "force");
    }
    // 失敗の理由を、言葉で見分けられるように
    git.env("LC_ALL", "C");
    // グループを分けるのは、やめさせるときに、中で動かしたもの（フックや ssh）も、まとめて指すため
    git.process_group(0).stdout(Stdio::null()).stderr(Stdio::piped());
    let mut running = git.spawn().map_err(|e| e.to_string())?;
    let (tell, said) = channel();
    if let Some(errors) = running.stderr.take() {
        thread::spawn(move || {
            let mut line = vec![];
            for byte in BufReader::new(errors).bytes().map_while(Result::ok) {
                match byte {
                    b'\r' | b'\n' if tell.send(without_secrets(&text(&line))).is_err() => return,
                    b'\r' | b'\n' => line.clear(),
                    byte => line.push(byte),
                }
            }
            let _ = tell.send(without_secrets(&text(&line)));
        });
    }
    let mut last = VecDeque::new();
    let mut keep = |line: String| {
        hear(&line);
        last.push_back(line);
        if last.len() > REASON {
            last.pop_front();
        }
    };
    let mut heard = Instant::now();
    let status = loop {
        while let Ok(line) = said.try_recv() {
            heard = Instant::now();
            keep(line);
        }
        match running.try_wait().map_err(|e| e.to_string())? {
            Some(status) => break status,
            None if stopped(stop) || limit.is_some_and(|limit| heard.elapsed() > limit) => {
                end(&mut running);
                return Ok(false);
            }
            None => thread::sleep(LOOK),
        }
    };
    // 裏に残ったものが出力をつかんでいると、読み終わらない
    let end = Instant::now();
    while end.elapsed() < Duration::from_secs(1)
        && let Ok(line) = said.recv_timeout(Duration::from_millis(500))
    {
        keep(line);
    }
    if status.success() { Ok(true) } else { Err(format!("{status}: {}", Vec::from(last).join("\n").trim())) }
}

/// URL に書かれた、利用者の名前とパスワードを除く。
pub fn without_secrets(text: &str) -> String {
    let mut parts = text.split("://");
    let first = parts.next().unwrap_or_default().to_owned();
    parts.fold(first, |all, part| {
        let host = part.find(|c: char| c == '/' || c.is_whitespace() || "'\"".contains(c)).unwrap_or(part.len());
        let start = part[..host].rfind('@').map_or(0, |at| at + 1);
        all + "://" + &part[start..]
    })
}

/// やめさせて、終わるまで待つ。git が作りかけを片付けられるように、先に頼む。
fn end(running: &mut Child) {
    let group = format!("-{}", running.id());
    for signal in ["-TERM", "-KILL"] {
        let _ = Command::new("/bin/kill").args([signal, "--", &group]).output();
        let start = Instant::now();
        while start.elapsed() < ENDING {
            if !matches!(running.try_wait(), Ok(None)) {
                return;
            }
            thread::sleep(LOOK);
        }
    }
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
    names.find(|name| exists(folder, &tracked("origin", name)))
}

/// リモートのブランチの、手元に取ってある分。
pub fn tracked(remote: &str, branch: &str) -> String {
    format!("refs/remotes/{remote}/{branch}")
}

/// `origin/main` のような名前を、リモートとブランチに分ける。リモートでなければ None。
pub fn split(folder: &Path, name: &str) -> Option<(String, String)> {
    let remotes = git(folder, &["remote"]).ok()?;
    let mine = |remote: &str| Some((remote.to_owned(), name.strip_prefix(remote)?.strip_prefix('/')?.to_owned()));
    remotes.lines().filter_map(mine).find(|(_, branch)| !branch.is_empty())
}

/// リモートのブランチ 1 つの、最新のものを取る。取れたら true。
pub fn fetch(folder: &Path, remote: &str, branch: &str, stop: &AtomicBool) -> bool {
    let what = format!("+refs/heads/{branch}:{}", tracked(remote, branch));
    // 失敗の理由は、記録に残さない。リモートの URL に、秘密が書かれていることがある
    git_until(folder, &["fetch", "--quiet", "--no-tags", remote, &what], stop, Some(FETCH), |_| {}).unwrap_or(false)
}

/// どのリモートの、どのブランチも、最新のものを取る。取れたら true。リモートが無ければ、することが無い。
pub fn fetch_all(folder: &Path, stop: &AtomicBool) -> bool {
    git_until(folder, &["fetch", "--quiet", "--no-tags", "--all"], stop, Some(FETCH_ALL), |_| {}).unwrap_or(false)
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
