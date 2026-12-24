//! macOS の「クイックルック」で、文書を HTML か PDF に作り直す。

use std::{
    fs::read_dir,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread::sleep,
    time::{Duration, Instant},
};

/// これより長くかかったら、やめる
const LIMIT: Duration = Duration::from_secs(30);

/// `file` を作り直して `into` に置き、できたものを返す。失敗は、開発者向けの説明。
/// `qlmanage` は macOS に付いてくる確かめ用の道具で、窓は出さない（`-o`）。Word・Excel・PowerPoint・iWork などを読める。
pub fn preview(file: &Path, into: &Path) -> Result<PathBuf, String> {
    let mut made = Command::new("/usr/bin/qlmanage");
    made.args(["-p", "-o"]).arg(into).arg(file).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    let mut running = made.spawn().map_err(|e| e.to_string())?;
    let end = Instant::now() + LIMIT;
    while running.try_wait().map_err(|e| e.to_string())?.is_none() {
        if Instant::now() > end {
            let _ = running.kill();
            let _ = running.wait();
            return Err("qlmanage took too long".into());
        }
        sleep(Duration::from_millis(20));
    }
    // 終了コードは、作れなくても 0 になる。`<名前>.qlpreview/Preview.<種類>` を探す
    let inside = |folder: PathBuf| read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path());
    let named = |path: &PathBuf| path.file_stem().is_some_and(|name| name == "Preview");
    inside(into.into()).flat_map(inside).find(named).ok_or_else(|| "qlmanage made nothing".into())
}
