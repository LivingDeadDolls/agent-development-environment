/// シェルに打ち込む文字にする。シェル（zsh・bash・fish）に、特別な意味で読まれないように囲む。要らないときは囲まない。
/// 改行のほかの制御文字は除く（Ctrl-C は、囲んでいても行を打ち切り、続きがコマンドとして実行される。タブは補完になる）。
pub fn quoted(word: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "_./:@+-".contains(c);
    if !word.is_empty() && word.chars().all(plain) {
        return word.into();
    }
    let text = word.replace('\t', " ").replace(|c: char| c.is_control() && c != '\n', "");
    // fish は、囲みの中でも \' と \\ を特別に読むので、\ も囲みの外に出す
    let escaped: String = text.trim_end_matches('\n').chars().fold(String::new(), |all, c| match c {
        '\'' | '\\' => all + "'\\" + c.encode_utf8(&mut [0; 4]) + "'",
        _ => all + c.encode_utf8(&mut [0; 4]),
    });
    format!("'{escaped}'")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quoted_words_reach_the_shell_as_they_are() {
        for word in ["it's", "\\", "a\\'; echo X; #", "$(id) `id` $HOME !! *", "1 行目\n2 行目", "", "--opt=x"] {
            let script = format!("printf %s {}", quoted(word));
            for shell in ["/bin/sh", "/bin/zsh", "/bin/bash"] {
                let output = std::process::Command::new(shell).args(["-c", &script]).output().unwrap();
                assert_eq!(String::from_utf8(output.stdout).unwrap(), word, "{shell} {script}");
            }
        }
        assert_eq!([quoted("a/b.c-1"), quoted("a\u{3}\tb\n")], ["a/b.c-1", "'a b'"]);
        // fish では、\ が囲みの中にあると、続きの ' で囲みが終わらない
        assert_eq!(quoted("\\'"), r"''\\''\'''");
    }
}
