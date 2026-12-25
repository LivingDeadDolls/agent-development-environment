use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
    thread,
    time::{Duration, Instant},
};

use tempfile::TempDir;

use super::*;

/// 1 回コミットしたリポジトリ。
fn repository() -> (TempDir, PathBuf) {
    let root = tempfile::tempdir().unwrap();
    let web = root.path().canonicalize().unwrap().join("web");
    fs::create_dir(&web).unwrap();
    git(&web, &["init", "-q", "-b", "main"]);
    for (name, value) in [("user.name", "t"), ("user.email", "t@example.com"), ("commit.gpgsign", "false")] {
        git(&web, &["config", name, value]);
    }
    for name in ["a", "b", "c"] {
        fs::write(web.join(name), "1\n").unwrap();
    }
    git(&web, &["add", "."]);
    git(&web, &["commit", "-qm", "first"]);
    (root, web)
}

/// ふつうの git。
fn git(folder: &Path, args: &[&str]) -> String {
    let done = Command::new("git").arg("-C").arg(folder).args(args).output().unwrap();
    assert!(done.status.success(), "{args:?}: {}", String::from_utf8_lossy(&done.stderr));
    String::from_utf8(done.stdout).unwrap().trim_end().into()
}

fn script(at: &Path, body: &str) {
    fs::write(at, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(at, PermissionsExt::from_mode(0o755)).unwrap();
}

fn env() -> BTreeMap<String, String> {
    ["PATH", "HOME"].into_iter().filter_map(|name| Some((name.into(), std::env::var(name).ok()?))).collect()
}

/// 署名の付いたコミットを作り、ブランチを付ける。
fn sign(web: &Path) {
    let tree = git(web, &["rev-parse", "HEAD^{tree}"]);
    let who = "t <t@example.com> 1 +0000";
    let signature = "gpgsig -----BEGIN PGP SIGNATURE-----\n \n x\n -----END PGP SIGNATURE-----";
    let body = format!("tree {tree}\nauthor {who}\ncommitter {who}\n{signature}\n\nsigned\n");
    let made = Look::at(web).given(&["hash-object", "-t", "commit", "-w", "--stdin"], body.as_bytes()).unwrap();
    fs::write(web.join(".git/refs/heads/signed"), made).unwrap();
}

#[test]
fn nothing_the_repository_says_runs_while_only_looking() {
    let (root, web) = repository();
    sign(&web);
    let ran = root.path().join("ran");
    let trap = |name: &str| {
        let at = root.path().join(name);
        script(&at, &format!("echo {name} >> '{}'; cat", ran.display()));
        at.to_str().unwrap().to_owned()
    };
    let traps = [
        ("core.fsmonitor", "fsmonitor"),
        ("gpg.program", "gpg"),
        ("diff.external", "external"),
        ("diff.x.textconv", "textconv"),
        // -c では止められない名前
        ("filter.a=b.clean", "clean"),
    ];
    for (name, trap) in traps.map(|(name, own)| (name, trap(own))) {
        git(&web, &["config", name, &trap]);
    }
    git(&web, &["config", "filter.a=b.required", "true"]);
    git(&web, &["config", "log.showSignature", "true"]);
    // include した先と、worktree の設定に書いたもの
    fs::write(web.join(".git/more"), format!("[filter \"c\"]\n\tclean = {}\n", trap("included"))).unwrap();
    git(&web, &["config", "include.path", "more"]);
    git(&web, &["config", "extensions.worktreeConfig", "true"]);
    git(&web, &["config", "--worktree", "filter.d.clean", &trap("worktree")]);
    fs::write(web.join(".gitattributes"), "a filter=a=b\nb filter=c diff=x\nc filter=d\n").unwrap();
    fs::copy(trap("hook"), web.join(".git/hooks/post-index-change")).unwrap();
    // 大きさが同じなので、中身を比べないと、変わったか分からない
    let touch = || ["a", "b", "c"].map(|name| fs::write(web.join(name), "2\n").unwrap());

    let look = Look::at(&web);
    for args in [
        &["status", "--porcelain=v2", "-z"][..],
        &["diff-files", "-p", "--no-ext-diff", "--no-textconv"],
        &["diff-index", "-p", "--no-ext-diff", "--no-textconv", "HEAD"],
        &["diff-index", "--numstat", "--no-ext-diff", "--no-textconv", "HEAD"],
        &["blame", "--no-textconv", "--porcelain", "-L", "1,1", "--", "b"],
        &["log", "--format=%s", "signed"],
    ] {
        touch();
        assert!(!look.text(args).unwrap().is_empty(), "{args:?}");
        assert!(!ran.exists(), "{args:?} が動かした: {}", fs::read_to_string(&ran).unwrap());
    }
    // 仕掛けは、ふつうの git なら、どれも動く。fsmonitor の仕掛けは「何も変わっていない」と答えるので、続きでは切る
    let off = "core.fsmonitor=false";
    for args in
        [&["status"][..], &["-c", off, "diff", "b"], &["-c", off, "diff", "--no-ext-diff", "b"], &["log", "signed"]]
    {
        touch();
        let _ = Command::new("git").arg("-C").arg(&web).args(args).output().unwrap();
    }
    let said = fs::read_to_string(&ran).unwrap();
    let ran: BTreeSet<_> = said.lines().collect();
    let all = ["clean", "external", "fsmonitor", "gpg", "hook", "included", "textconv", "worktree"];
    assert_eq!(ran, all.into());
}

#[test]
fn a_long_answer_is_cut_and_a_failure_tells_what_was_said() {
    let (_root, web) = repository();
    let look = Look::at(&web);
    fs::write(web.join("big"), "x".repeat(3 << 20)).unwrap();
    git(&web, &["add", "."]);
    let (bytes, cut) = look.some(&["cat-file", "blob", ":big"], 1000).unwrap();
    assert_eq!((bytes.len(), cut), (1000, true));
    assert_eq!(look.some(&["cat-file", "blob", ":a"], 2).unwrap(), (b"1\n".to_vec(), false));
    assert!(look.text(&["cat-file", "blob", ":none"]).unwrap_err().contains("none"));
    // 大きい入力と大きい出力が、互いに待ち続けない
    let names = "none\n".repeat(200_000);
    let told = look.given(&["cat-file", "--batch-check"], names.as_bytes()).unwrap();
    assert_eq!(told.len(), "none missing\n".len() * 200_000);
}

#[test]
fn hooks_run_like_in_a_terminal_and_what_they_say_is_told() {
    let (_root, web) = repository();
    let hook = web.join(".git/hooks/pre-commit");
    let commit = |env: &BTreeMap<String, String>| {
        act(&web, env, &["commit", "-F", "-", "--allow-empty"], b"second", &Stop::default())
    };
    // * は、フックの中の git でも、いつもどおりに読まれる
    script(&hook, "echo \"$TOOL\" $(git ls-files '*'); echo no >&2; exit 1");
    let mut env = env();
    env.insert("TOOL".into(), "lint".into());
    let Err(Failure::Said(said)) = commit(&env) else { panic!() };
    assert!(said.contains("lint a b c") && said.contains("no"), "{said}");
    // 裏に残したものが、出力を持ったままでも、終わりを待たない
    script(&hook, "sleep 20 & echo $! > pid");
    let start = Instant::now();
    commit(&env).unwrap();
    assert!(start.elapsed() < Duration::from_secs(10));
    let _ = Command::new("kill").arg(fs::read_to_string(web.join("pid")).unwrap().trim()).status();
    assert_eq!(git(&web, &["log", "-1", "--format=%s"]), "second");
}

#[test]
fn a_running_command_stops_with_what_it_started() {
    let (_root, web) = repository();
    script(&web.join(".git/hooks/pre-commit"), "sleep 30 & echo $! > pid; wait");
    let stop = Stop::default();
    let running = {
        let (web, stop) = (web.clone(), stop.clone());
        thread::spawn(move || act(&web, &env(), &["commit", "-F", "-", "--allow-empty"], b"x", &stop))
    };
    let pid = || fs::read_to_string(web.join("pid")).unwrap_or_default();
    let end = Instant::now() + Duration::from_secs(10);
    let wait = |why: &str, done: &dyn Fn() -> bool| {
        while !done() {
            assert!(Instant::now() < end, "{why}");
            thread::sleep(Duration::from_millis(20));
        }
    };
    wait("フックが始まらない", &|| pid().ends_with('\n'));
    stop.stop();
    assert_eq!(running.join().unwrap(), Err(Failure::Stopped));
    let alive = || Command::new("kill").args(["-0", pid().trim()]).output().unwrap().status.success();
    wait("フックの中のものが残っている", &|| !alive());
    assert!(!web.join(".git/index.lock").exists());
    assert_eq!(act(&web, &env(), &["status"], b"", &stop), Err(Failure::Stopped), "続きも動かない");
}
