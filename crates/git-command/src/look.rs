//! 見るだけの `git`。

use std::{
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
};

use crate::command;

/// いつも付ける指定。どれも、設定に書かれたプログラムを動かさないためか、出力の形をそろえるため。
const FIXED: &[&str] = &[
    "--no-pager",
    // 名前に * や : の入ったファイルを、そのまま渡せるように
    "--literal-pathspecs",
    "-c",
    "core.fsmonitor=false",
    "-c",
    "core.hooksPath=/dev/null",
    "-c",
    "log.showSignature=false",
    "-c",
    "core.quotePath=false",
];

/// 見るだけの `git`。手元にあるものだけで答える。
///
/// リポジトリの設定には、動かすプログラムを書いておける。他人の用意したフォルダを開いて見ているだけのときに、
/// それが動かないようにする。ロックも取らない（エージェントの `git` とぶつかって、そちらが失敗する）。
pub struct Look {
    folder: PathBuf,
    /// 止めておく設定（名前と、代わりの値）
    off: Vec<(String, &'static str)>,
}

impl Look {
    /// 利用者がそこで作業させているフォルダ。設定に書かれた filter は、ふつうの git と同じに動かす。止めたまま中身を残すと、
    /// 戻したときに壊れる（リポジトリの設定で入れた Git LFS や git-crypt）。フックは動かさない。
    pub fn trusted(folder: &Path) -> Self {
        Self { folder: folder.into(), off: vec![] }
    }

    /// 利用者のステージの代わりに `index` を使い、`input` を標準入力に渡す。
    pub fn given_index(&self, index: &Path, args: &[&str], input: &[u8]) -> Result<Vec<u8>, String> {
        let mut git = self.command(args);
        git.env("GIT_INDEX_FILE", index);
        read(git, input, usize::MAX).map(|(bytes, _)| bytes)
    }
}

impl Look {
    pub fn at(folder: &Path) -> Self {
        let mut look = Self { folder: folder.into(), off: vec![] };
        // Git LFS は、拡張として書かれたコマンドも動かす
        let runs = look.own(r"^(filter\..*\.(clean|process|required)|lfs\.extension\..*\.clean)$").into_iter();
        look.off = runs.map(|name| if name.ends_with("required") { (name, "false") } else { (name, "") }).collect();
        look
    }

    /// リポジトリの設定にある名前のうち、`pattern` に合うもの。利用者の設定にあるもの（Git LFS など）は、利用者が決めたことなので、入れない。
    pub fn own(&self, pattern: &str) -> Vec<String> {
        let ask = ["config", "--includes", "--show-scope", "--null", "--name-only", "--get-regexp", pattern];
        // 1 つも無ければ、失敗として返る。設定が壊れているなら、続きのものも失敗する
        let found = self.text(&ask).unwrap_or_default();
        let words: Vec<_> = found.split('\0').collect();
        let theirs = words.as_chunks::<2>().0.iter().filter(|[scope, _]| ["local", "worktree"].contains(scope));
        theirs.map(|[_, name]| (*name).to_owned()).collect()
    }

    /// 同じリポジトリを、別のフォルダから見る。
    pub fn moved(self, folder: &Path) -> Self {
        Self { folder: folder.into(), ..self }
    }

    /// 標準出力。失敗したら、標準エラー出力。
    pub fn bytes(&self, args: &[&str]) -> Result<Vec<u8>, String> {
        self.some(args, usize::MAX).map(|(bytes, _)| bytes)
    }

    /// 1 行の答え。末尾の改行は除く。
    pub fn text(&self, args: &[&str]) -> Result<String, String> {
        self.bytes(args).map(|bytes| String::from_utf8_lossy(&bytes).trim_end_matches('\n').to_owned())
    }

    /// 標準出力の、初めの `most` バイト。もう 1 つは、続きがあったか。
    pub fn some(&self, args: &[&str], most: usize) -> Result<(Vec<u8>, bool), String> {
        read(self.command(args), &[], most)
    }

    /// `input` を標準入力に渡す。
    pub fn given(&self, args: &[&str], input: &[u8]) -> Result<Vec<u8>, String> {
        read(self.command(args), input, usize::MAX).map(|(bytes, _)| bytes)
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut git = command(&self.folder, None);
        git.args(FIXED).args(args);
        // Finder から開いたアプリの PATH には、Homebrew が無い。利用者の設定にある Git LFS などが見つからないと、答えない
        let path = std::env::var("PATH").unwrap_or_else(|_| "/usr/bin:/bin".into());
        git.env("PATH", format!("{path}:/opt/homebrew/bin:/usr/local/bin"));
        // 最後の 2 つは、足りないものを取りに行かせない。2 つあるのは、1 つ目を知らない古い git（2.39.3 など）のため
        git.env("GIT_OPTIONAL_LOCKS", "0").env("GIT_NO_LAZY_FETCH", "1").env("GIT_ALLOW_PROTOCOL", "");
        // -c で渡すと、名前に = の入ったものを止められない
        git.env("GIT_CONFIG_COUNT", self.off.len().to_string());
        for (i, (name, value)) in self.off.iter().enumerate() {
            git.env(format!("GIT_CONFIG_KEY_{i}"), name).env(format!("GIT_CONFIG_VALUE_{i}"), value);
        }
        git
    }
}

fn read(mut git: Command, input: &[u8], most: usize) -> Result<(Vec<u8>, bool), String> {
    git.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = git.spawn().map_err(|e| e.to_string())?;
    let (stdin, stdout, stderr) = (child.stdin.take(), child.stdout.take(), child.stderr.take());
    let (mut out, mut said) = (vec![], vec![]);
    // 標準入力と標準エラー出力は、別のスレッドで受け持つ。どれかがいっぱいになると、互いに待ち続ける
    thread::scope(|scope| {
        // 読み終える前に終わる git もある
        scope.spawn(move || stdin.map(|mut stdin| stdin.write_all(input)));
        scope.spawn(|| stderr.map(|mut stderr| stderr.read_to_end(&mut said)));
        let _ = stdout.map(|stdout| stdout.take((most as u64).saturating_add(1)).read_to_end(&mut out));
        if out.len() > most {
            let _ = child.kill();
        }
    });
    let ended = child.wait().map_err(|e| e.to_string())?;
    let cut = out.len() > most;
    out.truncate(most);
    if cut || ended.success() { Ok((out, cut)) } else { Err(String::from_utf8_lossy(&said).trim_end().into()) }
}
