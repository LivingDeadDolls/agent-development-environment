//! 同梱のプラグインと本体が、互いのファイルに触れていないか。フォルダごと別のリポジトリに移せる状態を保つ。

use crate::repo::{File, is_handwritten_product};

/// プラグインの中に書いてはいけないもの: 本体のフォルダ、ほかのプラグインのフォルダ、アプリが内部で使うもの。
const INSIDE: &[&str] = &["crates/", "ui/src", "apps/", "plugins/", "TASK_SOCKET", "state.db", "config.toml"];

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

#[cfg(test)]
mod tests {
    use super::*;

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
            ("plugins/y/plugin.toml", "run = \"../x/a.sh\""),
            ("crates/a/src/lib.rs", "include_str!(\"../../../plugins/x/a.sh\")"),
            ("ui/src/a.ts", "import '../../plugins/x/a.js'"),
        ] {
            assert_eq!(found(path, text), 1, "{path}: {text}");
        }
        for (path, text) in [
            ("plugins/x/a.sh", "\"$TASK_CLI\" tab open"),
            ("plugins/y/plugin.toml", "detail = \"例: --add-dir ../docs\""),
            ("plugins/README.md", "plugins/x/a.sh"),
            ("crates/a/src/lib.rs", "data.join(\"plugins\")"),
            ("ui/src/a.test.ts", "plugins/x/a.js"),
        ] {
            assert_eq!(found(path, text), 0, "{path}: {text}");
        }
    }
}
