//! ホストを本物と同じように別のプロセスで動かして確かめる。

use std::{
    io::{Read, Write},
    os::unix::net::UnixStream,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, mpsc::channel},
    thread,
    time::{Duration, Instant},
};

use kernel::TaskId;
use terminal::{Front, Listener, OnExit, OnOutput, Output, Pty, PtyError, PtyProcess, Size, Start, TerminalId};

use crate::{
    Client, HostError, Launcher, serve,
    wire::{self, Hello},
};

const FIRST: TerminalId = TerminalId { task: TaskId(1), number: 1 };
const SECOND: TerminalId = TerminalId { task: TaskId(2), number: 1 };
const SIZE: Size = Size { cols: 80, rows: 24 };

/// 打たれたものをそのまま出すシェル。"later" は少し後に出し、"exit" で終わる。
struct Echo;
struct EchoProcess(Mutex<std::sync::mpsc::Sender<Vec<u8>>>);

impl Pty for Echo {
    fn spawn(&self, start: &Start, _: Size, out: OnOutput, exit: OnExit) -> Result<Box<dyn PtyProcess>, PtyError> {
        if start.folder == "/gone" {
            return Err(PtyError::FolderMissing("/gone".into()));
        }
        if start.folder == "/unreachable" {
            thread::sleep(Duration::from_secs(60));
        }
        let (input, typed) = channel::<Vec<u8>>();
        thread::spawn(move || {
            for data in typed.iter().take_while(|data| data != b"exit") {
                if data == b"later" {
                    thread::sleep(Duration::from_millis(300));
                }
                out(&data);
            }
            exit();
        });
        Ok(Box::new(EchoProcess(Mutex::new(input))))
    }
}

impl PtyProcess for EchoProcess {
    fn write(&self, data: &[u8]) {
        let _ = self.0.lock().unwrap().send(data.to_vec());
    }
    fn resize(&self, _: Size) {}
    fn busy(&self) -> bool {
        true
    }
    fn command(&self) -> Option<String> {
        Some("echo".into())
    }
}

/// ホストの本体。テストのプログラムを、この名前とフォルダを引数にして起動すると、ホストになる。
#[test]
fn host_process() {
    let folder = PathBuf::from(std::env::args().next_back().unwrap());
    if folder.join("terminal-host").exists() {
        serve(&folder, Box::new(Echo));
    }
}

fn launcher(program: PathBuf) -> Launcher {
    Launcher { program, argument: "tests::host_process", environment: &["HOME"], app: "test".into() }
}

fn client(folder: &Path, program: PathBuf) -> Client {
    Client::new(folder.into(), launcher(program))
}

/// ホストを置く所。終わるときに、残っているホストを止める。
struct Place {
    _root: tempfile::TempDir,
    folder: PathBuf,
}

impl Place {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        // ソケットのパスの上限（103 バイト）より長くする
        let folder = root.path().join("長い名前の<フォルダ> & ".repeat(4));
        Self { _root: root, folder }
    }

    fn client(&self) -> Client {
        client(&self.folder, std::env::current_exe().unwrap())
    }

    fn host_is_gone(&self) -> bool {
        std::fs::File::open(self.folder.join("lock")).unwrap().try_lock().is_ok()
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        if let Ok(Some(host)) = self.client().find() {
            let _ = host.stop();
        }
    }
}

fn until(done: impl Fn() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < Duration::from_secs(10), "timed out");
        thread::sleep(Duration::from_millis(5));
    }
}

/// 画面が、ちょうどこの内容になるまで待つ。
fn shows(seen: &Mutex<String>, text: &str) {
    let start = Instant::now();
    while *seen.lock().unwrap() != text {
        assert!(start.elapsed() < Duration::from_secs(10), "{text:?} にならない: {:?}", seen.lock().unwrap());
        thread::sleep(Duration::from_millis(5));
    }
}

fn new_screen() -> (Listener, Arc<Mutex<String>>) {
    let seen = Arc::new(Mutex::new(String::new()));
    let log = seen.clone();
    let text = |d: &[u8]| String::from_utf8(d.to_vec()).unwrap();
    let listener = move |o: Output| {
        *log.lock().unwrap() += &match o {
            Output::Redraw { seen, unseen } => format!("<{}|{}>", text(seen), text(unseen)),
            Output::Data(d) => text(d),
            Output::Exit => "<exit>".into(),
            Output::Lost => "<lost>".into(),
        }
    };
    (Box::new(listener), seen)
}

