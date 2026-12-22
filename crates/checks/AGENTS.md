# checks

責務: crate の依存と製品名の直書きの検査、`brand.toml` からの生成、Rust の文字列と文言の抽出（`read-rust`）。

文字列の中身と文言の表の規則は `ui/scripts/` にある（Rust と画面を同じ規則で見るため）。

- crate を足したら `boundaries.toml` に登録する。
- 違反の文には直し方まで書く。
- 規則を足したら、違反を見つけられることを確かめるテストも足す。

やらないこと: 製品のコードに依存しない。

試し方: `cargo test -p checks`
