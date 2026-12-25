//! ほかのターミナルの設定ファイルを、このアプリの設定の項目として読む。

mod colors;
mod sources;

use std::path::Path;

use serde_json::{Map, Value, json};

/// 取り込めるターミナル。名前と、画面に出す名前。
pub const APPS: &[(&str, &str)] = &[("ghostty", "Ghostty"), ("kitty", "Kitty"), ("alacritty", "Alacritty")];

/// 取り込むもの。書かれていない項目は入らない（今の設定のまま）。
#[derive(Debug, Default, PartialEq)]
pub struct Imported {
    /// ターミナルの設定の項目 → 値
    pub terminal: Map<String, Value>,
    /// 配色。ライトとダークに 1 つずつまで
    pub themes: Vec<Theme>,
}

#[derive(Debug, PartialEq)]
pub struct Theme {
    /// 元の設定にある名前。無ければ、ターミナルの名前
    pub title: String,
    pub dark: bool,
    /// このアプリの配色の色の名前 → `#rrggbb`
    pub colors: Map<String, Value>,
}

/// ファイルを読む口。無ければ None。
pub type Read<'a> = &'a dyn Fn(&Path) -> Option<String>;

/// `app` の設定ファイルを読む。1 つも無いか、取り込めるものが無ければ None。`home` は、ホームフォルダ。
pub fn read(app: &str, home: &Path, read: Read) -> Option<Imported> {
    let imported = match app {
        "ghostty" => sources::ghostty(home, read),
        "kitty" => sources::kitty(home, read),
        "alacritty" => sources::alacritty(home, read),
        _ => return None,
    };
    Some(imported).filter(|found| *found != Imported::default())
}

impl Imported {
    fn set(&mut self, item: &str, value: impl Into<Value>) {
        self.terminal.insert(item.into(), value.into());
    }

