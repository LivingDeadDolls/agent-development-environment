use std::{fmt, str::FromStr};

/// 一緒に押すキー 1 組。`cmd+shift+d` のように書く。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Keys {
    pub cmd: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    /// 修飾キー無しで打てる文字（英字は小文字）か、文字でないキーの名前（`NAMED` と f1〜f20）
    pub key: String,
}

/// 文字でないキーの名前と、メニューで使われる記号。
const NAMED: &[(&str, &str)] = &[
    ("enter", "↩"),
    ("tab", "⇥"),
    ("space", "Space"),
    ("backspace", "⌫"),
    ("delete", "⌦"),
    ("escape", "⎋"),
    ("left", "←"),
    ("right", "→"),
    ("up", "↑"),
    ("down", "↓"),
    ("home", "↖"),
    ("end", "↘"),
    ("pageup", "⇞"),
    ("pagedown", "⇟"),
];

impl Keys {
    fn is_character(&self) -> bool {
        self.key.chars().count() == 1
    }

    /// ターミナルに届けるキーか。操作に使ってよいのは、⌘ が付くものと、⌃⇥、⌃ に ⇧ か ⌥ が付くものだけ。
    /// ⌃⇧ と記号は、⌃ だけのときと同じく届ける（英語配列では、⌃_ や ⌃^ を ⇧ と一緒に打つ）。
    pub(crate) fn is_input(&self) -> bool {
        let shifted = self.shift && (!self.is_character() || self.key.chars().all(char::is_alphabetic));
        !(self.cmd || self.ctrl && (self.alt || shifted || self.key == "tab"))
    }

    /// メニューと同じ書き方（⇧⌘D など）。
    pub fn symbols(&self) -> String {
        let held = [(self.ctrl, "⌃"), (self.alt, "⌥"), (self.shift, "⇧"), (self.cmd, "⌘")];
        let named = NAMED.iter().find(|(name, _)| *name == self.key).map(|(_, symbol)| (*symbol).to_owned());
        let held = held.into_iter().filter(|(on, _)| *on).map(|(_, symbol)| symbol);
        held.collect::<String>() + &named.unwrap_or_else(|| self.key.to_uppercase())
    }
}

/// 設定ファイルに書く形。
impl fmt::Display for Keys {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let held = [(self.cmd, "cmd+"), (self.ctrl, "ctrl+"), (self.alt, "alt+"), (self.shift, "shift+")];
        held.into_iter().filter(|(on, _)| *on).try_for_each(|(_, name)| f.write_str(name))?;
        f.write_str(&self.key)
    }
}

impl FromStr for Keys {
    type Err = ();

    /// 修飾キーの順と、大文字か小文字かは問わない。
    fn from_str(text: &str) -> Result<Self, ()> {
        let text = text.to_lowercase();
        let (held, key) = match text.rsplit_once('+') {
            None => (None, text.trim()),
            // 最後の「+」は、区切りではなくキー（cmd++）
            Some(("", "")) => (None, "+"),
            Some((held, "")) => (Some(held.strip_suffix('+').ok_or(())?), "+"),
            Some((held, key)) => (Some(held), key.trim()),
        };
        let mut keys = Self { cmd: false, ctrl: false, alt: false, shift: false, key: String::new() };
        for name in held.into_iter().flat_map(|held| held.split('+')) {
            match name.trim() {
                "cmd" | "command" => keys.cmd = true,
                "ctrl" | "control" => keys.ctrl = true,
                "alt" | "option" => keys.alt = true,
                "shift" => keys.shift = true,
                _ => return Err(()),
            }
        }
        if let Some(number @ 1..=20) = key.strip_prefix('f').and_then(|n| n.parse::<u8>().ok()) {
            keys.key = format!("f{number}");
            return Ok(keys);
        }
        keys.key = match key {
            "esc" => "escape",
            "return" => "enter",
            key => key,
        }
        .into();
        let known = NAMED.iter().any(|(name, _)| *name == keys.key);
        let written = keys.is_character() && keys.key.chars().all(|c| !c.is_whitespace() && !c.is_control());
        if known || written { Ok(keys) } else { Err(()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_read_in_any_order_and_written_in_one() {
        for (text, written, symbols) in [
            ("cmd+t", "cmd+t", "⌘T"),
            (" Shift + Command + D", "cmd+shift+d", "⇧⌘D"),
            ("ctrl+shift+tab", "ctrl+shift+tab", "⌃⇧⇥"),
            ("option+cmd+control+Left", "cmd+ctrl+alt+left", "⌃⌥⌘←"),
            ("cmd++", "cmd++", "⌘+"),
            ("cmd+shift+;", "cmd+shift+;", "⇧⌘;"),
            ("cmd+¥", "cmd+¥", "⌘¥"),
            ("cmd+return", "cmd+enter", "⌘↩"),
            ("f12", "f12", "F12"),
            ("cmd+F01", "cmd+f1", "⌘F1"),
            ("cmd+f020", "cmd+f20", "⌘F20"),
            ("cmd+space", "cmd+space", "⌘Space"),
            ("+", "+", "+"),
        ] {
            let keys: Keys = text.parse().expect(text);
            assert_eq!((keys.to_string(), keys.symbols()), (written.into(), symbols.into()), "{text}");
            assert_eq!(keys.to_string().parse(), Ok(keys));
        }
        for wrong in
            ["", " ", "cmd", "cmd+", "cmd+ ", "+t", "cmd+shift", "hyper+t", "cmd+tt", "f0", "f21", "cmd+t+d", "\u{1b}"]
        {
            assert_eq!(wrong.parse::<Keys>(), Err(()), "{wrong:?}");
        }
    }

    #[test]
    fn what_programs_in_a_terminal_need_is_told_apart() {
        let input = |text: &str| text.parse::<Keys>().expect(text).is_input();
        for text in ["a", "shift+a", "enter", "shift+enter", "shift+tab", "f5", "ctrl+c", "ctrl+space", "ctrl+left"] {
            assert!(input(text), "{text}");
        }
        // Meta と、Option で打つ記号。⇧ と一緒に打つ、⌃_ と ⌃^
        for text in ["alt+b", "alt+shift+left", "ctrl+shift+-", "ctrl+shift+6"] {
            assert!(input(text), "{text}");
        }
        for text in ["cmd+a", "cmd+left", "ctrl+tab", "ctrl+shift+tab", "ctrl+shift+k", "ctrl+shift+f5", "ctrl+alt+1"] {
            assert!(!input(text), "{text}");
        }
    }
}
