//! 端末の中のプロセスが使っている、CPU とメモリ。
#![expect(deprecated, reason = "mach_timebase_info のためだけに、別の crate を足さない")]

use std::time::Duration;

/// 端末を指定して、そこにいるプロセスを並べる（sys/proc_info.h の PROC_TTY_ONLY。libc に無い）
const BY_TERMINAL: u32 = 3;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Usage {
    /// 使っているメモリ（バイト）。macOS のアクティビティモニタと同じ数え方
    pub memory: u64,
    /// 今までに使った CPU の時間
    pub cpu: Duration,
}

/// プロセスグループ（`Front::foreground`）と同じ端末にいる、プロセスの合計。ほかの利用者のもの（sudo など）は入らない。
pub fn usage(group: i32) -> Usage {
    let Some(terminal) = crate::terminal_of(group) else { return Usage::default() };
    let pids = crate::listed(|to, size| {
        // SAFETY: 渡した大きさまでしか書かれない
        unsafe { libc::proc_listpids(BY_TERMINAL, terminal, to, size) };
    });
    pids.into_iter()
        .filter_map(of)
        .fold(Usage::default(), |all, one| Usage { memory: all.memory + one.memory, cpu: all.cpu + one.cpu })
}

fn of(pid: i32) -> Option<Usage> {
    // SAFETY: 0 で埋めてよい型で、決まった大きさまでしか書かれない
    let mut info: libc::rusage_info_v0 = unsafe { std::mem::zeroed() };
    let read = unsafe { libc::proc_pid_rusage(pid, libc::RUSAGE_INFO_V0, (&raw mut info).cast()) };
    let mut base = libc::mach_timebase_info { numer: 0, denom: 0 };
    // SAFETY: 渡した所にだけ書かれる
    unsafe { libc::mach_timebase_info(&raw mut base) };
    // 時間は、CPU の刻みの数で届く（Apple のチップでは、1 ナノ秒ではない）
    let ticks = u128::from(info.ri_user_time) + u128::from(info.ri_system_time);
    let time = ticks * u128::from(base.numer) / u128::from(base.denom.max(1));
    let cpu = Duration::from_nanos(time.try_into().unwrap_or(u64::MAX));
    (read == 0).then_some(Usage { memory: info.ri_phys_footprint, cpu })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_time_is_in_real_seconds_and_the_memory_in_bytes() {
        let used = || {
            // SAFETY: 0 で埋めてよい型で、決まった大きさまでしか書かれない
            let mut now: libc::rusage = unsafe { std::mem::zeroed() };
            unsafe { libc::getrusage(libc::RUSAGE_SELF, &raw mut now) };
            let of = |time: libc::timeval| Duration::new(time.tv_sec as u64, time.tv_usec as u32 * 1000);
            of(now.ru_utime) + of(now.ru_stime)
        };
        let block = vec![1u8; 64 << 20];
        while used() < Duration::from_millis(300) {
            std::hint::black_box(block.iter().map(|&b| u64::from(b)).sum::<u64>());
        }
        let (before, now, after) = (used(), of(std::process::id() as i32).unwrap(), used());
        // OS が 2 つを合わせる時期が違うので、少しずれる
        let slack = Duration::from_millis(100);
        assert!(before < now.cpu + slack && now.cpu < after + slack, "{before:?} {now:?} {after:?}");
        assert!(now.memory > block.len() as u64, "{now:?}");
    }
}
