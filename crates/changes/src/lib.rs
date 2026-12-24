//! 作業フォルダの変更（ソース管理）。

mod act;
mod diff;
mod history;
mod material;
mod review;
mod state;

pub use act::{Act, Step, Take};
pub use diff::{Hunk, Listing, Patch, Point, Scope, Wanted};
pub use history::{History, Logged, Ref, RefKind};
pub use material::material;
pub use review::{NewNote, Note, Review, ReviewAct, ReviewRepository, Reviews};
pub use state::{
    Area, Base, Branch, Changes, Commit, Conflict, Discarded, Doing, File, Kind, Next, Operation, Side, Sides, Upstream,
};

/// できなかった理由。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChangeError {
    /// git で管理していないフォルダ
    Unmanaged,
    /// ほかの git が使っている途中。ロックのファイルの場所
    Locked(String),
    /// 途中の操作がある
    Doing,
    /// 見ていたものから、変わっていた
    Moved,
    /// 途中でやめた
    Stopped,
    /// コミットするものが無い
    Nothing,
    /// コミットする人の名前とメールアドレスが、決まっていない
    Nameless,
    /// リモートに、まだ取り込んでいないコミットがある
    Behind,
    /// push する先（リモート）が無い
    NoRemote,
    /// 取り込みが、手元の変更とぶつかって、途中で止まった
    Conflicted,
    /// コミットしていない変更が残っている
    Dirty,
    /// どのブランチにもいない
    Detached,
    /// 文字のファイルではないので、できない
    Binary,
    /// 比べる相手にするブランチが、決まらない
    NoBase,
    /// 比べる相手（ブランチやコミット）が無い
    Unknown(String),
    /// ブランチに使えない名前
    BranchName(String),
    /// もうあるブランチ
    BranchTaken(String),
    /// 足す（打ち消す）変更が、もう入っている
    Applied,
    /// どのブランチにもいない間にした、どこにも入っていないコミットがある。その数
    Alone(u32),
    /// 無くなると困るもの（コミットしていない変更、無視しているファイル）が、これから書き換える所にある。そのファイル（1 行に 1 つ）
    Overlaps(String),
    /// ほかの理由。git とフックが出したもの
    Failed(String),
}
