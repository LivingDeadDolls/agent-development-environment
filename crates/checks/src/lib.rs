//! リポジトリの規則の検査と、製品名からの生成。製品のコードからは使わない。
//! 規則ごとに「違反の文の一覧」を返す。違反の文には直し方まで書く。

pub mod boundaries;
pub mod brand;
pub mod literals;
pub mod repo;
pub mod rules;