fn running(client: &Client) -> usize {
    client.find().unwrap().map_or(0, |host| host.running)
}

fn at(folder: &str) -> Start {
    Start { folder: folder.into(), ..Start::default() }
}

fn home() -> Result<Start, &'static str> {
    Ok(at("/w"))
}

#[test]
fn the_work_goes_on_while_no_app_is_connected() {
    let place = Place::new();
    let first = place.client();
    let (listener, seen) = new_screen();
    let screen = first.open(FIRST, home, SIZE, false, listener).unwrap();
    first.write(screen, b"one", false);
    shows(&seen, "<|>one");
    first.write(screen, b"later", false);
    drop(first);
    thread::sleep(Duration::from_millis(1500));

    let second = place.client();
    assert_eq!(running(&second), 1);
    assert_eq!(second.left_running(), Ok(vec![FIRST]));
    let (listener, seen) = new_screen();
    let screen = second.open::<()>(FIRST, || unreachable!("もう動いている"), SIZE, false, listener).unwrap();
    second.write(screen, b"!", false);
    shows(&seen, "<one|later>!");
    second.detach(screen, usize::MAX);
    second.write(screen, b"unwatched", false);
    second.close::<()>(FIRST).unwrap();
    until(|| running(&second) == 0);
    assert_eq!(*seen.lock().unwrap(), "<one|later>!");
}

#[test]
fn joining_without_a_screen_keeps_the_size_and_what_nobody_has_seen() {
    let place = Place::new();
    let app = place.client();
    let size = Size { cols: 91, rows: 7 };
    // 起動していなければ、起動する
    let (screen, started) = app.join(SECOND, home, new_screen().0).unwrap();
    assert_eq!(started, SIZE);
    app.write(screen, b"behind", false);
    app.detach(screen, 0);
    let screen = app.open(FIRST, home, size, false, new_screen().0).unwrap();
    app.write(screen, b"one", false);
    until(|| {
        let (listener, seen) = new_screen();
        let (joined, now) = app.join::<()>(FIRST, || unreachable!("もう動いている"), listener).unwrap();
        app.detach(joined, 0);
        assert_eq!(now, size);
        seen.lock().unwrap().contains("one")
    });
    let (listener, seen) = new_screen();
    app.open(SECOND, home, SIZE, false, listener).unwrap();
    shows(&seen, "<|behind>");
}

#[test]
fn what_is_shown_as_output_reaches_every_screen_and_stays() {
    let place = Place::new();
    let (app, other) = (place.client(), place.client());
    let ((listener, seen), (behind, unseen)) = (new_screen(), new_screen());
    let screen = app.open(FIRST, home, SIZE, false, listener).unwrap();
    other.open(FIRST, home, SIZE, false, behind).unwrap();
    app.write(screen, b"one", false);
    for seen in [&seen, &unseen] {
        shows(seen, "<|>one");
    }
    assert_eq!(app.show::<()>(FIRST, "\x1b[<u".into()), Ok(true));
    for seen in [&seen, &unseen] {
        shows(seen, "<|>one\x1b[<u");
    }
    // 出力を足せない、前の版のホストのときのもの
    app.show_here(FIRST, "here");
    app.show_here(SECOND, "elsewhere");
    shows(&seen, "<|>one\x1b[<uhere");
    let (listener, again) = new_screen();
    app.open::<()>(FIRST, || unreachable!("もう動いている"), SIZE, false, listener).unwrap();
    shows(&again, "<one\x1b[<u|>");
    assert_eq!(*unseen.lock().unwrap(), "<|>one\x1b[<u");
    // シェルが無ければ、何もしない
    assert_eq!(app.show::<()>(SECOND, "x".into()), Ok(true));
}

