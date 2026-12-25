//! 利用者が、変更にすること。

use serde::Deserialize;

/// すること 1 つ。`paths` は、無ければ全部で、末尾が `/` のものは、フォルダの中の全部。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "do", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Act {
    Stage {
        paths: Option<Vec<String>>,
    },
    /// ステージから外す
    Unstage {
        paths: Option<Vec<String>>,
    },
    /// ステージしていない変更を破棄する。控えの番号が返る
    Discard {
        paths: Option<Vec<String>>,
    },
    /// 破棄したものを、元に戻す
    Restore {
        id: String,
    },
    /// コミットの番号が返る
    Commit {
        message: String,
        /// 見ていた `Changes::staged`。無ければ、全部をステージしてからコミットする
        staged: Option<String>,
        /// 前のコミットを直す。見ていた、直す前のコミットの番号
        amend: Option<String>,
        /// 見ていたブランチ。変わっていたら断る
        #[serde(default)]
        on: Option<String>,
    },
    /// リモートの新しいものを取ってくる。手元のブランチは変わらない
    Fetch,
    Pull,
    Push {
        /// 見ていたブランチ。変わっていたら断る
        #[serde(default)]
        on: Option<String>,
    },
    /// 取り込んでから push する
    Sync,
    /// 書き換えた後の push。`tip` は、見ていた `Upstream::tip`
    Replace {
        tip: String,
    },
    /// ブランチを切り替える
    Switch {
        branch: String,
        /// リモートのもの（`origin/fix`）から、手元のものを作る
        remote: bool,
    },
    /// ブランチを作る
    Branch {
        name: String,
        /// 始めるコミットかブランチ。無ければ、今いる所
        from: Option<String>,
        /// 作った後に、切り替える
        switch: bool,
        /// 見ていたブランチ。変わっていたら断る
        #[serde(default)]
        on: Option<String>,
    },
    /// コミットを取り出す（どのブランチにもいない状態になる）
    Detach {
        commit: String,
    },
    /// 起点のブランチの新しい分を取り込む
    Update {
        /// マージする。でなければ、その上に付け直す（リベース）
        merge: bool,
    },
    /// ほかのコミットの変更を足す
    Pick {
        commit: String,
        /// 逆の変更を足す（打ち消す）
        undo: bool,
    },
    /// 止まっている操作を、どうするか
    Step {
        step: Step,
    },
    /// ぶつかったファイルを、1 つに決める
    Resolve {
        path: String,
        take: Take,
    },
    /// ぶつかったファイルの、1 か所だけを決める。`line` と `mark` は、見ていた `Conflict` のもの
    Settle {
        path: String,
        line: u32,
        mark: String,
        take: Take,
    },
}

/// 止まっている操作を、どうするか。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Step {
    Continue,
    /// 今のコミットを入れずに、次へ進む
    Skip,
    /// やめて、始める前に戻す
    Abort,
}

/// ぶつかったファイルを、どれにするか。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Take {
    Ours,
    Theirs,
    /// 両方の行を残す
    Both,
    /// 今のファイルのまま（`Resolve` だけ）
    Now,
}
