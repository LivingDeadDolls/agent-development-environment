//! 作業フォルダの、今の様子。

use serde::{Deserialize, Serialize};

/// 変更が、どこにあるか。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Area {
    /// 取り込みがぶつかっている
    Conflicted,
    Staged,
    Unstaged,
    /// まだ管理していない
    Untracked,
    /// コミットした
    Committed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Added,
    Changed,
    Deleted,
    Renamed,
    Copied,
    /// ファイルがリンクになったなど
    Retyped,
}

/// ぶつかったファイルに、片方の側がしたこと。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Added,
    Changed,
    Deleted,
}

/// ぶつかったファイルの両側。どちらがどちらかは、操作で違う（リベースでは `ours` が、取り込む先）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Sides {
    pub ours: Side,
    pub theirs: Side,
}

/// ぶつかったファイルの、まだ決めていない 1 か所。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Conflict {
    /// 始まり（`<<<<<<<`）の行（1 から）
    pub line: u32,
    /// 分かれる前の行。分からなければ None
    pub base: Option<Vec<String>>,
    /// 中身の印。決めるときに、見ていたものと同じかを確かめる
    pub mark: String,
}

/// 変わったファイル 1 つ。ステージした後にまた変えたものは、`area` ごとに 1 つずつある。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct File {
    pub area: Area,
    pub path: String,
    /// 名前を変える（写す）前のパス
    pub old: Option<String>,
    pub kind: Kind,
    /// 足した行の数。文字のファイルでないか、大きすぎれば None
    pub added: Option<u32>,
    pub deleted: Option<u32>,
    pub submodule: bool,
    /// `Conflicted` のとき
    pub sides: Option<Sides>,
}

/// 今いるブランチの、push する先。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Upstream {
    /// `origin/main` の形
    pub name: String,
    /// 最後に見たときの先端のコミット。リモートから消えていれば None
    pub tip: Option<String>,
    /// まだ push していないコミットの数
    pub ahead: u32,
    /// まだ取り込んでいないコミットの数
    pub behind: u32,
    /// 手元で書き換えた（amend・リベースなど）ので、取り込んでいないものは、どれも前に自分が持っていたもの
    pub rewritten: bool,
}

/// 起点のブランチとの差。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Base {
    /// `origin/main` の形
    pub name: String,
    pub ahead: u32,
    pub behind: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Operation {
    Merge,
    Rebase,
    CherryPick,
    Revert,
    Bisect,
}

/// 途中で止まっている操作。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Doing {
    pub operation: Operation,
    /// 操作しているブランチ（リベースの間は、どのブランチにもいない）
    pub branch: Option<String>,
    /// 全部で何個のうちの、何個目か（リベース）
    pub step: Option<(u32, u32)>,
}

/// 次にすること。一覧の下のボタンになる。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Next {
    /// ステージした分をコミットする
    Commit,
    /// ステージした分が無いので、全部をコミットする
    CommitAll,
    /// 初めて push する
    Publish,
    Push,
    Pull,
    /// 取り込んでから push する
    Sync,
}

/// 作業フォルダの、git から見た今の様子。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Changes {
    /// リポジトリの一番上（絶対パス）
    pub top: String,
    /// 作業フォルダが、`top` から見てどこか（末尾は `/`）。一番上なら空
    pub prefix: String,
    /// 今いるブランチ。どのブランチにもいなければ None
    pub branch: Option<String>,
    /// 今いるコミット。まだ 1 つも無ければ None
    pub head: Option<String>,
    pub upstream: Option<Upstream>,
    pub base: Option<Base>,
    pub doing: Option<Doing>,
    pub files: Vec<File>,
    /// 多すぎて、`files` に入れなかった数
    pub more: u32,
    /// ステージした中身の印。見た後に変わっていないかを、コミットするときに確かめる
    pub staged: String,
    /// push する先（リモート）がある
    pub remote: bool,
    /// push すると、起点のブランチか、リモートの既定のブランチに、そのまま入る
    pub direct: bool,
    pub next: Option<Next>,
}

/// 破棄した変更の控え。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Discarded {
    /// 元に戻すときに渡す番号
    pub id: String,
    /// 破棄した時刻（1970 年からのミリ秒）
    pub time: u64,
    pub paths: Vec<String>,
}

/// コミット 1 つ。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Commit {
    pub id: String,
    pub parents: Vec<String>,
    pub author: String,
    /// 1970 年からの秒
    pub time: i64,
    pub subject: String,
}

