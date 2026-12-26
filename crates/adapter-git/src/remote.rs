//! リモートとのやりとり。

use changes::{ChangeError, Upstream};

use crate::{Repository, act::Hand, mark};

/// 画面に見せる先と、通常・強制のどちらでも送る先。
struct Destination {
    remote: String,
    /// リモートでの名前（refs/heads/…）
    theirs: String,
    kind: Push,
}

enum Push {
    /// 初めて。送った後に追跡する
    First,
    /// 取り込む先と同じ
    Tracked,
    /// 取り込む先とは別のリモートにある、手元と同名のブランチ
    Separate,
}

impl Destination {
    fn name(&self) -> Option<String> {
        Some(format!("{}/{}", self.remote, self.theirs.strip_prefix("refs/heads/")?))
    }

    fn tip(&self, at: &Repository, branch: &str) -> Option<String> {
        let name = match self.kind {
            Push::First => return None,
            // 手元に持つ名前を remote.<名前>.fetch で変えていることもある
            Push::Tracked => format!("{branch}@{{upstream}}"),
            Push::Separate => format!("refs/remotes/{}", self.name()?),
        };
        at.commit(&name).ok()
    }

    fn urls(&self) -> [&str; 6] {
        ["remote", "get-url", "--push", "--all", "--", &self.remote]
    }

    /// リモートの名前が同じでも URL が変わっていれば別の相手。認証情報を含みうるので、画面には印だけを渡す。
    fn lease(&self, branch: &str, head: &str, tip: &str, urls: &str) -> Option<String> {
        // 複数の URL に送ると、確認した先で断られても、別の先だけを書き換えることがある
        if urls.is_empty() || urls.contains('\n') {
            return None;
        }
        Some(mark([branch, head, &self.remote, &self.theirs, urls, tip].join("\0").as_bytes()))
    }
}

/// push 先の指定。未設定と、設定を読めなかったときを区別する。
fn push_remote(
    branch: &str,
    read: impl Fn(&[&str]) -> Result<String, ChangeError>,
) -> Result<Option<String>, ChangeError> {
    let key = format!("branch.{branch}.pushRemote");
    for key in [key.as_str(), "remote.pushDefault"] {
        let name = read(&["config", "--default", "", key])?;
        if !name.is_empty() {
            return Ok(Some(name));
        }
    }
    Ok(None)
}

impl Repository {
    pub(crate) fn remotes(&self) -> Vec<String> {
        self.look.text(&["remote"]).unwrap_or_default().lines().map(str::to_owned).collect()
    }

    /// `origin/main` の形の名前の、リモート。手元のブランチなら None。
    pub(crate) fn remote_of(&self, name: &str) -> Option<String> {
        if name.starts_with("refs/heads/") {
            return None;
        }
        let name = name.strip_prefix("refs/remotes/").unwrap_or(name);
        let theirs = |remote: &String| name.strip_prefix(remote.as_str()).is_some_and(|rest| rest.starts_with('/'));
        self.remotes().into_iter().find(theirs)
    }

    /// 今いるブランチ。どのブランチにもいなければ、断る。
    fn branch(&self) -> Result<String, ChangeError> {
        // 同名のタグがあっても、status と同じ名前を取る。
        let name = self.look.text(&["symbolic-ref", "--quiet", "HEAD"]).map_err(|_| ChangeError::Detached)?;
        name.strip_prefix("refs/heads/").map(str::to_owned).ok_or(ChangeError::Detached)
    }

    /// 指定が無ければ origin、無ければ先頭のリモート。
    fn first_remote(&self, preferred: Option<String>) -> Result<String, ChangeError> {
        let remotes = self.remotes();
        let chosen = preferred.filter(|name| remotes.contains(name));
        let origin = remotes.iter().find(|name| *name == "origin").or(remotes.first()).cloned();
        chosen.or(origin).ok_or(ChangeError::NoRemote)
    }

    fn destination(&self, branch: &str, own: Option<String>) -> Result<Destination, ChangeError> {
        let same = || format!("refs/heads/{branch}");
        Ok(match (self.tracked(branch), own) {
            (Some((remote, _)), Some(own)) if own != remote => {
                Destination { remote: own, theirs: same(), kind: Push::Separate }
            }
            (Some((remote, theirs)), _) => Destination { remote, theirs, kind: Push::Tracked },
            (None, own) => {
                let remote = own.map_or_else(|| self.first_remote(None), Ok)?;
                Destination { remote, theirs: same(), kind: Push::First }
            }
        })
    }

