//! Fetch, pull, push, and the list of remotes.

use super::*;
use super::finish::current_branch;
use super::protect::{ensure_pull_keeps_protected, is_protected};

pub fn fetch(repo: &Path) -> R<String> {
    run_op(repo, &["fetch", "--all", "--prune", "--progress"])
}

/// `git pull` merging or rebasing, whatever `pull.rebase` says.
fn pull_args(rebase: bool) -> &'static [&'static str] {
    if rebase { &["pull", "--rebase"] } else { &["pull", "--no-rebase", "--no-edit"] }
}

/// A pull with rebase replays HEAD's commits onto the upstream: refused when that rewrites commits of
/// a protected branch (checked against the upstream as last fetched, see ensure_pull_keeps_protected).
pub fn pull(repo: &Path, rebase: bool) -> R<String> {
    if rebase && let Ok(up) = run_s(repo, &["rev-parse", "--abbrev-ref", "@{upstream}"]) {
        ensure_pull_keeps_protected(repo, up.trim())?;
    }
    run_op(repo, pull_args(rebase))
}

/// `branch.<branch>.<key>` from the config (None when unset or empty).
pub(super) fn branch_config(repo: &Path, branch: &str, key: &str) -> Option<String> {
    run_s(repo, &["config", "--get", &format!("branch.{branch}.{key}")]).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// Split `<remote>/<branch>` at the longest configured remote that prefixes it (remote names may
/// contain '/'), or None when no remote does.
pub(super) fn split_remote<'a>(remotes: &[String], name: &'a str) -> Option<(&'a str, &'a str)> {
    let r = remotes
        .iter()
        .filter(|r| name.len() > r.len() + 1 && name.starts_with(r.as_str()) && name.as_bytes()[r.len()] == b'/')
        .max_by_key(|r| r.len())?;
    Some((&name[..r.len()], &name[r.len() + 1..]))
}

/// A remote-tracking branch's remote and branch name: `origin/feature/x` → (`origin`, `feature/x`).
pub(super) fn split_remote_ref(repo: &Path, name: &str) -> R<(String, String)> {
    let rs = remote_names(repo)?;
    let (r, b) = split_remote(&rs, name).ok_or_else(|| msg!("remote.noRemoteFor", name = name))?;
    Ok((r.to_string(), b.to_string()))
}

/// Commits only on the left and only on the right of `range` (`A...B`).
pub(super) fn left_right(repo: &Path, range: &str) -> R<(usize, usize)> {
    let counts = run_s(repo, &["rev-list", "--left-right", "--count", range])?;
    let mut n = counts.split_whitespace().map(|x| x.parse::<usize>().unwrap_or(0));
    Ok((n.next().unwrap_or(0), n.next().unwrap_or(0)))
}

/// Pull from the branch context menu.
/// - `remote` branch: pull it into the current branch (merge or rebase).
/// - `local`, non-current branch: fast-forward it from its upstream without checking it out.
/// - current branch: plain `pull`.
pub fn pull_branch(repo: &Path, name: &str, kind: BranchScope, rebase: bool) -> R<String> {
    not_option("branch", name)?;
    match kind {
        BranchScope::Remote => {
            let (remote, branch) = split_remote_ref(repo, name)?;
            // `origin/--upload-pack=<cmd>` passes the check above, its branch half would run <cmd>
            not_option("branch", &branch)?;
            if rebase {
                ensure_pull_keeps_protected(repo, name)?;
            }
            let mut a = pull_args(rebase).to_vec();
            a.extend([remote.as_str(), &branch]);
            run_op(repo, &a)
        }
        BranchScope::Local => {
            if current_branch(repo).as_deref() == Some(name) {
                return pull(repo, rebase);
            }
            let (Some(remote), Some(merge)) = (branch_config(repo, name, "remote"), branch_config(repo, name, "merge")) else {
                return Err(msg!("remote.noUpstream", branch = name));
            };
            // No leading '+': git refuses anything but a fast-forward.
            run_op(repo, &["fetch", not_option("remote", &remote)?, &format!("{merge}:refs/heads/{name}")])
        }
    }
}

