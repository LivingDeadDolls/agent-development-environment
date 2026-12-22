use std::{
    path::{Path, PathBuf},
    process::Command,
};

/// リポジトリのファイル 1 つ。`path` は一番上からの相対パス。
pub struct File {
    pub path: String,
    pub text: String,
}

pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// git が無視しない、文字として読めるファイルの全部（まだ add していないものも含む）。
pub fn files() -> Vec<File> {
    let out = Command::new("git")
        .args(["ls-files", "-z", "--cached", "--others", "--exclude-standard"])
        .current_dir(root())
        .output()
        .expect("git ls-files を実行できない");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout)
        .expect("パスが UTF-8 でない")
        .split_terminator('\0')
        // 画像と、消したがまだ add していないファイルは読めないので飛ばす
        .filter_map(|p| Some(File { path: p.into(), text: std::fs::read_to_string(root().join(p)).ok()? }))
        .collect()
}

pub fn is_test(path: &str) -> bool {
    path.contains("/tests/") || path.contains(".test.")
}