#[test]
fn joining_to_type_gets_no_replay_even_for_a_long_log_but_hears_an_early_exit() {
    let place = Place::new();
    let app = place.client();
    let (listener, seen) = new_screen();
    let (input, ready) = app.join_input(FIRST, home, listener).unwrap();
    assert!(!ready);
    assert_eq!(*seen.lock().unwrap(), "");
    app.write(input, b"\x1b[6n", false);
    app.detach(input, 0);
    let join = || {
        let (listener, seen) = new_screen();
        let (id, ready) = app.join_input::<()>(FIRST, || unreachable!(), listener).unwrap();
        app.detach(id, 0);
        (ready, seen.lock().unwrap().clone())
    };
    until(|| join().0);
    assert_eq!(join(), (true, String::new()));
    let (listener, seen) = new_screen();
    let screen = app.open(FIRST, home, SIZE, false, listener).unwrap();
    shows(&seen, "<|\x1b[6n>");
    let size = Size { cols: 91, rows: 7 };
    app.resize(screen, size);
    let log = "x".repeat(1024 * 1024 + 1);
    app.write(screen, log.as_bytes(), false);
    until(|| seen.lock().unwrap().ends_with(&log));
    assert_eq!(join(), (true, String::new()));
    let (listener, seen) = new_screen();
    let (read, now) = app.join(FIRST, home, listener).unwrap();
    assert_eq!(now, size);
    assert!(seen.lock().unwrap().contains(&"x".repeat(1024 * 1024)));
    app.detach(read, 0);
    app.write(screen, b"exit", false);
    until(|| running(&app) == 0);
    assert_eq!(join(), (true, "<exit>".into()));
}

#[test]
fn typing_uses_an_old_hosts_redraw_only_if_the_host_answers() {
    let place = Place::new();
    let listener = unix_socket::listen(&place.folder).unwrap();
    let hosts = thread::spawn(move || {
        let connect = || {
            let (mut stream, _) = listener.accept().unwrap();
            Hello { protocol: wire::PROTOCOL, running: 1 }.send(&mut stream).unwrap();
            stream.read_exact(&mut [0]).unwrap();
            stream.write_all(&wire::frame(&[FIRST], &[])).unwrap();
            stream
        };
        let open = |stream: &mut UnixStream, body: Option<&[u8]>| {
            let (request, _) = wire::read(stream).unwrap();
            let wire::Request::Open { screen, keep: true, input_only: true, .. } = request else { panic!() };
            if let Some(body) = body {
                let redraw = wire::Reply::Redraw { screen, seen: 0 };
                stream.write_all(&wire::frame(&redraw, &[body])).unwrap();
            }
            screen
        };
        let answer = |stream: &mut UnixStream, screen| {
            let opened = serde_json::json!({"Opened":{"screen":screen, "result":{"Ok":null}}});
            stream.write_all(&wire::frame(&opened, &[])).unwrap();
            assert!(matches!(wire::read(stream).unwrap().0, wire::Request::Detach { .. }));
        };
        let mut old = connect();
        for body in [b"".as_slice(), b"$ "] {
            let screen = open(&mut old, Some(body));
            answer(&mut old, screen);
        }
        // 描き直しの後で切れた。つなぎ直した先はまだ何も出しておらず、描き直しも送らない。
        open(&mut old, Some(b"old"));
        drop(old);
        let mut new = connect();
        let screen = open(&mut new, None);
        answer(&mut new, screen);
    });
    let app = place.client();
    for expected in [false, true, false] {
        let (id, ready) = app.join_input(FIRST, home, Box::new(|_| {})).unwrap();
        assert_eq!(ready, expected);
        app.detach(id, 0);
    }
    hosts.join().unwrap();
}

#[test]
fn joining_does_not_undo_a_resize_made_meanwhile() {
    let place = Place::new();
    let app = place.client();
    let screen = app.open(FIRST, home, SIZE, false, new_screen().0).unwrap();
    let join = || {
        let (joined, now) = app.join::<()>(FIRST, || unreachable!("もう動いている"), new_screen().0).unwrap();
        app.detach(joined, 0);
        now
    };
    for n in 0..500 {
        let size = Size { cols: 40 + n % 100, rows: 10 + n % 30 };
        thread::scope(|scope| {
            scope.spawn(join);
            thread::sleep(Duration::from_micros((n * 7 % 300).into()));
            app.resize(screen, size);
        });
        assert_eq!(join(), size);
    }
}

#[test]
fn a_removed_socket_comes_back_with_the_shells() {
    let place = Place::new();
    let app = place.client();
    app.open(FIRST, home, SIZE, false, new_screen().0).unwrap();
    drop(app);
    std::fs::remove_file(place.folder.join("socket")).unwrap();
    let app = place.client();
    until(|| running(&app) == 1);
}

#[test]
fn a_removed_folder_does_not_stop_what_an_app_is_using() {
    let place = Place::new();
    let app = place.client();
    let (listener, seen) = new_screen();
    let screen = app.open(FIRST, home, SIZE, false, listener).unwrap();
    let lock = std::fs::File::open(place.folder.join("lock")).unwrap();
    std::fs::remove_dir_all(&place.folder).unwrap();
    // ホストが見に来る間隔（1 秒）より長く待つ
    thread::sleep(Duration::from_millis(2500));
    app.write(screen, b"still", false);
    shows(&seen, "<|>still");
    drop(app);
    until(|| lock.try_lock().is_ok());
}

