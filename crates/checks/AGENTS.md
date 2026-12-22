# checks

責務: リポジトリの規則の検査と、`brand.toml` からの生成。画面と文言の表の検査は `ui/scripts/` にある。

- crate を足したら `boundaries.toml` に登録する。
- 規則は `src/rules.rs` の関数 1 つにつき 1 つ。違反の文には直し方まで書く。
- 規則を足したら、違反を見つけられることを確かめるテストも足す。

やらないこと: 製品のコードに依存しない。

試し方: `cargo test -p checks`
