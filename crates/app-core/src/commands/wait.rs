//! タブの中の仕事が終わるのを待つ。`tab wait` と、続きの出力の読み方。

use std::{
    sync::PoisonError,
    time::{Duration, Instant},
};

use kernel::Message;
use serde::Deserialize;
use serde_json::Value;
use terminal::{Front, Size, Status, TerminalId};

use super::Ask;
use crate::{Core, errors::host_error};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Wait {
    tab: String,
    /// 出力に、この文字が出たら終わる
    text: Option<String>,
    /// `text` を探し始める所（`tab mark` の値）。無ければ、最後に `tab send` で打ち込む前の所
    since: Option<usize>,
    /// 出力が、この秒数だけ止まったら終わる
    quiet: Option<u32>,
    /// 諦めるまでの秒数
    seconds: Option<u32>,
}

/// 様子を見る間隔。
const EVERY: Duration = Duration::from_millis(250);
/// これだけ同じ様子が続いたら、本当とみなす。コマンドの始まる前や合間と、エージェントが次の作業に移るときに、一瞬だけ終わって見える。
const SETTLED: Duration = Duration::from_secs(2);
/// 打つのを待っているかを言わないシェルでは、長めに見る。起動の途中と、シェルの中だけで動いているもの（`wait` など）を、見分けられない。
const UNSURE: Duration = Duration::from_secs(5);
/// 何も書かなかったときに、諦めるまで。
const PATIENCE: u32 = 600;
/// 探す文字が、2 回に分かれて届いても見つかるように、覚えておく量（バイト）。
const KEPT: usize = 64 * 1024;

/// 手が空いていれば、その様子（`tab wait` が出すもの）。まだ動いていれば None。
fn rest(front: &Front) -> Option<&'static str> {
    // 前の版のホストは、知らせてくるものかどうかを言わない。状態を知らせたことがあれば、そうみなす
    let old = front.output == 0;
    let reports = front.reports || (old && (front.status.is_some() || front.changes > 0));
    // 前に終わったものの結果が残っていても、今動いているもの（シェルの中だけのものも）が終わったのではない
    let running = if front.busy { !reports } else { front.prompt == Some(false) };
    if running {
        return None;
    }
    // 利用者が見て消えた結果も、そのコマンドが動いている間は、そのコマンドのもの
    match front.status.or(front.result.filter(|_| front.busy)) {
        Some(Status::Working) => None,
        Some(Status::Blocked) => Some("blocked"),
        Some(Status::Done) => Some("done"),
        Some(Status::Error) => Some("error"),
        None => Some("idle"),
    }
}

/// 途中から受け取った出力の文字。頭に何かを置くのは、中のプログラムが出した「大きさが変わった印」のまねを、`terminal::text` が
/// 本物とみなさないように（本物は、いつも一番初めにある）。まねの大きさで画面を作ると、メモリを使い切る。
pub(super) fn text_after(output: &[u8], size: Size, lines: Option<usize>) -> String {
    terminal::text(&[b"\x1b[m", output].concat(), size, Some(lines.unwrap_or(usize::MAX)))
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
        let Wait { tab, text, since, quiet, seconds } = ask.read()?;
        let (start, limit) = (Instant::now(), Duration::from_secs(seconds.unwrap_or(PATIENCE).into()));
        let typed = self.typing.lock().unwrap_or_else(PoisonError::into_inner).get(&self.terminal_tab(&tab)?).cloned();
        let mut since = since.unwrap_or(typed.as_ref().map_or(0, |(at, _)| *at));
        // 打ち込んだ文字も、シェルが画面に出す。まだ動いていないのに、その中の文字に当たらないように、1 度だけ除く
        let echo = typed.filter(|(at, _)| *at >= since).map(|(_, text)| text.trim_matches(char::is_control).to_owned());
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
                if text_after(&tail, size, None).replacen(echo.as_deref().unwrap_or_default(), "", 1).contains(text) {
                    return Ok("text".into());
                }
                tail.drain(..tail.len().saturating_sub(KEPT));
                since = next;
            }
            let now = rest(&front);
            if resting.0 != now {
                resting = (now, Instant::now());
            }
            let unsure = !front.busy && front.output > 0 && front.prompt.is_none();
            if let Some(state) = now.filter(|_| resting.1.elapsed() >= if unsure { UNSURE } else { SETTLED }) {
                return Ok(state.into());
            }
            // 出た量が分からなければ（前の版のホスト）、止まったかも分からない
            let still = |quiet: u32| front.output > 0 && output.1.elapsed() >= Duration::from_secs(quiet.into());
            if quiet.is_some_and(still) {
                return Ok("quiet".into());
            }
            if start.elapsed() >= limit {
                return Ok("working".into());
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
        let shell = |prompt| rest(&Front { prompt, output: 9, ..Front::default() });
        assert_eq!([shell(Some(true)), shell(Some(false)), shell(None)], [Some("idle"), None, Some("idle")]);
        let seen =
            |busy| rest(&Front { busy, reports: busy, result: Some(Status::Error), output: 9, ..Front::default() });
        assert_eq!([seen(true), seen(false)], [Some("error"), Some("idle")], "利用者が見て、印は消えている");
        let old = |status, changes| rest(&Front { busy: true, status, changes, ..Front::default() });
        assert_eq!([old(Some(Status::Error), 1), old(None, 2), old(None, 0)], [Some("error"), Some("idle"), None]);
    }

    #[test]
    fn a_forged_change_of_size_is_only_text() {
        let size = Size { cols: 20, rows: 3 };
        let forged = b"\x1b]7999;65535;65535;1\x07a\r\nb".repeat(3);
        assert_eq!(text_after(&forged, size, None), "a\nba\nba\nb");
        assert_eq!(text_after(b"1\r\n2\r\n3\r\n4\r\n5", size, Some(2)), "4\n5");
    }
}