/// ブランチ 1 つ。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Branch {
    /// `fix/a` の形。リモートのものは `origin/fix/a`
    pub name: String,
    pub remote: bool,
    /// 今いるブランチ
    pub current: bool,
    /// ほかの作業ツリーで使っていれば、その場所。そこでは切り替えられない
    pub elsewhere: Option<String>,
    /// 先端のコミットの時刻（1970 年からの秒）と、題
    pub time: i64,
    pub subject: String,
}

impl Changes {
    /// 次にすること。迷うもの（途中の操作、書き換えた後の push）は、ボタンにしない。
    pub fn decide(&self) -> Option<Next> {
        let has = |areas: &[Area]| self.files.iter().any(|file| areas.contains(&file.area));
        if self.doing.is_some() || has(&[Area::Conflicted]) {
            return None;
        }
        if has(&[Area::Staged]) {
            return Some(Next::Commit);
        }
        if has(&[Area::Unstaged, Area::Untracked]) {
            return Some(Next::CommitAll);
        }
        self.branch.as_ref().filter(|_| self.head.is_some())?;
        match &self.upstream {
            // 起点から何も進んでいないブランチ（作ったばかりなど）を、push するように勧めない
            None => {
                let own = self.base.as_ref().is_none_or(|base| base.ahead > 0);
                (self.remote && own).then_some(Next::Publish)
            }
            // リモートから消えている（取り込まれて、片付けられたなど）
            Some(Upstream { tip: None, .. }) | Some(Upstream { rewritten: true, .. }) => None,
            Some(Upstream { ahead, behind, .. }) => match (ahead, behind) {
                (0, 0) => None,
                (_, 0) => Some(Next::Push),
                (0, _) => Some(Next::Pull),
                _ => Some(Next::Sync),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(area: Area) -> File {
        File {
            area,
            path: "a".into(),
            old: None,
            kind: Kind::Changed,
            added: Some(1),
            deleted: Some(0),
            submodule: false,
            sides: None,
        }
    }

    fn clean() -> Changes {
        Changes {
            top: "/w".into(),
            prefix: String::new(),
            branch: Some("fix".into()),
            head: Some("1".into()),
            upstream: None,
            base: Some(Base { name: "origin/main".into(), ahead: 1, behind: 0 }),
            doing: None,
            files: vec![],
            more: 0,
            staged: String::new(),
            remote: true,
            direct: false,
            next: None,
        }
    }

    #[test]
    fn the_button_offers_the_next_step() {
        let with = |areas: &[Area]| Changes { files: areas.iter().map(|area| file(*area)).collect(), ..clean() };
        assert_eq!(with(&[Area::Unstaged, Area::Staged]).decide(), Some(Next::Commit));
        assert_eq!(with(&[Area::Untracked]).decide(), Some(Next::CommitAll));
        assert_eq!(with(&[Area::Staged, Area::Conflicted]).decide(), None);
        let doing = Some(Doing { operation: Operation::Rebase, branch: None, step: None });
        assert_eq!(Changes { doing, ..with(&[Area::Staged]) }.decide(), None);

        assert_eq!(clean().decide(), Some(Next::Publish));
        assert_eq!(Changes { remote: false, ..clean() }.decide(), None);
        assert_eq!(Changes { base: None, ..clean() }.decide(), Some(Next::Publish));
        let same = Some(Base { name: "origin/main".into(), ahead: 0, behind: 3 });
        assert_eq!(Changes { base: same, ..clean() }.decide(), None, "まだ何もしていないブランチ");
        assert_eq!(Changes { branch: None, ..clean() }.decide(), None);
        assert_eq!(Changes { head: None, ..clean() }.decide(), None);

        let upstream = |ahead, behind, rewritten, tip: Option<&str>| {
            let upstream = Upstream { name: "origin/fix".into(), tip: tip.map(Into::into), ahead, behind, rewritten };
            Changes { upstream: Some(upstream), ..clean() }.decide()
        };
        let tip = Some("2");
        assert_eq!(upstream(0, 0, false, tip), None);
        assert_eq!(upstream(2, 0, false, tip), Some(Next::Push));
        assert_eq!(upstream(0, 2, false, tip), Some(Next::Pull));
        assert_eq!(upstream(1, 2, false, tip), Some(Next::Sync));
        // 書き換えた後に同期すると、書き換える前のコミットが戻ってくる
        assert_eq!(upstream(1, 2, true, tip), None);
        assert_eq!(upstream(1, 0, false, None), None);
    }
}
