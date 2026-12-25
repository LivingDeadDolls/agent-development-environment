//! 設定の形と、設定ファイルの中身。

mod dotenv;
mod model;
mod quick;

pub use dotenv::{is_env_name, read_env};
pub use model::{
    Active, Appearance, Browser, Changes, Config, Cursor, CustomTheme, EnvValue, General, Inactive, Language,
    LinkPlace, MessageStyle, Notifications, OwnWorktree, PluginSettings, Plugins, Project, ProjectBrowser, Tasks,
    Terminal, Theme, Worktree,
};
pub use quick::{Allowed, Offered, Place, QUICK_FILE, Quick, Quicks, parse_quicks};
pub use toml::Value;

use kernel::StoreError;
use toml_edit::{DocumentMut, Item, Table, TableLike, TomlError};

/// 設定ファイル。
pub trait ConfigFile: Send + Sync {
    /// まだ無ければ、空の文字列。
    fn read(&self) -> Result<String, StoreError>;
    fn write(&self, text: &str) -> Result<(), StoreError>;
}

pub struct Settings {
    file: Box<dyn ConfigFile>,
}

impl Settings {
    pub fn new(file: Box<dyn ConfigFile>) -> Self {
        Self { file }
    }

    pub fn get(&self) -> Result<Config, StoreError> {
        parse(&self.file.read()?).map_err(failed)
    }

    /// 保存して、使える値に直したものを返す。今のファイルを読めないときは、書かない（手で書いたものを消さない）。
    /// 読んでから書くまでの間に、ほかの変更が割り込まないようにするのは、呼ぶ側。
    pub fn save(&self, config: Config) -> Result<Config, StoreError> {
        let config = config.checked();
        let before = self.file.read()?;
        let after = rewrite(&before, &config).map_err(failed)?;
        if after != before {
            self.file.write(&after)?;
        }
        Ok(config)
    }
}

fn failed(e: impl std::fmt::Display) -> StoreError {
    StoreError::Failed(e.to_string())
}

fn parse(text: &str) -> Result<Config, toml_edit::de::Error> {
    toml_edit::de::from_str(text).map(Config::checked)
}

/// 変わった項目だけを書き換える。既定に戻した項目は消す。
fn rewrite(text: &str, config: &Config) -> Result<String, Box<dyn std::error::Error>> {
    let mut document: DocumentMut = text.parse().map_err(|e: TomlError| e.to_string())?;
    let [before, after, default] =
        [&parse(text)?, config, &Config::default()].map(toml_edit::ser::to_document).map(Result::unwrap_or_default);
    merge(document.as_table_mut(), Some(before.as_table()), after.as_table(), Some(default.as_table()));
    // 消した配色は、知らない項目が残っていても、丸ごと消す。残すと、必須の項目が足りず、設定の全体が読めなくなる
    if let Some(themes) = document.get_mut("themes").and_then(Item::as_table_like_mut) {
        let gone = |id: &String| !config.themes.contains_key(id);
        let gone: Vec<_> = themes.iter().map(|(id, _)| id.to_owned()).filter(gone).collect();
        gone.iter().for_each(|id| drop(themes.remove(id)));
    }
    Ok(document.to_string())
}

fn merge(
    written: &mut dyn TableLike,
    before: Option<&dyn TableLike>,
    after: &dyn TableLike,
    default: Option<&dyn TableLike>,
) {
    let text = |item: Option<&Item>| item.map(Item::to_string);
    let gone = before.into_iter().flat_map(|t| t.iter()).filter(|(key, _)| after.get(key).is_none());
    let keys: Vec<_> = after.iter().chain(gone).map(|(key, _)| key.to_owned()).collect();
    for key in &keys {
        let (old, new) = (before.and_then(|t| t.get(key)), after.get(key));
        let usual = default.and_then(|t| t.get(key));
        if text(old) == text(new) {
            continue;
        }
        if let Some(inner) = new.and_then(Item::as_table_like) {
            let mut table = Table::new();
            // 中に表しか無い表の見出しは、書かない
            table.set_implicit(true);
            // 表でないものが書いてあれば（`[shortcuts]` に、プラグインの名前だけを書いたなど）、置き換える
            if written.get(key).is_none_or(|item| !item.is_table_like()) {
                written.insert(key, Item::Table(table));
            }
            if let Some(written) = written.get_mut(key).and_then(Item::as_table_like_mut) {
                let [old, usual] = [old, usual].map(|item| item.and_then(Item::as_table_like));
                merge(written, old, inner, usual);
            }
        } else if let Some(new) = new.filter(|_| text(new) != text(usual)) {
            match written.get_mut(key).and_then(Item::as_value_mut).zip(new.as_value()) {
                // 前の行と右に書いてあるコメントは残す
                Some((old, new)) => {
                    if !edited(old, new) {
                        let around = old.decor().clone();
                        *old = new.clone();
                        *old.decor_mut() = around;
                    }
                }
                None => drop(written.insert(key, new.clone())),
            }
        } else {
            // 表は、中の知らない項目を残して、知っているものだけを消す
            let tables = old.and_then(Item::as_table_like).zip(written.get_mut(key).and_then(Item::as_table_like_mut));
            let left = tables.is_some_and(|(old, written)| {
                merge(written, Some(old), &Table::new(), None);
                !written.is_empty()
            });
            if !left {
                written.remove(key);
            }
        }
    }
}

