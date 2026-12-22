# checks

責務: crate の依存とファイル単位の規則の検査、`brand.toml` からの生成、Rust の文字列の抽出（`rust-strings`）。

文字列の中身と文言の表の規則は `ui/scripts/` にある（Rust と画面を同じ規則で見るため）。

- crate を足したら `boundaries.toml` に登録する。
- ファイル単位の規則は `src/rules.rs` の関数 1 つにつき 1 つ。違反の文には直し方まで書く。
- 規則を足したら、違反を見つけられることを確かめるテストも足す。

やらないこと: 製品のコードに依存しない。

試し方: `cargo test -p checks`
