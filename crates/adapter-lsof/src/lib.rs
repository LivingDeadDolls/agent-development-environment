//! 待ち受けているポート（開発サーバーなど）を、macOS の lsof に聞く。

use std::{
    collections::BTreeMap,
    io,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

/// 合図を送ってから、終わるのを待つ時間。越えたら、強制的に止める。
const GRACE: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 3 });

/// 1 つのプロセスが待ち受けているポート。子に分けて受けるサーバーでは、同じポートがいくつもある。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listening {
    pub port: u16,
    pub pid: i32,
    /// 待ち受けているアドレス。`*` は、この Mac のどのアドレスでも（ほかの機器からも届く）
    pub addresses: Vec<String>,
}

/// 待ち受けている TCP のポート。番号の順。
pub fn listening() -> io::Result<Vec<Listening>> {
    let mut lsof = Command::new("/usr/sbin/lsof");
    // -bw: つながらないネットワークのディスクがあっても、待たない
    lsof.args(["-bw", "-nP", "-iTCP", "-sTCP:LISTEN", "-Fn"]).stdin(Stdio::null()).stderr(Stdio::null());
    // 1 つも無いときと、調べられないプロセスがあるときも、終了コードは 1
    Ok(read(&String::from_utf8_lossy(&lsof.output()?.stdout)))
}

/// 1 行に 1 項目。`p` の後がプロセスの番号で、続く `n` の後が、それの待ち受けているアドレスとポート。
fn read(output: &str) -> Vec<Listening> {
    let mut found = BTreeMap::<(u16, i32), Vec<String>>::new();
    let mut now = None;
    for line in output.lines() {
        if let Some(pid) = line.strip_prefix('p') {
            now = pid.parse().ok();
        } else if let Some((address, port)) = line.strip_prefix('n').and_then(|name| name.rsplit_once(':'))
            && let (Ok(port), Some(pid)) = (port.parse(), now)
        {
            let addresses = found.entry((port, pid)).or_default();
            if !addresses.iter().any(|known| known == address) {
                addresses.push(address.into());
            }
        }
    }
    found.into_iter().map(|((port, pid), addresses)| Listening { port, pid, addresses }).collect()
}

/// `pids` のうち、このポートで待ち受けているものを止める。ポートが空いたら true。`force` なら、終わらないものを強制的に止める
/// （データを書いている途中かもしれないので、中身の分からないものには使わない）。
pub fn stop(port: u16, pids: &[i32], force: bool) -> io::Result<bool> {
    for signal in if force { &[libc::SIGTERM, libc::SIGKILL][..] } else { &[libc::SIGTERM] } {
        let start = Instant::now();
        let mut told = false;
        while start.elapsed() < GRACE {
            // 送る直前に確かめる。一覧を見た後で終わっていると、同じ番号が、別のプロセスに使い回されていることがある
            let left: Vec<_> = listening()?.into_iter().filter(|l| l.port == port && pids.contains(&l.pid)).collect();
            if left.is_empty() {
                return Ok(true);
            }
            if !told {
                for one in &left {
                    // SAFETY: 合図を送るだけ
                    unsafe { libc::kill(one.pid, *signal) };
                }
                told = true;
            }
            thread::sleep(Duration::from_millis(100));
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use std::{
        io::{BufRead, BufReader},
        net::TcpListener,
    };

    use super::*;

    #[test]
    fn a_port_is_listed_once_per_process_with_its_addresses() {
        let one = |port, pid, addresses: &[&str]| Listening {
            port,
            pid,
            addresses: addresses.iter().map(|a| a.to_string()).collect(),
        };
        let output = "p12\nf5\nn*:5173\nf6\nn*:5173\nf7\nn[::1]:80\np9\nf3\nn127.0.0.1:5173\nn[::1]:5173\nnodd\nn*:x\n";
        let expected = [one(80, 12, &["[::1]"]), one(5173, 9, &["127.0.0.1", "[::1]"]), one(5173, 12, &["*"])];
        assert_eq!(read(output), expected);
        assert_eq!(read(""), []);
    }

    #[test]
    fn what_this_process_listens_on_is_found() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let found = listening().unwrap().into_iter().find(|l| l.port == port).unwrap();
        assert_eq!((found.pid, found.addresses), (std::process::id() as i32, vec!["127.0.0.1".into()]));
        // 指していないプロセスは、止めない
        assert!(stop(port, &[1], true).unwrap());
        assert!(listening().unwrap().iter().any(|l| l.port == port));
    }

    /// 終わるように言っても聞かないもの。
    #[test]
    fn a_server_that_ignores_the_signal_is_stopped_all_the_same() {
        let script = "$SIG{TERM} = 'IGNORE'; use IO::Socket::INET; \
            my $s = IO::Socket::INET->new(LocalAddr => '127.0.0.1', LocalPort => 0, Listen => 1) or die; \
            $| = 1; print $s->sockport, \"\\n\"; sleep 60;";
        let mut server = Command::new("/usr/bin/perl").args(["-e", script]).stdout(Stdio::piped()).spawn().unwrap();
        let mut port = String::new();
        BufReader::new(server.stdout.take().unwrap()).read_line(&mut port).unwrap();
        let stop = |force| stop(port.trim().parse().unwrap(), &[server.id() as i32], force).unwrap();
        assert_eq!([stop(false), stop(true)], [false, true]);
        assert!(!server.wait().unwrap().success());
    }
}
