//! Fetch, pull, push, and the list of remotes.

use super::base::base_ref;
use super::protect::{ensure_pull_keeps_protected, is_protected};
use super::repo::{branch_config, current_branch};
use super::*;

pub fn fetch(repo: &Path) -> R<String> {
    run_op_cancellable(repo, &["fetch", "--all", "--prune", "--progress"])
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
            // No leading '+': git refuses anything but a fast-forward (with fetch.showForcedUpdates=false
            // only when told to check)
            run_op(repo, &["fetch", "--show-forced-updates", not_option("remote", &remote)?, &format!("{merge}:refs/heads/{name}")])
        }
    }
}

/// Where a push of a local branch goes (push_target).
struct PushTarget {
    remote: String,
    /// the branch there that is updated (`refs/heads/…`)
    dest: String,
    /// make it the branch's upstream (`-u`)
    set_upstream: bool,
}

fn push_target(repo: &Path, br: &str) -> R<PushTarget> {
    match (branch_config(repo, br, "remote"), branch_config(repo, br, "merge")) {
        // Remote names may contain '/', so read the config instead of splitting `@{upstream}`.
        (Some(remote), Some(merge)) if remote != "." => {
            not_option("remote", &remote)?;
            Ok(PushTarget { remote, dest: merge, set_upstream: false })
        }
        (local_upstream, _) => {
            let rs = remote_names(repo)?;
            let remote = default_remote(&rs).ok_or_else(|| msg!("remote.noneConfigured"))?;
            // Publishing: set upstream, unless the branch deliberately tracks a local branch.
            Ok(PushTarget { remote, dest: format!("refs/heads/{br}"), set_upstream: local_upstream.is_none() })
        }
    }
}

/// `origin/main` for remote `origin` and `refs/heads/main` there.
fn push_dest_name(remote: &str, dest: &str) -> String {
    format!("{remote}/{}", dest.strip_prefix("refs/heads/").unwrap_or(dest))
}

/// Is branch `dest` (`refs/heads/…`) of `remote` protected (never force-pushed)?
fn push_dest_protected(repo: &Path, remote: &str, dest: &str) -> R<bool> {
    match dest.strip_prefix("refs/heads/") {
        Some(b) => is_protected(repo, &format!("refs/remotes/{remote}/{b}")),
        None => Ok(false),
    }
}

/// Push local branch `br`. Sets upstream when missing. `expected`: a force push that git
/// refuses unless the remote branch is still at this commit (push_diagnosis's `remote_tip`; empty:
/// still doesn't exist), so it only drops the commits the user was shown, not one pushed meanwhile.
/// There is no force push without it: a plain `--force-with-lease` expects the remote-tracking
/// branch, which any fetch moves (an auto fetch, another program's) without the user seeing it.
pub fn push(repo: &Path, br: &str, tags: bool, expected: Option<&str>) -> R<String> {
    let PushTarget { remote, dest, set_upstream } = push_target(repo, br)?;
    let mut a: Vec<String> = vec!["push".into(), "--porcelain".into()];
    if let Some(sha) = expected {
        // a hex object id, not a revision: `main@{1}` would be resolved locally, not pinned
        if !matches!(sha.len(), 0 | 40 | 64) || !sha.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(msg!("remote.badExpected", value = sha));
        }
        a.push(format!("--force-with-lease={dest}:{sha}"));
    }
    if tags {
        a.push("--follow-tags".into());
    }
    if set_upstream {
        a.push("-u".into());
    }
    let target = push_dest_name(&remote, &dest);
    if expected.is_some() && push_dest_protected(repo, &remote, &dest)? {
        return Err(msg!("protect.forcePush", branch = target));
    }
    a.push(remote);
    a.push(format!("refs/heads/{br}:{dest}"));
    let args: Vec<&str> = a.iter().map(|s| s.as_str()).collect();
    run_op_cancellable(repo, &args).map_err(|e| explain_rejection(e, &dest, &target))
}

/// Why the remote refused a push of one branch.
#[derive(Debug, PartialEq)]
enum Rejection {
    /// the remote branch has commits the pushed one lacks (`fetch first`, `non-fast-forward`)
    Diverged,
    /// a force push found the remote branch moved from the commit it expected
    StaleLease,
    /// the server refused it (a hook, a protection rule), with its reason
    Remote(String),
}

