//! brand.toml から、製品名の入るファイルを作る（`mise run gen`）。

use checks::{brand, repo};

fn main() {
    for (path, text) in brand::generate(&brand::read()) {
        std::fs::write(repo::root().join(path), text).unwrap_or_else(|e| panic!("{path}: {e}"));
    }
}
