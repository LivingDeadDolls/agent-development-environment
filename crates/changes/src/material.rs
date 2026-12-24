//! コミットメッセージを書いてもらうときに渡す、変更の中身。

use crate::{File, Kind, Patch};

/// 差分の長さ（バイト）。ファイル 1 つの分と、全部。多すぎると、書くのに時間がかかる
const EACH: usize = 6 * 1024;
const ALL: usize = 60 * 1024;

/// 変更の中身を、タグで分けた文字にする。`patches` は `files` の順で、読めなかったものは None。`recent` は、最近のコミットの題。
/// 入りきらないものと、鍵の入っていそうなものは、名前だけを渡す。
pub fn material(files: &[File], patches: &[Option<Patch>], branch: Option<&str>, recent: &[String]) -> String {
    let tag = |name: &str, text: &str| match text.trim_end() {
        "" => String::new(),
        text => format!("<{name}>\n{text}\n</{name}>\n"),
    };
    let mut diff = String::new();
    for (file, patch) in files.iter().zip(patches) {
        let named = secret(&file.path) || file.old.as_deref().is_some_and(secret);
        let patch = patch.as_ref().filter(|patch| !patch.hunks.is_empty() && !named && !holds_secret(patch));
        let Some(Patch { hunks, .. }) = patch else { continue };
        let lines = hunks.iter().flat_map(|hunk| {
            std::iter::once(format!("@@ -{} +{} @@ {}", hunk.old, hunk.new, hunk.title)).chain(hunk.lines.clone())
        });
        let text = lines.collect::<Vec<_>>().join("\n");
        let kept = &text[..text.floor_char_boundary(EACH)];
        let more = if kept.len() < text.len() { "\n…" } else { "" };
        let one = format!("--- {}\n{kept}{more}\n", file.path);
        if diff.len() + one.len() <= ALL {
            diff += &one;
        }
    }
    let files: Vec<_> = files.iter().map(line).collect();
    [
        tag("branch", branch.unwrap_or_default()),
        tag("recent", &recent.join("\n")),
        tag("files", &files.join("\n")),
        tag("diff", &diff),
    ]
    .concat()
}

fn line(file: &File) -> String {
    let kind = match file.kind {
        Kind::Added => "added",
        Kind::Changed => "changed",
        Kind::Deleted => "deleted",
        Kind::Renamed => "renamed",
        Kind::Copied => "copied",
        Kind::Retyped => "retyped",
    };
    let old = file.old.as_ref().map(|old| format!("{old} -> ")).unwrap_or_default();
    let counts = file.added.zip(file.deleted).map(|(a, d)| format!(" (+{a} -{d})")).unwrap_or_default();
    format!("{kind} {old}{}{counts}", file.path)
}

/// 鍵やパスワードの入っていそうな名前か。送ったものは取り消せないので、広めに見る（名前だけは渡す）。
fn secret(path: &str) -> bool {
    let path = path.to_lowercase();
    let (folder, name) = path.rsplit_once('/').unwrap_or(("", &path));
    let extension = name.trim_start_matches('.').rsplit_once('.').map_or("", |(_, extension)| extension);
    let starts = [
        ".env",
        ".netrc",
        "_netrc",
        ".npmrc",
        ".pypirc",
        ".pgpass",
        ".my.cnf",
        ".htpasswd",
        ".dockercfg",
        "kubeconfig",
    ];
    let starts = starts.iter().chain(&["id_rsa", "id_dsa", "id_ecdsa", "id_ed25519"]);
    let keys = ["env", "pem", "key", "p8", "p12", "pfx", "ppk", "jks", "keystore", "kdbx", "tfvars", "tfstate"];
    // プログラム（secret_store.rs など）は、中身を渡す
    let data = [
        "",
        "json",
        "yaml",
        "yml",
        "toml",
        "ini",
        "cfg",
        "conf",
        "txt",
        "properties",
        "xml",
        "plist",
        "csv",
        "bak",
        "backup",
        "old",
    ];
    let words = [
        "secret",
        "credential",
        "password",
        "passwd",
        "service-account",
        "service_account",
        "serviceaccount",
        "tfstate",
    ];
    starts.into_iter().any(|start| name.starts_with(start))
        || keys.contains(&extension)
        || data.contains(&extension) && words.iter().any(|word| name.contains(word))
        || folder.split('/').any(|part| [".ssh", ".aws", ".kube", ".docker", ".gnupg"].contains(&part))
}

