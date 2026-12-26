//! どのブランチを、何という名前のフォルダで使うか。

use std::path::Path;

use task::{Base, Branch, Known, Names, WorktreeError};

use crate::git::{exists, git, git_offline, split, tracked, trees};

/// worktree 1 つのための、ブランチとフォルダ。
pub struct Target {
    pub branch: String,
    /// フォルダの名前
    pub folder: String,
    /// ブランチを作る、git の引数。手元にもうあれば None
    pub make: Option<Vec<String>>,
}

impl Target {
    /// `named` は、決めてあるフォルダの名前。空なら、ブランチの名前から付ける。`used` は、もう使っているフォルダの名前か。
    /// 名前が使えなければ断る。
    pub fn choose(
        project: &Path,
        base: &Base,
        branch: Branch,
        named: &str,
        used: &dyn Fn(&str) -> bool,
    ) -> Result<Self, WorktreeError> {
        if !named.is_empty() {
            check_folder(named, used)?;
            let any = Self::choose(project, base, branch, "", &|_| false)?;
            return Ok(Self { folder: named.into(), ..any });
        }
        let new = |branch: String, folder| {
            let make = ["branch", "--no-track", "--", &branch, &base.commit].map(str::to_owned).to_vec();
            Self { branch, folder, make: Some(make) }
        };
        match branch {
            Branch::Exact(name) => {
                check_new(project, name)?;
                Ok(new(name.into(), free(&folder(name), used)))
            }
            Branch::Near(text) => {
                let name = near(project, text, |name| used(&folder(name)));
                let folder = folder(&name);
                Ok(new(name, folder))
            }
            Branch::Existing(name) => {
                let (branch, make) = existing(project, name)?;
                Ok(Self { folder: free(&folder(&branch), used), branch, make })
            }
        }
    }
}

/// 今あるブランチの、手元での名前と、無ければ作る git の引数。別の作業フォルダで使っていれば断る。
pub fn existing(project: &Path, name: &str) -> Result<(String, Option<Vec<String>>), WorktreeError> {
    let local = format!("refs/heads/{name}");
    if exists(project, &local) {
        let all = trees(project).map_err(WorktreeError::Failed)?;
        let using = all.into_iter().find(|tree| tree.branch.as_ref() == Some(&local));
        return using.map_or(Ok((name.into(), None)), |tree| Err(WorktreeError::BranchInUse(tree.path)));
    }
    let (remote, branch) = split(project, name).ok_or_else(|| WorktreeError::UnknownBase(name.into()))?;
    if here(project, &branch) {
        return Err(WorktreeError::BranchTaken(branch));
    }
    let make = ["branch", "--track", "--", &branch, &tracked(&remote, &branch)].map(str::to_owned).to_vec();
    Ok((branch, Some(make)))
}

fn is_valid(project: &Path, branch: &str) -> bool {
    !branch.starts_with('-') && git(project, &["check-ref-format", &format!("refs/heads/{branch}")]).is_ok()
}

/// 新しいブランチに使える名前か。
pub fn check_new(project: &Path, branch: &str) -> Result<(), WorktreeError> {
    if !is_valid(project, branch) {
        return Err(WorktreeError::BranchName(branch.into()));
    }
    if taken(project, branch) { Err(WorktreeError::BranchTaken(branch.into())) } else { Ok(()) }
}

/// `text` を元にした、新しく作れるブランチの名前。
fn near(project: &Path, text: &str, used: impl Fn(&str) -> bool) -> String {
    open(project, slug(text), used)
}

/// `near` か、それが使われていれば、近い名前。
fn open(project: &Path, near: String, used: impl Fn(&str) -> bool) -> String {
    let near = if blocked(project, &near) { folder(&near) } else { near };
    free(&near, |name| taken(project, name) || used(name))
}

/// 名前の案を、そのまま作れる形にする。使える名前は、書き方を変えない（命名規則で、大文字などを決めてあることがある）。
pub fn usable(project: &Path, names: &Names, used: impl Fn(&str) -> bool) -> Names {
    let Names { worktree, branch } = names;
    let fits = check_folder(worktree, |_| false).is_ok() && !worktree.contains(char::is_whitespace);
    let worktree = if fits && !worktree.is_empty() { worktree.clone() } else { folder(&slug(worktree)) };
    let branch = if is_valid(project, branch) { branch.clone() } else { slug(branch) };
    Names { worktree: free(&worktree, used), branch: open(project, branch, |_| false) }
}