/// The rejection of remote ref `dest` in `git push --porcelain` output, from the ref's line
/// (`!<TAB>refs/heads/x:refs/heads/x<TAB>[rejected] (fetch first)`), not from git's prose. None
/// when it wasn't rejected or for another reason (auth and network errors have no such line).
fn rejection(out: &str, dest: &str) -> Option<Rejection> {
    out.lines().find_map(|l| {
        let mut f = l.split('\t');
        let (flag, refs, summary) = (f.next()?, f.next()?, f.next()?);
        if flag != "!" || refs.split_once(':')?.1 != dest {
            return None;
        }
        let (kind, reason) = summary.split_once(" (").map_or((summary, ""), |(k, r)| (k, r.strip_suffix(')').unwrap_or(r)));
        match (kind, reason) {
            ("[rejected]", "fetch first" | "non-fast-forward") => Some(Rejection::Diverged),
            ("[rejected]", "stale info") => Some(Rejection::StaleLease),
            ("[remote rejected]", r) => Some(Rejection::Remote(r.to_string())),
            _ => None,
        }
    })
}

/// A failed push's output with a plain explanation in front when it was rejected (the error code
/// comes from that message, see lib.rs error_code); `target`: `origin/main`.
fn explain_rejection(err: String, dest: &str, target: &str) -> String {
    let why = match rejection(&err, dest) {
        Some(Rejection::Diverged) => msg!("remote.pushDiverged", target = target),
        Some(Rejection::StaleLease) => msg!("remote.pushStaleLease", target = target),
        Some(Rejection::Remote(reason)) => msg!("remote.pushRemoteRejected", target = target, reason = reason),
        None => return err,
    };
    format!("{why}\n\n{err}")
}

/// A commit on the remote branch that the pushed branch doesn't have.
#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct RemoteCommit {
    pub hash: String,
    pub subject: String,
    pub author: String,
    /// for PushDiagnosis's `all_mine`
    #[serde(skip)]
    pub email: String,
}

/// What a rejected push ran into, or a force push would delete (push_diagnosis).
#[derive(Serialize, Debug, Clone, Default)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct PushDiagnosis {
    /// the branch pushed to, `origin/main`
    pub target: String,
    /// its tip as just fetched, empty when the remote doesn't have the branch: the lease of a force
    /// push from here (push's `expected`)
    pub remote_tip: String,
    /// commits only on the remote branch, newest first, at most DIAGNOSIS_SHOWN of `remote_only_count`
    pub remote_only: Vec<RemoteCommit>,
    pub remote_only_count: usize,
    /// every remote-only commit's author email is `user.email` (false when that is unset)
    pub all_mine: bool,
    /// a protected branch: never force-pushed
    pub protected: bool,
}

/// How many remote-only commits push_diagnosis lists.
const DIAGNOSIS_SHOWN: usize = 50;

/// Where `remote`'s branches are read from to compare with a push: the remote itself, or its push URL
/// when that is another one (a fork, `remote.<name>.pushurl`): the lease is checked there. Of
/// several push URLs, the first. A branch published with `git push -u <url>` has that URL as its
/// remote: it is used as it is.
fn push_source(repo: &Path, remote: &str) -> R<String> {
    if !remote_names(repo)?.iter().any(|r| r == remote) {
        return Ok(not_option("remote", remote)?.to_string());
    }
    let push = remote_url(repo, remote, true)?;
    let same = push == remote_url(repo, remote, false)?;
    Ok(if same { not_option("remote", remote)? } else { not_option("URL", &push)? }.to_string())
}

/// The URL `remote` is fetched from, or with `push` pushed to (the first one), as `insteadOf` rewrites it.
fn remote_url(repo: &Path, remote: &str, push: bool) -> R<String> {
    let kind: &[&str] = if push { &["--push"] } else { &[] };
    let out = run_s(repo, &[&["remote", "get-url"], kind, &["--", remote]].concat())?;
    Ok(out.lines().next().unwrap_or_default().trim().to_string())
}

