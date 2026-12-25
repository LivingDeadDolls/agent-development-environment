//! それぞれのターミナルの設定ファイルの、置き場所と書き方。

use std::path::{Path, PathBuf};

use crate::{
    Imported, Read, Theme,
    colors::{Palette, parse},
};

/// ほかのファイルを読み込む行を、たどる深さの上限（互いに読み込んでいても、終わるように）。
const DEEPEST: usize = 8;

/// 設定ファイルの行。項目と値。後のものほど強い。
type Lines = Vec<(String, String)>;

/// 1 行に 1 項目の設定ファイルの書き方。
struct Format {
    /// 1 行を、項目と値に分ける
    split: fn(&str) -> Option<(&str, &str)>,
    /// ほかのファイルを読み込む項目
    include: &'static str,
    /// 読み込んだものは、書いた所ではなく、ファイルの終わりに書いたのと同じになる
    last: bool,
}

/// ファイルの行を、読み込んでいるファイルのものも含めて足す。
fn add(lines: &mut Lines, format: &Format, home: &Path, path: &Path, read: Read, depth: usize) {
    let Some(text) = read(path).filter(|_| depth < DEEPEST) else { return };
    let include = |lines: &mut Lines, file: &str| {
        // ? は、無くてもよい印
        let file = at_home(home, file.trim_start_matches('?').trim_matches('"'));
        add(lines, format, home, &path.parent().unwrap_or(path).join(file), read, depth + 1);
    };
    let mut last = vec![];
    for (item, value) in text.lines().map(str::trim).filter(|line| !line.starts_with('#')).filter_map(format.split) {
        let (item, value) = (item.trim(), value.trim().trim_matches('"'));
        if item != format.include {
            lines.push((item.into(), value.into()));
        } else if format.last {
            last.push(value);
        } else {
            include(lines, value);
        }
    }
    last.into_iter().for_each(|file| include(lines, file));
}

/// `~/` で始まるパスを、ホームフォルダのものにする。
fn at_home(home: &Path, path: &str) -> PathBuf {
    path.strip_prefix("~/").map_or_else(|| path.into(), |rest| home.join(rest))
}

fn yes(text: &str) -> Option<bool> {
    match text {
        "true" | "yes" | "left" | "right" | "both" => Some(true),
        "false" | "no" => Some(false),
        _ => None,
    }
}

/// カーソルの形の、このアプリでの名前。
fn cursor(shape: &str) -> Option<&'static str> {
    match shape {
        "block" | "block_hollow" => Some("block"),
        "bar" | "beam" => Some("bar"),
        "underline" => Some("underline"),
        _ => None,
    }
}

/// `120%` や、`20%` 増しを、倍にする。
fn height(text: &str, base: f64) -> Option<String> {
    let percent = text.strip_suffix('%')?.trim().parse::<f64>().ok()?;
    Some(((base + percent) / 100.0).to_string())
}

/// シェルと、その引数。パスで書いていないものは、どれのことか分からないので取り込まない。
fn shell(found: &mut Imported, program: &str, args: Vec<String>) {
    if program.starts_with('/') {
        found.set("shell", program);
        if !args.is_empty() {
            found.set("shell_args", args);
        }
    }
}

/// 空白だけで区切ってあるもの。引用符やシェルの記号があると、分け方が変わり、シェルがすぐ終わるものになる。
fn command(found: &mut Imported, line: &str) {
    if line.contains(|c: char| "\"'\\$`|&;<>()*?~".contains(c)) {
        return;
    }
    let mut words = line.split_whitespace().map(String::from);
    if let Some(program) = words.next() {
        shell(found, &program, words.collect());
    }
}

/// `when` は、暗いときのものか。決まっていなければ、背景の色で決める。
fn add_theme(found: &mut Imported, title: &str, palette: &Palette, when: Option<bool>) {
    if let Some((dark, colors)) = palette.theme().map(|(dark, colors)| (when.unwrap_or(dark), colors))
        // 選べるのは、ライトとダークに 1 つずつ
        && found.themes.iter().all(|theme| theme.dark != dark)
    {
        found.themes.push(Theme { title: title.into(), dark, colors });
    }
}