#[test]
fn a_task_can_be_closed_before_anything_is_opened() {
    let place = Place::new();
    place.client().open(FIRST, home, SIZE, false, new_screen().0).unwrap();
    let app = place.client();
    app.close::<()>(SECOND).unwrap();
    assert_eq!(running(&app), 1);
    app.close::<()>(FIRST).unwrap();
    until(|| running(&app) == 0);
}

#[test]
fn a_removed_task_takes_all_its_terminals_and_busy_ones_can_be_asked_about() {
    let place = Place::new();
    let app = place.client();
    let idle = Front::default();
    let echo = Front { busy: true, command: Some("echo".into()), ..Front::default() };
    assert_eq!((app.front::<()>(FIRST), app.running::<()>()), (Ok(idle.clone()), Ok(vec![])), "ホストがいない");
    let another = TerminalId { number: 2, ..FIRST };
    let unknown = TerminalId { number: 9, ..FIRST };
    assert_eq!(app.fronts(&[FIRST, another], &[]), None);
    for id in [FIRST, another, SECOND] {
        app.open(id, home, SIZE, false, new_screen().0).unwrap();
    }
    assert_eq!(app.running::<()>(), Ok(vec![FIRST, another, SECOND]));
    assert_eq!(app.front::<()>(another), Ok(echo.clone()));
    assert_eq!(app.front::<()>(unknown), Ok(idle.clone()));
    assert_eq!(app.fronts(&[unknown, another], &[]), Some(vec![idle.clone(), echo]));
    app.close_tasks(&[TaskId(1)]);
    until(|| app.running::<()>() == Ok(vec![SECOND]));
    assert_eq!(app.front::<()>(another), Ok(idle));
}

#[test]
fn reasons_for_not_opening_reach_the_app() {
    let place = Place::new();
    let broken = client(&place.folder, "/no/such/program".into());
    assert!(matches!(broken.open(FIRST, home, SIZE, false, new_screen().0), Err(HostError::Lost(_))));
    // いなければ、起動せずに済ませる
    broken.close::<()>(FIRST).unwrap();
    assert!(broken.find().unwrap().is_none());
    let app = place.client();
    let open = |folder: Result<&str, &'static str>| app.open(FIRST, || folder.map(at), SIZE, false, new_screen().0);
    assert_eq!(open(Ok("/gone")), Err(HostError::Pty(PtyError::FolderMissing("/gone".into()))));
    assert_eq!(open(Err("no database")), Err(HostError::Folder("no database")));
    assert!(open(Ok("/w")).is_ok());
}

#[test]
fn watching_never_combines_shells_from_two_connections() {
    let place = Place::new();
    let app = place.client();
    let narrow = |opened| opened > 0;
    assert_eq!(app.watch_fronts(narrow, |_| unreachable!()), None);
    let open = |id| app.open(id, home, SIZE, false, new_screen().0).unwrap();
    open(FIRST);
    let direct = app.watch_fronts(
        |_| false,
        |running| {
            assert!(running.is_empty());
            vec![FIRST]
        },
    );
    assert!(direct.unwrap()[0].1.busy);

    // 動いているものを調べた直後に、1 つ閉じて、別の 1 つが始まる。
    let ended = app.watch_fronts(narrow, |running| {
        assert_eq!(running, [FIRST]);
        app.close::<()>(FIRST).unwrap();
        open(SECOND);
        running.to_vec()
    });
    assert_eq!(ended, Some(vec![(FIRST, Front::default())]));

    // 今度は調べている途中で接続ごと替わる。古い一覧で新しい相手に聞かない。
    let lost = app.watch_fronts(narrow, |running| {
        assert_eq!(running, [SECOND]);
        app.find().unwrap().unwrap().stop().unwrap();
        until(|| app.fronts(&[], &[]).is_none());
        open(FIRST);
        running.to_vec()
    });
    assert_eq!(lost, None);
    let fronts = app.watch_fronts(narrow, |running| running.to_vec()).unwrap();
    assert_eq!(fronts.len(), 1);
    assert_eq!(fronts[0].0, FIRST);
    assert!(fronts[0].1.busy);
}

