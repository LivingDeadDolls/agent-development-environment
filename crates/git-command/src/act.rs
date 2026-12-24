//! 利用者が頼んだことをする `git`。

use std::{
    collections::BTreeMap,
    io::{Read, Write},
    os::unix::process::CommandExt,
    path::Path,
    process::Stdio,
    sync::{Arc, Mutex, MutexGuard, PoisonError, mpsc::channel},
    thread,
    time::Duration,
};

use crate::command;

/// 終わるように頼んでから、止めるまでの時間。
const GRACE: Duration = Duration::from_secs(5);
/// 終わった後に、残りの出力を待つ時間。フックが裏に残したものが出力を持ったままだと、いつまでも終わらない。
const REST: Duration = Duration::from_millis(500);
/// 返す出力の、終わりからの長さ（バイト）。
const SAID: usize = 64 * 1024;

/// できなかった理由。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// 途中でやめた
    Stopped,
    /// `git` とフックが出したもの（標準出力と標準エラー出力）
    Said(String),
}

/// 動いている `git` を止める口。写したものも、同じものを止める。1 回止めたら、続きも動かない。
#[derive(Debug, Clone, Default)]
pub struct Stop(Arc<Mutex<State>>);

#[derive(Debug, Default)]
struct State {
    asked: bool,
    /// 動いているものの番号（中で動かしたものも含めた、まとまりの番号）
    group: Option<i32>,
}

impl Stop {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// 中で動かしたもの（フックなど）ごと、終わるように頼む。頼んでも終わらなければ、止める。
    pub fn stop(&self) {
        let mut state = self.state();
        state.asked = true;
        let Some(group) = state.group else { return };
        signal(group, libc::SIGTERM);
        let again = self.clone();
        thread::spawn(move || {
            thread::sleep(GRACE);
            if again.state().group == Some(group) {
                signal(group, libc::SIGKILL);
            }
        });
    }

    /// 同じものを止める口か。
    pub fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    pub fn stopped(&self) -> bool {
        self.state().asked
    }
}

fn signal(group: i32, signal: i32) {
    // SAFETY: 合図を送るだけ
    unsafe { libc::killpg(group, signal) };
}

/// 利用者が頼んだことを、`git` にさせる。フックも filter も、ターミナルで打ったときと同じように動く。
/// `env` は環境変数の全部で、フックが利用者の入れた道具を見つけられるように、シェルのものを渡す。返すのは、出したもの。
pub fn act(
    folder: &Path,
    env: &BTreeMap<String, String>,
    args: &[&str],
    input: &[u8],
    stop: &Stop,
) -> Result<String, Failure> {
    let failed = |e: std::io::Error| Failure::Said(e.to_string());
    let mut git = command(folder, Some(env));
    git.args(args);
    // コミットの文などを直すエディターは、開いても見えない。用意されている文のまま進める
    git.env("GIT_EDITOR", "true").env("GIT_SEQUENCE_EDITOR", "true");
    git.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    // 端末から切り離す（開発用の起動では、ssh などがそこでパスワードを聞いて、待ち続ける）。まとめて止められるようにもなる
    // SAFETY: fork の後に呼んでよいもの（async-signal-safe）だけを呼ぶ
    unsafe {
        git.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    let mut state = stop.state();
    if state.asked {
        return Err(Failure::Stopped);
    }
    let mut child = git.spawn().map_err(failed)?;
    state.group = Some(child.id() as i32);
    drop(state);

    let (input, stdin) = (input.to_owned(), child.stdin.take());
    thread::spawn(move || stdin.map(|mut stdin| stdin.write_all(&input)));
    let said = Arc::new(Mutex::new(vec![]));
    let (done, all_read) = channel::<()>();
    let out = child.stdout.take().map(|out| Box::new(out) as Box<dyn Read + Send>);
    let err = child.stderr.take().map(|err| Box::new(err) as Box<dyn Read + Send>);
    for mut from in [out, err].into_iter().flatten() {
        let (said, done) = (said.clone(), done.clone());
        thread::spawn(move || {
            let mut buffer = [0; 8192];
            while let Ok(n @ 1..) = from.read(&mut buffer) {
                let mut said = said.lock().unwrap_or_else(PoisonError::into_inner);
                said.extend_from_slice(&buffer[..n]);
                let over = said.len().saturating_sub(SAID);
                said.drain(..over);
            }
            drop(done);
        });
    }
    drop(done);
    let ended = child.wait();
    stop.state().group = None;
    // 送るものは無く、読み終えたら閉じる
    let _ = all_read.recv_timeout(REST);
    let said = std::mem::take(&mut *said.lock().unwrap_or_else(PoisonError::into_inner));
    let said = String::from_utf8_lossy(&said).trim_start_matches('\u{fffd}').trim().to_owned();
    match ended.map_err(failed)? {
        ended if ended.success() => Ok(said),
        _ if stop.stopped() => Err(Failure::Stopped),
        ended => Err(Failure::Said(if said.is_empty() { ended.to_string() } else { said })),
    }
}