    /// 送る先のブランチ。進んだ数、遅れた数、確認で見せる一覧は、すべて同じ 2 つのコミットで比べる。
    pub(crate) fn upstream(&self, branch: &str, head: &str) -> Option<Upstream> {
        let own = push_remote(branch, |args| self.look.text(args).map_err(ChangeError::Failed)).ok()?;
        let to = self.destination(branch, own).ok()?;
        if matches!(to.kind, Push::First) {
            return None;
        }
        let name = to.name()?;
        let Some(tip) = to.tip(self, branch) else {
            // 取り込む先とは別の所にまだ無ければ、これから作る。
            // 追跡していたものが消えた、または URL で指定されていて分からなければ、勧めない。
            return matches!(to.kind, Push::Tracked).then_some(Upstream {
                name,
                tip: None,
                ahead: 0,
                behind: 0,
                rewritten: false,
                lease: None,
            });
        };
        let (ahead, behind) = self.apart(&tip, head)?;
        let rewritten = ahead > 0 && behind > 0 && self.had(branch, &tip);
        let lease = if rewritten {
            self.look.text(&to.urls()).ok().and_then(|urls| to.lease(branch, head, &tip, &urls))
        } else {
            None
        };
        Some(Upstream { name, tip: Some(tip), ahead, behind, rewritten, lease })
    }
}

impl Hand<'_> {
    /// 初回の発行先も、push を動かすシェルの設定で決める。画面で見えている先と違えば送らない。
    fn destination(&self, branch: &str) -> Result<Destination, ChangeError> {
        let own = push_remote(branch, |args| self.once(args, b""))?;
        let to = self.at.destination(branch, own.clone())?;
        if !matches!(to.kind, Push::First) || own.is_none() {
            let seen = push_remote(branch, |args| self.at.look.text(args).map_err(ChangeError::Failed))?;
            if own != seen && self.at.destination(branch, seen)?.remote != to.remote {
                return Err(ChangeError::Moved);
            }
        }
        Ok(to)
    }

    /// リモートの新しいものを取ってくる。手元のブランチは変えない。
    pub(crate) fn fetch(&self) -> Result<(), ChangeError> {
        let own = self.at.branch().ok().and_then(|branch| self.at.tracked(&branch)).map(|(remote, _)| remote);
        let base = self.at.base_name(self.base).and_then(|base| self.at.remote_of(&base));
        let mut remotes: Vec<_> = own.into_iter().chain(base).collect();
        remotes.dedup();
        if remotes.is_empty() {
            let preferred = self.at.look.text(&["config", "remote.pushDefault"]).ok();
            remotes.push(self.at.first_remote(preferred)?);
        }
        remotes.iter().try_for_each(|remote| self.git(&["fetch", "--quiet", remote]).map(drop))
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
        self.patiently(|| {
            let to = self.destination(&branch)?;
            let first: &[&str] = if matches!(to.kind, Push::First) { &["--set-upstream"] } else { &[] };
            self.send_once(first, &format!("refs/heads/{branch}"), &to)
        })
    }

    /// 書き換えた後の push。リモートの先端が `tip`（利用者が見たもの）で、それを自分が前に持っていたときだけ、置き換える。
    pub(crate) fn replace(&self, tip: &str, lease: &str) -> Result<(), ChangeError> {
        // ほかの git を待つ間にも、送る先や手元の先端は変わりうる。
        self.patiently(|| self.replace_once(tip, lease))
    }

    fn replace_once(&self, tip: &str, lease: &str) -> Result<(), ChangeError> {
        let branch = self.at.branch()?;
        let head = self.at.commit(&format!("refs/heads/{branch}"))?;
        let to = self.destination(&branch)?;
        if matches!(to.kind, Push::First) {
            return Err(ChangeError::Moved);
        }
        let seen = to.tip(self.at, &branch).ok_or(ChangeError::Behind)?;
        // git の --force-if-includes は、先端を指定すると何も見ないので、こちらで見る
        let ours = self.at.had(&branch, &seen);
        // push と同じシェルの環境変数で聞く。見るだけのときとは設定が違うことがある。
        let urls = self.once(&to.urls(), b"")?;
        if to.lease(&branch, &head, tip, &urls).as_deref() != Some(lease) {
            return Err(ChangeError::Moved);
        }
        if seen != tip || !ours {
            return Err(ChangeError::Behind);
        }
        // この後にブランチが進んでも、確認したコミットだけを送る。
        self.send_once(&[&format!("--force-with-lease={}:{seen}", to.theirs)], &head, &to)
    }

    fn send_once(&self, how: &[&str], from: &str, to: &Destination) -> Result<(), ChangeError> {
        let what = format!("{from}:{}", to.theirs);
        self.once(&[&["push"], how, &["--", &to.remote, &what]].concat(), b"").map(drop).map_err(|e| match e {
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