/// Fetches only the branch a push of `br` goes to and compares it with the local one: for explaining a rejected push, and for a force push pinned to what was seen.
pub fn push_diagnosis(repo: &Path, br: &str) -> R<PushDiagnosis> {
    let PushTarget { remote, dest, .. } = push_target(repo, br)?;
    let (target, protected) = (push_dest_name(&remote, &dest), push_dest_protected(repo, &remote, &dest)?);
    // a configured remote's tracking branch is updated too; FETCH_HEAD has the tip in any case
    match run_op_cancellable(repo, &["fetch", "--no-tags", &push_source(repo, &remote)?, not_option("branch", &dest)?]) {
        Err(e) if e.contains("couldn't find remote ref") => {
            return Ok(PushDiagnosis { target, protected, ..Default::default() });
        }
        fetched => fetched?,
    };
    let tip = run_s(repo, &["rev-parse", "--verify", "FETCH_HEAD^{commit}"])?.trim().to_string();
    // all of them, for the count and `all_mine` (a rejected push is rarely far behind). The name as
    // `.mailmap` maps it, as the Log shows it; the email as recorded: `.mailmap` comes with the
    // repository, so other people's commits mapped to the user's email must not count as theirs
    let raw = run_s(repo, &["log", "--format=%H%x1f%s%x1f%aN%x1f%ae", &tip, &format!("^refs/heads/{br}"), "--"])?;
    let mut remote_only: Vec<RemoteCommit> = raw
        .lines()
        .filter_map(|l| {
            let [hash, subject, author, email] = fields(l)?;
            Some(RemoteCommit { hash: hash.into(), subject: subject.into(), author: author.into(), email: email.into() })
        })
        .collect();
    let me = run_s(repo, &["config", "user.email"]).map(|s| s.trim().to_string()).unwrap_or_default();
    let all_mine = !me.is_empty() && remote_only.iter().all(|c| c.email.eq_ignore_ascii_case(&me));
    let remote_only_count = remote_only.len();
    remote_only.truncate(DIAGNOSIS_SHOWN);
    Ok(PushDiagnosis { target, remote_tip: tip, remote_only, remote_only_count, all_mine, protected })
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

/// The hosting site of the current branch's remote (else `origin`, else the first remote): its
/// web host and `https://host/owner/repo`.
fn web_remote(repo: &Path) -> R<(String, String)> {
    let names = remote_names(repo)?;
    let remote = current_branch(repo)
        .and_then(|b| branch_config(repo, &b, "remote"))
        .filter(|r| names.contains(r))
        .or_else(|| default_remote(&names))
        .ok_or_else(|| msg!("remote.noRemote"))?;
    web_of(repo, &remote)
}

/// The web host and `https://host/owner/repo` of `remote`.
fn web_of(repo: &Path, remote: &str) -> R<(String, String)> {
    let url = remote_url(repo, remote, false)?;
    web_base(&url).ok_or_else(|| msg!("remote.unknownWebPage", remote = remote, url = url))
}

/// The kind of hosting site a web host is, which decides its page paths.
enum Forge {
    GitLab,
    Bitbucket,
    Azure,
    /// GitHub and the sites that copy its paths: Gitea, Forgejo, Codeberg
    GitHubLike,
    Unknown,
}

fn forge(host: &str) -> Forge {
    if host.contains("gitlab") {
        Forge::GitLab
    } else if host.contains("bitbucket") {
        Forge::Bitbucket
    } else if host == "dev.azure.com" || host.ends_with(".visualstudio.com") {
        Forge::Azure
    } else if ["github", "gitea", "forgejo", "codeberg"].iter().any(|h| host.contains(h)) {
        Forge::GitHubLike
    } else {
        Forge::Unknown
    }
}

/// The web page of commit `hash` on the hosting service of the current branch's
/// remote (else `origin`, else the first remote): GitHub, GitLab, Bitbucket, Gitea…
pub fn commit_web_url(repo: &Path, hash: &str) -> R<String> {
    not_option("commit", hash)?;
    let (host, base) = web_remote(repo)?;
    let path = match forge(&host) {
        Forge::GitLab => "-/commit",
        Forge::Bitbucket => "commits",
        _ => "commit",
    };
    Ok(format!("{base}/{path}/{hash}"))
}

/// Where `#123` and `!123` in a commit message link to, on the hosting site of the remote that
/// commit_web_url uses; `{n}` stands for the number. Both None when the site is unknown.
#[derive(Serialize, Debug, Clone, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct IssueLinks {
    /// `#123`: an issue (GitHub forwards to the pull request when 123 is one)
    pub issue: Option<String>,
    /// `!123`: a GitLab merge request
    pub merge_request: Option<String>,
}

