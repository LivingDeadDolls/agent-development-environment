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
        let patch = patch.as_ref().filter(|patch| !patch.hunks.is_empty() && !secret(&file.path));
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

/// 鍵やパスワードの入っていそうな名前か。
fn secret(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path).to_lowercase();
    let extension = name.rsplit_once('.').map_or("", |(_, extension)| extension);
    [".env", "id_rsa", "id_dsa", "id_ecdsa", "id_ed25519", "credentials", "secrets", ".netrc", ".npmrc"]
        .iter()
        .any(|start| name.starts_with(start))
        || ["pem", "key", "p8", "p12", "pfx", "jks", "keystore", "tfvars"].contains(&extension)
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
    fn a_huge_change_is_cut_without_breaking_a_letter() {
        let files: Vec<_> = (0..30).map(|n| file(&format!("f{n}"))).collect();
        let patches = vec![patch(&format!("+{}", "あ".repeat(EACH))); 30];
        let text = material(&files, &patches, Some("fix/a"), &[]);
        assert!(text.len() < ALL + 2000, "{}", text.len());
        assert!(text.contains("\n…\n--- f1\n") && text.contains("changed f29"), "入りきらないものも、名前は渡す");
    }
}
