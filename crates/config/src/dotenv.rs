//! `.env` の中身を読む。

/// 環境変数の名前にできるか。
pub fn is_env_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// 書いてある順の、名前と値。読めない行は飛ばす。`"…"` の中では、`\n` などと、続く行も使える。`'…'` は、そのままの文字。
pub fn read_env(text: &str) -> Vec<(String, String)> {
    let mut found = vec![];
    let mut rest = text;
    while !rest.is_empty() {
        let line = rest.lines().next().unwrap_or_default();
        let named = line.find('=').map(|at| (line[..at].trim(), at + 1));
        let named = named.map(|(name, at)| (name.strip_prefix("export ").unwrap_or(name).trim(), at));
        if let Some((name, at)) = named.filter(|(name, _)| is_env_name(name)) {
            let (value, after) = value(&rest[at..]);
            found.push((name.to_owned(), value));
            rest = after;
        }
        rest = rest.split_once('\n').map_or("", |(_, next)| next);
    }
    found
}

/// `=` の後ろから読んだ値と、その続き。
fn value(from: &str) -> (String, &str) {
    let body = from.trim_start_matches([' ', '\t']);
    if let Some((value, after)) = body.strip_prefix('\'').and_then(|inner| inner.split_once('\'')) {
        return (value.into(), after);
    }
    if let Some(inner) = body.strip_prefix('"') {
        let mut value = String::new();
        let mut chars = inner.char_indices();
        while let Some((at, c)) = chars.next() {
            match c {
                '"' => return (value, &inner[at + 1..]),
                '\\' => value.extend(chars.next().map(|(_, c)| match c {
                    'n' => '\n',
                    't' => '\t',
                    'r' => '\r',
                    c => c,
                })),
                c => value.push(c),
            }
        }
        // 閉じていなければ、この行だけを、書いてあるとおりに読む
    }
    // `A= # 後で` の、値の無いものも
    let line = from.lines().next().unwrap_or_default();
    (line.split_once(" #").map_or(line, |(value, _)| value).trim().into(), body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_written_in_a_dotenv_file_is_read() {
        let text = "# all\nA=1\n export B = two words # why\nC=\"x\\ny \\\"q\\\" # not a comment\"  # why\nD='$HOME\\n'\nE=\nJ= # later\nbad line\n1F=x\nG=\"line\nnext\"\nH=\"open\nI=http://a/#b\nA=2";
        let found = read_env(text);
        let expected = [
            ("A", "1"),
            ("B", "two words"),
            ("C", "x\ny \"q\" # not a comment"),
            ("D", "$HOME\\n"),
            ("E", ""),
            ("J", ""),
            ("G", "line\nnext"),
            ("H", "\"open"),
            ("I", "http://a/#b"),
            ("A", "2"),
        ];
        assert_eq!(found, expected.map(|(name, value)| (name.to_owned(), value.to_owned())));
        assert_eq!(["A_1", "_a", "1a", "a-b", "", "あ"].map(is_env_name), [true, true, false, false, false, false]);
    }
}