#[test]
fn a_stopped_host_ends_every_screen_and_the_next_one_can_start() {
    let place = Place::new();
    let app = place.client();
    let (listener, seen) = new_screen();
    app.open(FIRST, home, SIZE, false, listener).unwrap();
    place.client().find().unwrap().unwrap().stop().unwrap();
    shows(&seen, "<|><exit>");
    let (listener, seen) = new_screen();
    let screen = app.open(FIRST, home, SIZE, false, listener).unwrap();
    app.write(screen, b"again", false);
    shows(&seen, "<|>again");
}

#[test]
fn screens_taken_off_before_stopping_do_not_hear_the_end() {
    let place = Place::new();
    let app = place.client();
    let (listener, seen) = new_screen();
    app.open(FIRST, home, SIZE, false, listener).unwrap();
    app.detach_all();
    app.find().unwrap().unwrap().stop().unwrap();
    until(|| place.host_is_gone());
    // 切れたことが届くのを待つ
    thread::sleep(Duration::from_millis(200));
    assert_eq!(*seen.lock().unwrap(), "<|>");
}

#[test]
fn an_unused_host_goes_away_by_itself() {
    let place = Place::new();
    let app = place.client();
    let screen = app.open(FIRST, home, SIZE, false, new_screen().0).unwrap();
    app.write(screen, b"exit", false);
    until(|| running(&app) == 0);
    thread::sleep(Duration::from_millis(1500));
    assert!(!place.host_is_gone(), "アプリがつながっている間は残る");
    drop(app);
    until(|| place.host_is_gone());
}

#[test]
fn only_one_host_runs_per_folder() {
    let place = Place::new();
    let app = place.client();
    app.open(FIRST, home, SIZE, false, new_screen().0).unwrap();
    // 2 つ目は、何もせずに戻り、launchd の登録も残さない
    launcher(std::env::current_exe().unwrap()).launch(&place.folder).unwrap();
    thread::sleep(Duration::from_secs(3));
    let ours = format!("\tterminal-host.{}.", std::process::id());
    until(|| {
        let list = std::process::Command::new("/bin/launchctl").arg("list").output().unwrap().stdout;
        // 番号が - のものは、もう終わっている
        !String::from_utf8(list).unwrap().lines().any(|l| l.starts_with("-\t") && l.contains(&ours))
    });
    serve(&place.folder, Box::new(Echo));
    assert_eq!(running(&app), 1);
}

#[test]
fn a_host_of_another_version_is_only_stopped_when_told_to() {
    let place = Place::new();
    let listener = unix_socket::listen(&place.folder).unwrap();
    let old = thread::spawn(move || {
        let mut answers = vec![];
        for (stream, running) in listener.incoming().zip([2, 2, 0]) {
            let mut stream = stream.unwrap();
            Hello { protocol: wire::PROTOCOL + 1, running }.send(&mut stream).unwrap();
            let mut answer = vec![];
            let _ = stream.take(1).read_to_end(&mut answer);
            answers.push(answer);
        }
        answers
    });
    let app = place.client();
    let open = || app.open(FIRST, home, SIZE, false, new_screen().0);
    assert_eq!(open(), Err(HostError::OtherVersion { running: 2 }));
    app.replace().unwrap();
    // 何も動いていなければ、自分で終わるのを待って入れ替わる
    open().unwrap();
    assert_eq!(old.join().unwrap(), [vec![], vec![wire::STOP], vec![]]);
    assert_eq!(running(&app), 1);
}

#[test]
fn a_host_left_by_an_earlier_app_is_renewed_only_when_nothing_would_be_lost() {
    let place = Place::new();
    let app = place.client();
    app.open(FIRST, home, SIZE, false, new_screen().0).unwrap();
    let another = place.folder.with_file_name("another");
    std::fs::write(&another, "another build").unwrap();
    let (same, updated) = (place.client(), client(&place.folder, another));
    same.renew().unwrap();
    // このテストのシェルはプロセスではないので、何かが動いているかを確かめられない
    updated.renew().unwrap();
    assert_eq!(running(&app), 1);
    app.close::<()>(FIRST).unwrap();
    same.renew().unwrap();
    assert!(app.find().unwrap().is_some(), "同じ版");
    app.renew().unwrap();
    updated.renew().unwrap();
    assert!(app.find().unwrap().is_none());
}

