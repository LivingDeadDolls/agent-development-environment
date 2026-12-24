//! ブラウザーのプロファイル（Cookie などの置き場所を分けたもの）と、サイトごとに覚えたこと。

use std::sync::PoisonError;

use browser::{PageId, Store};
use kernel::{Arg, Message, TaskId};
use serde::Deserialize;
use serde_json::{Value, json};
use task::ProjectId;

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
struct Use {
    project: ProjectId,
    profile: Option<String>,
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
                self.change_profiles(|config| drop(config.profiles.insert(id.clone(), name.trim().into())))?;
                Ok(id.into())
            }
            "profile-rename" => {
                let Rename { profile, name } = ask.read()?;
                self.known_profile(&profile)?;
                self.change_profiles(|config| drop(config.profiles.insert(profile, name.trim().into())))
            }
            // 開いているタブは、開き直すまで、そのまま使える
            "profile-remove" => {
                let Which { profile } = ask.read()?;
                self.known_profile(&profile)?;
                self.change_profiles(|config| {
                    config.profiles.remove(&profile);
                    if config.profile == profile {
                        config.profile.clear();
                    }
                })?;
                self.browser.engine().clear(&Store::Own(profile), true);
                DONE
            }
            // 値が無ければ、全体と同じにする
            "profile-use" => {
                let Use { project, profile } = ask.read()?;
                if let Some(profile) = profile.as_deref().filter(|profile| !profile.is_empty()) {
                    self.known_profile(profile)?;
                }
                let path = self.project_path(project)?;
                let _turn = self.changing.lock().unwrap_or_else(PoisonError::into_inner);
                let mut config = self.config_now()?;
                config.projects.entry(path).or_default().browser.profile = profile;
                self.save_config(config)?;
                self.tell(Change::Config);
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
                Ok(sites.into_iter().map(|(site, kept)| json!({ "site": site, "allows": kept.allows })).collect())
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

    fn known_profile(&self, id: &str) -> Result<(), Message> {
        let known = self.config_now()?.browser.profiles.contains_key(id);
        known.then_some(()).ok_or_else(|| phrases::error_page_profile(Arg::Text(id.into())))
    }

    fn change_profiles(&self, change: impl FnOnce(&mut config::Browser)) -> Result<Value, Message> {
        let _turn = self.changing.lock().unwrap_or_else(PoisonError::into_inner);
        let mut config = self.config_now()?;
        change(&mut config.browser);
        self.save_config(config)?;
        self.tell(Change::Config);
        DONE
    }

    /// タブの Cookie などの置き場所。
    pub(crate) fn store_of(&self, PageId { task, pane }: PageId) -> Store {
        let layout = self.layout(task).unwrap_or_default();
        let data = layout.panes().iter().find(|one| one.id == pane).map(|one| one.data.clone()).unwrap_or_default();
        store(data["profile"].as_str().unwrap_or_default())
    }

    /// 新しいタブで使うプロファイル。プロジェクトで決めていれば、それ。
    pub(crate) fn usual_profile(&self, task: TaskId) -> String {
        let config = self.load_config().config;
        let folder = self.tasks().ok().and_then(|tasks| tasks.project_folder(task).ok());
        let own = folder.and_then(|folder| config.projects.get(&folder)?.browser.profile.clone());
        own.unwrap_or(config.browser.profile)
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
