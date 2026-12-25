//! リモートとのやりとり。

use changes::ChangeError;
use git_command::act;

use crate::{
    Repository,
    act::{Hand, failed},
};

/// 裏で取ってくるときに、プログラムを動かさず、ほかの所を読み書きせず、認証情報の送り先も変えないと分かっている、設定の分類。
/// ここに無いものがリポジトリの設定にあれば、取ってこない。危ないものを並べる形だと、git に増えたもの（`hook.*` など）を見落とす。
const HARMLESS: &str = "advice alias am apply author blame branch checkout cola color column commit committer delta diff difftool \
     extensions feature fetch filter format gc git-town gitbutler gitflow gitk gitreview gpg grep gui hub i18n include includeif \
     index init interactive lfs log machete maintenance merge mergetool pack protocol pull push rebase receive rerere safe \
     sendemail sequence ssh stash status submodule switch tag tig transfer url user versionsort worktree";
/// 分類の中に、危ないものもあるもの。後ろは、害の無い項目
const PARTLY: &[(&str, &str)] = &[
    (
        "core",
        "abbrev attributesfile autocrlf bare bigfilethreshold checkstat commentchar commentstring commitgraph compression \
         createobject deltabasecachelimit editor eol excludesfile filemode filesreflocktimeout fsmonitor fsync fsyncmethod \
         fsyncobjectfiles hookspath ignorecase logallrefupdates longpaths loosecompression multipackindex notesref \
         packedgitlimit packedgitwindowsize packedrefstimeout pager precomposeunicode preloadindex protecthfs protectntfs \
         quotepath repositoryformatversion safecrlf sharedrepository sparsecheckout sparsecheckoutcone splitindex symlinks \
         trustctime untrackedcache usereplacerefs whitespace worktree",
    ),
    (
        "remote",
        "fetch followremotehead gh-resolved mirror partialclonefilter promisor prune prunetags push pushurl receivepack \
         serveroption skipdefaultupdate skipfetchall tagopt url",
    ),
    ("http", "lowspeedlimit lowspeedtime maxrequestbuffer maxrequests minsessions postbuffer version"),
];

/// 裏で取ってきてよい設定か。`name` は `remote.origin.url` の形（分類と項目は、git が小文字にする）。
fn harmless(name: &str) -> bool {
    let has = |words: &str, one: &str| words.split_whitespace().any(|word| word == one);
    let (section, rest) = name.split_once('.').unwrap_or((name, ""));
    let item = rest.rsplit('.').next().unwrap_or_default();
    has(HARMLESS, section) || PARTLY.iter().any(|(partly, items)| *partly == section && has(items, item))
}

impl Repository {
    pub(crate) fn remotes(&self) -> Vec<String> {
        self.look.text(&["remote"]).unwrap_or_default().lines().map(str::to_owned).collect()
    }

    /// `origin/main` の形の名前の、リモート。手元のブランチなら None。
    pub(crate) fn remote_of(&self, name: &str) -> Option<String> {
        let theirs = |remote: &String| name.strip_prefix(remote.as_str()).is_some_and(|rest| rest.starts_with('/'));
        self.remotes().into_iter().find(theirs)
    }

    /// 今いるブランチ。どのブランチにもいなければ、断る。
    pub fn branch(&self) -> Result<String, ChangeError> {
        self.points_to("HEAD")
            .and_then(|full| Some(full.strip_prefix("refs/heads/")?.into()))
            .ok_or(ChangeError::Detached)
    }

    /// `name`（`HEAD` など）の指す先の名前（`refs/heads/main` の形）。`--short` は、同じ名前のタグがあると `heads/v1` のように
    /// 書き方が変わるので、使わない。
    pub(crate) fn points_to(&self, name: &str) -> Option<String> {
        self.look.text(&["symbolic-ref", "--quiet", name]).ok()
    }

    /// 利用者が、取り込む先とは別に決めた、push する先のリモート。
    pub(crate) fn push_remote(&self, branch: &str) -> Option<String> {
        let ask = |key: &str| self.look.text(&["config", key]).ok().filter(|name| !name.is_empty());
        ask(&format!("branch.{branch}.pushRemote")).or_else(|| ask("remote.pushDefault"))
    }

