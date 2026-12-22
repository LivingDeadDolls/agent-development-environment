//! ファイルの単位で見る規則。文字列の中身の規則は ui/scripts/text.mjs にある。

use std::collections::BTreeSet;

use crate::{
    brand, literals,
    repo::{File, is_handwritten_product},
};

const MAX_LINES: usize = 400;
const MAX_AGENTS_LINES: usize = 30;
/// AGENTS.md を置く単位
const UNITS: [&str; 3] = ["crates/", "apps/", "plugins/"];

pub fn file_length(files: &[File]) -> Vec<String> {
    let is_code =
        |p: &str| [".rs", ".ts", ".svelte", ".js", ".mjs", ".cjs", ".css", ".html"].iter().any(|e| p.ends_with(e));
    files
        .iter()
        .filter(|f| is_code(&f.path) && is_handwritten_product(&f.path))
        .map(|f| (&f.path, f.text.lines().count() - test_lines(f)))
        .filter(|(_, n)| *n > MAX_LINES)
        .map(|(path, n)| format!("{path}: テストを除いて {n} 行ある（上限 {MAX_LINES}）。責務ごとにファイルを分ける"))
        .collect()
}

fn test_lines(f: &File) -> usize {
    if !f.path.ends_with(".rs") {
        return 0;
    }
    literals::read(&f.text).unwrap_or_else(|e| panic!("{}: {e}", f.path)).test_lines
}

pub fn brand_name(files: &[File], name: &str) -> Vec<String> {
    let name = name.to_lowercase();
    let allowed = |p: &str| p == brand::SOURCE || brand::GENERATED.contains(&p);
    let mut out = vec![];
    for f in files.iter().filter(|f| !allowed(&f.path)) {
        for (i, line) in f.text.lines().enumerate() {
            if line.to_lowercase().contains(&name) {
                out.push(format!(
                    "{}:{}: 製品名が書かれている。文言なら {{ -app }}、ほかは brand.toml から生成する",
                    f.path,
                    i + 1
                ));
            }
        }
    }
    out
}

pub fn agents_md(files: &[File]) -> Vec<String> {
    let mut units: BTreeSet<String> = ["ui".into()].into();
    for f in files {
        if let Some(prefix) = UNITS.iter().find(|u| f.path.starts_with(**u))
            && let Some((name, _)) = f.path[prefix.len()..].split_once('/')
        {
            units.insert(format!("{prefix}{name}"));
        }
    }
    units
        .iter()
        .filter_map(|u| {
            let path = format!("{u}/AGENTS.md");
            match files.iter().find(|f| f.path == path).map(|f| f.text.lines().count()) {
                None => Some(format!("{path} がない。責務・ここでやらないこと・試し方を書く")),
                Some(n) if n > MAX_AGENTS_LINES => {
                    Some(format!("{path}: {n} 行ある（上限 {MAX_AGENTS_LINES}）。コードから分かることを消す"))
                }
                Some(_) => None,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(path: &str, text: &str) -> File {
        File { path: path.into(), text: text.into() }
    }

    #[test]
    fn long_files_are_reported_except_tests_and_generated() {
        let long = "x\n".repeat(401);
        let files = ["a.rs", "crates/a/tests/a.rs", "a/src/tests.rs", "a.test.ts", "a.gen.ts", "a.md", "a.css"]
            .map(|p| file(p, &long));
        let out = file_length(&files);
        assert_eq!(out.len(), 2);
        assert!(out[0].starts_with("a.rs: テストを除いて 401 行"));
        assert!(out[1].starts_with("a.css: "));
    }

    #[test]
    fn inline_tests_do_not_count() {
        let text = format!("{}#[cfg(test)]\nmod tests {{\n{}}}\n", "x;\n".repeat(400), "y;\n".repeat(100));
        assert_eq!(file_length(&[file("a.rs", &text)]), Vec::<String>::new());
        assert_eq!(file_length(&[file("a.rs", &format!("x;\n{text}"))]).len(), 1);
    }

    #[test]
    fn brand_name_is_reported_outside_its_source() {
        let files = [file("brand.toml", "Zeta"), file("messages/brand.ftl", "Zeta"), file("a.md", "x\nzeta-app")];
        assert_eq!(brand_name(&files, "Zeta").len(), 1);
    }

    #[test]
    fn missing_and_long_agents_md_are_reported() {
        let files = [
            file("ui/AGENTS.md", "x"),
            file("crates/a/src/lib.rs", ""),
            file("plugins/b/plugin.toml", ""),
            file("plugins/b/AGENTS.md", &"x\n".repeat(31)),
        ];
        let out = agents_md(&files);
        assert_eq!(out.len(), 2, "{out:?}");
        assert!(out[0].starts_with("crates/a/AGENTS.md がない"));
        assert!(out[1].starts_with("plugins/b/AGENTS.md: 31 行"));
    }
}
