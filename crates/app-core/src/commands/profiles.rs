//! ブラウザーのプロファイル（Cookie などの置き場所を分けたもの）と、サイトごとに覚えたこと。

use std::sync::PoisonError;

use browser::{PageId, Store};
use kernel::{Arg, Message, TaskId};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Ask, Change, DONE, Nothing};
use crate::{Core, errors::store_error, phrases, web::PRIVATE};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Name {
    name: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rename {
    profile: String,
    name: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Which {
    /// 空なら、標準のもの
    profile: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Forbid {
    site: String,
}

impl Core {
    pub(super) fn profile_command(&self, action: &str, ask: Ask) -> Result<Value, Message> {
        match action {
            "profiles" => {
                let Nothing {} = ask.read()?;
                let profiles = self.config_now()?.browser.profiles;
                Ok(profiles.into_iter().map(|(id, name)| json!({ "profile": id, "name": name })).collect())
            }
            "profile-add" => {
                let Name { name } = ask.read()?;
                let id = browser::new_store();
                self.change_profiles(|config| drop(config.browser.profiles.insert(id.clone(), name.trim().into())))?;
                Ok(id.into())
            }
            "profile-rename" => {
                let Rename { profile, name } = ask.read()?;
                self.known_profile(&profile)?;
                self.change_profiles(|config| drop(config.browser.profiles.insert(profile, name.trim().into())))
            }
            // 開いているタブは、開き直すまで、そのまま使える
            "profile-remove" => {
                let Which { profile } = ask.read()?;
                self.known_profile(&profile)?;
                self.change_profiles(|config| {
                    config.browser.profiles.remove(&profile);
                    if config.browser.profile == profile {
                        config.browser.profile.clear();
                    }
                    for own in config.projects.values_mut() {
                        own.browser.profile.take_if(|chosen| *chosen == profile);
                    }
                    config.projects.retain(|_, own| *own != config::Project::default());
                })?;
                self.browser.engine().clear(&Store::Own(profile), true);
                DONE
            }
            "clear" => {
                let Which { profile } = ask.read()?;
                if !profile.is_empty() {
                    self.known_profile(&profile)?;
                }
                self.browser.engine().clear(&store(&profile), false);
                DONE
            }
            "sites" => {
                let Nothing {} = ask.read()?;
                let sites = self.records()?.sites().map_err(store_error)?;
                // 拡大率だけを覚えたサイトは、除く
                let asked = sites.into_iter().filter(|(_, kept)| !kept.allows.is_empty());
                Ok(asked.map(|(site, kept)| json!({ "site": site, "allows": kept.allows })).collect())
            }
            // 次に頼まれたときに、もう一度聞く
            "site-forget" => {
                let Forbid { site } = ask.read()?;
                let records = self.records()?;
                let mut kept = records.site(&site).map_err(store_error)?;
                kept.allows.clear();
                records.save_site(&site, &kept).map_err(store_error)?;
                DONE
            }
            _ => self.look_command(action, ask),
        }
    }

    pub(super) fn known_profile(&self, id: &str) -> Result<(), Message> {
        let known = self.config_now()?.browser.profiles.contains_key(id);
        known.then_some(()).ok_or_else(|| phrases::error_page_profile(Arg::Text(id.into())))
    }

    /// 新しいタブで使えるプロファイルか。空は標準で、`private` は残さないもの。
    pub(crate) fn usable_profile(&self, id: &str) -> Result<(), Message> {
        if id.is_empty() || id == PRIVATE { Ok(()) } else { self.known_profile(id) }
    }

    fn change_profiles(&self, change: impl FnOnce(&mut config::Config)) -> Result<Value, Message> {
        let _turn = self.changing.lock().unwrap_or_else(PoisonError::into_inner);
        let mut config = self.config_now()?;
        change(&mut config);
        self.save_config(config)?;
        self.tell(Change::Config);
        DONE
    }

    /// タブの Cookie などの置き場所。もう消したプロファイルのタブは、残さないものにする（消した置き場所を、また作らないように）。
    pub(crate) fn store_of(&self, page: PageId) -> Store {
        let found = store(self.kept_data(page)["profile"].as_str().unwrap_or_default());
        // 設定を読めないときは、消したかが分からない
        let gone = |id: &String| self.config_now().is_ok_and(|now| !now.browser.profiles.contains_key(id));
        if matches!(&found, Store::Own(id) if gone(id)) { Store::Private } else { found }
    }

    /// 新しいタブで使うプロファイル。プロジェクトで決めていれば、それ。
    pub(crate) fn usual_profile(&self, task: TaskId) -> String {
        let config = self.load_config().config;
        self.own_browser(&config, task).profile.unwrap_or(config.browser.profile)
    }

    /// CLI から、ページを読み・操作してよいか。プロジェクトで決めていれば、それ。
    pub(super) fn may_automate(&self, args: &Value) -> bool {
        let config = self.load_config().config;
        let tab = args["tab"].as_str().and_then(|tab| tab.split('.').next()?.parse().ok());
        let own = args["task"].as_i64().or(tab).and_then(|task| self.own_browser(&config, TaskId(task)).automation);
        own.unwrap_or(config.browser.automation)
    }

    /// カメラや別のアプリを、許すことになるか。CLI を使うエージェントは、ページに頼まれただけかもしれないので、利用者が画面で答える。
    pub(super) fn grants(&self, args: &Value) -> bool {
        let page = args["tab"].as_str().and_then(|tab| self.page_tab(tab).ok());
        let asking = page.and_then(|page| self.browser.state(page)?.asking);
        args["answer"] != "no" && asking.is_some_and(|asking| Self::is_wish(&asking))
    }

    /// タスクのプロジェクトだけの設定。
    fn own_browser(&self, config: &config::Config, task: TaskId) -> config::ProjectBrowser {
        let folder = self.tasks().ok().and_then(|tasks| tasks.project_folder(task).ok());
        folder.and_then(|folder| config.projects.get(&folder)).map(|own| own.browser.clone()).unwrap_or_default()
    }
}

/// ペインの data に書いてある、プロファイルの名前。
pub(crate) fn store(profile: &str) -> Store {
    match profile {
        "" => Store::Usual,
        PRIVATE => Store::Private,
        id => Store::Own(id.into()),
    }
}
