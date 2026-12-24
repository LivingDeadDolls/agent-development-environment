//! よく使うコマンド。設定に登録したもの（プロジェクトだけのものと、全体のもの）と、リポジトリに書いてあるもの。

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::Config;

/// よく使うコマンド 1 つ。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Quick {
    /// 打ち込む文字。`to` がプラグインのコマンドなら、そこに渡す指示
    pub run: String,
    /// 空なら、新しいタブで実行する。`Quick::INSERT` か、指示を渡すプラグインのコマンド（`<プラグイン>.<コマンド>`）
    #[serde(skip_serializing_if = "String::is_empty")]
    pub to: String,
}

impl Quick {
    /// 新しいタブで実行せずに、使っているタブに入力するだけにする
    pub const INSERT: &str = "insert";

    /// ターミナルに打ち込む文字。`quoted` は、シェルに特別な意味で読まれないように囲むもの。
    pub fn typed(&self, quoted: impl Fn(&str) -> String) -> String {
        // タブの文字は、シェルの補完になる
        let text = self.run.trim_end_matches('\n').replace('\t', " ");
        if self.to == Self::INSERT {
            // 改行は Enter になる。入力するだけのはずのものが、動いてしまう
            return text.replace('\n', " ");
        }
        // まとめて渡して、スクリプトに書いたときと同じ意味にする
        if text.contains(AS_TYPED) { format!("eval {}", quoted(&text)) } else { text }
    }
}

/// 対話のシェルに打つと、スクリプトに書いたときと違う意味になる文字。zsh は `#` の後ろも動かし、`!` と `^` は、前に打ったコマンドに置き換わる。
const AS_TYPED: &[char] = &['\n', '#', '!', '^'];

/// 名前 → 中身。
pub type Quicks = BTreeMap<String, Quick>;

/// 書いてある所。同じ名前なら、先にあるものを使う。
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Place {
    /// 設定の、プロジェクトだけのもの
    Project,
    /// 設定の、全体のもの
    Everywhere,
    /// リポジトリのファイル。ほかの人が書いたものかもしれない
    Repository,
}

/// リポジトリに書いてあるもののうち、利用者が中身を見て、動かしてよいとしたもの。
/// 名前と中身で覚えるので、書き換わると、また確かめる。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Allowed {
    pub name: String,
    #[serde(flatten)]
    pub quick: Quick,
}

/// 使えるもの 1 つ。
#[derive(Debug, Clone, PartialEq)]
pub struct Offered {
    pub name: String,
    pub quick: Quick,
    pub place: Place,
    /// 動かしてよい。リポジトリのものは、利用者が中身を見て、よいとするまで false
    pub allowed: bool,
}

/// リポジトリに書く、よく使うコマンドのファイル。プロジェクトのフォルダに置く。
pub const QUICK_FILE: &str = ".commands.toml";

/// `QUICK_FILE` の中身を読む。形は、設定の `[commands]` の中と同じ。
/// 利用者に見せて確かめる中身と、動くものが違ってしまうものは断る。
pub fn parse_quicks(text: &str) -> Result<Quicks, String> {
    let all: Quicks = toml::from_str(text).map_err(|e| e.to_string())?;
    for (name, quick) in &all {
        if quick.run.trim().is_empty() {
            return Err(format!("{name:?} needs `run`"));
        }
        // 知らないものを、新しいタブで実行しない
        if !quick.to.is_empty() && quick.to != Quick::INSERT && !quick.to.contains('.') {
            return Err(format!("{name:?} has an unknown `to`: {:?}", quick.to));
        }
        // 絵文字の一部なら、名前と、エージェントへの指示には、あってよい
        let emoji = |c: char| hidden(c) && !matches!(c, '\u{200d}' | '\u{fe0f}');
        let shown = if quick.to.contains('.') { !quick.run.contains(emoji) } else { !quick.run.contains(hidden) };
        if name.contains(emoji) || !shown {
            return Err(format!("{name:?} has a character that cannot be seen"));
        }
        // 利用者が Enter を押すと、見せたとおりには動かない
        if quick.to == Quick::INSERT && quick.run.contains(AS_TYPED) {
            return Err(format!("{name:?} cannot have a line break, `#`, `!` or `^` when it is only typed"));
        }
    }
    Ok(all)
}

