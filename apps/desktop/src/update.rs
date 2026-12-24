//! 新しい版を見つけて、入れ替えて、開き直す。
//! 配布先と公開鍵は、配るビルドにだけ入れる（scripts/dist.mjs）。無いビルドでは、確かめに行かない。
//! 署名を確かめるのと、`.app` を一度に入れ替えるのは、Tauri の updater が行う。

use std::{
    io::ErrorKind,
    process::Command,
    sync::{Mutex, MutexGuard, OnceLock, PoisonError},
    time::Duration,
};

use app_core::{Core, phrases};
use kernel::Message;
use tauri::{
    AppHandle, Config, Manager,
    async_runtime::{spawn, spawn_blocking},
    ipc::Channel,
};
use tauri_plugin_updater::{Error, Update, UpdaterExt};

/// 相手から何も届かないときに、待つ時間。遅いだけの回線では切らないように、全部でかかる時間は決めない。
const SILENCE: Duration = Duration::from_secs(20);

/// 見つけた新しい版。
static FOUND: Mutex<Option<Update>> = Mutex::new(None);
/// ダウンロードを止める口。ダウンロードしている間だけある。
static STOP: Mutex<Option<Box<dyn FnOnce() + Send>>> = Mutex::new(None);
/// 入れ替えたので、終わるときに新しいほうを開く。値は、前に出すか。
static REOPEN: OnceLock<bool> = OnceLock::new();

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// 確かめられるビルドか。
pub fn possible(config: &Config) -> bool {
    config.plugins.0.contains_key("updater")
}

/// 今より新しい版。無ければ None。
pub async fn check(app: &AppHandle) -> Result<Option<String>, Message> {
    if !possible(app.config()) {
        return Ok(None);
    }
    let builder = app.updater_builder().configure_client(|c| c.connect_timeout(SILENCE).read_timeout(SILENCE));
    let found = builder.build().map_err(refused)?.check().await.map_err(refused)?;
    let version = found.as_ref().map(|update| update.version.clone());
    *lock(&FOUND) = found;
    Ok(version)
}

/// 見つけた版をダウンロードして入れ替え、開き直す。`progress` には、済んだ割合（%）を送る。
/// 途中でやめたら、何もしない。失敗したら、今のアプリのまま。
pub async fn install(app: AppHandle, progress: Channel<u64>) -> Result<(), Message> {
    let Some(update) = lock(&FOUND).clone() else { return Ok(()) };
    let download = spawn(async move {
        let (mut done, mut told) = (0, 0);
        let arrived = |bytes: usize, all: Option<u64>| {
            done += bytes as u64;
            let percent = all.map_or(0, |all| done * 100 / all.max(1));
            if std::mem::replace(&mut told, percent) != percent {
                // 送れないのは、画面がもう無いとき
                let _ = progress.send(percent);
            }
        };
        update.download(arrived, || {}).await.map(|bytes| (update, bytes))
    });
    let running = download.inner().abort_handle();
    *lock(&STOP) = Some(Box::new(move || running.abort()));
    let downloaded = download.await;
    // 口が無ければ、やめた後。ダウンロードが先に終わっていても、入れ替えない
    if lock(&STOP).take().is_none() {
        return Ok(());
    }
    let (update, bytes) = downloaded.expect("download panicked").map_err(refused)?;
    // 待つ間にほかのアプリへ移っていたら、前に出さない。入れ替えるときに、macOS がパスワードの画面を出すことがあるので、その前に見る
    let used = app.webview_windows().values().any(|window| window.is_focused().unwrap_or(false));
    spawn_blocking(move || update.install(bytes)).await.expect("install panicked").map_err(refused)?;
    let _ = REOPEN.set(used);
    app.exit(0);
    Ok(())
}

/// ダウンロードをやめる。入れ替え始めていたら、やめられない。
pub fn cancel() {
    if let Some(stop) = lock(&STOP).take() {
        stop();
    }
}

/// アプリが終わるときに呼ぶ。入れ替えた後なら、新しいほうを開く。画面はもう動かないので、2 つが同時に使うことはない。
/// 終わるのを待ってから開く役を残すと、macOS が、裏で動くことを許されていないアプリのものとして止めることがある。
pub fn reopen(app: &AppHandle) {
    let Some(front) = REOPEN.get() else { return };
    // 新しいほうが、一覧を開けるように（Tauri の `restart` は、持ったまま開く）
    app.state::<Core>().give_up_turn();
    let opened = std::env::current_exe().and_then(|program| {
        // <アプリ>.app/Contents/MacOS/<実行ファイル>
        let bundle = program.ancestors().nth(3).unwrap_or(&program);
        Command::new("/usr/bin/open").arg("-n").args((!front).then_some("-g")).arg(bundle).output()
    });
    if !opened.as_ref().is_ok_and(|output| output.status.success()) {
        log::error!("cannot open the new version: {opened:?}");
    }
}

fn refused(e: Error) -> Message {
    // {e} には、つながらなかった理由（名前を引けない、切れたなど）が入らない
    log::error!("could not update: {e}: {e:?}");
    match e {
        Error::Reqwest(_) | Error::Network(_) | Error::ReleaseNotFound => phrases::error_update_network(),
        Error::Minisign(_)
        | Error::Base64(_)
        | Error::SignatureUtf8(_)
        | Error::SignedVersionMismatch { .. }
        | Error::MissingSignedVersion => phrases::error_update_signature(),
        Error::Io(e) => match e.kind() {
            // .dmg の中か、ダウンロードした所から動かさずに開いたとき（macOS が、書き込めない所に写して開く）
            ErrorKind::ReadOnlyFilesystem => phrases::error_update_place(),
            ErrorKind::PermissionDenied => phrases::error_update_denied(),
            ErrorKind::StorageFull => phrases::error_store_full(),
            _ => phrases::error_update_failed(),
        },
        _ => phrases::error_update_failed(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 自分でビルドしたものが確かめに行くと、版が 0.0.0 なので、いつも配布したものに入れ替えようとする。
    #[test]
    fn only_a_build_that_knows_where_to_look_checks_for_updates() {
        let mut config: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let read = |config: &serde_json::Value| serde_json::from_value::<Config>(config.clone()).unwrap();
        assert!(!possible(&read(&config)));
        config["plugins"]["updater"] = serde_json::json!({ "pubkey": "x", "endpoints": [] });
        assert!(possible(&read(&config)));
    }

    #[test]
    fn each_failure_is_told_with_what_to_do_next() {
        let io = |kind: ErrorKind| Error::Io(kind.into());
        let mismatch = Error::SignedVersionMismatch { signed: "1.0.0".into(), announced: "2.0.0".into() };
        for (error, key) in [
            (Error::ReleaseNotFound, "error-update-network"),
            (Error::Network("404".into()), "error-update-network"),
            (mismatch, "error-update-signature"),
            (io(ErrorKind::ReadOnlyFilesystem), "error-update-place"),
            (io(ErrorKind::PermissionDenied), "error-update-denied"),
            (io(ErrorKind::StorageFull), "error-store-full"),
            (io(ErrorKind::Other), "error-update-failed"),
            (Error::UnsupportedArch, "error-update-failed"),
        ] {
            assert_eq!(refused(error).key, key);
        }
    }
}
