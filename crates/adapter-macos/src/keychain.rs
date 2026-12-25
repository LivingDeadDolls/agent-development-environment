//! 鍵やパスワードを、macOS のキーチェーンに置く。
//!
//! 読み書きは `security` に任せる。アプリが自分で置くと、更新で署名が変わるたびに、読んでよいかを聞く画面が出る。

use std::{
    io::Write,
    process::{Command, Stdio},
};

use base64::{Engine, engine::general_purpose::STANDARD};

/// `security -i` が 1 行として読む長さ（バイト）。超えた分は、次のコマンドとして読まれ、鍵の一部が理由に出る。
const LINE: usize = 4000;

/// キーチェーンの中の、このアプリの置き場所。
pub struct Keychain {
    /// ほかのアプリのものとの見分け。試験用のアプリと普段のアプリでも違う
    service: String,
    /// 本物のキーチェーンに触らないための、試験用のホーム
    #[cfg(test)]
    home: std::path::PathBuf,
}

impl Keychain {
    pub fn new(service: &str) -> Self {
        Self {
            service: plain(service),
            #[cfg(test)]
            home: std::path::PathBuf::new(),
        }
    }

    fn security(&self) -> Command {
        #[allow(unused_mut)]
        let mut security = Command::new("/usr/bin/security");
        #[cfg(test)]
        security.env("HOME", &self.home);
        security
    }

    /// `name` で置く。もうあれば、置き換える。できなければ、`security` の言った理由。
    pub fn keep(&self, name: &str, secret: &str) -> Result<(), String> {
        // そのまま置くと、記号は区切りとして読まれ、日本語は 16 進数で返る
        let kept = STANDARD.encode(secret);
        let line = format!("add-generic-password -U -s {} -a {} -w {kept}\n", self.service, plain(name));
        if line.len() > LINE {
            return Err("too long".into());
        }
        let mut security = self.security();
        // 引数で渡すと、ほかのプロセスから見えるので、標準入力で渡す
        security.arg("-i").stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped());
        let mut security = security.spawn().map_err(|e| e.to_string())?;
        let stdin = security.stdin.take();
        stdin.map(|mut stdin| stdin.write_all(line.as_bytes())).transpose().map_err(|e| e.to_string())?;
        let said = security.wait_with_output().map_err(|e| e.to_string())?;
        // 中の失敗は、終了コードに出ないことがある
        if self.find(name).as_deref() == Some(secret) {
            return Ok(());
        }
        Err(String::from_utf8_lossy(&said.stderr).trim().to_owned())
    }

    pub fn find(&self, name: &str) -> Option<String> {
        let found = self.security().args(["find-generic-password", "-w"]).args(self.place(name)).output().ok()?;
        let kept = STANDARD.decode(found.stdout.trim_ascii()).ok().filter(|_| found.status.success())?;
        String::from_utf8(kept).ok()
    }

    /// 消す。無くてもよい。
    pub fn forget(&self, name: &str) {
        if let Err(e) = self.security().arg("delete-generic-password").args(self.place(name)).output() {
            log::error!("cannot forget a secret: {e}");
        }
    }

    fn place(&self, name: &str) -> [String; 4] {
        ["-s".into(), self.service.clone(), "-a".into(), plain(name)]
    }
}

/// `security` に渡す行で、区切りとして読まれる文字を除く。
fn plain(name: &str) -> String {
    name.replace(|c: char| !(c.is_ascii_alphanumeric() || "._-".contains(c)), "_")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_secret_is_kept_replaced_and_forgotten() {
        let home = tempfile::tempdir().unwrap();
        let keychain = Keychain { service: plain("a b"), home: home.path().into() };
        // 先に作る。置く所が無いか、時間がたって鍵がかかると、`security` は、画面に窓を出して待つ
        for args in [
            &["create-keychain", "-p", "x", "login.keychain-db"][..],
            &["default-keychain", "-s", "login.keychain-db"],
            &["set-keychain-settings", "login.keychain-db"],
        ] {
            assert!(keychain.security().args(args).output().unwrap().status.success());
        }
        assert_eq!(keychain.find("x.key"), None);
        for secret in ["sk-1", "日本語 \"q\" $x\n2 行目", &"a".repeat(2800)] {
            keychain.keep("x.key", secret).unwrap();
            assert_eq!(keychain.find("x.key").as_deref(), Some(secret));
        }
        // 長すぎるものは、前のものを壊さずに断り、理由に中身を出さない
        assert_eq!(keychain.keep("x.key", &"b".repeat(3500)), Err("too long".into()));
        assert_eq!(keychain.find("x.key").as_deref(), Some(&*"a".repeat(2800)));
        assert_eq!(keychain.find("x.other"), None);
        keychain.forget("x.key");
        keychain.forget("x.key");
        assert_eq!(keychain.find("x.key"), None);
    }
}
