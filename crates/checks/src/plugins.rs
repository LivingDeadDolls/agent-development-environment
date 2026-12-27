//! 同梱のプラグインと本体が、互いのファイルに触れていないか。フォルダごと別のリポジトリに移せる状態を保つ。
//! プラグインの文が、日本語と英語の両方にあるか（文言の表を使わないので、表の検査では見つからない）。

use std::collections::HashSet;

use crate::repo::{File, is_handwritten_product};

/// 同梱のプラグインが動かすコマンドの名前。宣言の直下の programs だけを読む。
pub fn programs(files: &[File]) -> Vec<String> {
    #[derive(serde::Deserialize)]
    struct Manifest {
        #[serde(default)]
        programs: Vec<String>,
    }
    let mut names = vec![];
    for f in files {
        let Some((_, "plugin.toml")) = f.path.strip_prefix("plugins/").and_then(|p| p.split_once('/')) else {
            continue;
        };
        let manifest: Manifest = toml::from_str(&f.text).unwrap_or_else(|e| {
            panic!("{}: 宣言を読めない。TOML の書き方と programs の文字列の配列を確認する: {e}", f.path)
        });
        names.extend(manifest.programs);
    }
    names
}

/// プラグインの中に書いてはいけないもの: 本体のフォルダ、ほかのプラグインのフォルダ、アプリが内部で使うもの。
const INSIDE: &[&str] = &["crates/", "ui/src", "apps/", "plugins/", "TASK_SOCKET", "state.db", "config.toml"];

pub fn entangled(files: &[File]) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut bundled = vec![];
    let mut out = vec![];
    for f in files {
        let Some((id, _)) = f.path.strip_prefix("plugins/").and_then(|p| p.split_once('/')) else { continue };
        if seen.insert(id) {
            bundled.push((id, format!("plugins/{id}/")));
        }
        // 宣言では、値の途中の ../ は、説明の中の例のことがある
        let outside = if f.path.ends_with(".toml") { "\"../" } else { "../" };
        for (i, line) in f.text.lines().enumerate() {
            // プラグインが受け持つプログラムの設定にも、アプリのものと同じ名前のことがある。その置き場所（`…_HOME`）の中のものは、アプリのものではない
            let own = |word: &str| word == "config.toml" && line.contains("_HOME");
            let mut words = INSIDE.iter().chain([&outside]);
            if let Some(found) = words.find(|word| line.contains(**word) && !own(word)) {
                out.push(format!(
                    "{}:{}: プラグインのフォルダの外（{found}）に触れている。アプリの操作は CLI（$TASK_CLI）で行い、要るファイルは自分のフォルダに置く",
                    f.path,
                    i + 1
                ));
            }
        }
    }
    let product = |f: &&File| {
        ["crates/", "apps/", "ui/src/"].iter().any(|top| f.path.starts_with(top)) && is_handwritten_product(&f.path)
    };
    for f in files.iter().filter(product) {
        for (i, line) in f.text.lines().enumerate() {
            if let Some((id, _)) = bundled.iter().find(|(_, folder)| line.contains(folder)) {
                out.push(format!(
                    "{}:{}: 本体が同梱のプラグイン（{id}）のファイルに触れている。どのプラグインでも使える口を足す",
                    f.path,
                    i + 1
                ));
            }
        }
    }
    out
}

/// シェルの ja) の後ろに、同じ case の英語の分岐があるか。
fn translated_case(line: &str, next: Option<&str>) -> bool {
    let Some(ja) = line.strip_prefix("ja)").or_else(|| line.split_once(" ja)").map(|(_, rest)| rest)) else {
        return false;
    };
    let Some((_, rest)) = ja.split_once(";;") else { return false };
    let branch = if rest.trim().is_empty() { next.unwrap_or_default() } else { rest.trim() };
    branch.strip_prefix("*)").or_else(|| branch.strip_prefix("en)")).is_some_and(|body| {
        let command = body.split(";;").next().unwrap_or_default().trim();
        !command.is_empty() && command != ":"
    })
}

/// 日本語だけの文。宣言は同じ行、シェルでは次の分岐も見る。
pub fn untranslated(files: &[File]) -> Vec<String> {
    let japanese = |c: char| matches!(c, '\u{3000}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{ff01}'..='\u{ff60}');
    let mut out = vec![];
    for f in files.iter().filter(|f| f.path.starts_with("plugins/")) {
        let how = match f.path.rsplit_once('.') {
            Some((_, "toml")) => "{ ja = \"…\", en = \"…\" }",
            Some((_, "sh")) => "case $TASK_LANGUAGE in ja) … ;; *) … ;; esac",
            _ => continue,
        };
        let mut lines = f
            .text
            .lines()
            .map(|line| without_comment(line).trim())
            .enumerate()
            .filter(|(_, line)| !line.is_empty())
            .peekable();
        while let Some((i, line)) = lines.next() {
            if !line.contains(japanese) {
                continue;
            }
            let both = if f.path.ends_with(".sh") {
                translated_case(line, lines.peek().map(|(_, line)| *line))
            } else {
                line.contains("ja = ") && line.contains("en = ")
            };
            if !both {
                out.push(format!("{}:{}: 日本語だけの文がある。英語と並べて書く: {how}", f.path, i + 1));
            }
        }
    }
    out
}

