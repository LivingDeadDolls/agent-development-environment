//! 置いてあるプラグインと、その設定の値。

use std::{collections::BTreeMap, path::PathBuf};

use config::{Config, PluginSettings, Value};
use kernel::{Arg, Base, Message};
use plugin::{Manifest, Setting};

use crate::{COMMANDS, Core, OPERATIONS, errors::open_error, phrases};

/// 鍵やパスワードをキーチェーンに置いたときに、設定ファイルに書く値。`secret_for` のものは、置いた値の組を、空白で区切って続ける（`keychain openai`）。
const KEPT: &str = "keychain";

/// 鍵 1 つ。
pub(crate) struct Secret {
    /// `<プラグイン>.<項目>`
    name: String,
    /// `secret_for` の項目の、今の値の組。無ければ空
    of: String,
    /// 設定ファイルに書いてある値
    kept: String,
}

impl Secret {
    pub fn new(config: &Config, plugin: &str, settings: &[Setting], setting: &Setting) -> Self {
        let text = |setting: &Setting| match shared(config, plugin, setting) {
            Value::String(text) if text.is_empty() => "-".into(),
            Value::String(text) => text.replace(char::is_whitespace, "_"),
            other => other.to_string(),
        };
        // 使っていない項目（接続先が決まっているときの URL など）は、変わっても同じ組とみなす
        let text = |one: &Setting| if in_use(config, plugin, settings, one) { text(one) } else { "-".into() };
        let values = setting.secret_for.iter().filter_map(|key| settings.iter().find(|one| one.key == *key)).map(text);
        let kept = shared(config, plugin, setting).as_str().unwrap_or_default().to_owned();
        Self { name: format!("{plugin}.{}", setting.key), of: values.collect::<Vec<_>>().join(","), kept }
    }

    /// 今の値の組のものを、置いてあるか。
    pub fn is_kept(&self) -> bool {
        let mut words = self.kept.split(' ');
        words.next() == Some(KEPT) && (self.of.is_empty() || words.any(|one| one == self.of))
    }

    /// キーチェーンの中の名前。
    pub fn place(&self) -> String {
        if self.of.is_empty() { self.name.clone() } else { format!("{}.{}", self.name, self.of) }
    }

    /// 置いた後か、消した後の、設定ファイルに書く値。1 つも無ければ空。
    pub fn after(&self, kept: bool) -> String {
        let others = self.kept.split(' ').skip(1).filter(|one| *one != self.of);
        let own = Some(self.of.as_str()).filter(|of| kept && !of.is_empty());
        let all: Vec<_> = others.chain(own).collect();
        match all.is_empty() {
            true if kept => KEPT.into(),
            true => String::new(),
            false => format!("{KEPT} {}", all.join(" ")),
        }
    }
}

/// 置いてあるプラグイン。
pub(crate) struct Installed {
    pub id: String,
    pub folder: PathBuf,
    /// アプリに組み込みのもの（利用者が入れたものではない）
    pub builtin: bool,
    /// 読めなければ、その理由
    pub manifest: Result<Manifest, String>,
}

/// プラグインに使わせない名前（標準のコマンドの 1 つ目の語と、CLI と設定で別の意味のあるもの）。
fn reserved() -> Vec<&'static str> {
    let first = COMMANDS.iter().filter_map(|command| command.id.split('.').next());
    // 設定の `shortcuts.<名前>` で、操作のキーと重なる
    let operations = OPERATIONS.iter().map(|one| one.id);
    first.chain(operations).chain(["run", "help", "enabled", crate::QUOTE]).collect()
}

impl Core {
    /// 名前の順。聞かれるたびにフォルダを読む（置いたり直したりしたら、すぐ使えるように）。
    pub(crate) fn installed(&self) -> Vec<Installed> {
        let reserved = reserved();
        let read = |(id, found): (String, adapter_plugin_folder::Found)| {
            let manifest = found.manifest.and_then(|text| plugin::read(&text, &id, &reserved));
            let builtin = found.folder.starts_with(&self.plugin_folders[0]);
            Installed { id, folder: found.folder, builtin, manifest }
        };
        adapter_plugin_folder::find(&self.plugin_folders).into_iter().map(read).collect()
    }

    pub(crate) fn plugin(&self, id: &str) -> Option<Installed> {
        self.installed().into_iter().find(|plugin| plugin.id == id)
    }

    /// 画面に出す名前。
    pub(crate) fn plugin_name(&self, id: &str) -> String {
        let manifest = self.plugin(id).and_then(|plugin| plugin.manifest.ok());
        manifest.map_or_else(|| id.into(), |manifest| manifest.name.of(self.language()).into())
    }