    /// push する先のリモートと、そこでの名前（`refs/heads/main` の形）。もう 1 つは、まだ追いかけていない（初めての push）か。
    pub(crate) fn destination(&self, branch: &str) -> Result<(String, String, bool), ChangeError> {
        let own = self.push_remote(branch);
        Ok(match self.tracked(branch) {
            Some((remote, _)) if own.as_ref().is_some_and(|own| *own != remote) => {
                (own.unwrap_or(remote), format!("refs/heads/{branch}"), false)
            }
            Some((remote, theirs)) => (remote, theirs, false),
            None => (self.first_remote()?, format!("refs/heads/{branch}"), true),
        })
    }

    /// push すると、起点のブランチ（`base`）か、リモートの既定のブランチに、そのまま入るか。同じブランチでも、手元とリモートや、
    /// フォークの元と先では名前が違うので、リモートの名前を除いて比べる。
    pub(crate) fn is_direct(&self, branch: &str, base: Option<&str>) -> bool {
        let Ok((remote, theirs, _)) = self.destination(branch) else { return false };
        let theirs = theirs.trim_start_matches("refs/heads/");
        let short = |name: &str| match self.remote_of(name) {
            Some(remote) => name[remote.len() + 1..].to_owned(),
            None => name.to_owned(),
        };
        let usual = self.points_to(&format!("refs/remotes/{remote}/HEAD"));
        let usual = usual.is_some_and(|usual| usual == format!("refs/remotes/{remote}/{theirs}"));
        usual || base.is_some_and(|base| short(base) == theirs)
    }

    /// 初めて push する先のリモート。
    fn first_remote(&self) -> Result<String, ChangeError> {
        let remotes = self.remotes();
        let chosen = self.look.text(&["config", "remote.pushDefault"]).ok().filter(|name| remotes.contains(name));
        let origin = remotes.iter().find(|name| *name == "origin").or(remotes.first()).cloned();
        chosen.or(origin).ok_or(ChangeError::NoRemote)
    }
}