/// Push `branch` (None = current). Sets upstream when missing.
pub fn push(repo: &Path, branch: Option<&str>, force: bool, tags: bool) -> R<String> {
    let br = match branch.map(String::from).or_else(|| current_branch(repo)) {
        Some(b) if !b.is_empty() => b,
        _ => return Err(msg!("remote.detached")),
    };
    let (up_remote, up_merge) = (branch_config(repo, &br, "remote"), branch_config(repo, &br, "merge"));
    let mut a: Vec<String> = vec!["push".into(), "--porcelain".into()];
    if force {
        a.push("--force-with-lease".into());
    }
    if tags {
        a.push("--follow-tags".into());
    }
    // the remote and the branch there that is updated
    let (remote, dest) = match (up_remote, up_merge) {
        // Remote names may contain '/', so read the config instead of splitting `@{upstream}`.
        (Some(remote), Some(merge)) if remote != "." => {
            not_option("remote", &remote)?;
            (remote, merge)
        }
        (local_upstream, _) => {
            let rs = remote_names(repo)?;
            let remote = default_remote(&rs).ok_or_else(|| msg!("remote.noneConfigured"))?;
            // Publishing: set upstream, unless the branch deliberately tracks a local branch.
            if local_upstream.is_none() {
                a.push("-u".into());
            }
            (remote, format!("refs/heads/{br}"))
        }
    };
    if force
        && let Some(b) = dest.strip_prefix("refs/heads/")
        && is_protected(repo, &format!("refs/remotes/{remote}/{b}"))?
    {
        return Err(msg!("protect.forcePush", branch = format!("{remote}/{b}")));
    }
    a.push(remote);
    a.push(format!("refs/heads/{br}:{dest}"));
    let args: Vec<&str> = a.iter().map(|s| s.as_str()).collect();
    run_op(repo, &args)
}

#[derive(Serialize, Debug, Clone, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Remote {
    pub name: String,
    /// `remote.<name>.url` (fetch, and push when there is no push URL)
    pub urls: Vec<String>,
    /// `remote.<name>.pushurl`; empty = pushes go to the fetch URL
    pub push_urls: Vec<String>,
}

/// Configured remotes with their URLs as written in the config (before `insteadOf` rewriting).
pub fn remote_list(repo: &Path) -> R<Vec<Remote>> {
    let mut out: Vec<Remote> = remote_names(repo)?.into_iter().map(|name| Remote { name, ..Default::default() }).collect();
    // exit code 1 = no URL configured at all
    let o = run_full(repo, &["config", "-z", "--get-regexp", r"^remote\..*\.(url|pushurl)$"], None)?;
    for rec in o.stdout.split(|&b| b == 0).filter(|r| !r.is_empty()) {
        let rec = lossy(rec);
        let (key, val) = rec.split_once('\n').unwrap_or((&rec, ""));
        let Some(k) = key.strip_prefix("remote.") else { continue };
        let (name, push) = match (k.strip_suffix(".pushurl"), k.strip_suffix(".url")) {
            (Some(n), _) => (n, true),
            (_, Some(n)) => (n, false),
            _ => continue,
        };
        if let Some(r) = out.iter_mut().find(|r| r.name == name) {
            if push { &mut r.push_urls } else { &mut r.urls }.push(val.to_string());
        }
    }
    Ok(out)
}

pub fn remote_add(repo: &Path, name: &str, url: &str) -> R<String> {
    let (name, url) = (name.trim(), url.trim());
    if name.is_empty() || url.is_empty() {
        return Err(msg!("remote.enterNameAndUrl"));
    }
    run_op(repo, &["remote", "add", "--", not_option("remote name", name)?, not_option("URL", url)?])
}

/// Renames the remote, its remote-tracking branches and the upstream config of branches that track it.
pub fn remote_rename(repo: &Path, old: &str, new: &str) -> R<String> {
    let new = new.trim();
    if new.is_empty() {
        return Err(msg!("remote.enterNewName"));
    }
    run_op(repo, &["remote", "rename", "--", not_option("remote", old)?, not_option("remote name", new)?])
}

