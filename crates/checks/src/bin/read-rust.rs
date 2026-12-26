//! Rust の文字列と文言、同梱プラグインのコマンド名を JSON で出す。規則に照らすのは ui/scripts（画面のコードと同じ規則で見るため）。

use checks::{literals, plugins, repo};
use serde_json::json;

fn main() {
    let (mut strings, mut phrases) = (vec![], vec![]);
    let files = repo::files();
    let programs = plugins::programs(&files);
    for f in files {
        if !f.path.ends_with(".rs") || !repo::is_handwritten_product(&f.path) {
            continue;
        }
        let source = literals::read(&f.text).unwrap_or_else(|e| panic!("{}: {e}", f.path));
        strings.extend(source.strings.iter().map(|(line, text)| json!({ "path": f.path, "line": line, "text": text })));
        phrases.extend(source.phrases);
    }
    println!("{}", json!({ "strings": strings, "phrases": phrases, "programs": programs }));
}