/// 行の `#` から後ろを除く。引用符の中の `#` と、`${1#?}` のように、前に空白の無い `#` は、文の一部。
fn without_comment(line: &str) -> &str {
    let (mut quote, mut before) = (None, ' ');
    for (i, c) in line.char_indices() {
        match quote {
            None if c == '#' && before.is_whitespace() => return &line[..i],
            None if c == '"' || c == '\'' => quote = Some(c),
            Some(open) if c == open => quote = None,
            _ => {}
        }
        before = c;
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn program_names_follow_toml_syntax_and_only_come_from_bundled_manifests() {
        let file = |path: &str, text: &str| File { path: path.into(), text: text.into() };
        let files = [
            file("plugins/x/plugin.toml", "  'programs'=[\n  'first', # comment\n  \"sec\\u006Fnd\",\n]"),
            file("plugins/y/plugin.toml", "[env]\nprograms = 'other'"),
            file("plugins/x/example/plugin.toml", "programs = ['example']"),
            file("plugins/x/other.toml", "programs = ['other']"),
        ];
        assert_eq!(programs(&files), ["first", "second"]);
    }

    #[test]
    fn a_text_only_in_japanese_is_reported() {
        let found = |path: &str, text: &str| untranslated(&[File { path: path.into(), text: text.into() }]).len();
        for (path, text) in [
            ("plugins/x/plugin.toml", "title = \"モデル\" # model"),
            ("plugins/x/plugin.toml", "title = { ja = \"モデル\" }"),
            ("plugins/x/a.sh", "echo \"ありません #1\" >&2"),
            ("plugins/x/a.sh", "  *) echo '（none）' ;;"),
            ("plugins/x/a.sh", "case $TASK_LANGUAGE in\n  ja) echo 'ありません' ;;\nesac\n*) echo other ;;"),
            ("plugins/x/a.sh", "case $TASK_LANGUAGE in\n  ja) echo 'ありません' ;;\n  *) ;;\nesac"),
        ] {
            assert_eq!(found(path, text), 1, "{path}: {text}");
        }
        for (path, text) in [
            ("plugins/x/plugin.toml", "# 説明\ntitle = \"Claude Code\" # 説明"),
            ("plugins/x/plugin.toml", "title = { ja = \"モデル\", en = \"Model\" }"),
            ("plugins/x/a.sh", "home=${1#?} # 先頭を除く"),
            ("plugins/x/a.sh", "case $TASK_LANGUAGE in ja) echo \"ありません\" ;; *) echo \"None\" ;; esac >&2"),
            ("plugins/x/a.sh", "awk '\n  # 日本語の説明\n  { print }\n'"),
            ("plugins/x/a.sh", "case $TASK_LANGUAGE in\n  ja) echo \"ありません\" ;;\n  *) echo \"None\" ;;\nesac"),
            (
                "plugins/x/a.sh",
                "case $TASK_LANGUAGE in\n  ja) echo 'ありません' ;;\n  # 英語\n  en) echo 'None' ;;\nesac",
            ),
            ("plugins/README.md", "日本語"),
        ] {
            assert_eq!(found(path, text), 0, "{path}: {text}");
        }
    }

    #[test]
    fn what_ties_a_plugin_and_the_app_together_is_reported() {
        let found = |path: &str, text: &str| {
            let files = [("plugins/x/plugin.toml", "id = \"x\""), (path, text)];
            entangled(&files.map(|(path, text)| File { path: path.into(), text: text.into() })).len()
        };
        for (path, text) in [
            ("plugins/x/a.sh", ". \"$here/../y/lib.sh\""),
            ("plugins/x/a.js", "import '../../ui/src/a.ts'"),
            ("plugins/x/a.sh", "nc -U \"$TASK_SOCKET\""),
            ("plugins/x/a.sh", "cat \"$data/config.toml\""),
            ("plugins/y/plugin.toml", "run = \"../x/a.sh\""),
            ("crates/a/src/lib.rs", "include_str!(\"../../../plugins/x/a.sh\")"),
            ("ui/src/a.ts", "import '../../plugins/x/a.js'"),
        ] {
            assert_eq!(found(path, text), 1, "{path}: {text}");
        }
        for (path, text) in [
            ("plugins/x/a.sh", "\"$TASK_CLI\" tab open"),
            ("plugins/x/a.sh", "cat \"$TOOL_HOME/config.toml\""),
            ("plugins/y/plugin.toml", "detail = \"例: --add-dir ../docs\""),
            ("plugins/README.md", "plugins/x/a.sh"),
            ("crates/a/src/lib.rs", "data.join(\"plugins\")"),
            ("ui/src/a.test.ts", "plugins/x/a.js"),
        ] {
            assert_eq!(found(path, text), 0, "{path}: {text}");
        }
    }
}
