//! ホストを起動する。

use std::{
    fs::{self, DirBuilder, OpenOptions},
    io::{self, Write},
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicU32, Ordering},
};

/// 起動の仕方。
pub struct Launcher {
    /// ホストの実行ファイルの元と、引数（後ろに、ホストを置くフォルダが付く）
    pub program: PathBuf,
    pub argument: &'static str,
    /// ホストに渡す環境変数の名前
    pub environment: &'static [&'static str],
}

const LABEL: &str = "terminal-host.";

impl Launcher {
    /// launchd に起動してもらう。アプリの子にすると、フォルダを読む許可がアプリの元の場所に結び付き、
    /// アプリを更新した後に読めなくなることがある（Orca #13921）。
    pub fn launch(&self, folder: &Path) -> io::Result<()> {
        DirBuilder::new().recursive(true).mode(0o700).create(folder)?;
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let unique = format!("{}.{}", std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed));

        // 写したものを動かす。アプリを置き換えたり消したりしても、ホストが困らないように。
        // 上書きすると、同じファイルから動いている前のホストが落ちるので、名前を付け替える
        let program = folder.join("terminal-host");
        let copy = folder.join(format!("terminal-host.{unique}"));
        fs::copy(&self.program, &copy)?;
        fs::rename(&copy, &program)?;

        let job = folder.join(format!("{unique}.plist"));
        // 環境変数が入るので、ほかの利用者に読ませない
        let mut file = OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&job)?;
        file.write_all(self.job(&format!("{LABEL}{unique}"), &program, folder).as_bytes())?;
        let domain = format!("gui/{}", fs::metadata(folder)?.uid());
        let result = Command::new("/bin/launchctl").arg("bootstrap").arg(domain).arg(&job).output();
        let _ = fs::remove_file(&job);
        let output = result?;
        if output.status.success() {
            return Ok(());
        }
        Err(io::Error::other(format!("launchctl: {}", String::from_utf8_lossy(&output.stderr).trim())))
    }

    /// launchd に渡す設定。
    fn job(&self, label: &str, program: &Path, folder: &Path) -> String {
        let text = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
        let arguments: String = [&program.to_string_lossy(), self.argument, &folder.to_string_lossy()]
            .map(|a| format!("<string>{}</string>", text(a)))
            .concat();
        let environment: String = self
            .environment
            .iter()
            .filter_map(|name| Some(format!("<key>{name}</key><string>{}</string>", text(&std::env::var(name).ok()?))))
            .collect();
        // Interactive: 裏の仕事として遅くされないように
        // NumberOfFiles: launchd の既定は 256。シェル 1 つにファイルを 3 つ使うので、足さないと 82 個目から開けない
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>Label</key><string>{label}</string>
<key>ProgramArguments</key><array>{arguments}</array>
<key>EnvironmentVariables</key><dict>{environment}</dict>
<key>RunAtLoad</key><true/>
<key>ProcessType</key><string>Interactive</string>
<key>SoftResourceLimits</key><dict><key>NumberOfFiles</key><integer>4096</integer></dict>
</dict></plist>
"#
        )
    }
}

/// 終わるホストが、launchd に残る自分の登録を消す。
pub fn retire() {
    if let Ok(label) = std::env::var("XPC_SERVICE_NAME")
        && label.starts_with(LABEL)
    {
        let quiet = || Stdio::null();
        // 待たずに終わると、launchd が一緒に止めてしまう。待つ間に、自分も止められる
        let _ = Command::new("/bin/launchctl").arg("remove").arg(label).stdout(quiet()).stderr(quiet()).status();
    }
}