/// 中身に、鍵がそのまま書いてあるか。よくあるサービスの鍵の、決まった始まり方だけを見る。
fn holds_secret(patch: &Patch) -> bool {
    let marks = [
        "PRIVATE KEY-----",
        "sk-ant-",
        "sk-proj-",
        "sk-or-",
        "ghp_",
        "gho_",
        "github_pat_",
        "glpat-",
        "xoxb-",
        "xoxp-",
        "AKIA",
        "AIza",
    ];
    patch.hunks.iter().flat_map(|hunk| &hunk.lines).any(|line| marks.iter().any(|mark| line.contains(mark)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Area, Hunk};

    fn file(path: &str) -> File {
        File {
            area: Area::Staged,
            path: path.into(),
            old: None,
            kind: Kind::Changed,
            added: Some(1),
            deleted: Some(0),
            submodule: false,
            sides: None,
        }
    }

    fn patch(line: &str) -> Option<Patch> {
        let hunk = Hunk { old: 1, new: 1, title: "fn a()".into(), lines: vec![line.into()] };
        Some(Patch { hunks: vec![hunk], ..Patch::default() })
    }

    #[test]
    fn the_material_holds_the_changes_without_what_may_be_a_key() {
        let renamed = File { old: Some("old".into()), kind: Kind::Renamed, added: None, ..file("a") };
        let files = [renamed, file("b.png"), file("web/.env.local"), file("Server.PEM")];
        let patches = [patch("+x"), None, patch("+KEY=1"), patch("+KEY=2")];
        assert_eq!(
            material(&files, &patches, None, &["直す".into()]),
            "<recent>\n直す\n</recent>\n<files>\nrenamed old -> a\nchanged b.png (+1 -0)\nchanged web/.env.local (+1 -0)\nchanged Server.PEM (+1 -0)\n</files>\n<diff>\n--- a\n@@ -1 +1 @@ fn a()\n+x\n</diff>\n"
        );
    }

    #[test]
    fn only_the_names_of_files_that_may_hold_a_key_are_told() {
        let told = |file: File, line: &str| material(&[file], &[patch(line)], None, &[]).contains("<diff>");
        for path in [
            ".env.production",
            "prod.env",
            "secret.yaml",
            "k8s/Secrets.yml",
            ".git-credentials",
            "aws_credentials",
            ".aws/config",
            "service-account.json",
            "terraform.tfstate",
            "terraform.tfstate.backup",
            ".pgpass",
            "kubeconfig",
            "config/db-password.txt",
            "a/id_rsa",
        ] {
            assert!(!told(file(path), "+x"), "{path}");
        }
        for path in ["src/secret_store.rs", "ui/PasswordField.svelte", "environment.ts", "keys.md", "src/env.rs"] {
            assert!(told(file(path), "+x"), "{path}");
        }
        assert!(!told(File { old: Some(".env".into()), kind: Kind::Renamed, ..file("env.sample") }, "+x"), "前の名前");
        assert!(!told(file("a.ts"), "+const key = \"sk-ant-api03-x\""));
        assert!(!told(file("a.txt"), "+-----BEGIN OPENSSH PRIVATE KEY-----"));
    }

    #[test]
    fn a_huge_change_is_cut_without_breaking_a_letter() {
        let files: Vec<_> = (0..30).map(|n| file(&format!("f{n}"))).collect();
        let patches = vec![patch(&format!("+{}", "あ".repeat(EACH))); 30];
        let text = material(&files, &patches, Some("fix/a"), &[]);
        assert!(text.len() < ALL + 2000, "{}", text.len());
        assert!(text.contains("\n…\n--- f1\n") && text.contains("changed f29"), "入りきらないものも、名前は渡す");
    }
}
