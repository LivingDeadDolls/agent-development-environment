//! 本物のソケットを通して、知らせとセットアップの結果を確かめる。シェルだけを置き換える。

use std::{
    fs,
    process::{Child, Command},
    sync::mpsc::TryRecvError::{Disconnected, Empty},
    thread,
    time::Instant,
};

use terminal::{OnExit, OnOutput, Pty, PtyError, PtyProcess, Size};

use super::*;

struct Shell;

impl Pty for Shell {
    fn spawn(&self, start: &Start, _: Size, out: OnOutput, _: OnExit) -> Result<Box<dyn PtyProcess>, PtyError> {
        let state = match start.env[crate::TASK].as_str() {
            "3" => "done",
            "4" => "error",
            _ => "blocked",
        };
        out(format!("\x1b]7501;state={state}\x07").as_bytes());
        Ok(Box::new(Shell))
    }
}

impl PtyProcess for Shell {
    fn busy(&self) -> bool {
        true
    }
    fn command(&self) -> Option<String> {
        None
    }
    fn write(&self, _: &[u8]) {}
    fn resize(&self, _: Size) {}
}

struct Host(Child);

impl Host {
    fn start(data: &Path, core: &Core) -> Self {
        let folder = data.join("terminals");
        fs::create_dir_all(&folder).unwrap();
        let mut host = Self(
            Command::new(std::env::current_exe().unwrap())
                .arg("watch_across_host_changes")
                .env("TEST_WATCH_HOST", folder)
                .spawn()
                .unwrap(),
        );
        let since = Instant::now();
        while !core.terminals.reach() {
            assert!(host.0.try_wait().unwrap().is_none() && since.elapsed() < Duration::from_secs(10));
            thread::sleep(Duration::from_millis(5));
        }
        host
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn app(data: &Path, count: usize) -> Core {
    fs::write(data.join("config.toml"), "[notifications]\nactive='app'\nsound=false\nbadge=true\n").unwrap();
    let core = Core::open(data, "/no/such/program".into(), "".into());
    let project = core.add_project(data.to_str().unwrap()).unwrap();
    let tasks = format!(
        "WITH RECURSIVE n(i) AS (VALUES(1) UNION ALL SELECT i+1 FROM n WHERE i<{count})
         INSERT INTO tasks(id,project,title) SELECT i,{},'x' FROM n",
        project.id.0
    );
    assert!(Command::new("/usr/bin/sqlite3").arg(data.join("state.db")).arg(tasks).status().unwrap().success());
    core
}

#[test]
fn watch_across_host_changes() {
    if let Some(folder) = std::env::var_os("TEST_WATCH_HOST") {
        adapter_terminal_host::serve(Path::new(&folder), Box::new(Shell));
        return;
    }
    let data = tempfile::tempdir().unwrap();
    let core = app(data.path(), 150);
    let host = Host::start(data.path(), &core);
    let tab = |n| TerminalId { task: TaskId(n), number: 1 };
    let notices = Mutex::new(vec![]);
    let watch = || core.watch(true, |notice| notices.lock().unwrap().push(notice.id)).unwrap();
    assert_eq!(watch(), 0);
    core.start_behind(tab(2)).unwrap();
    assert_eq!((watch(), watch()), (1, 1));
    assert_eq!(*notices.lock().unwrap(), ["2.1"]);
    let before = core.terminals.running::<()>().unwrap();
    assert_eq!(before, [tab(2)]);

    // 元の接続が生きたまま、ソケットだけ消え、別のホストが同じ場所に現れる。
    let second = tempfile::tempdir().unwrap();
    let other = app(second.path(), 1);
    let _other = Host::start(second.path(), &other);
    other.start_behind(tab(1)).unwrap();
    let socket = data.path().join("terminals/socket");
    let saved = socket.with_file_name("saved");
    fs::rename(&socket, &saved).unwrap();
    assert_eq!(watch(), 1);
    fs::rename(second.path().join("terminals/socket"), &socket).unwrap();
    assert_eq!(core.terminals.running::<()>().unwrap(), [tab(1)]);

    // 一覧を調べた後に開いたタブ。結果を画面で見ていても、待っている相手には届ける。
    let wait = |id| {
        let (ended, end) = channel();
        core.setups.watched.lock().unwrap().insert(id, Watched { ended, idle: 0, most: STARTING });
        end
    };
    let setup = |id: TerminalId| {
        core.start_behind(id).unwrap();
        assert_eq!(core.pane_fronts(id.task, &[1], &[1])[0].status, None);
        wait(id)
    };
    let done = setup(tab(3));
    let failed = setup(tab(4));
    assert_eq!(core.panes_to_watch(core.board().unwrap(), &before), [tab(2), tab(3), tab(4)]);
    assert_eq!(watch(), 1);
    assert_eq!(done.try_recv(), Err(Disconnected));
    assert_eq!(failed.try_recv(), Ok(()));
    assert_eq!(failed.try_recv(), Err(Disconnected));
    fs::rename(&saved, &socket).unwrap();
    assert_eq!((watch(), watch()), (1, 1));
    assert_eq!(*notices.lock().unwrap(), ["2.1"]);

    // 接続が切れた回は、何も動いていないと数えない。
    let pending = wait(tab(2));
    assert_eq!(watch(), 1);
    drop(host);
    assert_eq!(core.fronts().unwrap(), None);
    for _ in 0..STARTED {
        assert_eq!(watch(), 0);
    }
    assert_eq!(pending.try_recv(), Err(Empty));
    let _again = Host::start(data.path(), &core);
    core.start_behind(tab(2)).unwrap();
    assert_eq!((watch(), watch()), (1, 1));
    assert_eq!(*notices.lock().unwrap(), ["2.1"]);

    // 本当に閉じて開き直したときは、新しい知らせが 1 回だけ出る。
    core.terminals.close::<()>(tab(2)).unwrap();
    for _ in 0..STARTED {
        assert_eq!(watch(), 0);
    }
    assert_eq!(pending.try_recv(), Ok(()));
    assert_eq!(pending.try_recv(), Err(Disconnected));
    core.start_behind(tab(2)).unwrap();
    assert_eq!((watch(), watch(), watch()), (1, 1, 1));
    assert_eq!(*notices.lock().unwrap(), ["2.1", "2.1"]);
}