    /// 有効なプラグインの、フォルダと宣言。
    pub(crate) fn enabled(&self, id: &str) -> Option<(PathBuf, Manifest)> {
        let on = self.load_config().config.plugins.enabled.iter().any(|enabled| enabled == id);
        let Installed { folder, manifest, .. } = self.plugin(id).filter(|_| on)?;
        Some((folder, manifest.ok()?))
    }

    /// 有効なプラグインが、新しいタブの環境変数に足すもの。
    pub(crate) fn plugin_env(&self, config: &Config) -> BTreeMap<String, String> {
        let on = self.installed().into_iter().filter(|plugin| config.plugins.enabled.contains(&plugin.id));
        let one = |Installed { folder, manifest, .. }: Installed| {
            let place = move |value: String| match value.strip_prefix("./") {
                Some(path) => folder.join(path).display().to_string(),
                None => value,
            };
            let env = manifest.map(|manifest| manifest.env).unwrap_or_default();
            env.into_iter().map(move |(name, value)| (name, place(value)))
        };
        on.flat_map(one).collect()
    }

    /// 利用者が作った配色か、`<プラグイン>.<配色>` の指す配色が、`base` のときに使うものか。
    pub(crate) fn has_theme(&self, config: &Config, name: &str, base: Base) -> bool {
        if let Some(theme) = config.themes.get(name) {
            return theme.base == base;
        }
        let Some((plugin, id)) = name.split_once('.') else { return false };
        let manifest = self.plugin(plugin).and_then(|plugin| plugin.manifest.ok());
        manifest.is_some_and(|manifest| manifest.themes.iter().any(|theme| theme.id == id && theme.base == base))
    }

    /// プラグインのフォルダを、Finder で開く。None なら、利用者がプラグインを置く所（まだ無ければ作る）。
    pub fn open_plugins(&self, plugin: Option<&str>) -> Result<(), Message> {
        let folder = match plugin {
            Some(id) => self.plugin(id).ok_or_else(|| phrases::error_plugin_unknown(Arg::Text(id.into())))?.folder,
            None => self.plugin_folders[1].clone(),
        };
        std::fs::create_dir_all(&folder).map_err(|e| {
            log::error!("cannot make the folder of plugins: {e}");
            phrases::error_folder_missing(Arg::Text(folder.display().to_string()))
        })?;
        self.links.open(&["/".into()], &folder.to_string_lossy(), |_| false).map_err(open_error)
    }
}

fn stored<'a>(settings: &'a PluginSettings, plugin: &str, setting: &Setting) -> Option<&'a Value> {
    // 手で書いた、使えない値は、無いものとみなす
    settings.get(plugin)?.get(&setting.key).filter(|value| setting.accepts(value))
}

/// 使うはずの値が、使えないもの（手で書いた、プラグインの更新で選択肢が消えた）なら、設定ファイルでの場所と、その値。
pub(crate) fn misused<'a>(
    config: &'a Config,
    project: Option<&str>,
    plugin: &str,
    setting: &Setting,
) -> Option<(String, &'a Value)> {
    let path = project.filter(|_| setting.project);
    let project = path.and_then(|path| config.projects.get(path));
    let own = project.and_then(|project| project.plugins.get(plugin)?.get(&setting.key));
    let name = format!("plugins.{plugin}.{}", setting.key);
    let found = match own {
        // そのまま書き写せるように囲む（JSON の文字列は、TOML でも読める）
        Some(value) => (format!("projects.{}.{name}", serde_json::Value::from(path.unwrap_or_default())), value),
        None => (name, config.plugins.settings.get(plugin)?.get(&setting.key)?),
    };
    Some(found).filter(|(_, value)| !setting.accepts(value))
}

/// 全体の設定の値。
pub(crate) fn shared(config: &Config, plugin: &str, setting: &Setting) -> Value {
    stored(&config.plugins.settings, plugin, setting).unwrap_or(&setting.default).clone()
}

/// 今の設定で、使う項目か（宣言の `when`）。
pub(crate) fn in_use(config: &Config, plugin: &str, settings: &[Setting], setting: &Setting) -> bool {
    let is = |(key, value): (&String, &String)| {
        let other = settings.iter().find(|one| one.key == *key).map(|other| shared(config, plugin, other));
        other.is_some_and(|other| other.as_str().map_or_else(|| other.to_string(), str::to_owned) == *value)
    };
    setting.when.iter().all(is)
}

/// プロジェクト（フォルダのパス）だけの値。決めていなければ None。
pub(crate) fn own(config: &Config, project: &str, plugin: &str, setting: &Setting) -> Option<Value> {
    let settings = &config.projects.get(project).filter(|_| setting.project)?.plugins;
    stored(settings, plugin, setting).cloned()
}

