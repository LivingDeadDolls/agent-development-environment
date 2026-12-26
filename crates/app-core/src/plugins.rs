//! 置いてあるプラグインと、その設定の値。

use std::{collections::BTreeMap, path::PathBuf};

use config::{Config, PluginSettings, Value};
use kernel::{Arg, Base, Message};
use plugin::{Manifest, Setting};

use crate::{COMMANDS, Core, OPERATIONS, errors::open_error, phrases};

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
        self.plugins(None).collect()
    }

    pub(crate) fn plugin(&self, id: &str) -> Option<Installed> {
        self.plugins(Some(id)).next()
    }

    fn plugins(&self, only: Option<&str>) -> impl Iterator<Item = Installed> {
        let reserved = reserved();
        let read = move |(id, found): (String, adapter_plugin_folder::Found)| {
            let manifest = found.manifest.and_then(|text| plugin::read(&text, &id, &reserved));
            let builtin = found.folder.starts_with(&self.plugin_folders[0]);
            Installed { id, folder: found.folder, builtin, manifest }
        };
        adapter_plugin_folder::find(&self.plugin_folders, only).into_iter().map(read)
    }

    /// 有効なプラグインの、フォルダと宣言。
    pub(crate) fn enabled(&self, id: &str) -> Option<(PathBuf, Manifest)> {
        if !self.load_config().config.plugins.enabled.iter().any(|enabled| enabled == id) {
            return None;
        }
        let Installed { folder, manifest, .. } = self.plugin(id)?;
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

    /// 標準の配色か、利用者が作った配色か、`<プラグイン>.<配色>` の指す配色が、`base` のときに使うものか。
    pub(crate) fn has_theme(&self, config: &Config, name: &str, base: Base) -> bool {
        if let Some((_, own)) = kernel::STANDARD_THEMES.iter().find(|(id, _)| *id == name) {
            return *own == base;
        }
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

/// プロジェクト（フォルダのパス）だけの値。決めていなければ None。
pub(crate) fn own(config: &Config, project: &str, plugin: &str, setting: &Setting) -> Option<Value> {
    let settings = &config.projects.get(project).filter(|_| setting.project)?.plugins;
    stored(settings, plugin, setting).cloned()
}

/// 値を変える。None なら消す（既定か、全体の設定に戻る）。空になった入れ物も消す。
pub(crate) fn put(config: &mut Config, project: Option<&str>, plugin: &str, setting: &Setting, value: Option<Value>) {
    // 全体の設定では、既定の値は書かない。プロジェクトでは、全体の設定と違うかもしれないので書く
    let value = value.filter(|v| project.is_some() || *v != setting.default);
    let change = |settings: &mut PluginSettings| {
        let items = settings.entry(plugin.into()).or_default();
        match value {
            Some(value) => drop(items.insert(setting.key.clone(), value)),
            None => drop(items.remove(&setting.key)),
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
    fn a_plugin_page_uses_the_current_manifest_and_never_falls_back_on_a_broken_override() {
        let data = tempfile::tempdir().unwrap();
        let bundled = data.path().join("bundled");
        let own = data.path().join("plugins/sample");
        let core = Core::open(data.path(), "".into(), bundled.clone());
        let manifest = "id='sample'\n[[pages]]\nid='main'\ntitle='Main'\nfile='./index.html'\nmenu='tab-new'";
        for (folder, text) in [(bundled.join("sample"), "bundled"), (own.clone(), "own")] {
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(folder.join("plugin.toml"), manifest).unwrap();
            std::fs::write(folder.join("index.html"), text).unwrap();
        }
        std::fs::write(data.path().join("config.toml"), "[plugins]\nenabled=['sample']").unwrap();
        let page = || core.page_file("sample", "/index.html");
        assert_eq!(page().as_deref(), Some(&b"own"[..]));
        let file = own.join("plugin.toml");
        std::fs::write(&file, manifest.replace("sample", "other")).unwrap();
        assert!(core.plugin("sample").unwrap().manifest.is_err());
        assert_eq!(page(), None);
        std::fs::write(&file, "id='sample'").unwrap();
        assert_eq!(page(), None);
        std::fs::remove_file(file).unwrap();
        assert!(core.plugin("sample").unwrap().builtin);
        assert_eq!(page().as_deref(), Some(&b"bundled"[..]));
    }

    #[test]
    fn the_place_of_a_wrong_setting_can_be_written_back_as_it_is_shown() {
        let toml = "id = \"hi\"\n[[settings]]\nkey = \"word\"\ntitle = \"\"\ndefault = \"\"\nproject = true";
        let setting = &plugin::read(toml, "hi", &[]).unwrap().settings[0];
        // 濁点の分かれた文字（Finder で作ったフォルダ）と、引用符
        let path = "/w/フ\u{309a}ロ it's \"a\"";
        let mut config = Config::default();
        put(&mut config, Some(path), "hi", setting, Some(1.into()));
        let (place, _) = misused(&config, Some(path), "hi", setting).unwrap();
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("config.toml");
        std::fs::write(&file, format!("{place} = 1")).unwrap();
        let read = config::Settings::new(Box::new(adapter_config_fs::TomlFile(file))).get();
        assert_eq!(read, Ok(config), "{place}");
    }
}