/// Removes the remote and its remote-tracking branches (nothing on the server).
pub fn remote_remove(repo: &Path, name: &str) -> R<String> {
    run_op(repo, &["remote", "remove", "--", not_option("remote", name)?])
}

/// Set the fetch URL, or with `push` the push URL; an empty push URL clears it (push to the fetch URL).
pub fn remote_set_url(repo: &Path, name: &str, url: &str, push: bool) -> R<String> {
    not_option("remote", name)?;
    let url = not_option("URL", url.trim())?;
    if !remote_names(repo)?.iter().any(|r| r == name) {
        return Err(msg!("remote.noSuchRemote", name = name));
    }
    if !push {
        if url.is_empty() {
            return Err(msg!("remote.emptyUrl"));
        }
        return run_op(repo, &["remote", "set-url", "--", name, url]);
    }
    // replace every push URL (`set-url --push` refuses to overwrite several)
    let key = format!("remote.{name}.pushurl");
    if run(repo, &["config", "--get-all", &key]).is_ok() {
        run_op(repo, &["config", "--unset-all", &key])?;
    }
    if url.is_empty() {
        return Ok(String::new());
    }
    run_op(repo, &["remote", "set-url", "--push", "--", name, url])
}

/// `origin`, else the first of the remotes `names`.
fn default_remote(names: &[String]) -> Option<String> {
    names.iter().find(|n| *n == "origin").or(names.first()).cloned()
}

/// The web page of commit `hash` on the hosting service of the current branch's
/// remote (else `origin`, else the first remote): GitHub, GitLab, Bitbucket, Gitea…
pub fn commit_web_url(repo: &Path, hash: &str) -> R<String> {
    not_option("commit", hash)?;
    let names = remote_names(repo)?;
    let remote = current_branch(repo)
        .and_then(|b| branch_config(repo, &b, "remote"))
        .filter(|r| names.contains(r))
        .or_else(|| default_remote(&names))
        .ok_or_else(|| msg!("remote.noRemote"))?;
    // get-url applies `insteadOf` rewriting
    let url = run_s(repo, &["remote", "get-url", "--", &remote])?.trim().to_string();
    let (host, base) = web_base(&url).ok_or_else(|| msg!("remote.unknownWebPage", remote = remote, url = url))?;
    let path = if host.contains("gitlab") {
        "-/commit"
    } else if host.contains("bitbucket") {
        "commits"
    } else {
        "commit"
    };
    Ok(format!("{base}/{path}/{hash}"))
}

