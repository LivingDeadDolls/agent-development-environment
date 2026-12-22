//! crate の依存の向きを、表（`boundaries.toml`）と `cargo metadata` で検査する。

pub mod check;
pub mod graph;
pub mod table;
