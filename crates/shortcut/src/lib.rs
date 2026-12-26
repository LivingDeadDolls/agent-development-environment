//! 操作のキー（ショートカット）。

mod keys;

pub use keys::Keys;

use std::collections::HashMap;

/// macOS のどのアプリでも同じ操作に使うキー。メニューの標準の項目（コピー・終了など）が使い、変えられない。
const SYSTEM: &[&str] = &[
    "cmd+c",
    "cmd+v",
    "cmd+x",
    "cmd+a",
    "cmd+z",
    "cmd+shift+z",
    "cmd+q",
    "cmd+alt+q",
    "cmd+h",
    "cmd+alt+h",
    "cmd+m",
    "cmd+ctrl+f",
];

/// 操作 1 つに付いているキー。
#[derive(Debug, Clone, PartialEq)]
pub struct Assigned {
    pub keys: Option<Keys>,
    /// 設定に書いてあるもの（無ければ、標準のもの）を、使えない理由
    pub refused: Option<Refused>,
}

/// キーを付けられない理由。
#[derive(Debug, Clone, PartialEq)]
pub enum Refused {
    /// 書き方が違う
    Unreadable(String),
    /// ターミナルの入力に使う
    Input(Keys),
    /// macOS のどのアプリでも、同じ操作に使う
    System(Keys),
    /// ほかの操作に付いている
    Taken { keys: Keys, by: String },
}

/// 使ってよいキーか。空なら、付けないという意味。
fn usable(text: &str) -> Result<Option<Keys>, Refused> {
    if text.trim().is_empty() {
        return Ok(None);
    }
    let keys: Keys = text.parse().map_err(|()| Refused::Unreadable(text.into()))?;
    if keys.is_input() {
        return Err(Refused::Input(keys));
    }
    if SYSTEM.contains(&keys.to_string().as_str()) {
        return Err(Refused::System(keys));
    }
    Ok(Some(keys))
}

/// 操作の順に、今のキーを付ける。`operations` は、名前と標準のキー（無ければ空）。`written` は、設定に書いてあるもの（空なら、外してある）。
/// 使えないものが書いてあれば、標準のキーにする。同じキーがぶつかったら、書いてあるほうを使う。どちらも書いてあれば、先に並ぶほう。
pub fn assign(operations: &[(&str, &str)], written: impl Fn(&str) -> Option<String>) -> Vec<Assigned> {
    let (mut all, mut own) = (vec![], vec![]);
    for (id, usual) in operations {
        let chosen = written(id).map(|text| usable(&text));
        own.push(matches!(chosen, Some(Ok(_))));
        all.push(match chosen {
            Some(Ok(keys)) => Assigned { keys, refused: None },
            other => Assigned { keys: usable(usual).unwrap_or(None), refused: other.and_then(Result::err) },
        });
    }
    let mut taken: HashMap<Keys, &str> = HashMap::new();
    for turn in [true, false] {
        for (i, (id, _)) in operations.iter().enumerate().filter(|(i, _)| own[*i] == turn) {
            let Some(keys) = all[i].keys.clone() else { continue };
            if let Some(by) = taken.get(&keys) {
                let by = (*by).to_owned();
                all[i].keys = None;
                all[i].refused.get_or_insert(Refused::Taken { keys, by });
            } else {
                taken.insert(keys, id);
            }
        }
    }
    all
}