/// 値を変える。None なら消す（既定か、全体の設定に戻る）。空になった入れ物も消す。
pub(crate) fn put(config: &mut Config, project: Option<&str>, plugin: &str, key: &str, value: Option<Value>) {
    let change = |settings: &mut PluginSettings| {
        let items = settings.entry(plugin.into()).or_default();
        match value {
            Some(value) => drop(items.insert(key.into(), value)),
            None => drop(items.remove(key)),
        }
        settings.retain(|_, items| !items.is_empty());
    };
    match project {
        None => change(&mut config.plugins.settings),
        Some(path) => {
            change(&mut config.projects.entry(path.into()).or_default().plugins);
            config.projects.retain(|_, project| *project != config::Project::default());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_secret_belongs_to_the_values_it_was_kept_for() {
        let toml = "id = 'x'\n[[settings]]\nkey = 'to'\ntitle = ''\ndefault = 'a'\n[[settings]]\nkey = 'url'\ntitle = ''\ndefault = ''\nwhen = { to = 'b' }\n\
            [[settings]]\nkey = 'key'\ntitle = ''\ndefault = ''\nsecret = true\nsecret_for = ['to', 'url']\n\
            [[settings]]\nkey = 'plain'\ntitle = ''\ndefault = ''\nsecret = true";
        let settings = plugin::read(toml, "x", &[]).unwrap().settings;
        let mut config = Config::default();
        let secret = |config: &Config, at: usize| Secret::new(config, "x", &settings, &settings[at]);
        let set = |config: &mut Config, key: &str, value: &str| put(config, None, "x", key, Some(value.into()));
        let first = secret(&config, 2);
        assert_eq!((first.is_kept(), first.place().as_str()), (false, "x.key.a,-"));
        set(&mut config, "key", &first.after(true));
        assert!(secret(&config, 2).is_kept());
        set(&mut config, "to", "b");
        let second = secret(&config, 2);
        assert!(!second.is_kept(), "接続先を変えたら、前の鍵は渡さない");
        assert_eq!((second.place().as_str(), second.after(true).as_str()), ("x.key.b,-", "keychain a,- b,-"));
        set(&mut config, "key", &second.after(true));
        assert!(secret(&config, 2).is_kept());
        assert_eq!(secret(&config, 2).after(false), "keychain a,-");
        set(&mut config, "to", "a");
        assert!(secret(&config, 2).is_kept(), "戻せば、前のものを使う");
        set(&mut config, "url", "http://x y");
        assert!(secret(&config, 2).is_kept(), "使っていない項目は、変わっても同じ");
        set(&mut config, "to", "b");
        assert_eq!((secret(&config, 2).is_kept(), secret(&config, 2).place().as_str()), (false, "x.key.b,http://x_y"));
        assert_eq!([0, 1, 2].map(|at| in_use(&config, "x", &settings, &settings[at])), [true; 3]);
        set(&mut config, "to", "a");
        assert!(!in_use(&config, "x", &settings, &settings[1]));

        let plain = secret(&config, 3);
        assert_eq!(
            (plain.is_kept(), plain.place().as_str(), plain.after(true).as_str()),
            (false, "x.plain", "keychain")
        );
        set(&mut config, "plain", "keychain");
        assert!(secret(&config, 3).is_kept());
        assert_eq!(secret(&config, 3).after(false), "");
        for wrong in [
            "secret_for = ['to']",
            "secret = true\nsecret_for = ['none']",
            "when = { none = 'a' }",
            "when = { w = 'a' }",
        ] {
            let toml = format!("{toml}\n[[settings]]\nkey = 'w'\ntitle = ''\ndefault = ''\n{wrong}");
            assert!(plugin::read(&toml, "x", &[]).is_err(), "{wrong}");
        }
    }

    #[test]
    fn the_place_of_a_wrong_setting_can_be_written_back_as_it_is_shown() {
        let toml = "id = \"hi\"\n[[settings]]\nkey = \"word\"\ntitle = \"\"\ndefault = \"\"\nproject = true";
        let setting = &plugin::read(toml, "hi", &[]).unwrap().settings[0];
        // 濁点の分かれた文字（Finder で作ったフォルダ）と、引用符
        let path = "/w/フ\u{309a}ロ it's \"a\"";
        let mut config = Config::default();
        put(&mut config, Some(path), "hi", "word", Some(1.into()));
        let (place, _) = misused(&config, Some(path), "hi", setting).unwrap();
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("config.toml");
        std::fs::write(&file, format!("{place} = 1")).unwrap();
        let read = config::Settings::new(Box::new(adapter_config_fs::TomlFile(file))).get();
        assert_eq!(read, Ok(config), "{place}");
    }
}