/// The web host and `https://host/owner/repo` for a clone URL: `https://`, `ssh://`, `git://`
/// or scp-like `git@host:owner/repo.git`. None for local paths and anything that doesn't look like a host.
fn web_base(url: &str) -> Option<(String, String)> {
    let (scheme, host, path) = match url.split_once("://") {
        Some((scheme, rest)) => {
            let (auth, path) = rest.split_once('/')?;
            let host = auth.rsplit_once('@').map_or(auth, |(_, h)| h);
            let scheme = scheme.to_ascii_lowercase();
            // a port only means something for the web on http(s); ssh ports are not web ports
            let host = if scheme == "http" || scheme == "https" { host } else { host.split(':').next()? };
            (if scheme == "http" { "http" } else { "https" }, host, path)
        }
        None => {
            // scp-like: [user@]host:path, where the host part has no '/' (else it is a local path)
            let (auth, path) = url.split_once(':')?;
            if auth.contains('/') || auth.contains('\\') || auth.len() < 2 {
                return None;
            }
            ("https", auth.rsplit_once('@').map_or(auth, |(_, h)| h), path)
        }
    };
    let host = host.to_ascii_lowercase();
    let path = path.trim_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    let ok_host = !host.is_empty() && host.chars().all(|c| c.is_ascii_alphanumeric() || ".-:[]".contains(c));
    let ok_path = !path.is_empty() && !path.chars().any(|c| c.is_whitespace() || c.is_control() || "?#\\".contains(c));
    if !ok_host || !ok_path {
        return None;
    }
    let (host, path) = match host.as_str() {
        // git@ssh.dev.azure.com:v3/org/project/repo
        "ssh.dev.azure.com" | "vs-ssh.visualstudio.com" => {
            let p: Vec<&str> = path.strip_prefix("v3/")?.split('/').collect();
            let [org, project, repo] = p.as_slice() else { return None };
            ("dev.azure.com".to_string(), format!("{org}/{project}/_git/{repo}"))
        }
        "ssh.github.com" => ("github.com".to_string(), path.to_string()),
        // an ~/.ssh/config alias for a second account, e.g. git@github.com-work:owner/repo
        h => match ["github.com-", "gitlab.com-", "bitbucket.org-"].iter().find(|p| h.starts_with(*p)) {
            Some(p) => (p.trim_end_matches('-').to_string(), path.to_string()),
            None => (host.clone(), path.to_string()),
        },
    };
    let base = format!("{scheme}://{host}/{path}");
    Some((host, base))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::test_util::*;
    use std::fs;

    #[test]
    fn pull_refuses_a_remote_branch_that_looks_like_an_option() {
        let up = tmp_repo("pull-option-up");
        sh(&up, &["commit", "-q", "--allow-empty", "-m", "init"]);
        // no spaces in ref names, nor a Windows path's `C:\`: the command runs in the pulling checkout
        let evil = "--upload-pack=touch${IFS}PWNED;false";
        sh(&up, &["update-ref", &format!("refs/heads/{evil}"), "HEAD"]);
        let d = tmp_repo("pull-option");
        sh(&d, &["remote", "add", "origin", &up.display().to_string()]);
        sh(&d, &["fetch", "-q", "origin"]);
        let name = format!("origin/{evil}");
        assert!(pull_branch(&d, &name, BranchScope::Remote, false).is_err());
        assert!(checkout(&d, &name, CheckoutKind::Remote).is_err());
        assert!(!d.join("PWNED").exists(), "git pull ran the command in the branch name");
        let _ = fs::remove_dir_all(&d);
        let _ = fs::remove_dir_all(&up);
    }

    #[test]
    fn manage_remotes() {
        let up = tmp_repo("remotes-up");
        fs::write(up.join("a.txt"), "a\n").unwrap();
        stage(&up, &["a.txt".into()]).unwrap();
        commit(&up, "first", false, false).unwrap();
        let r = tmp_repo("remotes");
        assert!(remote_list(&r).unwrap().is_empty());
        let url = up.to_string_lossy().into_owned();
        remote_add(&r, "origin", &url).unwrap();
        remote_add(&r, "other", "https://example.com/x.git").unwrap();
        assert!(remote_add(&r, "origin", &url).is_err());
        assert!(remote_add(&r, "-x", &url).is_err());
        assert!(remote_add(&r, "x", "--upload-pack=y").is_err());
        assert!(remote_add(&r, "", &url).is_err());
        let l = remote_list(&r).unwrap();
        assert_eq!(l.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["origin", "other"]);
        assert_eq!(l[0].urls, std::slice::from_ref(&url));
        assert!(l[0].push_urls.is_empty());

        // push URL: set, replace (also when there are several), clear
        remote_set_url(&r, "other", "https://example.com/push.git", true).unwrap();
        sh(&r, &["remote", "set-url", "--add", "--push", "other", "https://example.com/push2.git"]);
        remote_set_url(&r, "other", "https://example.com/push3.git", true).unwrap();
        let other = |r: &Path| remote_list(r).unwrap().into_iter().find(|x| x.name == "other").unwrap();
        assert_eq!(other(&r).push_urls, ["https://example.com/push3.git"]);
        remote_set_url(&r, "other", "", true).unwrap();
        assert!(other(&r).push_urls.is_empty());
        remote_set_url(&r, "other", "https://example.com/y.git", false).unwrap();
        assert_eq!(other(&r).urls, ["https://example.com/y.git"]);
        assert!(remote_set_url(&r, "other", "", false).is_err());
        assert!(remote_set_url(&r, "nope", "https://example.com/z.git", false).is_err());
        assert!(remote_set_url(&r, "-x", "https://example.com/z.git", false).is_err());

        // rename moves the remote-tracking branches; remove deletes them
        sh(&r, &["fetch", "-q", "origin"]);
        let remote_branches = |r: &Path| {
            branches(r).unwrap().into_iter().filter(|b| b.kind == "remote").map(|b| b.name).collect::<Vec<_>>()
        };
        assert_eq!(remote_branches(&r), ["origin/main"]);
        remote_rename(&r, "origin", "upstream").unwrap();
        assert_eq!(remote_branches(&r), ["upstream/main"]);
        assert!(remote_rename(&r, "upstream", "-x").is_err());
        assert!(remote_rename(&r, "upstream", " ").is_err());
        remote_remove(&r, "upstream").unwrap();
        assert!(remote_branches(&r).is_empty());
        assert!(remote_remove(&r, "upstream").is_err());
        assert!(remote_remove(&r, "--all").is_err());
        assert_eq!(remote_list(&r).unwrap().len(), 1);
        fs::remove_dir_all(&up).ok();
        fs::remove_dir_all(&r).ok();
    }

    #[test]
    fn small_helpers() {
        let rs = ["origin".to_string(), "my".to_string(), "my/fork".to_string()];
        assert_eq!(split_remote(&rs, "origin/feature/x"), Some(("origin", "feature/x")));
        assert_eq!(split_remote(&rs, "my/fork/main"), Some(("my/fork", "main")));
        assert_eq!(split_remote(&rs, "my/main"), Some(("my", "main")));
        assert_eq!(split_remote(&rs, "origin/"), None);
        assert_eq!(split_remote(&rs, "originx/main"), None);
        assert_eq!(split_remote(&rs, "main"), None);
        assert_eq!((short("0123456789abcdef"), short("abc"), short("")), ("01234567", "abc", ""));
    }

    #[test]
    fn web_urls() {
        let base = |u: &str| web_base(u).map(|(_, b)| b);
        assert_eq!(base("git@github.com:owner/repo.git").as_deref(), Some("https://github.com/owner/repo"));
        assert_eq!(base("https://github.com/owner/repo").as_deref(), Some("https://github.com/owner/repo"));
        assert_eq!(base("https://user:tok@github.com/owner/repo.git/").as_deref(), Some("https://github.com/owner/repo"));
        assert_eq!(base("ssh://git@gitlab.example.com:2222/group/sub/repo.git").as_deref(), Some("https://gitlab.example.com/group/sub/repo"));
        assert_eq!(base("http://git.local:3000/me/repo.git").as_deref(), Some("http://git.local:3000/me/repo"));
        assert_eq!(base("ssh://git@ssh.github.com:443/owner/repo.git").as_deref(), Some("https://github.com/owner/repo"));
        assert_eq!(base("git@github.com-work:owner/repo.git").as_deref(), Some("https://github.com/owner/repo"));
        assert_eq!(base("git@ssh.dev.azure.com:v3/org/proj/repo").as_deref(), Some("https://dev.azure.com/org/proj/_git/repo"));
        assert_eq!(base("/home/me/repo.git"), None);
        assert_eq!(base("../repo"), None);
        assert_eq!(base("C:\\src\\repo"), None);
        assert_eq!(base("file:///home/me/repo"), None);
    }

    #[test]
    fn commit_web_url_picks_the_remote() {
        let r = tmp_repo("web-url");
        let h = commit_with(&r, &[("a.txt", "a\n")], "c1");
        assert!(commit_web_url(&r, &h).unwrap_err() == msg!("remote.noRemote"));
        sh(&r, &["remote", "add", "fork", "git@bitbucket.org:me/repo.git"]);
        assert_eq!(commit_web_url(&r, &h).unwrap(), format!("https://bitbucket.org/me/repo/commits/{h}"));
        sh(&r, &["remote", "add", "origin", "git@gitlab.com:team/repo.git"]);
        assert_eq!(commit_web_url(&r, &h).unwrap(), format!("https://gitlab.com/team/repo/-/commit/{h}"));
        // the current branch's upstream remote wins
        sh(&r, &["config", "branch.main.remote", "up"]);
        sh(&r, &["remote", "add", "up", "https://github.com/up/repo.git"]);
        assert_eq!(commit_web_url(&r, &h).unwrap(), format!("https://github.com/up/repo/commit/{h}"));
        fs::remove_dir_all(&r).ok();
    }
}
