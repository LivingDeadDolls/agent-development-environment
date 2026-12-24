//! タブの中の仕事が終わるのを待つ。`tab wait` と、続きの出力の読み方。

use std::time::{Duration, Instant};

use kernel::{Arg, Message};
use serde::Deserialize;
use serde_json::Value;
use terminal::{Front, Size, Status, TerminalId};

use super::Ask;
use crate::{Core, errors::host_error, phrases};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Wait {
    tab: String,
    /// 出力に、この文字が出たら終わる
    text: Option<String>,
    /// `text` を探し始める所（`tab mark` の値）
    #[serde(default)]
    since: usize,
    /// 出力が、この秒数だけ止まったら終わる
    quiet: Option<u32>,
    /// 諦めるまでの秒数
    timeout: Option<u32>,
}

/// 様子を見る間隔。
const EVERY: Duration = Duration::from_millis(250);
/// これだけ同じ様子が続いたら、本当とみなす。コマンドの始まる前や合間と、エージェントが次の作業に移るときに、一瞬だけ終わって見える。
const SETTLED: Duration = Duration::from_secs(2);
/// 何も書かなかったときに、諦めるまで。
const PATIENCE: u32 = 600;
/// 探す文字が、2 回に分かれて届いても見つかるように、覚えておく量（バイト）。
const KEPT: usize = 64 * 1024;

/// 手が空いていれば、その様子（`tab wait` が出すもの）。まだ動いていれば None。
fn rest(front: &Front) -> Option<&'static str> {
    // 前の版のホストは、知らせてくるものかどうかを言わないので、状態があれば信じる
    let reports = front.reports || (front.output == 0 && front.status.is_some());
    // 前に終わったものの結果が残っていても、今動いているものが終わったのではない
    if front.busy && !reports {
        return None;
    }
    match front.status {
        Some(Status::Working) => None,
        Some(Status::Blocked) => Some("blocked"),
        Some(Status::Done) => Some("done"),
        Some(Status::Error) => Some("error"),
        None => Some("idle"),
    }
}

impl Core {
    /// 出た量が `since` になった後の出力と、端末の大きさと、続きを聞くときの `since`。
    pub(super) fn output_since(&self, terminal: TerminalId, since: usize) -> Result<(Vec<u8>, Size, usize), Message> {
        let now = self.terminals.front(terminal).map_err(host_error)?.output;
        // 起動し直したシェルは、0 から数え直している
        let since = if since > now { 0 } else { since };
        let joined = self.join_terminal(terminal, Some(since))?;
        self.terminals.detach(joined.listener, 0);
        // 多すぎて、もう捨てられた分があれば、足しても届かない
        let next = (since + joined.output.len()).max(now);
        Ok((joined.output, joined.size, next))
    }

    pub(super) fn wait(&self, ask: Ask) -> Result<Value, Message> {
        let Wait { tab, text, mut since, quiet, timeout } = ask.read()?;
        let (start, limit) = (Instant::now(), Duration::from_secs(timeout.unwrap_or(PATIENCE).into()));
        let (mut resting, mut output, mut tail) = ((None, start), (None, start), vec![]);
        loop {
            // 待っている間に、閉じられることがある
            let terminal = self.terminal_tab(&tab)?;
            let front = self.terminals.front(terminal).map_err(host_error)?;
            if output.0 != Some(front.output) {
                output = (Some(front.output), Instant::now());
            }
            // 出た量を言わない前の版のホストには、毎回聞く
            if let Some(text) = &text
                && (front.output == 0 || front.output > since)
            {
                let (more, size, next) = self.output_since(terminal, since)?;
                tail.extend(more);
                if terminal::text(&tail, size, Some(usize::MAX)).contains(text) {
                    return Ok("text".into());
                }
                tail.drain(..tail.len().saturating_sub(KEPT));
                since = next;
            }
            let now = rest(&front);
            if resting.0 != now {
                resting = (now, Instant::now());
            }
            if let Some(state) = now.filter(|_| resting.1.elapsed() >= SETTLED) {
                return Ok(state.into());
            }
            if quiet.is_some_and(|quiet| output.1.elapsed() >= Duration::from_secs(quiet.into())) {
                return Ok("quiet".into());
            }
            if start.elapsed() >= limit {
                return Err(phrases::error_tab_wait(Arg::Number(limit.as_secs() as i64), Arg::Text(tab)));
            }
            std::thread::sleep(EVERY);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn work_ends_when_the_command_ends_or_when_it_says_so() {
        let state = |busy, reports, status| rest(&Front { busy, reports, status, output: 9, ..Front::default() });
        assert_eq!(state(false, false, None), Some("idle"));
        assert_eq!(state(true, false, None), None, "何も知らせないものは、終わるまで");
        assert_eq!(state(true, true, None), Some("idle"));
        assert_eq!(state(true, true, Some(Status::Working)), None);
        assert_eq!(state(true, true, Some(Status::Blocked)), Some("blocked"));
        assert_eq!(state(false, false, Some(Status::Done)), Some("done"));
        assert_eq!(state(true, false, Some(Status::Done)), None, "前に終わったものの結果");
        let old = |status| rest(&Front { busy: true, status, ..Front::default() });
        assert_eq!([old(Some(Status::Error)), old(None)], [Some("error"), None], "前の版のホスト");
    }
}
