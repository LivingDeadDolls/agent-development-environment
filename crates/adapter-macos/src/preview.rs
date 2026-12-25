//! macOS に付いてくる道具で、文書を HTML か PDF に作り直す。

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
/// Word・Excel・PowerPoint・iWork などは、クイックルックの確かめ用の道具（`qlmanage`）に頼む。窓は出さない（`-o`）。
/// RTF と ODT は、クイックルックでは HTML にならないので、`textutil` に頼む。
pub fn preview(file: &Path, into: &Path) -> Result<PathBuf, String> {
    let text = file.extension().is_some_and(|kind| ["rtf", "odt"].iter().any(|one| kind.eq_ignore_ascii_case(one)));
    let page = into.join("Preview.html");
    let mut made = Command::new(if text { "/usr/bin/textutil" } else { "/usr/bin/qlmanage" });
    if text {
        made.args(["-convert", "html", "-encoding", "UTF-8", "-output"]).arg(&page);
    } else {
        made.args(["-p", "-o"]).arg(into);
    }
    made.arg(file).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    let mut running = made.spawn().map_err(|e| e.to_string())?;
    let end = Instant::now() + LIMIT;
    while running.try_wait().map_err(|e| e.to_string())?.is_none() {
        if Instant::now() > end {
            let _ = running.kill();
            let _ = running.wait();
            return Err("it took too long".into());
        }
        sleep(Duration::from_millis(20));
    }
    if page.exists() {
        return Ok(page);
    }
    // 終了コードは、作れなくても 0 になる。`<名前>.qlpreview/Preview.<種類>` を探す。url は、元の場所を書いただけのもの
    let inside = |folder: PathBuf| read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path());
    let named = |path: &PathBuf| {
        path.file_stem().is_some_and(|name| name == "Preview") && path.extension().is_some_and(|kind| kind != "url")
    };
    inside(into.into()).flat_map(inside).find(named).ok_or_else(|| "nothing was made".into())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn a_rich_text_becomes_a_page() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("文書.RTF");
        fs::write(&file, r"{\rtf1\ansi {\b bold} \u26085?}").unwrap();
        let page = fs::read_to_string(preview(&file, folder.path()).unwrap()).unwrap();
        assert!(page.contains("<b>bold</b>") && page.contains('日'), "{page}");
    }
}
