//! 長いパスに置いた Unix ソケット。

use std::{
    fs::DirBuilder,
    io,
    os::unix::{
        fs::DirBuilderExt,
        net::{UnixListener, UnixStream},
    },
    path::Path,
    sync::atomic::{AtomicU32, Ordering},
};

const NAME: &str = "socket";

/// `folder` の中のソケットを開く。前のものが残っていれば、置き換える。フォルダには、ほかの利用者を入れない。
pub fn listen(folder: &Path) -> io::Result<UnixListener> {
    DirBuilder::new().recursive(true).mode(0o700).create(folder)?;
    let _ = std::fs::remove_file(folder.join(NAME));
    through_short_path(folder, |path| UnixListener::bind(path))
}

/// `folder` の中のソケットにつなぐ。
pub fn connect(folder: &Path) -> io::Result<UnixStream> {
    // 短い名前のリンクを作れないのを、ソケットが無いのと取り違えないように、先に見る
    std::fs::symlink_metadata(folder.join(NAME))?;
    through_short_path(folder, |path| UnixStream::connect(path))
}

/// ソケットのパスは 103 バイトまでなので、短い名前のリンクを通して使う。
pub fn through_short_path<T>(folder: &Path, act: impl FnOnce(&Path) -> io::Result<T>) -> io::Result<T> {
    // 長くなければ、そのまま使う。TMPDIR が無い・長い・書けない所（隔離された環境など）からも、つなげるように
    let path = folder.join(NAME);
    if path.as_os_str().len() <= 103 {
        return act(&path);
    }
    static COUNT: AtomicU32 = AtomicU32::new(0);
    // macOS の一時フォルダは、ほかの利用者が書けない
    let name = format!("socket-{}-{}", std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed));
    let link = std::env::temp_dir().join(name);
    let _ = std::fs::remove_file(&link);
    // NotFound のまま返すと、相手がいないように見える
    std::os::unix::fs::symlink(folder, &link).map_err(io::Error::other)?;
    let result = act(&link.join(NAME));
    let _ = std::fs::remove_file(&link);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_socket_in_a_long_folder_can_be_replaced_and_connected_to() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("長い名前のフォルダ".repeat(5));
        assert_eq!(connect(&folder).unwrap_err().kind(), io::ErrorKind::NotFound);
        drop(listen(&folder).unwrap());
        assert_eq!(connect(&folder).unwrap_err().kind(), io::ErrorKind::ConnectionRefused);
        let _listener = listen(&folder).unwrap();
        connect(&folder).unwrap();
    }
}
