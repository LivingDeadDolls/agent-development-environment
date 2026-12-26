//! 本物の端末ホストに、打ち込まれたものを記録するシェルをつなぐ。

use std::{
    sync::{Arc, Mutex},
    thread,
};

use terminal::{OnExit, OnOutput, Pty, PtyError, PtyProcess, Size, Start};

use super::*;

#[derive(Clone, Default)]
struct Shell(Arc<Mutex<Vec<u8>>>);

impl Pty for Shell {
    fn spawn(&self, _: &Start, _: Size, out: OnOutput, _: OnExit) -> Result<Box<dyn PtyProcess>, PtyError> {
        out(b"$ ");
        Ok(Box::new(self.clone()))
    }
}

impl PtyProcess for Shell {
    fn write(&self, data: &[u8]) {
        self.0.lock().unwrap().extend_from_slice(data);
    }
    fn resize(&self, _: Size) {}
    // 文字を受け取った直後、Enter が届く前に、名前の分からないコマンドが始まる
    fn busy(&self) -> bool {
        self.0.lock().unwrap().ends_with(b"start")
    }
    fn command(&self) -> Option<String> {
        None
    }
    fn foreground(&self) -> Option<i32> {
        Some(10)
    }
}

#[test]
fn sending_only_when_idle_checks_before_text_and_again_before_enter() {
    let data = tempfile::tempdir().unwrap();
    let folder = data.path().join("terminals");
    std::fs::create_dir_all(&folder).unwrap();
    let shell = Shell::default();
    let typed = shell.0.clone();
    let host = thread::spawn(move || adapter_terminal_host::serve(&folder, Box::new(shell)));
    let core = Core::open(data.path(), "/no/such/program".into(), "".into());
    let since = Instant::now();
    while !core.terminals.reach() {
        assert!(!host.is_finished() && since.elapsed() < Duration::from_secs(10));
        thread::sleep(Duration::from_millis(5));
    }
    let project = core.add_project(data.path().to_str().unwrap()).unwrap();
    let task = core.add_task(project.id, "x", None).unwrap().task.id;
    let terminal = TerminalId { task, number: 1 };
    let tab = name(terminal);
    let send = |text| core.run("tab.send", json!({ "tab": tab, "text": text, "enter": true, "if-idle": true }));
    assert_eq!(send("one"), DONE);
    assert_eq!(send("start").unwrap_err().key, "error-tab-busy");
    assert_eq!(send("other").unwrap_err().key, "error-tab-busy");
    assert_eq!(*typed.lock().unwrap(), b"one\rstart");

    // 断ったときも離れる。元の番号では、もう打ち込めない
    let joined = core.join_terminal(terminal).unwrap();
    let refused = core.type_in(terminal, joined.listener, "two", Enter::No, true);
    assert_eq!(refused.unwrap_err().key, "error-tab-busy");
    core.terminals.write(joined.listener, b"left", false);
    // 条件を付けなければ、動いているプログラムにも送れる
    assert_eq!(core.run("tab.send", json!({ "tab": tab, "text": "stop", "enter": true })), DONE);
    assert_eq!(*typed.lock().unwrap(), b"one\rstartstop\r");

    // 待っている間にシェルが無くなっても、空いていると見なさない
    let joined = core.join_terminal(terminal).unwrap();
    core.terminals.close::<()>(terminal).unwrap();
    let gone = core.type_in(terminal, joined.listener, "late", Enter::Yes, true);
    assert_eq!(gone.unwrap_err().key, "error-tab-idle-unknown");
    core.terminals.find().unwrap().unwrap().stop().unwrap();
    host.join().unwrap();
}