/// 見えない文字。端末を操るもの、並びを逆にするもの、幅の無いもの（Unicode の Default_Ignorable_Code_Point）。
#[rustfmt::skip]
fn hidden(c: char) -> bool {
    (c.is_control() && !matches!(c, '\n' | '\t'))
        || matches!(c,
            '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}'..='\u{1160}' | '\u{17b4}'..='\u{17b5}' | '\u{180b}'..='\u{180f}'
            | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{3164}' | '\u{fe00}'..='\u{fe0f}'
            | '\u{feff}' | '\u{ffa0}' | '\u{fff0}'..='\u{fff8}' | '\u{1bca0}'..='\u{1bca3}' | '\u{1d173}'..='\u{1d17a}' | '\u{e0000}'..='\u{e0fff}')
}

/// `project` は、どれもプロジェクトのフォルダ。None なら、全体のもの。
impl Config {
    /// 登録してある名前の全部。どのプロジェクトのものも。
    pub fn quick_names(&self) -> BTreeSet<&String> {
        self.projects.values().map(|project| &project.commands).chain([&self.commands]).flat_map(Quicks::keys).collect()
    }

    /// 使えるものの全部。`shared` は、リポジトリに書いてあるもの。
    pub fn quicks(&self, project: Option<&str>, shared: &Quicks) -> Vec<Offered> {
        let project = project.and_then(|folder| self.projects.get(folder));
        let own = project.map(|project| (Place::Project, &project.commands));
        let mut all: Vec<Offered> = vec![];
        for (place, quicks) in own.into_iter().chain([(Place::Everywhere, &self.commands), (Place::Repository, shared)])
        {
            for (name, quick) in quicks {
                if all.iter().any(|one| one.name == *name) {
                    continue;
                }
                let one = Allowed { name: name.clone(), quick: quick.clone() };
                let seen = project.is_some_and(|project| project.allowed.contains(&one));
                let Allowed { name, quick } = one;
                all.push(Offered { name, quick, place, allowed: place != Place::Repository || seen });
            }
        }
        all
    }

    /// 登録するか、書き換える。`was` は、名前を変えるときの、前の名前。
    pub fn set_quick(&mut self, project: Option<String>, was: Option<&str>, name: &str, quick: Quick) {
        let all = self.registered(project);
        was.map(|was| all.remove(was));
        all.insert(name.into(), quick);
        // 付けてあったキーも移す。ほかの所に、まだ前の名前のものがあれば、そちらに残す
        let Some(was) = was.filter(|was| !self.quick_names().iter().any(|name| name == was)) else { return };
        let [was, name] = [was, name].map(|name| format!("quick.{name}"));
        if let Some(keys) = self.shortcut(&was) {
            self.set_shortcut(&was, None);
            self.set_shortcut(&name, Some(keys));
        }
    }

    /// 無ければ false。
    pub fn remove_quick(&mut self, project: Option<String>, name: &str) -> bool {
        self.registered(project).remove(name).is_some()
    }

    /// リポジトリに書いてあるものを、動かしてよいとする。
    pub fn allow_quick(&mut self, project: String, one: Allowed) {
        let allowed = &mut self.projects.entry(project).or_default().allowed;
        if !allowed.contains(&one) {
            allowed.push(one);
        }
    }

