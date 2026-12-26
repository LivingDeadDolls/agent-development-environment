//! 本物の端末ホストに、打ち込まれたものを記録するシェルをつなぐ。

use std::{
    sync::{
        Arc, Mutex,
        mpsc::{Sender, channel},
    },
    thread,
};

use terminal::{OnExit, OnOutput, Pty, PtyError, PtyProcess, Size, Start};

use super::*;

#[derive(Clone)]
struct Shell {
    started: Sender<(OnOutput, OnExit)>,
    typed: Arc<Mutex<Vec<u8>>>,
}

impl Pty for Shell {
    fn spawn(&self, _: &Start, _: Size, out: OnOutput, exit: OnExit) -> Result<Box<dyn PtyProcess>, PtyError> {
        self.started.send((out, exit)).unwrap();
        Ok(Box::new(self.clone()))
    }
}

impl PtyProcess for Shell {
    fn write(&self, data: &[u8]) {
        self.typed.lock().unwrap().extend_from_slice(data);
    }
    fn resize(&self, _: Size) {}
    // 文字を受け取った直後、Enter が届く前に、名前の分からないコマンドが始まる
    fn busy(&self) -> bool {
        self.typed.lock().unwrap().ends_with(b"start")
    }
    fn command(&self) -> Option<String> {
        None
    }
    fn foreground(&self) -> Option<i32> {
        Some(10)
    }
}

fn with_tab(check: impl FnOnce(&Core, String, OnOutput, OnExit, &dyn Fn() -> Vec<u8>)) {
    let data = tempfile::tempdir().unwrap();
    let core = Core::open(data.path(), "/no/such/program".into(), "".into());
    let project = core.add_project(data.path().to_str().unwrap()).unwrap();
    let task = core.add_task(project.id, "a", None).unwrap().task.id;
    let folder = data.path().join("terminals");
    std::fs::create_dir_all(&folder).unwrap();
    let (started, shell) = channel();
    let typed = Arc::new(Mutex::new(vec![]));
    let pty = Shell { started, typed: typed.clone() };
    let host = thread::spawn(move || adapter_terminal_host::serve(&folder, Box::new(pty)));
    let since = Instant::now();
    while !core.terminals.reach() {
        assert!(!host.is_finished() && since.elapsed() < Duration::from_secs(10));
        thread::sleep(Duration::from_millis(10));
    }
    let tab = core.run("tab.open", json!({ "task": task })).unwrap();
    let (out, exit) = shell.try_recv().unwrap();
    check(&core, tab.as_str().unwrap().into(), out, exit, &|| typed.lock().unwrap().clone());
    core.stop_terminals(core.find_terminals().unwrap().unwrap()).unwrap();
    host.join().unwrap();
}

#[test]
fn sending_to_a_background_tab_waits_for_its_first_output_and_keeps_it_for_reading() {
    with_tab(|core, tab, out, exit, typed| {
        let task = core.terminal_tab(&tab).unwrap().task;
        core.run("task.archive", json!({ "task": task })).unwrap();
        let send = Send { tab: tab.clone(), text: "ls".into(), enter: false, if_idle: false };
        // 実時間には頼らず、待ちに入ったところで初めてシェルから出力する。
        let mut prompts = [b"".as_slice(), b"ready$ "].into_iter();
        core.send_to_tab(send, |_| out(prompts.next().unwrap())).unwrap();
        assert_eq!(prompts.len(), 0);
        assert_eq!(typed(), b"ls");
        // 打ちかけではまだ戻さず、Enter を押したときに一覧に戻す。
        core.bring_back(&[], &[]).unwrap();
        assert!(core.board().unwrap().tasks[0].archived.is_some());
        core.run("tab.send", json!({ "tab": tab, "text": "", "enter": true })).unwrap();
        assert_eq!(typed(), b"ls\r");
        core.bring_back(&[], &[]).unwrap();
        assert!(core.board().unwrap().tasks[0].archived.is_none());
        exit();
        let ended = core.run("tab.send", json!({ "tab": tab, "text": "again" })).unwrap_err();
        assert_eq!(ended.key, "error-tab-ended");
        assert_eq!(typed(), b"ls\r");
        assert_eq!(core.run("tab.read", json!({ "tab": tab })).unwrap(), "ready$");
    });
}

#[test]
fn sending_only_when_idle_checks_before_text_and_again_before_enter() {
    with_tab(|core, tab, out, _, typed| {
        out(b"$ ");
        let terminal = core.terminal_tab(&tab).unwrap();
        let send = |text| core.run("tab.send", json!({ "tab": tab, "text": text, "enter": true, "if-idle": true }));
        assert_eq!(send("one"), DONE);
        assert_eq!(send("start").unwrap_err().key, "error-tab-busy");
        assert_eq!(send("other").unwrap_err().key, "error-tab-busy");
        assert_eq!(typed(), b"one\rstart");

        // 断ったときも離れる。元の番号では、もう打ち込めない
        let joined = core.join_input(terminal).unwrap();
        let refused = core.type_in(terminal, joined.listener, "two", Enter::No, true);
        assert_eq!(refused.unwrap_err().key, "error-tab-busy");
        core.terminals.write(joined.listener, b"left", false);
        // 条件を付けなければ、動いているプログラムにも送れる
        assert_eq!(core.run("tab.send", json!({ "tab": tab, "text": "stop", "enter": true })), DONE);
        assert_eq!(typed(), b"one\rstartstop\r");

        // 待っている間にシェルが無くなっても、空いていると見なさない
        let joined = core.join_input(terminal).unwrap();
        core.terminals.close::<()>(terminal).unwrap();
        let gone = core.type_in(terminal, joined.listener, "late", Enter::Yes, true);
        assert_eq!(gone.unwrap_err().key, "error-tab-idle-unknown");
    });
}
