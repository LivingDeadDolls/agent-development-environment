//! 実際のリポジトリを検査する。

use std::process::Command;

use checks::{
    boundaries::{check::check, graph::Graph, table::Table},
    brand,
    repo::{files, root},
    rules,
};

fn pass(violations: Vec<String>) {
    assert!(violations.is_empty(), "\n{}\n", violations.join("\n"));
}

#[test]
fn crates_follow_the_dependency_table() {
    let out = Command::new(env!("CARGO"))
        .args(["metadata", "--format-version", "1", "--locked"])
        .current_dir(root())
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let graph = Graph::from_metadata(&serde_json::from_slice(&out.stdout).unwrap()).unwrap();
    pass(check(&Table::parse(include_str!("../boundaries.toml")).unwrap(), &graph));
}

#[test]
fn files_stay_short() {
    pass(rules::file_length(&files()));
}

#[test]
fn only_adapters_know_agent_names() {
    pass(rules::agent_names(&files()));
}

#[test]
fn brand_name_lives_in_one_place() {
    pass(rules::brand_name(&files(), &brand::read().name));
}

#[test]
fn rust_has_no_prose() {
    pass(rules::rust_prose(&files()));
}

#[test]
fn every_unit_has_a_short_agents_md() {
    pass(rules::agents_md(&files()));
}

#[test]
fn generated_brand_files_are_fresh() {
    let stale = |(path, text): &(&str, String)| std::fs::read_to_string(root().join(path)).ok().as_ref() != Some(text);
    let generated = brand::generate(&brand::read());
    pass(
        generated.iter().filter(|g| stale(g)).map(|(p, _)| format!("{p} が古い。`mise run gen` で作り直す")).collect(),
    );
}
