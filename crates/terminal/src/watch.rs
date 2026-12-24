//! 中のプログラムの状態の変化を、いつ利用者に知らせるか。

use std::collections::BTreeMap;

use crate::{Status, TerminalId};

/// 状態と、その説明と、それまでに変わった回数。
pub type Said = (Status, Option<String>, u32);

#[derive(Default)]
pub struct Watch {
    /// 前に見たものと、もう知らせたか（知らせなくてよいと決めたか）。まだ 1 度も見ていなければ None
    known: Option<BTreeMap<TerminalId, (Said, bool)>>,
}

/// 前に見たときからの違い。
#[derive(Debug, Default, PartialEq, Eq)]
pub struct News {
    /// 知らせるもの
    pub new: Vec<TerminalId>,
    /// 知らせたが、もう古いもの
    pub gone: Vec<TerminalId>,
}

/// 同じ知らせか。結果は、説明が後から付いても同じ。
fn same(a: &Said, b: &Said) -> bool {
    a.0 == b.0 && a.2 == b.2 && (a.0.is_result() || a.1 == b.1)
}

impl Watch {
    /// 続けて呼ぶ。`now` は、利用者を待っているか、結果の出たもの。`seen` は、利用者が見ているもの。
    /// 続けて 2 回同じだったものだけを知らせる（作業の途中で、一瞬だけ「完了」になるプログラムがある）。
    pub fn step(&mut self, now: impl IntoIterator<Item = (TerminalId, Said)>, seen: &[TerminalId]) -> News {
        let before = self.known.take();
        let mut news = News::default();
        let mut known = BTreeMap::new();
        for (id, said) in now {
            let same = before.as_ref().and_then(|before| before.get(&id)).filter(|(last, _)| same(last, &said));
            // アプリを開く前から出ていたものは、知らせない
            let mut told = before.is_none() || seen.contains(&id) || same.is_some_and(|(_, told)| *told);
            if !told && same.is_some() {
                news.new.push(id);
                told = true;
            }
            known.insert(id, (said, told));
        }
        let gone = |(id, (said, told)): (TerminalId, (Said, bool))| {
            (told && known.get(&id).is_none_or(|(now, _)| !same(now, &said))).then_some(id)
        };
        news.gone = before.into_iter().flatten().filter_map(gone).collect();
        self.known = Some(known);
        news
    }
}

#[cfg(test)]
mod tests {
    use kernel::TaskId;

    use super::*;

    const A: TerminalId = TerminalId { task: TaskId(1), number: 1 };
    const B: TerminalId = TerminalId { task: TaskId(1), number: 2 };

    #[test]
    fn a_change_is_told_once_after_it_has_settled() {
        let mut watch = Watch::default();
        let blocked = |text: &str| (A, (Status::Blocked, Some(text.to_owned()), 0));
        let done = |id| (id, (Status::Done, None, 0));
        let told = |new: &[TerminalId], gone: &[TerminalId]| News { new: new.into(), gone: gone.into() };
        assert_eq!(watch.step([done(B)], &[]), told(&[], &[]), "開く前からのもの");
        assert_eq!(watch.step([done(B), blocked("x")], &[]), told(&[], &[]));
        assert_eq!(watch.step([done(B), blocked("x")], &[]), told(&[A], &[]));
        assert_eq!(watch.step([blocked("x")], &[]), told(&[], &[B]));
        // 答えた後の、次の確認
        assert_eq!(watch.step([blocked("y")], &[]), told(&[], &[A]));
        assert_eq!(watch.step([blocked("y")], &[]), told(&[A], &[]));
        // 要約が後から付いた完了
        let summed = (B, (Status::Done, Some("z".into()), 0));
        assert_eq!(watch.step([done(B)], &[]), told(&[], &[A]));
        assert_eq!(watch.step([done(B)], &[]), told(&[B], &[]));
        assert_eq!(watch.step([summed.clone()], &[]), told(&[], &[]));
        assert_eq!(watch.step([blocked("y")], &[]), told(&[], &[B]));
        assert_eq!(watch.step([blocked("y")], &[]), told(&[A], &[]));
        // 一瞬だけの完了
        assert_eq!(watch.step([done(A)], &[]), told(&[], &[A]));
        assert_eq!(watch.step([], &[]), told(&[], &[]));
    }

    #[test]
    fn what_the_user_is_looking_at_is_not_told_even_after_looking_away() {
        let mut watch = Watch::default();
        watch.step([], &[]);
        let now = |changes| [(A, (Status::Blocked, None, changes))];
        for seen in [&[A][..], &[A], &[], &[]] {
            assert_eq!(watch.step(now(1), seen).new, []);
        }
        // 答えた後すぐに、同じ確認をもう一度求めた（間の「作業中」は、見に来る間に過ぎた）
        assert_eq!([watch.step(now(3), &[]).new, watch.step(now(3), &[]).new], [vec![], vec![A]]);
    }
}