impl Hand<'_> {
    /// リモートの新しいものを取ってくる。手元のブランチは変えない。
    pub(crate) fn fetch(&self) -> Result<(), ChangeError> {
        self.sources()?.iter().try_for_each(|remote| self.git(&["fetch", "--quiet", remote]).map(drop))
    }

    /// `fetch` と同じことを、利用者の見ていない所でする。リポジトリに書かれたプログラムは、フックも含めて動かさない（設定に、害が無いと
    /// 分かっているもののほかがあれば、何もせずに断る）。変えるのは、リモートのブランチの写しだけ。
    pub fn fetch_behind(&self) -> Result<(), ChangeError> {
        let sources = self.sources()?;
        // 名前が - で始まると、git の指定として読まれる。手元のブランチに直に取り込む指定（`--mirror` など）だと、push していないコミットが消える
        let copies = |remote: &String| {
            let into =
                self.at.look.text(&["config", "--get-all", &format!("remote.{remote}.fetch")]).unwrap_or_default();
            into.lines().filter_map(|one| one.split_once(':')).all(|(_, to)| to.starts_with("refs/remotes/"))
        };
        let odd = sources.iter().find(|remote| remote.starts_with('-') || !copies(remote)).cloned();
        if let Some(name) = odd.or_else(|| self.at.look.own(".").into_iter().find(|name| !harmless(name))) {
            return Err(ChangeError::Failed(name));
        }
        // `ext::` で始まる URL は、コマンドを動かす
        let env = self.env.iter().map(|(name, value)| (name.clone(), value.clone()));
        let env = env.chain([("GIT_ALLOW_PROTOCOL".into(), "https:http:ssh:git:file".into())]).collect();
        let fixed = ["-c", "core.hooksPath=/dev/null", "-c", "core.fsmonitor=false", "fetch", "--quiet"];
        // FETCH_HEAD は、エージェントの `git pull` や `git merge FETCH_HEAD` が使う
        let quiet = ["--no-recurse-submodules", "--no-auto-gc", "--no-write-fetch-head", "--no-prune-tags", "--"];
        let fixed = [&fixed[..], &quiet].concat();
        let fetch = |remote: &String| act(&self.at.top, &env, &[&fixed[..], &[remote]].concat(), b"", self.stop);
        sources.iter().try_for_each(|remote| fetch(remote).map(drop).map_err(failed))
    }

    /// 取ってくる先。今いるブランチのものと、起点のブランチのもの。
    fn sources(&self) -> Result<Vec<String>, ChangeError> {
        let own = self.at.branch().ok().and_then(|branch| self.at.tracked(&branch)).map(|(remote, _)| remote);
        let base = self.at.base_name(self.base).and_then(|base| self.at.remote_of(&base));
        let mut remotes: Vec<_> = own.into_iter().chain(base).collect();
        remotes.dedup();
        if remotes.is_empty() {
            remotes.push(self.at.first_remote()?);
        }
        Ok(remotes)
    }

    /// 取り込む。両方が進んでいたら、利用者の設定（`pull.rebase` など）に従い、無ければマージする。
    pub(crate) fn pull(&self) -> Result<(), ChangeError> {
        let branch = self.at.branch()?;
        let (remote, _) = self.at.tracked(&branch).ok_or(ChangeError::NoRemote)?;
        // 決めていないと、git は聞くだけで何もしない
        let set = |key: &str| self.at.look.text(&["config", key]).is_ok();
        let chosen = set("pull.rebase") || set("pull.ff") || set(&format!("branch.{branch}.rebase"));
        let how: &[&str] = if chosen { &[] } else { &["--no-rebase"] };
        let theirs = self.at.look.text(&["rev-parse", "--symbolic-full-name", "@{upstream}"]).ok();
        let Some(theirs) = theirs.filter(|name| name.starts_with("refs/remotes/")) else {
            return self.halted(self.git(&[&["pull"], how].concat()));
        };
        self.git(&["fetch", "--quiet", &remote])?;
        let told = |key: &str| self.at.look.text(&["config", key]).ok();
        let how_told = told(&format!("branch.{branch}.rebase")).or_else(|| told("pull.rebase")).unwrap_or_default();
        let merge = ["", "false", "no", "off", "0"].contains(&how_told.to_lowercase().as_str());
        self.keeps_ignored(&self.at.commit(&theirs)?, merge)?;
        // もう取ってきてあるので、手元のものから取り込む
        self.halted(self.git(&[&["pull"], how, &[".", &theirs]].concat()))
    }

    /// push する。初めてなら、リモートに同じ名前のブランチを作り、push する先として覚える。
    pub(crate) fn push(&self) -> Result<(), ChangeError> {
        let branch = self.at.branch()?;
        let (remote, theirs, first) = self.at.destination(&branch)?;
        self.send(if first { &["--set-upstream"] } else { &[] }, &remote, &branch, &theirs)
    }

    /// 書き換えた後の push。リモートの先端が `tip`（利用者が見たもの）で、それを自分が前に持っていたときだけ、置き換える。
    pub(crate) fn replace(&self, tip: &str) -> Result<(), ChangeError> {
        let branch = self.at.branch()?;
        let (remote, theirs) = self.at.tracked(&branch).ok_or(ChangeError::NoRemote)?;
        // git の --force-if-includes は、先端を指定すると何も見ないので、こちらで見る
        if !self.at.had(&branch, tip) {
            return Err(ChangeError::Behind);
        }
        self.send(&[&format!("--force-with-lease={theirs}:{tip}")], &remote, &branch, &theirs)
    }

    fn send(&self, how: &[&str], remote: &str, branch: &str, theirs: &str) -> Result<(), ChangeError> {
        let what = format!("refs/heads/{branch}:{theirs}");
        self.git(&[&["push"], how, &[remote, &what]].concat()).map(drop).map_err(|e| match e {
            ChangeError::Failed(said)
                if ["(non-fast-forward)", "(fetch first)", "(stale info)", "(remote ref updated since checkout)"]
                    .iter()
                    .any(|why| said.contains(why)) =>
            {
                ChangeError::Behind
            }
            e => e,
        })
    }
}
