/// 保存先の失敗。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreError {
    /// ほかのアプリが使っている
    InUse,
    /// 新しい版のアプリが書いたデータ。壊さないように、読み書きしない
    Newer,
    /// ディスクの空きが足りない
    Full,
    /// 保存先が返した、開発者向けの説明
    Failed(String),
}
