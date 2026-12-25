//! 同梱のプラグインと本体が、互いのファイルに触れていないか。フォルダごと別のリポジトリに移せる状態を保つ。
//! プラグインの文が、日本語と英語の両方にあるか（文言の表を使わないので、表の検査では見つからない）。

use crate::repo::{File, is_handwritten_product};

/// プラグインの中に書いてはいけないもの: 本体のフォルダ、ほかのプラグインのフォルダ、アプリが内部で使うもの（設定ファイルは、名前ではなく
/// 置き場所で見る。config.toml は、ほかの道具も使う名前なので）。
const INSIDE: &[&str] = &["crates/", "ui/src", "apps/", "plugins/", "TASK_SOCKET", "state.db", "Application Support"];

pub fn entangled(files: &[File]) -> Vec<String> {
    let bundled: Vec<_> =
        files.iter().filter_map(|f| Some((f, f.path.strip_prefix("plugins/")?.split_once('/')?.0))).collect();
    let mut out = vec![];
    for (f, _) in &bundled {
        // 宣言では、値の途中の ../ は、説明の中の例のことがある
        let outside = if f.path.ends_with(".toml") { "\"../" } else { "../" };
        for (i, line) in f.text.lines().enumerate() {
            if let Some(found) = INSIDE.iter().chain([&outside]).find(|word| line.contains(**word)) {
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
            if let Some((_, id)) = bundled.iter().find(|(_, id)| line.contains(&format!("plugins/{id}/"))) {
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

/// 日本語だけの文。1 行に両方を書く決まりにして、行ごとに見る。
pub fn untranslated(files: &[File]) -> Vec<String> {
    let japanese = |c: char| matches!(c, '\u{3000}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{ff01}'..='\u{ff60}');
    let mut out = vec![];
    for f in files.iter().filter(|f| f.path.starts_with("plugins/")) {
        let (both, how): (fn(&str) -> bool, _) = match f.path.rsplit_once('.') {
            Some((_, "toml")) => {
                (|line| line.contains("ja = ") && line.contains("en = "), "{ ja = \"…\", en = \"…\" }")
            }
            Some((_, "sh")) => (
                |line| line.starts_with("ja)") || (line.contains(" ja)") && line.contains(" *)")),
                "case $TASK_LANGUAGE in ja) … ;; *) … ;; esac",
            ),
            _ => continue,
        };
        for (i, line) in f.text.lines().enumerate() {
            let line = without_comment(line).trim();
            if line.contains(japanese) && !both(line) {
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
    fn a_text_only_in_japanese_is_reported() {
        let found = |path: &str, text: &str| untranslated(&[File { path: path.into(), text: text.into() }]).len();
        for (path, text) in [
            ("plugins/x/plugin.toml", "title = \"モデル\" # model"),
            ("plugins/x/plugin.toml", "title = { ja = \"モデル\" }"),
            ("plugins/x/a.sh", "echo \"ありません #1\" >&2"),
            ("plugins/x/a.sh", "  *) echo '（none）' ;;"),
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
            ("plugins/x/a.sh", "cat \"$HOME/Library/Application Support/app/config.toml\""),
            ("plugins/y/plugin.toml", "run = \"../x/a.sh\""),
            ("crates/a/src/lib.rs", "include_str!(\"../../../plugins/x/a.sh\")"),
            ("ui/src/a.ts", "import '../../plugins/x/a.js'"),
        ] {
            assert_eq!(found(path, text), 1, "{path}: {text}");
        }
        for (path, text) in [
            ("plugins/x/a.sh", "\"$TASK_CLI\" tab open"),
            ("plugins/x/a.sh", "grep provider \"$HOME/.tool/config.toml\""),
            ("plugins/y/plugin.toml", "detail = \"例: --add-dir ../docs\""),
            ("plugins/README.md", "plugins/x/a.sh"),
            ("crates/a/src/lib.rs", "data.join(\"plugins\")"),
            ("ui/src/a.test.ts", "plugins/x/a.js"),
        ] {
            assert_eq!(found(path, text), 0, "{path}: {text}");
        }
    }
}