pub fn ghostty(home: &Path, read: Read) -> Imported {
    const FORMAT: Format = Format { split: |line| line.split_once('='), include: "config-file", last: true };
    let mut lines = vec![];
    let folder = home.join(".config/ghostty");
    for folder in [&folder, &home.join("Library/Application Support/com.mitchellh.ghostty")] {
        for name in ["config", "config.ghostty"] {
            add(&mut lines, &FORMAT, home, &folder.join(name), read, 0);
        }
    }
    let color = |palette: &mut Palette, item: &str, value: &str| match item {
        "background" => palette.background = parse(value).or(palette.background),
        "foreground" => palette.foreground = parse(value).or(palette.foreground),
        "palette" => {
            if let Some((number, color)) = value.split_once('=')
                && let Some(one) = number.trim().parse().ok().and_then(|i: usize| palette.ansi.get_mut(i))
            {
                *one = parse(color.trim()).or(*one);
            }
        }
        _ => {}
    };
    let mut found = Imported::default();
    let mut themes = vec![];
    let mut fonts = 0;
    for (item, value) in &lines {
        match item.as_str() {
            // 並べて書いたものは、前のものに無い文字のため
            "font-family" if value.is_empty() => fonts = 0,
            "font-family" => {
                fonts += 1;
                if fonts == 1 {
                    found.set("font", value.as_str());
                }
            }
            "font-size" => found.number("font_size", value),
            "font-feature" if ["-calt", "-liga"].iter().any(|off| value.contains(off)) => found.set("ligatures", false),
            "adjust-cell-height" => {
                if let Some(height) = height(value, 100.0) {
                    found.number("line_height", &height);
                }
            }
            "window-padding-x" => found.number("padding", value.split(',').next().unwrap_or_default().trim()),
            "cursor-style" => {
                if let Some(shape) = cursor(value) {
                    found.set("cursor", shape);
                }
            }
            "cursor-style-blink" => {
                if let Some(on) = yes(value) {
                    found.set("cursor_blink", on);
                }
            }
            "macos-option-as-alt" => {
                if let Some(on) = yes(value) {
                    found.set("option_as_alt", on);
                }
            }
            // true は、選んだ文字だけの置き場所へのコピー
            "copy-on-select" if value != "true" => found.set("copy_on_select", value == "clipboard"),
            "minimum-contrast" => found.number("contrast", value),
            "mouse-scroll-multiplier" => {
                let speed = value.split(',').find_map(|one| one.trim().strip_prefix("precision:"));
                found.number("scroll_speed", speed.unwrap_or(value));
            }
            "right-click-action" => found.set("paste_on_right_click", value == "paste"),
            "command" => command(&mut found, value.trim_start_matches("direct:").trim_start_matches("shell:")),
            "theme" => {
                themes = value.split(',').map(|one| one.trim().to_owned()).collect();
            }
            _ => {}
        }
    }
    // 設定に直に書いた色は、テーマより強い
    let with_own = |mut palette: Palette| {
        lines.iter().for_each(|(item, value)| color(&mut palette, item, value));
        palette
    };
    for theme in &themes {
        let (when, name) = match theme.split_once(':') {
            Some(("light", name)) => (Some(false), name),
            Some(("dark", name)) => (Some(true), name),
            _ => (None, &**theme),
        };
        let places = [folder.join("themes"), "/Applications/Ghostty.app/Contents/Resources/ghostty/themes".into()];
        // 絶対パスで書いてあれば、そのファイルになる
        let Some(text) = places.iter().find_map(|place| read(&place.join(name))) else { continue };
        let mut palette = Palette::default();
        for (item, value) in text.lines().filter_map(FORMAT.split) {
            color(&mut palette, item.trim(), value.trim().trim_matches('"'));
        }
        add_theme(&mut found, name.rsplit('/').next().unwrap_or(name), &with_own(palette), when);
    }
    if found.themes.is_empty() {
        add_theme(&mut found, "Ghostty", &with_own(Palette::default()), None);
    }
    found
}

pub fn kitty(home: &Path, read: Read) -> Imported {
    const FORMAT: Format =
        Format { split: |line| line.split_once(char::is_whitespace), include: "include", last: false };
    let folder = home.join(".config/kitty");
    let lines = |name: &str| {
        let mut lines = vec![];
        add(&mut lines, &FORMAT, home, &folder.join(name), read, 0);
        lines
    };
    let color = |palette: &mut Palette, item: &str, value: &str| match item {
        "background" => palette.background = parse(value).or(palette.background),
        "foreground" => palette.foreground = parse(value).or(palette.foreground),
        _ => {
            if let Some(number) = item.strip_prefix("color")
                && let Some(one) = number.parse().ok().and_then(|i: usize| palette.ansi.get_mut(i))
            {
                *one = parse(value).or(*one);
            }
        }
    };
    let mut found = Imported::default();
    let mut palette = Palette::default();
    for (item, value) in lines("kitty.conf") {
        let first = value.split_whitespace().next().unwrap_or_default();
        match item.as_str() {
            "font_family" => {
                // `family="…" style=…` の形もある
                let family = value.split_once("family=").map_or(&*value, |(_, rest)| match rest.strip_prefix('"') {
                    Some(rest) => rest.split('"').next().unwrap_or_default(),
                    None => rest.split_whitespace().next().unwrap_or_default(),
                });
                if !["monospace", "auto", ""].contains(&family) {
                    found.set("font", family);
                }
            }
            "font_size" => found.number("font_size", first),
            "modify_font" => {
                if let Some(height) = value.strip_prefix("cell_height").and_then(|value| height(value.trim(), 0.0)) {
                    found.number("line_height", &height);
                }
            }
            "disable_ligatures" => found.set("ligatures", first != "always"),
            "window_padding_width" => found.number("padding", first),
            "cursor_shape" => {
                if let Some(shape) = cursor(first) {
                    found.set("cursor", shape);
                }
            }
            "cursor_blink_interval" => found.set("cursor_blink", first != "0"),
            // 負の数は、上限なし
            "scrollback_lines" => found.number("scrollback", if first.starts_with('-') { "100000" } else { first }),
            "macos_option_as_alt" => {
                if let Some(on) = yes(first) {
                    found.set("option_as_alt", on);
                }
            }
            "copy_on_select" if ["yes", "clipboard", "no"].contains(&first) => {
                found.set("copy_on_select", first != "no");
            }
            "touch_scroll_multiplier" => found.number("scroll_speed", first),
            "text_fg_override_threshold" if value.ends_with("ratio") => found.number("contrast", first),
            "shell" => command(&mut found, &value),
            _ => color(&mut palette, &item, &value),
        }
    }
    // macOS の明るい・暗いに合わせて切り替えるときの、決まった名前のファイル
    for (dark, name) in [(false, "light-theme.auto.conf"), (true, "dark-theme.auto.conf")] {
        let mut palette = Palette::default();
        lines(name).iter().for_each(|(item, value)| color(&mut palette, item, value));
        add_theme(&mut found, "Kitty", &palette, Some(dark));
    }
    if found.themes.is_empty() {
        add_theme(&mut found, "Kitty", &palette, None);
    }
    found
}