/// 並びなら、消えたものを除き、足したものを後ろに書く（間のコメントを残す）。それで同じにならなければ false。
fn edited(old: &mut toml_edit::Value, new: &toml_edit::Value) -> bool {
    let (Some(old), Some(new)) = (old.as_array_mut(), new.as_array()) else { return false };
    let text = |value: &toml_edit::Value| value.clone().decorated("", "").to_string();
    let wanted: Vec<_> = new.iter().map(text).collect();
    old.retain(|value| wanted.contains(&text(value)));
    let kept = old.iter().map(text).collect::<Vec<_>>();
    if !wanted.starts_with(&kept) {
        return false;
    }
    for value in new.iter().skip(kept.len()) {
        let mut value = value.clone();
        value.decor_mut().clear();
        old.push(value);
    }
    true
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    #[derive(Clone, Default)]
    struct Memory(Arc<Mutex<String>>);

    impl ConfigFile for Memory {
        fn read(&self) -> Result<String, StoreError> {
            Ok(self.0.lock().unwrap().clone())
        }
        fn write(&self, text: &str) -> Result<(), StoreError> {
            *self.0.lock().unwrap() = text.into();
            Ok(())
        }
    }

    fn settings(text: &str) -> (Settings, Memory) {
        let file = Memory(Arc::new(Mutex::new(text.into())));
        (Settings::new(Box::new(file.clone())), file)
    }

    #[test]
    fn only_what_differs_from_the_default_is_written() {
        let (settings, file) = settings("");
        let mut config = settings.get().unwrap();
        assert_eq!(config, Config::default());
        settings.save(config.clone()).unwrap();
        assert_eq!(file.read().unwrap(), "");
        config.terminal.font_size = 14;
        config.terminal.font = "SF Mono".into();
        settings.save(config.clone()).unwrap();
        assert_eq!(file.read().unwrap(), "[terminal]\nfont = \"SF Mono\"\nfont_size = 14\n");
        assert_eq!(settings.get().unwrap(), config);
        config.terminal.font_size = 12;
        settings.save(config).unwrap();
        assert_eq!(file.read().unwrap(), "[terminal]\nfont = \"SF Mono\"\n");
    }

    #[test]
    fn what_the_user_wrote_and_unknown_items_are_kept() {
        let text = "# mine\nfuture = 1\n\n[terminal]\n# why\nfont_size = 12 # as is\nlater = true\n";
        let (settings, file) = settings(text);
        let mut config = settings.get().unwrap();
        config.appearance.animation = true;
        settings.save(config).unwrap();
        assert_eq!(file.read().unwrap(), format!("{text}\n[appearance]\nanimation = true\n"));
    }

    #[test]
    fn comments_on_a_changed_item_are_kept() {
        let text = "[plugins]\n# mine\nenabled = [\"x\"] # all\n\n[terminal]\n# why\nfont_size = 14 # as is\n";
        let (settings, file) = settings(text);
        let mut config = settings.get().unwrap();
        config.terminal.font_size = 15;
        config.plugins.enabled.push("y".into());
        settings.save(config).unwrap();
        assert_eq!(file.read().unwrap(), text.replace("14", "15").replace("[\"x\"]", "[\"x\", \"y\"]"));
    }

    #[test]
    fn comments_between_the_items_of_a_list_are_kept() {
        let text = "[plugins]\nenabled = [\n  # why\n  \"x\", # note\n  \"z\",\n]\n";
        for (now, comments) in [(&["x", "z", "y"][..], 2), (&["z"], 1), (&["z", "x"], 0)] {
            let (settings, file) = settings(text);
            let mut config = settings.get().unwrap();
            config.plugins.enabled = now.iter().map(|id| id.to_string()).collect();
            settings.save(config.clone()).unwrap();
            let after = file.read().unwrap();
            assert_eq!(settings.get().unwrap(), config, "{after}");
            assert_eq!(after.matches('#').count(), comments, "{after}");
        }
    }

    #[test]
    fn choices_are_written_by_name() {
        let (settings, file) = settings("[terminal]\nline_height = 1\n");
        let mut config = settings.get().unwrap();
        config.appearance.theme = Theme::Dark;
        config.terminal.cursor = Cursor::Bar;
        config.terminal.line_height = 1.2;
        settings.save(config).unwrap();
        let written = "[terminal]\nline_height = 1.2\ncursor = \"bar\"\n\n[appearance]\ntheme = \"dark\"\n";
        assert_eq!(file.read().unwrap(), written);
    }

    #[test]
    fn settings_of_plugins_are_kept_apart_and_only_the_changed_one_is_rewritten() {
        let text = "[plugins]\nenabled = [\"x\"]\n\n[plugins.x]\n# why\na = 1 # as is\nb = \"c\"\n";
        let (settings, file) = settings(text);
        let mut config = settings.get().unwrap();
        assert_eq!((config.plugins.enabled.as_slice(), config.plugins.settings.len()), (&["x".to_owned()][..], 1));
        config.plugins.settings.get_mut("x").unwrap().insert("b".into(), true.into());
        let own = Project { plugins: [("x".into(), [("a".into(), 2.into())].into())].into(), ..Project::default() };
        config.projects.insert("/w/web".into(), own);
        settings.save(config.clone()).unwrap();
        let added = "\n[projects.\"/w/web\".plugins.x]\na = 2\n";
        assert_eq!(file.read().unwrap(), text.replace("\"c\"", "true") + added);
        assert_eq!(settings.get().unwrap(), config);
        config.projects.clear();
        config.plugins.settings.clear();
        config.plugins.enabled.clear();
        settings.save(config.clone()).unwrap();
        assert_eq!(settings.get().unwrap(), Config::default());
    }

    #[test]
    fn a_project_makes_worktrees_in_its_own_way_and_otherwise_as_usual() {
        let text = "[worktree]\nprefix = \"{user}/\"\nbase = \"dev\"\n\n[projects.\"/w/web\".worktree]\nbase = \"\" # default\ncreate = false\n";
        let (settings, file) = settings(text);
        let mut config = settings.get().unwrap();
        let usual = Worktree { prefix: "{user}/".into(), base: "dev".into(), ..Worktree::default() };
        assert_eq!(config.worktree_in("/w/api"), usual);
        assert_eq!(config.worktree_in("/w/web"), Worktree { base: "".into(), create: false, ..usual });
        let own = &mut config.projects.get_mut("/w/web").unwrap().worktree;
        (own.create, own.place) = (None, Some("/x".into()));
        settings.save(config.clone()).unwrap();
        assert_eq!(file.read().unwrap(), text.replace("create = false", "place = \"/x\""));
        assert_eq!(settings.get().unwrap(), config);
    }

    #[test]
    fn variables_of_a_project_are_a_text_or_a_command() {
        let (settings, file) = settings("");
        let mut config = settings.get().unwrap();
        let env = &mut config.projects.entry("/w/web".into()).or_default().env;
        env.insert("MODE".into(), EnvValue::Text("dev".into()));
        env.insert("KEY".into(), EnvValue::Run { run: "op read x".into() });
        settings.save(config.clone()).unwrap();
        assert_eq!(settings.get().unwrap(), config, "{}", file.read().unwrap());
        config.projects.get_mut("/w/web").unwrap().env.insert("KEY".into(), EnvValue::Text("1".into()));
        settings.save(config.clone()).unwrap();
        assert_eq!(settings.get().unwrap(), config, "{}", file.read().unwrap());
        let file = Memory(Arc::new(Mutex::new("[projects.\"/w\".env]\nA = 1\n".into())));
        assert!(Settings::new(Box::new(file)).get().is_err(), "数は、文字で書く");
    }

    #[test]
    fn shortcuts_are_kept_as_written_even_when_they_cannot_be_read() {
        let text = "[terminal]\nfont_size = 14\n\n[shortcuts]\nfind = 3 # typo\ntab-new = \"cmd+shift+t\" # mine\ny = \"cmd+y\"\n\n[shortcuts.x]\ngo = \"cmd+g\"\n";
        let (settings, file) = settings(text);
        let mut config = settings.get().unwrap();
        assert_eq!(config.terminal.font_size, 14);
        let written = |config: &Config, id: &str| config.shortcut(id).unwrap_or("-".into());
        let ids = ["find", "tab-new", "x.go", "x.typo", "typo", "find.x", "x"];
        assert_eq!(
            ids.map(|id| written(&config, id)),
            ["3", "cmd+shift+t", "cmd+g", "-", "-", "-", "{ go = \"cmd+g\" }"]
        );
        config.set_shortcut("settings", Some("".into()));
        config.set_shortcut("x.go", Some("cmd+j".into()));
        config.set_shortcut("y.run", Some("cmd+r".into()));
        settings.save(config.clone()).unwrap();
        let after = file.read().unwrap();
        for kept in [
            "find = 3 # typo\n",
            "tab-new = \"cmd+shift+t\" # mine\n",
            "settings = \"\"\n",
            "[shortcuts.x]\ngo = \"cmd+j\"\n",
            "[shortcuts.y]\nrun = \"cmd+r\"\n",
        ] {
            assert!(after.contains(kept), "{kept}\n{after}");
        }
        assert_eq!(settings.get().unwrap(), config);
        for id in ["find", "tab-new", "settings", "x.go", "y.run"] {
            config.set_shortcut(id, None);
        }
        assert!(config.shortcuts.is_empty());
        settings.save(config).unwrap();
        assert!(!file.read().unwrap().contains("cmd"), "{}", file.read().unwrap());
    }

    #[test]
    fn quick_commands_are_written_by_name_and_remember_what_was_allowed() {
        let (settings, file) = settings("");
        let mut config = settings.get().unwrap();
        let quick = |run: &str, to: &str| Quick { run: run.into(), to: to.into() };
        config.commands.insert("開発 サーバー".into(), quick("npm run dev", ""));
        let project = config.projects.entry("/w/web".into()).or_default();
        project.commands.insert("test".into(), quick("npm test", "insert"));
        project.allowed.push(Allowed { name: "all".into(), quick: quick("make", "") });
        settings.save(config.clone()).unwrap();
        let written = file.read().unwrap();
        for part in [
            "[commands.\"開発 サーバー\"]\nrun = \"npm run dev\"\n",
            "[projects.\"/w/web\".commands.test]\nrun = \"npm test\"\nto = \"insert\"\n",
            "allowed = [{ name = \"all\", run = \"make\" }]\n",
        ] {
            assert!(written.contains(part), "{part}\n{written}");
        }
        assert_eq!(settings.get().unwrap(), config);
        config.commands.clear();
        config.projects.clear();
        settings.save(config).unwrap();
        assert_eq!(file.read().unwrap().trim(), "");
        // 知らない項目が残っていても、消したものは出ない
        file.write("[commands.dev]\nrun = \"a\"\nnote = \"b\"\n").unwrap();
        settings.save(Config::default()).unwrap();
        assert_eq!(
            (file.read().unwrap().as_str(), settings.get().unwrap()),
            ("[commands.dev]\nnote = \"b\"\n", Config::default())
        );
    }

    #[test]
    fn a_theme_is_kept_as_written_and_is_removed_whole() {
        let text = "[themes.night]\nid = \"night\" # 知らない項目\ntitle = \"夜\"\nbase = \"dark\"\n\n[themes.night.colors]\npanel = \"#101010\" # mine\n";
        let (settings, file) = settings(text);
        let mut config = settings.get().unwrap();
        let day = CustomTheme { title: "昼".into(), base: kernel::Base::Light, colors: kernel::Colors::default() };
        config.themes.insert("day".into(), day);
        settings.save(config.clone()).unwrap();
        assert!(file.read().unwrap().contains(text), "{}", file.read().unwrap());
        assert_eq!(settings.get().unwrap(), config);
        config.themes.clear();
        settings.save(config).unwrap();
        assert_eq!(file.read().unwrap(), "");
    }

    #[test]
    fn a_broken_file_is_not_overwritten() {
        let theme = |colors| format!("[themes.x]\ntitle = \"x\"\nbase = \"dark\"\ncolors = {{ {colors} }}\n");
        let themes = [theme("panel = \"red\""), theme("pink = \"#ffffff\"")];
        let broken = ["[terminal", "[terminal]\nfont_size = \"big\"\n", "terminal = 1\n"];
        for broken in broken.into_iter().chain(themes.iter().map(String::as_str)) {
            let (settings, file) = settings(broken);
            assert!(settings.get().is_err());
            assert!(settings.save(Config::default()).is_err());
            assert_eq!(file.read().unwrap(), broken);
        }
    }

    #[test]
    fn values_out_of_range_are_corrected() {
        let (settings, _) = settings("[terminal]\nfont_size = 900\nfont = \"a'; b\"\n");
        let config = settings.get().unwrap();
        assert_eq!((config.terminal.font_size, config.terminal.font.as_str()), (32, "a; b"));
        let small = Config { terminal: Terminal { font_size: 0, ..config.terminal }, ..config };
        assert_eq!(settings.save(small).unwrap().terminal.font_size, 8);
        let text = "[appearance]\nzoom = 1\nbackground_strength = 101\ntransparency = 100\n[terminal]\nline_height = nan\npadding = -1\nscrollback = 9999999\nshell = \" /bin/sh \"\n";
        let Config { appearance, terminal, .. } = self::settings(text).0.get().unwrap();
        assert_eq!((appearance.zoom, terminal.line_height, terminal.padding), (50, 1.0, 0));
        assert_eq!((appearance.background_strength, appearance.transparency), (100, 90));
        assert_eq!((terminal.scrollback, terminal.shell.as_str()), (100_000, "/bin/sh"));
    }
}
