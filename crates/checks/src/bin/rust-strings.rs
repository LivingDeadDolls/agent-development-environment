//! Rust のソースの文字列リテラルを JSON で出す。規則に照らすのは ui/scripts（画面のコードと同じ規則で見るため）。

use checks::{literals, repo};
use serde_json::json;

fn main() {
    let strings: Vec<_> = repo::files()
        .iter()
        .filter(|f| f.path.ends_with(".rs") && !repo::is_test(&f.path))
        .flat_map(|f| {
            let source = literals::read(&f.text).unwrap_or_else(|e| panic!("{}: {e}", f.path));
            source
                .literals
                .into_iter()
                .map(|l| json!({ "path": f.path, "line": l.line, "text": l.text, "messageKey": l.message_key }))
        })
        .collect();
    println!("{}", serde_json::Value::from(strings));
}
