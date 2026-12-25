//! 契約の枠を使い切ったとき。戻る時刻を覚えておき、頼まれていれば、戻ってから続ける。

use serde_json::Value;

use super::{Due, Session, now};
use crate::{ChatError, acp, model::Quota};

/// 戻る時刻が分からないか、戻ったはずなのにまた断られたときに、待つ時間（秒）。この回数だけ試したら、やめる。
const WAITS: [i64; 3] = [2 * 60, 5 * 60, 15 * 60];
/// 戻る時刻ちょうどだと、まだ断られることがある（秒）。
const MARGIN: i64 = 20;

impl Session {
    /// 枠を使い切って、断られた。続けるように頼まれていたら、もう一度待つ。
    pub(super) fn ran_out(&mut self, error: &Value) {
        let before = self.chat.notes.quota.take();
        let resets = acp::time(&error["data"]["resetsAt"]);
        let tries = before.as_ref().map_or(0, |before| before.tries + 1);
        let auto = before.is_some_and(|before| before.auto) && (tries <= WAITS.len() || resets.is_some_and(later));
        let quota = Quota { resets, tries, auto, retry: None };
        let retry = auto.then(|| next(&quota));
        self.chat.notes.quota = Some(Quota { retry, ..quota });
        if !auto {
            self.due = Some(Due::RanOut);
        }
    }

    /// 枠が戻ったら続けるか、続けないか。
    pub fn wait_for_quota(&mut self, on: bool) -> Result<(), ChatError> {
        if self.busy() {
            return Err(ChatError::Busy);
        }
        let quota = self.chat.notes.quota.as_mut().ok_or(ChatError::Unable)?;
        (quota.auto, quota.retry) = (on, on.then(|| next(quota)));
        self.show();
        self.save().map_err(ChatError::Store)
    }

    /// 自動で続けるのをやめる。利用者が、自分で何かをした。
    pub(super) fn stop_waiting(&mut self) {
        if let Some(quota) = &mut self.chat.notes.quota {
            (quota.auto, quota.retry) = (false, None);
        }
    }

    /// 利用者が触らなくても、今すること。1 回だけ返す。
    pub fn take_due(&mut self) -> Option<Due> {
        if let Some(quota) = &mut self.chat.notes.quota
            && quota.retry.is_some_and(|at| !later(at))
        {
            quota.retry = None;
            self.unsaved = true;
            return Some(Due::GoOn);
        }
        self.due.take()
    }
}

fn later(at: i64) -> bool {
    at > now()
}

fn next(quota: &Quota) -> i64 {
    let soon = now() + WAITS[quota.tries.min(WAITS.len() - 1)];
    quota.resets.filter(|at| later(*at)).map_or(soon, |at| at + MARGIN)
}