pub fn alacritty(home: &Path, read: Read) -> Imported {
    let mut all = toml::Table::new();
    for path in [".config/alacritty/alacritty.toml", ".config/alacritty.toml", ".alacritty.toml"] {
        let path = home.join(path);
        if read(&path).is_some() {
            all = table(home, &path, read, 0);
            break;
        }
    }
    let get = |path: &str| {
        let mut names = path.split('.');
        let first = all.get(names.next()?);
        names.fold(first, |at, name| at?.get(name))
    };
    let text = |path: &str| get(path).and_then(toml::Value::as_str);
    let number = |path: &str| get(path).filter(|v| v.is_integer() || v.is_float()).map(ToString::to_string);
    let mut found = Imported::default();
    if let Some(font) = text("font.normal.family") {
        found.set("font", font);
    }
    for (item, path) in
        [("font_size", "font.size"), ("padding", "window.padding.x"), ("scrollback", "scrolling.history")]
    {
        if let Some(number) = number(path) {
            found.number(item, &number);
        }
    }
    let style = text("cursor.style.shape").or(text("cursor.style")).unwrap_or_default().to_lowercase();
    if let Some(shape) = cursor(&style) {
        found.set("cursor", shape);
    }
    if let Some(blinking) = text("cursor.style.blinking") {
        found.set("cursor_blink", ["On", "Always"].contains(&blinking));
    }
    if let Some(sides) = text("window.option_as_alt") {
        found.set("option_as_alt", sides != "None");
    }
    if let Some(on) = get("selection.save_to_clipboard").and_then(toml::Value::as_bool) {
        found.set("copy_on_select", on);
    }
    if let Some(on) = get("colors.draw_bold_text_with_bright_colors").and_then(toml::Value::as_bool) {
        found.set("bright_bold", on);
    }
    for at in ["shell", "terminal.shell"] {
        let args = get(&format!("{at}.args")).and_then(toml::Value::as_array);
        let args = args.into_iter().flatten().filter_map(|arg| arg.as_str().map(String::from)).collect();
        if let Some(program) = text(&format!("{at}.program")).or(text(at)) {
            shell(&mut found, program, args);
        }
    }
    let color = |path: &str| text(path).and_then(parse);
    let names = ["black", "red", "green", "yellow", "blue", "magenta", "cyan", "white"];
    let ansi =
        std::array::from_fn(|i| color(&format!("colors.{}.{}", if i < 8 { "normal" } else { "bright" }, names[i % 8])));
    let (background, foreground) = (color("colors.primary.background"), color("colors.primary.foreground"));
    add_theme(&mut found, "Alacritty", &Palette { background, foreground, ansi }, None);
    found
}

/// 読み込むと書いてあるファイルの上に、自分の中身を重ねたもの。
fn table(home: &Path, path: &Path, read: Read, depth: usize) -> toml::Table {
    let own = read(path).filter(|_| depth < DEEPEST).and_then(|text| text.parse::<toml::Table>().ok());
    let own = own.unwrap_or_default();
    let mut all = toml::Table::new();
    let general = own.get("general").and_then(|general| general.get("import"));
    for file in general.or(own.get("import")).and_then(toml::Value::as_array).into_iter().flatten() {
        if let Some(file) = file.as_str() {
            let file = path.parent().unwrap_or(path).join(at_home(home, file));
            overlay(&mut all, table(home, &file, read, depth + 1));
        }
    }
    overlay(&mut all, own);
    all
}

fn overlay(under: &mut toml::Table, over: toml::Table) {
    for (name, value) in over {
        match (under.get_mut(&name), value) {
            (Some(toml::Value::Table(under)), toml::Value::Table(over)) => overlay(under, over),
            (_, value) => drop(under.insert(name, value)),
        }
    }
}
