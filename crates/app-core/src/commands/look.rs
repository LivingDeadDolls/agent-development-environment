//! ブラウザーのページの見え方と、ページの外に頼むこと。画面の大きさと明暗は、ペインの data の `look` に、拡大率はサイトごとに残る。

use browser::{Act, Look, PageId, Scheme, State, Store};
use kernel::{Arg, Message};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Ask, Change, DONE};
use crate::{
    Core,
    errors::{open_error, store_error},
    phrases,
};

/// 決められる、画面の幅と高さ（px）と、拡大率（%）。
const SIDES: std::ops::RangeInclusive<u32> = 100..=4000;
const ZOOMS: std::ops::RangeInclusive<u32> = 25..=500;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Size {
    tab: String,
    /// `390x844` のような幅と高さか、`full`（タブの大きさ）
    size: String,
    #[serde(default)]
    mobile: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Zoom {
    tab: String,
    percent: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Colors {
    tab: String,
    scheme: Scheme,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OfPage {
    tab: String,
}

fn sides(text: &str) -> Option<(u32, u32)> {
    let (width, height) = text.split_once(['x', 'X', '×'])?;
    let side = |text: &str| text.trim().parse().ok().filter(|side| SIDES.contains(side));
    side(width).zip(side(height))
}

/// 横にはみ出しているページが、幅に収まる拡大率。`size` は、100 % のときの大きさ（`kit.js` の size）。
fn fitting(size: &Value) -> u32 {
    let [width, whole] = ["width", "wholeWidth"].map(|side| size[side].as_f64().unwrap_or(1.0).max(1.0));
    (100.0 * width / whole).min(100.0) as u32
}

/// ペインの data にある見え方。CLI からは何でも渡せるので、使えない大きさなら、タブの大きさにする。
fn look_in(data: &Value) -> Look {
    let look: Look = serde_json::from_value(data["look"].clone()).unwrap_or_default();
    Look { size: look.size.filter(|(width, height)| SIDES.contains(width) && SIDES.contains(height)), ..look }
}

impl Core {
    pub(super) fn look_command(&self, action: &str, ask: Ask) -> Result<Value, Message> {
        match action {
            "size" => {
                let Size { tab, size, mobile } = ask.read()?;
                let size = match size.as_str() {
                    "full" => None,
                    text => Some(sides(text).ok_or_else(|| phrases::error_page_size(Arg::Text(text.into())))?),
                };
                self.change_look(&tab, |look| *look = Look { size, mobile, ..*look })
            }
            "scheme" => {
                let Colors { tab, scheme } = ask.read()?;
                self.change_look(&tab, |look| look.scheme = scheme)
            }
            "zoom" => {
                let Zoom { tab, percent } = ask.read()?;
                self.zoom_to(self.page_tab(&tab)?, percent)
            }
            "fit" => {
                let page = self.ready_page(&ask.read::<OfPage>()?.tab)?;
                // 縮めたままだと、中身の幅が分からない。戻してから測る
                self.zoom_to(page, 100)?;
                self.zoom_to(page, fitting(&self.in_page(page, "size", json!([]))?))
            }
            "mute" => self.turn_page(ask, Act::Mute),
            "unmute" => self.turn_page(ask, Act::Unmute),
            "devtools" => self.turn_page(ask, Act::Inspect),
            "print" => self.turn_page(ask, Act::Print),
            "outside" => {
                let page = self.page_tab(&ask.read::<OfPage>()?.tab)?;
                self.links.open(&[], &self.page_now(page)?.url, |_| false).map_err(open_error)?;
                DONE
            }
            _ => self.page_note_command(action, ask),
        }
    }

    /// 拡大率を変えて、サイトごとに覚える。
    fn zoom_to(&self, page: PageId, percent: u32) -> Result<Value, Message> {
        let percent = percent.clamp(*ZOOMS.start(), *ZOOMS.end());
        if self.store_of(page) == Store::Private {
            // サイトの名前を、どこにも書かない
            self.change_data(page, |data| data["zoom"] = percent.into())?;
            self.wear(page);
            return DONE;
        }
        let origin = browser::origin(&self.page_now(page)?.url).unwrap_or_default().to_owned();
        let records = self.records()?;
        let mut site = records.site(&origin).map_err(store_error)?;
        site.zoom = Some(percent).filter(|percent| *percent != self.usual_zoom());
        records.save_site(&origin, &site).map_err(store_error)?;
        // 同じサイトを開いている、ほかのタブも
        for page in self.browser.running() {
            let State { url, .. } = self.browser.state(page).unwrap_or_default();
            if browser::origin(&url) == Some(origin.as_str()) {
                self.wear(page);
            }
        }
        DONE
    }

    fn change_look(&self, tab: &str, change: impl FnOnce(&mut Look)) -> Result<Value, Message> {
        let page = self.page_tab(tab)?;
        let (mut before, mut after) = (Look::default(), Look::default());
        self.change_data(page, |data| {
            before = look_in(data);
            after = before;
            change(&mut after);
            data["look"] = json!({ "size": after.size, "mobile": after.mobile, "scheme": after.scheme });
        })?;
        self.wear(page);
        // 名乗り方は、次に読み込むときから変わる
        if before.mobile != after.mobile {
            self.browser.act(page, Act::Refresh);
        }
        self.tell(Change::Layout { task: page.task });
        DONE
    }

    fn usual_zoom(&self) -> u32 {
        self.load_config().config.browser.zoom as u32
    }

    /// そのサイトの拡大率。覚えていなければ、標準のもの。
    pub(crate) fn zoom_of(&self, url: &str) -> u32 {
        let site = browser::origin(url).and_then(|origin| self.records().ok()?.site(origin).ok());
        site.and_then(|site| site.zoom).unwrap_or_else(|| self.usual_zoom())
    }

    /// タブに残してある見え方。拡大率は、`url` のサイトのもの（どこにも残さないタブでは、タブに覚えたもの）。
    pub(crate) fn look_of(&self, page: PageId, url: &str) -> Look {
        let data = self.kept_data(page);
        let own = data["zoom"].as_u64().and_then(|zoom| u32::try_from(zoom).ok()).filter(|zoom| ZOOMS.contains(zoom));
        let zoom = match self.store_of(page) {
            Store::Private => own.unwrap_or_else(|| self.usual_zoom()),
            _ => self.zoom_of(url),
        };
        Look { zoom, ..look_in(&data) }
    }

    /// 動いているページを、残してある見え方にする。
    pub(crate) fn wear(&self, page: PageId) {
        let State { url, .. } = self.browser.state(page).unwrap_or_default();
        self.browser.engine().look(page, self.look_of(page, &url));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_wider_than_the_tab_is_made_smaller_to_fit() {
        for (width, whole, percent) in [(800, 1600, 50), (783, 1200, 65), (800, 800, 100), (800, 0, 100)] {
            assert_eq!(fitting(&json!({ "width": width, "wholeWidth": whole })), percent, "{whole}");
        }
    }

    #[test]
    fn a_size_is_two_sides_and_unusable_ones_are_ignored() {
        assert_eq!(sides("390x844"), Some((390, 844)));
        assert_eq!(sides("1280 × 800"), Some((1280, 800)));
        for wrong in ["390", "x", "0x800", "390x99999", "-1x800", "a x b"] {
            assert_eq!(sides(wrong), None, "{wrong}");
        }
        let look = look_in(&json!({ "look": { "size": [390, 844], "scheme": "dark" } }));
        assert_eq!((look.size, look.scheme, look.zoom), (Some((390, 844)), Scheme::Dark, 100));
        for data in [json!({ "look": { "size": [1, 844] } }), json!({ "look": "x" }), Value::Null] {
            assert_eq!(look_in(&data), Look::default(), "{data}");
        }
    }
}