/// 新しいフォルダに使える名前か。「.」で始まるものは隠れてしまい、「:」は Finder で「/」に見える。
pub fn check_folder(name: &str, used: impl Fn(&str) -> bool) -> Result<(), WorktreeError> {
    let odd = |c: char| c.is_control() || matches!(c, '/' | ':');
    if name.starts_with(['.', '-']) || name.contains(odd) || name.len() > 200 {
        return Err(WorktreeError::FolderName(name.into()));
    }
    if used(name) { Err(WorktreeError::FolderTaken(name.into())) } else { Ok(()) }
}

/// ブランチの名前に使える部分だけを残す。日本語だけの題名などで空になったら task。
pub fn slug(text: &str) -> String {
    let words = |part: &str| {
        let words = part.split(|c: char| !c.is_ascii_alphanumeric()).filter(|word| !word.is_empty());
        words.collect::<Vec<_>>().join("-").to_lowercase()
    };
    let parts: Vec<_> = text.split('/').map(words).filter(|part| !part.is_empty()).collect();
    let short: String = parts.join("/").chars().take(40).collect();
    let short = short.trim_end_matches(['-', '/']);
    if short.is_empty() { "task".into() } else { short.into() }
}

/// ブランチのためのフォルダの名前。
pub fn folder(branch: &str) -> String {
    branch.replace('/', "-")
}

/// `name`、`name-2`、`name-3`… のうち、最初の空いているもの。
fn free(name: &str, taken: impl Fn(&str) -> bool) -> String {
    let names = std::iter::once(name.to_owned()).chain((2..).map(|n| format!("{name}-{n}")));
    names.into_iter().find(|name| !taken(name)).unwrap_or_default()
}

/// `fix/login` に対する `fix` が、もうブランチとしてあるか。あると、その下には作れない。
/// `Fix/…` があるときも避ける。ディスクでは同じフォルダに入り、git が片付けるときに、片方が消える。
fn blocked(project: &Path, branch: &str) -> bool {
    let above = Path::new(branch).ancestors().skip(1).filter(|above| !above.as_os_str().is_empty());
    let all = git(project, &["for-each-ref", "--format=%(refname)", "refs/heads"]).unwrap_or_default();
    above.into_iter().any(|above| {
        let above = format!("refs/heads/{}", above.display());
        let under = format!("{above}/");
        let differs = |start: &str| start != under && start.eq_ignore_ascii_case(&under);
        exists(project, &above) || all.lines().any(|name| name.get(..under.len()).is_some_and(differs))
    })
}

/// どれかに当たるブランチがあるか。
/// macOS のディスクは大文字と小文字を区別しないので、`PROJ-1` と `proj-1` も同じとみなす。
fn any(project: &Path, names: &[&str]) -> bool {
    let found = git(project, &[&["for-each-ref", "--ignore-case", "--count=1"], names].concat());
    found.is_ok_and(|found| !found.is_empty())
}

/// 手元に、もうある名前か。
fn here(project: &Path, branch: &str) -> bool {
    let [this, under] = [format!("refs/heads/{branch}"), format!("refs/heads/{branch}/**")];
    any(project, &[&this, &under]) || blocked(project, branch)
}

/// 新しいブランチに使えない、もうある名前か。origin にだけあるものも数える（同じ名前で作ると、push できない）。
fn taken(project: &Path, branch: &str) -> bool {
    here(project, branch) || any(project, &[&tracked("origin", branch)])
}

/// 手元とリモートのブランチ。最後のコミットが新しい順。
pub fn all(project: &Path) -> Result<Vec<Known>, String> {
    let format = "--format=%(refname)%00%(symref)%00%(worktreepath)";
    let list = git_offline(project, &["for-each-ref", "--sort=-committerdate", format, "refs/heads", "refs/remotes"])?;
    let one = |line: &str| {
        let mut parts = line.split('\0');
        let (name, link, folder) = (parts.next()?, parts.next()?, parts.next()?);
        // origin/HEAD などは、ほかのブランチの別名
        if !link.is_empty() {
            return None;
        }
        let local = name.strip_prefix("refs/heads/");
        let folder = Some(folder.to_owned()).filter(|folder| !folder.is_empty());
        Some(Known { name: local.or(name.strip_prefix("refs/remotes/"))?.into(), remote: local.is_none(), folder })
    };
    Ok(list.lines().filter_map(one).collect())
}

/// ブランチかコミットの指す、コミットの番号。無ければ None。
pub fn commit(project: &Path, name: &str) -> Option<String> {
    // 「-」で始まると、git への指定として読まれる
    let named = Some(name).filter(|name| !name.starts_with('-'))?;
    git(project, &["rev-parse", "--verify", "--quiet", &format!("{named}^{{commit}}")]).ok()
}