/// 付けてよいキーか。`others` は、ほかの操作の名前と、今のキー。空なら、外すという意味。
pub fn check<'a>(others: impl IntoIterator<Item = (&'a str, &'a Keys)>, text: &str) -> Result<Option<Keys>, Refused> {
    let Some(keys) = usable(text)? else { return Ok(None) };
    match others.into_iter().find(|(_, other)| **other == keys) {
        Some((by, _)) => Err(Refused::Taken { keys, by: by.into() }),
        None => Ok(Some(keys)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 操作の順に、付いているキーと、使えない理由。
    fn assigned(written: &[(&str, &str)]) -> Vec<(String, Option<Refused>)> {
        let operations = [("new", "cmd+t"), ("close", "cmd+w"), ("next", "ctrl+tab"), ("list", ""), ("x.go", "")];
        let written = |id: &str| written.iter().find(|(name, _)| *name == id).map(|(_, text)| text.to_string());
        let text = |keys: Option<Keys>| keys.map(|keys| keys.to_string()).unwrap_or_default();
        assign(&operations, written).into_iter().map(|one| (text(one.keys), one.refused)).collect()
    }

    fn keys(text: &str) -> Keys {
        text.parse().unwrap()
    }

    #[test]
    fn written_keys_replace_the_usual_ones_and_an_empty_one_takes_it_off() {
        let plain = |all: [&str; 5]| all.map(|text| (text.to_owned(), None)).to_vec();
        assert_eq!(assigned(&[]), plain(["cmd+t", "cmd+w", "ctrl+tab", "", ""]));
        let written = [("new", "Shift+Cmd+T"), ("close", ""), ("x.go", "cmd+t"), ("typo", "cmd+k")];
        assert_eq!(assigned(&written), plain(["cmd+shift+t", "", "ctrl+tab", "", "cmd+t"]));
    }

    #[test]
    fn a_key_that_cannot_be_used_leaves_the_usual_one_and_the_others() {
        for (text, refused) in [
            ("foo", Refused::Unreadable("foo".into())),
            ("3", Refused::Input(keys("3"))),
            ("ctrl+c", Refused::Input(keys("ctrl+c"))),
            ("cmd+c", Refused::System(keys("cmd+c"))),
        ] {
            let all = assigned(&[("new", text), ("list", "cmd+l")]);
            assert_eq!(all[0], ("cmd+t".into(), Some(refused)), "{text}");
            assert_eq!([&all[1].0, &all[3].0], ["cmd+w", "cmd+l"]);
        }
    }

    #[test]
    fn when_two_have_the_same_key_the_written_one_has_it() {
        let taken = |text: &str, by: &str| Some(Refused::Taken { keys: keys(text), by: by.into() });
        let all = assigned(&[("list", "cmd+t")]);
        assert_eq!([&all[0], &all[3]], [&(String::new(), taken("cmd+t", "list")), &("cmd+t".into(), None)]);
        let all = assigned(&[("list", "cmd+k"), ("x.go", "cmd+k")]);
        assert_eq!([&all[3], &all[4]], [&("cmd+k".into(), None), &(String::new(), taken("cmd+k", "list"))]);
        // 読めないので標準のキーに戻したが、それもほかに使われている。直してもらうのは、読めないほう
        let all = assigned(&[("new", "foo"), ("list", "cmd+t")]);
        assert_eq!(all[0], (String::new(), Some(Refused::Unreadable("foo".into()))));
    }

    #[test]
    fn a_leading_zero_does_not_make_another_function_key() {
        let used = keys("cmd+f1");
        assert_eq!(check([("list", &used)], "cmd+f01"), Err(Refused::Taken { keys: used, by: "list".into() }));
    }

    #[test]
    fn a_key_in_use_is_not_taken_over() {
        let [new, close] = ["cmd+t", "cmd+w"].map(keys);
        let check = |text: &str| check([("new", &new), ("close", &close)], text);
        assert_eq!(check("Cmd+K"), Ok(Some(keys("cmd+k"))));
        assert_eq!(check(" "), Ok(None));
        assert_eq!(check("cmd+w"), Err(Refused::Taken { keys: close.clone(), by: "close".into() }));
        assert_eq!(check("a"), Err(Refused::Input(keys("a"))));
        assert_eq!(check("alt+cmd+h"), Err(Refused::System(keys("cmd+alt+h"))));
        assert_eq!(check("cmd+tt"), Err(Refused::Unreadable("cmd+tt".into())));
    }
}
