use std::collections::BTreeSet;

use crate::{brand, literals::strings, repo::File};

const MAX_LINES: usize = 400;
const MAX_AGENTS_LINES: usize = 30;
const AGENT_NAMES: [&str; 3] = ["claude", "codex", "gemini"];
/// エージェントの名前を知っていてよい所
const KNOWS_AGENTS: [&str; 3] = ["crates/adapter-claude/", "plugins/", "crates/checks/"];
/// AGENTS.md を置く単位
const UNITS: [&str; 3] = ["crates/", "apps/", "plugins/"];

pub fn file_length(files: &[File]) -> Vec<String> {
    let code = |f: &&File| is_code(&f.path) && !is_test(&f.path) && !f.path.contains(".gen.");
    files
        .iter()
        .filter(code)
        .map(|f| (f, f.text.lines().count()))
        .filter(|(_, n)| *n > MAX_LINES)
        .map(|(f, n)| format!("{}: {n} 行ある（上限 {MAX_LINES}）。責務ごとにファイルを分ける", f.path))
        .collect()
}

pub fn agent_names(files: &[File]) -> Vec<String> {
    let mut out = vec![];
    for f in files.iter().filter(|f| is_code(&f.path) && !is_test(&f.path)) {
        if KNOWS_AGENTS.iter().any(|p| f.path.starts_with(p)) {
            continue;
        }
        for (line, text) in quoted(f) {
            if let Some(name) = AGENT_NAMES.iter().find(|n| text.to_lowercase().contains(**n)) {
                out.push(format!(
                    "{}:{line}: エージェント名 {name} が書かれている。名前で分岐せず、AgentAdapter の実装（adapter か plugins/）に移す",
                    f.path
                ));
            }
        }
    }
    out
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

/// Rust に書かれた日本語の文章（画面側は ui/scripts/check-text.mjs が見る）。
pub fn rust_prose(files: &[File]) -> Vec<String> {
    let mut out = vec![];
    for f in files.iter().filter(|f| f.path.ends_with(".rs") && !is_test(&f.path)) {
        // 検査の文は開発者だけが読む
        if f.path.starts_with("crates/checks/") {
            continue;
        }
        for (line, text) in quoted(f) {
            if text.chars().any(is_japanese) {
                out.push(format!(
                    "{}:{line}: 文章が直に書かれている。messages/ja.ftl に足し、Message::new(\"キー\") で渡す",
                    f.path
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

fn is_code(path: &str) -> bool {
    [".rs", ".ts", ".svelte", ".mjs", ".js"].iter().any(|e| path.ends_with(e))
}

fn is_test(path: &str) -> bool {
    path.contains("/tests/") || path.contains(".test.")
}

fn is_japanese(c: char) -> bool {
    matches!(c, '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{ff66}'..='\u{ff9f}')
}

/// 引用符の中の文字と行番号。
fn quoted(f: &File) -> Vec<(usize, String)> {
    if f.path.ends_with(".rs") {
        return strings(&f.text).unwrap_or_else(|e| panic!("{}: {e}", f.path));
    }
    // shortcut: TS は行ごとに引用符で区切って見るだけ（コメントの中の引用符も拾う）。誤検知が出たら構文木で見る
    let pieces = |line: &str| line.split(['"', '\'', '`']).skip(1).step_by(2).map(String::from).collect::<Vec<_>>();
    f.text.lines().enumerate().flat_map(|(i, l)| pieces(l).into_iter().map(move |s| (i + 1, s))).collect()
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
        let files = ["a.rs", "crates/a/tests/a.rs", "a.test.ts", "a.gen.ts", "a.md"].map(|p| file(p, &long));
        let out = file_length(&files);
        assert_eq!(out.len(), 1);
        assert!(out[0].starts_with("a.rs: 401 行"));
    }

    #[test]
    fn agent_names_are_reported_outside_adapters() {
        let rust = "fn a() { if name == \"claude\" {} } // codex";
        let files = [
            file("crates/agent/src/lib.rs", rust),
            file("crates/adapter-claude/src/lib.rs", rust),
            file("ui/src/a.ts", "\nif (a === 'Codex') {}"),
        ];
        let out = agent_names(&files);
        assert_eq!(out.len(), 2, "{out:?}");
        assert!(out[0].starts_with("crates/agent/src/lib.rs:1:"));
        assert!(out[1].starts_with("ui/src/a.ts:2:"));
    }

    #[test]
    fn brand_name_is_reported_outside_its_source() {
        let files = [file("brand.toml", "Zeta"), file("messages/brand.ftl", "Zeta"), file("a.md", "x\nzeta-app")];
        assert_eq!(brand_name(&files, "Zeta").len(), 1);
    }

    #[test]
    fn japanese_in_rust_is_reported() {
        let files = [
            file("crates/a/src/lib.rs", "/// 説明\nfn a() -> String { format!(\"{} 件\", 1) }"),
            file("crates/a/tests/a.rs", "const A: &str = \"日本語\";"),
        ];
        let out = rust_prose(&files);
        assert_eq!(out.len(), 1, "{out:?}");
        assert!(out[0].starts_with("crates/a/src/lib.rs:2:"));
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