    /// 数として読めるものだけを入れる。
    fn number(&mut self, item: &str, text: &str) {
        if let Ok(number) = text.parse::<f64>()
            && number.is_finite()
        {
            // このアプリでは、小数を使えない項目がある
            let whole = matches!(item, "font_size" | "padding" | "scrollback");
            self.set(item, if whole { json!(number.round() as i64) } else { json!(number) });
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    fn found(app: &str, files: &[(&str, &str)]) -> Option<Imported> {
        let files: BTreeMap<_, _> = files.iter().map(|(path, text)| (Path::new("/h").join(path), *text)).collect();
        read(app, Path::new("/h"), &|path| files.get(path).map(|text| text.to_string()))
    }

    fn terminal(value: Value) -> Map<String, Value> {
        value.as_object().unwrap().clone()
    }

    #[test]
    fn ghostty_is_read_with_what_it_includes_and_the_chosen_themes() {
        let config = "# comment\nfont-family = \"JetBrains Mono\"\nfont-family = Noto\nfont-size=13.5\n\
            cursor-style = bar\ncursor-style-blink = false\nwindow-padding-x = 6,8\nmacos-option-as-alt = left\n\
            copy-on-select = clipboard\nadjust-cell-height = 20%\nminimum-contrast = 3\nfont-feature = -calt\n\
            mouse-scroll-multiplier = precision:2,discrete:3\ncommand = /opt/bin/fish --login\n\
            theme = light:Day,dark:Night Sky\nconfig-file = ?more\nbackground = 101112\nkeybind = a=b\nbroken\n";
        let day = "background = #ffffff\nforeground = #222222\npalette = 1=#cc0000\n";
        let night = "background = #000000\npalette = 0=#1d1f21\npalette = 9=#ff0000\npalette = 77=#ffffff\n";
        let files = [
            (".config/ghostty/config", config),
            (".config/ghostty/more", "font-size = 15\nconfig-file = config\n"),
            (".config/ghostty/themes/Day", day),
            (".config/ghostty/themes/Night Sky", night),
        ];
        let Imported { terminal: items, themes } = found("ghostty", &files).unwrap();
        let expected = json!({
            "font": "JetBrains Mono", "font_size": 15, "cursor": "bar", "cursor_blink": false, "padding": 6,
            "option_as_alt": true, "copy_on_select": true, "line_height": 1.2, "contrast": 3.0, "ligatures": false,
            "scroll_speed": 2.0, "shell": "/opt/bin/fish", "shell_args": ["--login"],
        });
        assert_eq!(items, terminal(expected));
        let seen: Vec<_> = themes.iter().map(|t| (&*t.title, t.dark)).collect();
        assert_eq!(seen, [("Day", false), ("Night Sky", true)]);
        // 設定に直に書いた色が、テーマより強い
        assert_eq!(themes[0].colors["panel"], "#101112");
        assert_eq!((&themes[0].colors["text"], &themes[0].colors["red"]), (&json!("#222222"), &json!("#cc0000")));
        assert_eq!(themes[1].colors["black"], "#1d1f21");
        assert_eq!(themes[1].colors["bright_red"], "#ff0000");
    }

    #[test]
    fn kitty_is_read_with_what_it_includes() {
        let config = "font_family      family=\"Fira Code\" style=Medium\nfont_size 12.0\ncursor_shape beam\n\
            cursor_blink_interval 0\nscrollback_lines -1\nwindow_padding_width 4 8\nmacos_option_as_alt no\n\
            modify_font cell_height 110%\ndisable_ligatures always\ninclude current-theme.conf\nshell .\n";
        let theme = "background #fdf6e3\nforeground #657b83\ncolor0 #073642\ncolor15 #fff\n";
        let files = [(".config/kitty/kitty.conf", config), (".config/kitty/current-theme.conf", theme)];
        let Imported { terminal: items, themes } = found("kitty", &files).unwrap();
        let expected = json!({
            "font": "Fira Code", "font_size": 12, "cursor": "bar", "cursor_blink": false, "scrollback": 100_000,
            "padding": 4, "option_as_alt": false, "line_height": 1.1, "ligatures": false,
        });
        assert_eq!(items, terminal(expected));
        assert_eq!((&*themes[0].title, themes[0].dark, themes.len()), ("Kitty", false, 1));
        assert_eq!(themes[0].colors["bright_white"], "#ffffff");
        // 決まった書体の名前でないものは、取り込まない
        assert_eq!(found("kitty", &[(".config/kitty/kitty.conf", "font_family monospace\n")]), None);
    }

    #[test]
    fn alacritty_is_read_with_what_it_imports() {
        let config = r##"
            general.import = ["~/colors.toml", "/none.toml"]
            terminal.shell = { program = "/bin/bash", args = ["-l"] }
            [font]
            size = 14
            normal = { family = "Menlo", style = "Regular" }
            [cursor]
            style = { shape = "Underline", blinking = "On" }
            [window]
            option_as_alt = "Both"
            padding = { x = 2, y = 3 }
            [scrolling]
            history = 20000
            [colors.primary]
            background = "0x1a1b26"
        "##;
        let colors =
            "[colors.primary]\nbackground = '#ffffff'\nforeground = '#a9b1d6'\n[colors.bright]\nblue = '#7aa2f7'\n";
        let files = [(".config/alacritty/alacritty.toml", config), ("colors.toml", colors)];
        let Imported { terminal: items, themes } = found("alacritty", &files).unwrap();
        let expected = json!({
            "font": "Menlo", "font_size": 14, "cursor": "underline", "cursor_blink": true, "option_as_alt": true,
            "padding": 2, "scrollback": 20000, "shell": "/bin/bash", "shell_args": ["-l"],
        });
        assert_eq!(items, terminal(expected));
        let colors = &themes[0].colors;
        assert_eq!(
            (&colors["panel"], &colors["text"], &colors["bright_blue"]),
            (&json!("#1a1b26"), &json!("#a9b1d6"), &json!("#7aa2f7"))
        );
        assert!(themes[0].dark);
    }

    #[test]
    fn nothing_is_made_of_files_that_are_missing_or_broken() {
        for (app, _) in APPS {
            assert_eq!(found(app, &[]), None);
        }
        assert_eq!(found("alacritty", &[(".config/alacritty/alacritty.toml", "= broken")]), None);
        assert_eq!(found("ghostty", &[(".config/ghostty/config", "font-size = big\nbackground = nothing\n")]), None);
        assert_eq!(found("other", &[]), None);
        // 分け方の分からないシェルの指定
        assert_eq!(found("ghostty", &[(".config/ghostty/config", "command = /bin/zsh -c 'tmux || zsh'\n")]), None);
    }
}
