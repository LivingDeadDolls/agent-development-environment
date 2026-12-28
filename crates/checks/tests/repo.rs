//! 実際のリポジトリを検査する。

use std::process::Command;

use checks::{
    boundaries::{check::check, graph::Graph},
    brand, plugins,
    repo::{files, root},
};

fn pass(violations: Vec<String>) {
    assert!(violations.is_empty(), "\n{}\n", violations.join("\n"));
}

#[test]
fn crates_follow_the_dependency_table() {
    let out = Command::new(env!("CARGO"))
        // 使うときだけ有効にする（optional な）依存も見る
        .args(["metadata", "--format-version", "1", "--locked", "--all-features"])
        .current_dir(root())
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let graph = Graph::from_metadata(&serde_json::from_slice(&out.stdout).unwrap()).unwrap();
    let text = std::fs::read_to_string(root().join("crates/checks/boundaries.toml")).unwrap();
    let table = toml::from_str(&text).unwrap_or_else(|e| panic!("boundaries.toml を直す\n{e}"));
    pass(check(&table, &graph));
}

#[test]
fn brand_name_lives_in_one_place() {
    pass(brand::written_elsewhere(&files(), &brand::read().name));
}

#[test]
fn bundled_plugins_can_be_moved_out_as_they_are() {
    pass(plugins::entangled(&files()));
}

#[test]
fn texts_of_bundled_plugins_are_in_every_language() {
    pass(plugins::untranslated(&files()));
}

#[test]
fn generated_brand_files_are_fresh() {
    let stale = |(path, text): &(&str, String)| std::fs::read_to_string(root().join(path)).ok().as_ref() != Some(text);
    let generated = brand::generate(&brand::read());
    pass(
        generated.iter().filter(|g| stale(g)).map(|(p, _)| format!("{p} が古い。`mise run gen` で作り直す")).collect(),
    );
}
