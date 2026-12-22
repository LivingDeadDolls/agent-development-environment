//! フォルダの git を読む。

use std::{path::Path, process::Command};

use task::ProjectImages;

/// remote が GitHub なら、持ち主のアバター。
pub struct GithubAvatars;

impl ProjectImages for GithubAvatars {
    fn find(&self, folder: &Path) -> Option<String> {
        let slug = |remote| parse(&remote_url(folder, remote)?);
        let owner = match (slug("origin"), slug("upstream")) {
            // 名前を変えたフォークは、もう自分のもの
            (Some(origin), Some(upstream)) if !origin.repo.eq_ignore_ascii_case(&upstream.repo) => origin.owner,
            (origin, upstream) => upstream.or(origin)?.owner,
        };
        Some(format!("https://github.com/{owner}.png?size=64"))
    }
}

fn remote_url(folder: &Path, remote: &str) -> Option<String> {
    let output = Command::new("git").arg("-C").arg(folder).args(["remote", "get-url", remote]).output().ok()?;
    output.status.success().then(|| String::from_utf8_lossy(&output.stdout).trim().to_string())
}

struct Slug {
    owner: String,
    repo: String,
}

/// `git@github.com:owner/repo.git`・`https://github.com/owner/repo`・`ssh://git@github.com/owner/repo.git` を読む。
fn parse(url: &str) -> Option<Slug> {
    let path = match url.strip_prefix("git@github.com:") {
        Some(path) => path,
        None => {
            let (host, path) = url.split_once("://")?.1.split_once('/')?;
            (host.rsplit('@').next() == Some("github.com")).then_some(path)?
        }
    };
    let (owner, repo) = path.trim_end_matches('/').trim_end_matches(".git").split_once('/')?;
    // URL に入れるので、GitHub の名前に使える文字だけ
    let valid = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
    (valid(owner) && valid(repo)).then(|| Slug { owner: owner.into(), repo: repo.into() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_github_urls_have_an_owner() {
        let owner = |url| parse(url).map(|s| s.owner);
        for url in [
            "git@github.com:acme/web-app.git",
            "https://github.com/acme/web-app",
            "https://token@github.com/acme/web-app/",
            "ssh://git@github.com/acme/web-app.git",
        ] {
            assert_eq!(owner(url).as_deref(), Some("acme"), "{url}");
        }
        for url in [
            "https://gitlab.com/acme/web-app.git",
            "https://github.com.example.com/acme/web-app",
            "https://github.com/acme",
            "https://github.com/acme/web-app/tree/main",
            "git@github.com:a?b/web-app",
            "/srv/web-app.git",
        ] {
            assert_eq!(owner(url), None, "{url}");
        }
    }

    #[test]
    fn a_fork_shows_the_original_owner_unless_renamed() {
        let folder = tempfile::tempdir().unwrap();
        let git = |args: &[&str]| {
            assert!(Command::new("git").arg("-C").arg(folder.path()).args(args).status().unwrap().success());
        };
        let image = || GithubAvatars.find(folder.path());
        assert_eq!(image(), None);
        git(&["init", "-q"]);
        assert_eq!(image(), None);
        git(&["remote", "add", "origin", "git@github.com:me/web-app.git"]);
        assert_eq!(image().as_deref(), Some("https://github.com/me.png?size=64"));
        git(&["remote", "add", "upstream", "https://github.com/acme/web-app.git"]);
        assert_eq!(image().as_deref(), Some("https://github.com/acme.png?size=64"));
        git(&["remote", "set-url", "upstream", "https://github.com/acme/other.git"]);
        assert_eq!(image().as_deref(), Some("https://github.com/me.png?size=64"));
    }
}
