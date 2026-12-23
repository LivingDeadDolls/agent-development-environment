//! 設定の形と、設定ファイルの中身。

mod model;

pub use model::{Appearance, Config, Cursor, General, Terminal, Theme};

use std::sync::Mutex;

use kernel::StoreError;
use toml_edit::{DocumentMut, Item, TomlError, table};

/// 設定ファイル。
pub trait ConfigFile: Send + Sync {
    /// まだ無ければ、空の文字列。
    fn read(&self) -> Result<String, StoreError>;
    fn write(&self, text: &str) -> Result<(), StoreError>;
}

pub struct Settings {
    file: Box<dyn ConfigFile>,
    /// 読んでから書くまでの間に、ほかの変更が割り込まないように
    turn: Mutex<()>,
}

impl Settings {
    pub fn new(file: Box<dyn ConfigFile>) -> Self {
        Self { file, turn: Mutex::default() }
    }

    pub fn get(&self) -> Result<Config, StoreError> {
        parse(&self.file.read()?).map_err(failed)
    }

    /// 保存して、使える値に直したものを返す。今のファイルを読めないときは、書かない（手で書いたものを消さない）。
    pub fn save(&self, config: Config) -> Result<Config, StoreError> {
        let _turn = self.turn.lock().unwrap_or_else(|e| e.into_inner());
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
    for (section, items) in after.iter() {
        for (key, item) in items.as_table_like().into_iter().flat_map(|items| items.iter()) {
            let same = |other: &DocumentMut| other[section][key].to_string() == item.to_string();
            if same(&before) {
                continue;
            }
            let written = document.entry(section).or_insert_with(table);
            let Some(written) = written.as_table_like_mut() else { continue };
            if same(&default) {
                written.remove(key);
            } else {
                written.insert(key, Item::clone(item));
            }
        }
    }
    Ok(document.to_string())
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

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
    fn a_broken_file_is_not_overwritten() {
        for broken in ["[terminal", "[terminal]\nfont_size = \"big\"\n", "terminal = 1\n"] {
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
        let text = "[appearance]\nzoom = 1\n[terminal]\nline_height = nan\npadding = -1\nscrollback = 9999999\nshell = \" /bin/sh \"\n";
        let Config { appearance, terminal, .. } = self::settings(text).0.get().unwrap();
        assert_eq!((appearance.zoom, terminal.line_height, terminal.padding), (50, 1.0, 0));
        assert_eq!((terminal.scrollback, terminal.shell.as_str()), (100_000, "/bin/sh"));
    }
}
