use serde::Deserialize;
use serde_json::{Value, json};

use crate::repo::{File, root};

const SOURCE: &str = "brand.toml";
const TAURI_TEMPLATE: &str = "apps/desktop/tauri.conf.template.json";
const TAURI: &str = "apps/desktop/tauri.conf.json";
const FTL: &str = "messages/brand.ftl";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Brand {
    pub name: String,
    pub identifier: String,
}

pub fn read() -> Brand {
    toml::from_str(&source(SOURCE)).expect("brand.toml を読めない")
}

/// 生成物のパスと中身。
pub fn generate(brand: &Brand) -> Vec<(&'static str, String)> {
    let plain = |c: char| c.is_alphanumeric() || c == ' ';
    let ok = !brand.name.is_empty() && brand.name.trim() == brand.name && brand.name.chars().all(plain);
    assert!(ok, "製品名には文字・数字と、語の間の空白だけを使う");
    let mut conf: Value = serde_json::from_str(&source(TAURI_TEMPLATE)).expect("テンプレートを読めない");
    conf["productName"] = json!(brand.name);
    conf["identifier"] = json!(brand.identifier);
    for window in conf["app"]["windows"].as_array_mut().expect("windows がない") {
        window["title"] = json!(brand.name);
    }
    vec![
        (TAURI, serde_json::to_string_pretty(&conf).expect("JSON にできない") + "\n"),
        (
            FTL,
            format!(
                "# {SOURCE} から `mise run gen` で作る。手で直さない\n-app = {}\n-command = {}\n",
                brand.name,
                brand.name.to_lowercase().replace(' ', "-")
            ),
        ),
    ]
}

fn source(path: &str) -> String {
    std::fs::read_to_string(root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// 製品名の直書き。
pub fn written_elsewhere(files: &[File], name: &str) -> Vec<String> {
    let name = name.to_lowercase();
    let mut out = vec![];
    for f in files.iter().filter(|f| ![SOURCE, TAURI, FTL].contains(&f.path.as_str())) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_is_reported_outside_its_source() {
        let file = |path: &str, text: &str| File { path: path.into(), text: text.into() };
        let files = [file("brand.toml", "Zeta"), file("messages/brand.ftl", "Zeta"), file("a.md", "x\nzeta-app")];
        let violations = written_elsewhere(&files, "Zeta");
        assert_eq!(violations.len(), 1);
        assert!(violations[0].starts_with("a.md:2:"), "{violations:?}");
    }
}
