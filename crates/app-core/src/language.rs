//! 表示する言語。どの表の文を使うかは、ここだけで決める（画面・メニュー・CLI には、決まった表だけを渡す）。

use std::{
    path::Path,
    sync::{LazyLock, PoisonError},
};

use adapter_config_fs::TomlFile;
use config::{Language, Settings};
use kernel::Message;
use message::{Messages, Table};

use crate::Core;

/// 言語の名前と、文言の表。
const TABLES: &[(&str, &str)] =
    &[("en", include_str!("../../../messages/en.ftl")), ("ja", include_str!("../../../messages/ja.ftl"))];

/// macOS の言語に合うもの。どれも合わなければ、英語。動いている間は変えない（macOS が出す画面も、開き直すまで変わらない）。
static SYSTEM: LazyLock<&str> = LazyLock::new(|| {
    let names: Vec<_> = TABLES.iter().map(|(name, _)| *name).collect();
    adapter_macos::language(&names).unwrap_or(TABLES[0].0)
});

fn name(language: Language) -> &'static str {
    // いつも先に調べる。アプリは、この後で macOS に頼む言語を変えるので、後から調べると、変えたものが返る
    let system = *SYSTEM;
    match language {
        Language::System => system,
        Language::Ja => "ja",
        Language::En => "en",
    }
}

fn chosen(settings: &Settings) -> Option<Language> {
    settings.get().ok().map(|config| config.general.language)
}

/// アプリのデータを置くフォルダ `data` の設定で選んだ言語。設定ファイルを読めなければ、macOS に合わせる。
pub fn language(data: &Path) -> &'static str {
    name(chosen(&Settings::new(Box::new(TomlFile(data.join("config.toml"))))).unwrap_or_default())
}

/// その言語の、文言の表。
pub fn table(language: &str) -> Table {
    // 製品名は別の表を見に行けないので、どの表にも入れる
    let brand = include_str!("../../../messages/brand.ftl");
    let (locale, source) = TABLES.iter().find(|(name, _)| *name == language).unwrap_or(&TABLES[0]);
    Table { locale: (*locale).into(), source: format!("{brand}\n{source}") }
}

impl Core {
    /// 今の設定の言語。設定ファイルを読めない間は、最後に読めたもの（書き間違えただけで、言語まで変わらないように）。
    pub fn language(&self) -> &'static str {
        let mut last = self.language.lock().unwrap_or_else(PoisonError::into_inner);
        *last = chosen(&self.settings).unwrap_or(*last);
        name(*last)
    }

    /// 今の言語の文にする。
    pub fn text(&self, message: &Message) -> String {
        Messages::new(&table(self.language())).format(message)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_language_stays_while_the_settings_cannot_be_read() {
        let data = tempfile::tempdir().unwrap();
        let write = |text: &str| std::fs::write(data.path().join("config.toml"), text).unwrap();
        let core = Core::open(data.path(), "/no/such/program".into(), "".into());
        assert_eq!((core.language(), language(data.path())), (*SYSTEM, *SYSTEM));
        for (written, expected) in [("ja", "ja"), ("en", "en"), ("system", *SYSTEM)] {
            write(&format!("[general]\nlanguage = {written:?}\n"));
            assert_eq!((core.language(), language(data.path())), (expected, expected));
            write("[general");
            assert_eq!((core.language(), language(data.path())), (expected, *SYSTEM), "{written}");
        }
    }

    #[test]
    fn every_language_that_can_be_chosen_has_its_own_table() {
        for language in [Language::Ja, Language::En] {
            assert_eq!(table(name(language)).locale, name(language));
        }
    }
}
