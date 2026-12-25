//! 動いているサーバー（待ち受けているポート）。ターミナルの中で動かしたものは、どのタブのものかも分かる。

use std::collections::HashMap;

use adapter_lsof::Listening;
use kernel::{Arg, Message};
use terminal::TerminalId;

use crate::{Core, errors::open_error, phrases};

/// サーバー 1 つ。子に分けて受けるものは、いくつものプロセスが、同じポートを受ける。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Server {
    pub port: u16,
    pub command: String,
    /// 動かしたタブ。このアプリの外のものなら None
    pub terminal: Option<TerminalId>,
    pub pids: Vec<i32>,
    addresses: Vec<String>,
}

/// この Mac の中からだけ届くアドレス。
fn is_loopback(address: &str) -> bool {
    address.starts_with("127.") || address == "[::1]"
}

impl Server {
    /// ブラウザで開く所。
    pub fn url(&self) -> String {
        let local = |address: &String| address == "*" || is_loopback(address);
        let elsewhere = self.addresses.first().filter(|_| !self.addresses.iter().any(local));
        format!("http://{}:{}", elsewhere.map_or("localhost", String::as_str), self.port)
    }

    /// ほかの機器からも届くか。
    pub fn is_shared(&self) -> bool {
        !self.addresses.iter().all(|address| is_loopback(address))
    }
}

/// 同じタブの、同じコマンドが、同じポートを受けているものは、1 つにまとめる。
fn together(
    listening: Vec<Listening>,
    command: impl Fn(i32) -> String,
    terminal: impl Fn(i32) -> Option<TerminalId>,
) -> Vec<Server> {
    let mut all: Vec<Server> = vec![];
    for Listening { port, pid, addresses } in listening {
        let (command, terminal) = (command(pid), terminal(pid));
        let same = |one: &&mut Server| (one.port, &one.command, one.terminal) == (port, &command, terminal);
        match all.iter_mut().find(same) {
            Some(one) => {
                one.pids.push(pid);
                one.addresses.extend(addresses);
            }
            None => all.push(Server { port, command, terminal, pids: vec![pid], addresses }),
        }
    }
    all
}

impl Core {
    /// 待ち受けているポートの順。
    pub(crate) fn servers(&self) -> Result<Vec<Server>, Message> {
        let listening = adapter_lsof::listening().map_err(|e| {
            log::error!("could not list the listening ports: {e}");
            phrases::error_servers()
        })?;
        // 前の版の端末ホストしかいないなど、ターミナルが分からなくても、ポートは見せる
        let terminals = self.terminals.running::<Message>().unwrap_or_default();
        let place = |terminal: TerminalId| {
            let front = self.terminals.front::<Message>(terminal).ok()?;
            Some((adapter_pty::terminal_of(front.foreground?)?, terminal))
        };
        let places: HashMap<_, _> = terminals.into_iter().filter_map(place).collect();
        let command = |pid| adapter_pty::command_name(pid).unwrap_or_default();
        Ok(together(listening, command, |pid| places.get(&adapter_pty::terminal_of(pid)?).copied()))
    }

    /// 止める。`pid` は、同じポートのもののうち、どれか。`force` でなければ、このアプリのターミナルの中のものだけ。
    pub(crate) fn stop_server(&self, port: u16, pid: Option<i32>, force: bool) -> Result<(), Message> {
        let number = || Arg::Text(port.to_string());
        let mut found = self.server(port, pid)?;
        if !force {
            found.retain(|server| server.terminal.is_some());
            if found.is_empty() {
                return Err(phrases::error_server_elsewhere(number()));
            }
        }
        for server in found {
            // ほかのアプリのもの（データベースなど）は、強制的には止めない
            if !adapter_lsof::stop(port, &server.pids, server.terminal.is_some()).unwrap_or_default() {
                return Err(phrases::error_server_stuck(number()));
            }
        }
        Ok(())
    }

    /// 既定のブラウザで開く。
    pub(crate) fn open_server(&self, port: u16, pid: Option<i32>) -> Result<(), Message> {
        let found = self.server(port, pid)?;
        // ターミナルの中のものが先
        let server = found.iter().max_by_key(|server| server.terminal.is_some());
        let url = server.map(Server::url).unwrap_or_default();
        self.links.open(&[], &url, |_| false).map_err(open_error)
    }

    /// このポートのもの。1 つも無ければ失敗。
    fn server(&self, port: u16, pid: Option<i32>) -> Result<Vec<Server>, Message> {
        let mut all = self.servers()?;
        all.retain(|server| server.port == port && pid.is_none_or(|pid| server.pids.contains(&pid)));
        if all.is_empty() { Err(phrases::error_server_unknown(Arg::Text(port.to_string()))) } else { Ok(all) }
    }
}

#[cfg(test)]
mod tests {
    use kernel::TaskId;

    use super::*;

    fn listening(port: u16, pid: i32, address: &str) -> Listening {
        Listening { port, pid, addresses: vec![address.into()] }
    }

    #[test]
    fn processes_of_one_server_are_one_and_a_port_shared_by_two_programs_stays_two() {
        let tab = TerminalId { task: TaskId(1), number: 2 };
        let all = [listening(5000, 1, "*"), listening(5000, 8, "127.0.0.1"), listening(5000, 9, "127.0.0.1")];
        let command = |pid| if pid == 1 { "ControlCenter" } else { "puma" }.to_owned();
        let servers = together(all.into(), command, |pid| (pid > 1).then_some(tab));
        let seen: Vec<_> = servers.iter().map(|s| (&*s.command, s.pids.len(), s.terminal, s.is_shared())).collect();
        assert_eq!(seen, [("ControlCenter", 1, None, true), ("puma", 2, Some(tab), false)]);
    }

    #[test]
    fn the_browser_is_sent_where_the_server_can_be_reached() {
        let url = |addresses: &[&str]| {
            let listening =
                Listening { port: 80, pid: 1, addresses: addresses.iter().map(|a| a.to_string()).collect() };
            together(vec![listening], |_| String::new(), |_| None)[0].url()
        };
        for local in [&["*"][..], &["127.0.0.1"], &["[::1]"], &["192.168.1.2", "127.0.0.1"]] {
            assert_eq!(url(local), "http://localhost:80", "{local:?}");
        }
        assert_eq!(url(&["192.168.1.2"]), "http://192.168.1.2:80");
        assert_eq!(url(&["[fe80::1]"]), "http://[fe80::1]:80");
    }
}
