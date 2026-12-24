//! 見たページと、サイトごとに覚えること。

use std::{
    collections::BTreeMap,
    hash::{BuildHasher, RandomState},
    time::SystemTime,
};

use kernel::StoreError;
use serde::{Deserialize, Serialize};

/// 見たページ 1 つ。同じ URL は、1 つにまとめる。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Visit {
    pub url: String,
    pub title: String,
    /// 見た回数
    pub count: u32,
    /// 最後に見たとき（UNIX 時間の秒）
    pub last: i64,
}

/// サイト（オリジン）ごとに覚えること。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Site {
    /// 拡大率（%）。無ければ、標準のもの
    pub zoom: Option<u32>,
    /// 頼み（`camera` など） → 許したか
    pub allows: BTreeMap<String, bool>,
}

/// 覚えたものの保存先。
pub trait Records: Send + Sync {
    /// `at` に見た。続けて届いた同じページ（題が後から分かったなど）は、1 回と数える。
    fn visit(&self, url: &str, title: &str, at: i64) -> Result<(), StoreError>;
    /// 新しい順に、`most` 個まで。
    fn visits(&self, most: u32) -> Result<Vec<Visit>, StoreError>;
    /// `since` から後に見たものを忘れる。`url` があれば、それだけ。
    fn forget_visits(&self, since: i64, url: Option<&str>) -> Result<(), StoreError>;
    /// 覚えていなければ、空。
    fn site(&self, origin: &str) -> Result<Site, StoreError>;
    /// 空なら、消す。
    fn save_site(&self, origin: &str, site: &Site) -> Result<(), StoreError>;
    fn sites(&self) -> Result<Vec<(String, Site)>, StoreError>;
}

/// 新しい置き場所（`Store::Own`）の ID。形は UUID。
pub fn new_store() -> String {
    let part = || RandomState::new().hash_one(SystemTime::now());
    let (a, b) = (part(), part());
    // 版（4: 乱数）と、種類の印
    let bytes = (u128::from(a) << 64 | u128::from(b)) & !(0xf000 << 64) & !(0xc000 << 48) | 0x4000 << 64 | 0x8000 << 48;
    let hex = format!("{bytes:032X}");
    [&hex[..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..]].join("-")
}

/// サイト（`https://a.example:8080`）。http と https のほかは None。
pub fn origin(url: &str) -> Option<&str> {
    let start = ["https://", "http://"].into_iter().find(|scheme| url.starts_with(scheme))?.len();
    let end = url[start..].find(['/', '?', '#']).map_or(url.len(), |end| start + end);
    Some(&url[..end]).filter(|_| end > start)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_store_has_a_name_of_the_form_webkit_reads() {
        let (a, b) = (new_store(), new_store());
        assert_ne!(a, b);
        let parts: Vec<_> = a.split('-').map(str::len).collect();
        assert_eq!(parts, [8, 4, 4, 4, 12], "{a}");
        assert!(a[14..].starts_with('4') && ['8', '9', 'A', 'B'].iter().any(|kind| a[19..].starts_with(*kind)), "{a}");
    }

    #[test]
    fn a_site_is_the_scheme_the_host_and_the_port() {
        for (url, site) in [
            ("https://a.example/b?c#d", Some("https://a.example")),
            ("http://localhost:3000", Some("http://localhost:3000")),
            ("http://localhost:3000?x=/", Some("http://localhost:3000")),
            ("about:blank", None),
            ("blob:https://a.example/1", None),
            ("https://", None),
        ] {
            assert_eq!(origin(url), site, "{url}");
        }
    }
}