pub fn issue_links(repo: &Path) -> R<IssueLinks> {
    let Ok((host, base)) = web_remote(repo) else { return Ok(IssueLinks::default()) };
    Ok(match forge(&host) {
        Forge::GitLab => {
            IssueLinks { issue: Some(format!("{base}/-/issues/{{n}}")), merge_request: Some(format!("{base}/-/merge_requests/{{n}}")) }
        }
        Forge::GitHubLike => IssueLinks { issue: Some(format!("{base}/issues/{{n}}")), merge_request: None },
        _ => IssueLinks::default(),
    })
}

/// Where Create Pull Request goes for a local branch.
#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct PullRequestLink {
    /// the hosting site's page for a new pull request, both branches filled in
    pub url: String,
    /// the remote the branch is pushed to, where the pull request is made
    pub remote: String,
    /// the branch on that remote the pull request merges into: the base branch's name
    pub target: String,
    /// commits of the branch not on the remote yet; None: the branch isn't on the remote at all
    #[cfg_attr(test, ts(type = "number | null"))]
    pub unpushed: Option<usize>,
}

/// `s` for a URL: percent-encoded except letters, digits, `-._~` and `/`.
fn url_part(s: &str) -> String {
    s.bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-._~/".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}

/// Create Pull Request for local branch `branch`: the page on its push remote's hosting site
/// (GitHub, GitLab, Bitbucket, Azure DevOps, Gitea / Forgejo / Codeberg) that opens one into the
/// base branch, and whether the branch is pushed.
pub fn pull_request_link(repo: &Path, branch: &str) -> R<PullRequestLink> {
    not_option("branch", branch)?;
    let PushTarget { remote, dest, .. } = push_target(repo, branch)?;
    let source = dest.strip_prefix("refs/heads/").unwrap_or(&dest).to_string();
    let base = base_ref(repo).ok_or_else(|| msg!("remote.noBaseBranch"))?;
    let target = match base.strip_prefix("refs/remotes/") {
        Some(b) => split_remote_ref(repo, b)?.1,
        None => base.strip_prefix("refs/heads/").unwrap_or(&base).to_string(),
    };
    if target == source {
        return Err(msg!("remote.prIsBase", branch = source));
    }
    let (host, web) = web_of(repo, &remote)?;
    let (src, tgt) = (url_part(&source), url_part(&target));
    let url = match forge(&host) {
        Forge::GitLab => {
            format!("{web}/-/merge_requests/new?merge_request%5Bsource_branch%5D={src}&merge_request%5Btarget_branch%5D={tgt}")
        }
        Forge::Bitbucket => format!("{web}/pull-requests/new?source={src}&dest={tgt}"),
        Forge::Azure => format!("{web}/pullrequestcreate?sourceRef={src}&targetRef={tgt}"),
        Forge::GitHubLike => format!("{web}/compare/{tgt}...{src}?expand=1"),
        Forge::Unknown => return Err(msg!("remote.noPullRequestPage", host = host)),
    };
    let tracking = format!("refs/remotes/{remote}/{source}");
    // fails when the branch isn't on the remote: no tracking ref
    let counted = run_full(repo, &["rev-list", "--count", &format!("{tracking}..refs/heads/{branch}"), "--"], None)?;
    let unpushed = counted.ok.then(|| String::from_utf8_lossy(&counted.stdout).trim().parse().unwrap_or(0));
    Ok(PullRequestLink { url, remote, target, unpushed })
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
        let up = TempDir::repo("pull-option-up");
        sh(&up, &["commit", "-q", "--allow-empty", "-m", "init"]);
        // no spaces in ref names, nor a Windows path's `C:\`: the command runs in the pulling checkout
        let evil = "--upload-pack=touch${IFS}PWNED;false";
        sh(&up, &["update-ref", &format!("refs/heads/{evil}"), "HEAD"]);
        let d = TempDir::repo("pull-option");
        sh(&d, &["remote", "add", "origin", &up.display().to_string()]);
        sh(&d, &["fetch", "-q", "origin"]);
        let name = format!("origin/{evil}");
        assert!(pull_branch(&d, &name, BranchScope::Remote, false).is_err());
        assert!(checkout(&d, &name, CheckoutKind::Remote).is_err());
        assert!(!d.join("PWNED").exists(), "git pull ran the command in the branch name");
    }

    /// Pull on a local branch that isn't checked out fast-forwards it to its upstream, without a
    /// checkout; git refuses when it has diverged, and the branch stays where it was.
    #[test]
    fn pull_branch_fast_forwards_another_local_branch() {
        let up = TempDir::repo("pull-local-up");
        commit_with(&up, &[("a.txt", "1\n")], "one");
        sh(&up, &["checkout", "-q", "-b", "feat"]);
        let d = TempDir::repo("pull-local");
        sh(&d, &["remote", "add", "origin", &up.text()]);
        sh(&d, &["fetch", "-q", "origin"]);
        sh(&d, &["checkout", "-q", "-b", "feat", "--track", "origin/feat"]);
        sh(&d, &["checkout", "-q", "-b", "work"]);

        let tip = commit_with(&up, &[("a.txt", "2\n")], "two");
        pull_branch(&d, "feat", BranchScope::Local, false).unwrap();
        assert_eq!(rev(&d, "feat"), tip);
        assert_eq!(current_branch(&d).as_deref(), Some("work"));
        assert_eq!(fs::read_to_string(d.join("a.txt")).unwrap(), "1\n", "nothing checked out");

        // a commit of its own on each side: not a fast-forward
        sh(&d, &["checkout", "-q", "feat"]);
        let mine = commit_with(&d, &[("b.txt", "mine\n")], "mine");
        sh(&d, &["checkout", "-q", "work"]);
        commit_with(&up, &[("a.txt", "3\n")], "three");
        sh(&d, &["config", "fetch.showForcedUpdates", "false"]);
        let e = pull_branch(&d, "feat", BranchScope::Local, false).unwrap_err();
        assert!(e.contains("non-fast-forward"), "{e}");
        assert_eq!(rev(&d, "feat"), mine);

        sh(&d, &["branch", "plain"]);
        assert_eq!(pull_branch(&d, "plain", BranchScope::Local, false).unwrap_err(), msg!("remote.noUpstream", branch = "plain"));
    }

    /// A fetch that hangs stops on cancel: at once, with SIGTERM to git and its helpers (so git
    /// removes its lock files), leaving no lock file and no process of its group behind.
    #[cfg(unix)]
    #[test]
    fn cancel_stops_a_hanging_fetch_and_its_helpers() {
        let d = TempDir::repo("cancel-fetch");
        let hang = hanging_remote(&d, false);
        let id = 4_000_001;
        let repo = d.to_path_buf();
        let t = std::thread::spawn(move || Cancellable::new(id).run(|| fetch(&repo)));
        let group = hanging_group(&hang);
        // SAFETY: reads this process's group id
        assert_ne!(group, unsafe { libc::getpgrp() }, "git runs in its own process group");
        let start = std::time::Instant::now();
        assert!(cancel_op(id));
        assert_eq!(t.join().unwrap(), Err(cancelled_error()));
        assert!(start.elapsed() < std::time::Duration::from_millis(1500), "{:?}", start.elapsed());
        assert!(hang.join("term").exists(), "the helper got no SIGTERM");
        assert!(!group_alive(group), "a process of the fetch survived");
        assert_eq!(lock_files(&d.join(".git")), Vec::<PathBuf>::new());
        assert!(!cancel_op(id), "an ended operation is forgotten");
    }

    #[test]
    fn rejected_push_is_diagnosed_and_force_push_is_pinned_to_what_was_seen() {
        use crate::i18n::has_msg;
        let up = TempDir::bare("push-diag-up");
        let url = up.display().to_string();

        let me = TempDir::repo("push-diag");
        commit_with(&me, &[("a.txt", "a\n")], "base");
        sh(&me, &["remote", "add", "origin", &url]);
        sh(&me, &["checkout", "-q", "-b", "feat"]);
        push(&me, "feat", false, None).unwrap();
        // the same user on another machine pushes to feat
        let other = TempDir::repo("push-diag-other");
        sh(&other, &["remote", "add", "origin", &url]);
        sh(&other, &["fetch", "-q", "origin"]);
        sh(&other, &["checkout", "-q", "-b", "feat", "origin/feat"]);
        commit_with(&other, &[("b.txt", "b\n")], "from my laptop");
        sh(&other, &["push", "-q", "origin", "feat"]);
        commit_with(&me, &[("c.txt", "c\n")], "mine");

        // the remote has a commit this clone hasn't even fetched (`fetch first`)
        assert!(has_msg(&push(&me, "feat", false, None).unwrap_err(), "remote.pushDiverged"));
        let d = push_diagnosis(&me, "feat").unwrap();
        assert_eq!((d.target.as_str(), d.remote_tip.clone()), ("origin/feat", rev(&up, "feat")));
        assert_eq!((d.remote_only_count, d.all_mine, d.protected), (1, true, false));
        assert_eq!(d.remote_only[0].subject, "from my laptop");
        // fetched now: `non-fast-forward`
        assert!(has_msg(&push(&me, "feat", false, None).unwrap_err(), "remote.pushDiverged"));

        // someone else pushes after the diagnosis: the force push pinned to it deletes nothing
        sh(&other, &["config", "user.email", "o@example.com"]);
        sh(&other, &["config", "user.name", "Olga"]);
        commit_with(&other, &[("d.txt", "d\n")], "theirs");
        sh(&other, &["push", "-q", "origin", "feat"]);
        // (also after a fetch, which would satisfy a plain --force-with-lease)
        sh(&me, &["fetch", "-q", "origin"]);
        let e = push(&me, "feat", false, Some(&d.remote_tip)).unwrap_err();
        assert!(has_msg(&e, "remote.pushStaleLease"), "{e}");
        assert_eq!(rev(&up, "feat"), rev(&other, "HEAD"));

        let d = push_diagnosis(&me, "feat").unwrap();
        assert_eq!((d.remote_only_count, d.all_mine), (2, false));
        let c = &d.remote_only[0];
        assert_eq!((c.subject.as_str(), c.author.as_str(), c.email.as_str()), ("theirs", "Olga", "o@example.com"));
        assert!(push(&me, "feat", false, Some("feat")).is_err(), "only an object id pins the lease");
        push(&me, "feat", false, Some(&d.remote_tip)).unwrap();
        assert_eq!(rev(&up, "feat"), rev(&me, "HEAD"));

        // a branch the remote doesn't have: nothing to delete, and it must still not be there
        sh(&me, &["checkout", "-q", "-b", "fresh"]);
        let d = push_diagnosis(&me, "fresh").unwrap();
        assert_eq!((d.target.as_str(), d.remote_tip.as_str(), d.remote_only_count), ("origin/fresh", "", 0));
        sh(&other, &["push", "-q", "origin", "HEAD:refs/heads/fresh"]);
        assert!(has_msg(&push(&me, "fresh", false, Some("")).unwrap_err(), "remote.pushStaleLease"));
        sh(&other, &["push", "-q", "origin", ":refs/heads/fresh"]);
        push(&me, "fresh", false, Some("")).unwrap();
        assert_eq!(rev(&up, "fresh"), rev(&me, "HEAD"));
        sh(&me, &["checkout", "-q", "feat"]);

        // pushes go to a fork, fetches come from elsewhere: the fork's branch is what counts
        let fork = TempDir::bare("push-diag-fork");
        sh(&me, &["remote", "set-url", "--push", "origin", &fork.text()]);
        push(&me, "feat", false, None).unwrap();
        sh(&me, &["commit", "-q", "--amend", "-m", "amended"]);
        let d = push_diagnosis(&me, "feat").unwrap();
        assert_eq!((d.remote_tip.clone(), d.remote_only_count), (rev(&fork, "feat"), 1));
        push(&me, "feat", false, Some(&d.remote_tip)).unwrap();
        assert_eq!(rev(&fork, "feat"), rev(&me, "HEAD"));
        sh(&me, &["config", "--unset", "remote.origin.pushurl"]);
        let d = push_diagnosis(&me, "feat").unwrap();
        push(&me, "feat", false, Some(&d.remote_tip)).unwrap();

        // published to a URL instead of a named remote
        sh(&me, &["checkout", "-q", "-b", "by-url"]);
        sh(&me, &["push", "-q", "-u", &fork.text(), "by-url"]);
        sh(&me, &["commit", "-q", "--amend", "-m", "amended again"]);
        let d = push_diagnosis(&me, "by-url").unwrap();
        assert_eq!(d.remote_only_count, 1);
        push(&me, "by-url", false, Some(&d.remote_tip)).unwrap();
        assert_eq!(rev(&fork, "by-url"), rev(&me, "HEAD"));
        sh(&me, &["checkout", "-q", "feat"]);

        // a server-side refusal keeps the server's reason
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let hook = up.join("hooks").join("pre-receive");
            fs::write(&hook, "#!/bin/sh\necho 'feat is frozen'\nexit 1\n").unwrap();
            fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
            commit_with(&me, &[("e.txt", "e\n")], "more");
            let e = push(&me, "feat", false, None).unwrap_err();
            assert!(
                has_msg(&e, "remote.pushRemoteRejected") && e.contains("pre-receive hook declined") && e.contains("feat is frozen"),
                "{e}"
            );
        }
    }

    #[test]
    fn manage_remotes() {
        let up = TempDir::repo("remotes-up");
        fs::write(up.join("a.txt"), "a\n").unwrap();
        stage(&up, &["a.txt".into()]).unwrap();
        commit(&up, "first", CommitOptions::default()).unwrap();
        let r = TempDir::repo("remotes");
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
        let remote_branches =
            |r: &Path| branches(r).unwrap().into_iter().filter(|b| b.kind == "remote").map(|b| b.name).collect::<Vec<_>>();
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
        assert_eq!(
            base("ssh://git@gitlab.example.com:2222/group/sub/repo.git").as_deref(),
            Some("https://gitlab.example.com/group/sub/repo")
        );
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
    fn pull_request_link_targets_the_base_branch() {
        let r = TempDir::repo("pr-link");
        let h = commit_with(&r, &[("a.txt", "a\n")], "c1");
        sh(&r, &["remote", "add", "origin", "git@github.com:acme/shop.git"]);
        sh(&r, &["update-ref", "refs/remotes/origin/main", &h]);
        sh(&r, &["symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/main"]);
        sh(&r, &["checkout", "-q", "-b", "feature/log+in"]);
        commit_with(&r, &[("b.txt", "b\n")], "c2");
        let l = pull_request_link(&r, "feature/log+in").unwrap();
        assert_eq!(l.url, "https://github.com/acme/shop/compare/main...feature/log%2Bin?expand=1");
        assert_eq!((l.remote.as_str(), l.target.as_str(), l.unpushed), ("origin", "main", None));
        // pushed, then one more commit
        sh(&r, &["update-ref", "refs/remotes/origin/feature/log+in", "HEAD"]);
        commit_with(&r, &[("c.txt", "c\n")], "c3");
        assert_eq!(pull_request_link(&r, "feature/log+in").unwrap().unpushed, Some(1));
        sh(&r, &["remote", "set-url", "origin", "https://gitlab.example.com/acme/shop.git"]);
        assert!(pull_request_link(&r, "feature/log+in").unwrap().url.ends_with(
            "/acme/shop/-/merge_requests/new?merge_request%5Bsource_branch%5D=feature/log%2Bin&merge_request%5Btarget_branch%5D=main"
        ));
        assert!(pull_request_link(&r, "main").is_err(), "the base branch itself");
    }

    #[test]
    fn issue_links_follow_the_hosting_site() {
        let r = TempDir::repo("issue-links");
        commit_with(&r, &[("a.txt", "a\n")], "c1");
        assert_eq!(issue_links(&r).unwrap(), IssueLinks::default());
        sh(&r, &["remote", "add", "origin", "git@github.com:acme/shop.git"]);
        assert_eq!(issue_links(&r).unwrap().issue.as_deref(), Some("https://github.com/acme/shop/issues/{n}"));
        sh(&r, &["remote", "set-url", "origin", "https://gitlab.example.com/acme/shop.git"]);
        let l = issue_links(&r).unwrap();
        assert_eq!(l.merge_request.as_deref(), Some("https://gitlab.example.com/acme/shop/-/merge_requests/{n}"));
        sh(&r, &["remote", "set-url", "origin", "git@bitbucket.org:acme/shop.git"]);
        assert_eq!(issue_links(&r).unwrap(), IssueLinks::default());
    }

    #[test]
    fn commit_web_url_picks_the_remote() {
        let r = TempDir::repo("web-url");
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
    }
}