    fn registered(&mut self, project: Option<String>) -> &mut Quicks {
        match project {
            Some(folder) => &mut self.projects.entry(folder).or_default().commands,
            None => &mut self.commands,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quick(run: &str, to: &str) -> Quick {
        Quick { run: run.into(), to: to.into() }
    }

    #[test]
    fn a_file_in_a_repository_must_be_readable_and_visible_as_it_is() {
        let all = parse_quicks("[dev]\nrun = \"a &&\\n\\tb\"\n[\"空 白\"]\nrun = \"日本語\"\nto = \"insert\"").unwrap();
        assert_eq!(
            all.into_iter().collect::<Vec<_>>(),
            [("dev".into(), quick("a &&\n\tb", "")), ("空 白".into(), quick("日本語", "insert")),]
        );
        for hidden in
            ["\\u001b[2J", "\\r", "\\u202e", "\\u200b", "\\u2066", "\\ufeff", "\\u3164", "\\U000E0041", "\\U000E0100"]
        {
            for text in ["[a]\nrun = \"ls_\"", "[a]\nrun = \"ls_\"\nto = \"x.y\"", "[\"a_\"]\nrun = \"ls\""] {
                assert!(parse_quicks(&text.replace('_', hidden)).is_err(), "{text} {hidden}");
            }
        }
        // 絵文字の一部
        assert!(parse_quicks("[\"\\u26a0\\ufe0f\"]\nrun = \"\\u26a0\\ufe0f 見て\"\nto = \"x.y\"").is_ok());
        assert!(parse_quicks("[a]\nrun = \"./a\\ufe0f\"").is_err(), "見た目の同じ、別のファイル");
        for typed in ["ls # x", "ls !!", "^a^b", "a\\nb"] {
            assert!(parse_quicks(&format!("[a]\nrun = \"{typed}\"")).is_ok(), "{typed}");
            assert!(parse_quicks(&format!("[a]\nrun = \"{typed}\"\nto = \"insert\"")).is_err(), "{typed}");
        }
        assert!(parse_quicks("[a]\ncommand = \"ls\"").unwrap_err().contains("run"), "項目の名前の書き間違い");
        assert!(parse_quicks("[a]\nrun = \"ls\"\nto = \"tab\"").unwrap_err().contains("to"));
        assert!(parse_quicks("").unwrap().is_empty());
    }

    #[test]
    fn what_is_typed_means_the_same_as_in_a_script() {
        let typed = |run: &str, to: &str| quick(run, to).typed(|text| format!("<{text}>"));
        assert_eq!(typed("a\tb\n", ""), "a b");
        for run in ["a\nb", "a # b", "echo !!", "^a^b"] {
            assert_eq!(typed(run, ""), format!("eval <{run}>"));
        }
        assert_eq!(typed("a\n\tb \n", Quick::INSERT), "a  b ", "Enter は押さず、続きを打てる");
    }

    #[test]
    fn what_a_repository_offers_is_allowed_as_it_was_seen_and_ones_own_come_first() {
        let mut config = Config::default();
        config.set_quick(None, None, "test", quick("mine", ""));
        config.set_quick(None, None, "all", quick("mine", ""));
        config.set_quick(Some("/web".into()), None, "test", quick("web", ""));
        let shared = Quicks::from([("all".into(), quick("shared", "")), ("dev".into(), quick("npm run dev", ""))]);
        let listed = |config: &Config, project, shared: &Quicks| {
            let one = |one: Offered| (one.name, one.quick.run, one.allowed);
            config.quicks(project, shared).into_iter().map(one).collect::<Vec<_>>()
        };
        let row = |name: &str, run: &str, allowed| (name.to_owned(), run.to_owned(), allowed);
        let expected =
            |allowed| [row("test", "web", true), row("all", "mine", true), row("dev", "npm run dev", allowed)];
        assert_eq!(listed(&config, Some("/web"), &shared), expected(false));
        let one = |name: &str| Allowed { name: name.into(), quick: quick("npm run dev", "") };
        config.allow_quick("/web".into(), one("dev"));
        config.allow_quick("/web".into(), one("dev"));
        assert_eq!(config.projects["/web"].allowed.len(), 1);
        assert_eq!(listed(&config, Some("/web"), &shared), expected(true));
        // ほかのプロジェクトのものと、書き換わったもの
        assert!(!listed(&config, Some("/api"), &shared)[2].2);
        for changed in [quick("npm run dev; x", ""), quick("npm run dev", "claude.start")] {
            assert!(!listed(&config, Some("/web"), &Quicks::from([("dev".into(), changed)]))[2].2);
        }
        let swapped = Quicks::from([("staging".into(), quick("npm run dev", ""))]);
        assert!(!listed(&config, Some("/web"), &swapped)[2].2, "名前だけを付け替えたもの");
        assert!(config.remove_quick(Some("/web".into()), "test") && !config.remove_quick(Some("/web".into()), "test"));
        assert_eq!(listed(&config, Some("/web"), &Quicks::new())[1], row("test", "mine", true));
    }

    #[test]
    fn a_key_stays_with_a_command_that_is_renamed() {
        let mut config = Config::default();
        let key = |config: &Config, name: &str| config.shortcut(&format!("quick.{name}"));
        config.set_quick(None, None, "a.b", quick("ls", ""));
        config.set_shortcut("quick.a.b", Some("cmd+j".into()));
        config.set_quick(None, Some("a.b"), "開発", quick("ls", ""));
        assert_eq!([key(&config, "a.b"), key(&config, "開発")], [None, Some("cmd+j".into())]);
        // ほかの所の、同じ名前のものが使っている
        config.set_quick(Some("/web".into()), None, "開発", quick("ls", ""));
        config.set_quick(None, Some("開発"), "b", quick("ls", ""));
        assert_eq!([key(&config, "開発"), key(&config, "b")], [Some("cmd+j".into()), None]);
        assert_eq!(config.quick_names().into_iter().collect::<Vec<_>>(), ["b", "開発"]);
        // 名前を変えずに書き換える
        config.set_quick(Some("/web".into()), Some("開発"), "開発", quick("pwd", ""));
        assert_eq!(key(&config, "開発"), Some("cmd+j".into()));
    }
}