#[test]
fn only_the_host_that_was_refused_is_replaced() {
    let place = Place::new();
    let listener = unix_socket::listen(&place.folder).unwrap();
    let app = place.client();
    let refused = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        Hello { protocol: wire::PROTOCOL + 1, running: 1 }.send(&mut stream).unwrap();
        stream
    });
    assert_eq!(app.open(FIRST, home, SIZE, false, new_screen().0), Err(HostError::OtherVersion { running: 1 }));
    refused.join().unwrap();
    // 断られた相手はもう終わり、別のアプリが次のホストで作業を始めている
    let other = place.client();
    other.open(FIRST, home, SIZE, false, new_screen().0).unwrap();
    app.replace().unwrap();
    assert_eq!(running(&other), 1);
}

#[test]
fn nothing_opens_between_pausing_and_stopping() {
    let place = Place::new();
    let app = place.client();
    let (began, begin) = channel();
    thread::scope(|scope| {
        let app = &app;
        scope.spawn(move || {
            let folder = || {
                began.send(()).unwrap();
                thread::sleep(Duration::from_millis(300));
                home()
            };
            app.open(FIRST, folder, SIZE, false, new_screen().0).unwrap();
        });
        begin.recv().unwrap();
        let paused = app.pause().unwrap();
        assert_eq!(running(app), 1, "開いている途中だったものも数える");
        let late = scope.spawn(|| app.open(SECOND, home, SIZE, false, new_screen().0));
        thread::sleep(Duration::from_millis(200));
        assert_eq!(running(app), 1);
        drop(paused);
        late.join().unwrap().unwrap();
        assert_eq!(running(app), 2);
    });
}

#[test]
fn a_folder_that_never_answers_does_not_keep_the_others_from_being_stopped() {
    let place = Place::new();
    let app = place.client();
    app.open(FIRST, home, SIZE, false, new_screen().0).unwrap();
    thread::scope(|scope| {
        let stuck = scope.spawn(|| {
            let unreachable = || Ok::<_, &str>(at("/unreachable"));
            app.open(SECOND, unreachable, SIZE, false, new_screen().0)
        });
        until(|| running(&app) == 2);
        let _paused = app.pause().unwrap();
        app.find().unwrap().unwrap().stop().unwrap();
        assert!(matches!(stuck.join().unwrap(), Err(HostError::Lost(_))));
    });
    assert_eq!(running(&app), 0);
}

#[test]
fn a_task_removed_by_any_app_while_its_shell_is_starting_leaves_nothing_behind() {
    let place = Place::new();
    let (app, other) = (place.client(), place.client());
    let folder = || {
        // フォルダを引いた直後に、別のアプリで消される
        other.close::<()>(FIRST).unwrap();
        thread::sleep(Duration::from_millis(100));
        home()
    };
    app.open(FIRST, folder, SIZE, false, new_screen().0).unwrap();
    until(|| running(&app) == 0);
}

#[test]
fn a_screen_that_vanished_while_opening_does_not_take_the_output() {
    let place = Place::new();
    let app = place.client();
    let vanish = || {
        app.detach_all();
        home()
    };
    assert!(app.open(FIRST, vanish, SIZE, false, new_screen().0).is_err());
    assert_eq!(running(&app), 0, "つなぎ直さない");
    let (listener, seen) = new_screen();
    let screen = app.open(FIRST, home, SIZE, false, listener).unwrap();
    app.write(screen, b"hello", false);
    shows(&seen, "<|>hello");
}

#[test]
fn a_silent_host_is_not_mistaken_for_no_host() {
    let place = Place::new();
    let silent = unix_socket::listen(&place.folder).unwrap();
    let app = place.client();
    assert!(matches!(app.ready::<()>(), Err(HostError::Lost(_))));
    drop(silent);
    assert!(app.find().unwrap().is_none());
}

#[test]
fn a_refused_host_can_still_finish_by_itself() {
    let place = Place::new();
    let listener = unix_socket::listen(&place.folder).unwrap();
    let app = place.client();
    thread::scope(|scope| {
        let old = scope.spawn(|| {
            let (mut stream, _) = listener.accept().unwrap();
            Hello { protocol: wire::PROTOCOL + 1, running: 1 }.send(&mut stream).unwrap();
            // アプリが切るまで返らない。切らないと、このホストは「使われている」まま
            stream.read(&mut [0]).unwrap()
        });
        assert_eq!(app.open(FIRST, home, SIZE, false, new_screen().0), Err(HostError::OtherVersion { running: 1 }));
        assert_eq!(old.join().unwrap(), 0);
    });
}
