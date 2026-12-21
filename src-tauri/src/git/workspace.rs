//! The workspace: Fetch All / Pull All, repository details, finding repositories.

use super::finish::current_branch;
use super::remote::{branch_config, left_right, split_remote_ref};
use super::repo::{has_branch, has_head};
use super::*;

str_enum!(
    /// What Fetch All / Pull All did in one checkout.
    BulkOutcome { #[default] Fetched = "fetched", Updated = "updated", UpToDate = "up-to-date", Skipped = "skipped", Error = "error" }
);

/// How many repositories Fetch All, Pull All and the summaries work on at once: enough to
/// overlap network waits, few enough not to spawn dozens of git processes in a big workspace.
pub const BULK_LIMIT: usize = 4;

/// Run `f` on every item on at most `limit` threads. Results come back in input order. The workers
/// run under the caller's stop flag (Cancellable::run), so its cancellable git calls stop there too.
pub fn for_each_limited<T: Sync, U: Send>(items: &[T], limit: usize, f: impl Fn(&T) -> U + Sync) -> Vec<U> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let cancel = cancel_flag();
    let next = AtomicUsize::new(0);
    let out: Mutex<Vec<Option<U>>> = Mutex::new(items.iter().map(|_| None).collect());
    std::thread::scope(|s| {
        for _ in 0..limit.max(1).min(items.len()) {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(item) = items.get(i) else { break };
                    let r = with_cancel(cancel.clone(), || f(item));
                    lock(&out)[i] = Some(r);
                }
            });
        }
    });
    out.into_inner().unwrap_or_else(|e| e.into_inner()).into_iter().map(|r| r.expect("every item was processed")).collect()
}

/// What Fetch All / Pull All did in one repository or worktree.
#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct BulkResult {
    pub path: String,
    pub outcome: BulkOutcome,
    /// git's output, or why it was skipped or failed
    pub message: String,
}

fn bulk(path: &str, outcome: BulkOutcome, message: impl Into<String>) -> BulkResult {
    BulkResult { path: path.to_string(), outcome, message: message.into() }
}

/// `git fetch --all --prune` (like the toolbar's Fetch) under the repository's lock. Skipped once
/// the run is cancelled (Cancellable): not started then, or its git stopped.
fn fetch_one(path: &str) -> BulkResult {
    let cancelled = || bulk(path, BulkOutcome::Skipped, cancelled_error());
    if cancel_requested() {
        return cancelled();
    }
    with_repo_locks(&[path], || {
        let repo = Path::new(path);
        match remote_names(repo) {
            Err(e) => bulk(path, BulkOutcome::Error, e),
            Ok(r) if r.is_empty() => bulk(path, BulkOutcome::Skipped, msg!("workspace.noRemotes")),
            Ok(_) => match run_op_cancellable(repo, &["fetch", "--all", "--prune"]) {
                Ok(out) => bulk(path, BulkOutcome::Fetched, out),
                Err(_) if cancel_requested() => cancelled(),
                Err(e) => bulk(path, BulkOutcome::Error, e),
            },
        }
    })
}

/// Fetch every repository, `BULK_LIMIT` at a time; `done` is called as each one finishes.
pub fn fetch_all(paths: &[String], done: impl Fn(&BulkResult) + Sync) -> Vec<BulkResult> {
    for_each_limited(paths, BULK_LIMIT, |p| {
        let r = fetch_one(p);
        done(&r);
        r
    })
}

/// Fast-forward the current branch to its upstream when that is safe, or say why not:
/// skipped when detached, without an upstream, during a merge/rebase/cherry-pick/revert,
/// or when the branch has diverged. Doesn't fetch (callers fetch first) and never stashes:
/// if local changes would be overwritten, git refuses and that is reported as an error.
pub fn pull_ff(repo: &Path) -> BulkResult {
    let path = &repo.to_string_lossy();
    match repo_state(repo) {
        Err(e) => return bulk(path, BulkOutcome::Error, e),
        Ok(s) if s.kind.in_progress() => return bulk(path, BulkOutcome::Skipped, msg!("workspace.inProgress", op = s.kind.op())),
        Ok(_) => {}
    }
    let Some(branch) = current_branch(repo) else {
        return bulk(path, BulkOutcome::Skipped, msg!("workspace.detached"));
    };
    if !has_head(repo) {
        return bulk(path, BulkOutcome::Skipped, msg!("workspace.noCommits", branch = branch));
    }
    let upstream = match run_s(repo, &["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"]) {
        Ok(u) => u.trim().to_string(),
        Err(_) => {
            let tracking = branch_config(repo, &branch, "merge").is_some();
            let why =
                if tracking { msg!("workspace.upstreamGone", branch = branch) } else { msg!("workspace.noUpstream", branch = branch) };
            return bulk(path, BulkOutcome::Skipped, why);
        }
    };
    let (ahead, behind) = match left_right(repo, "HEAD...@{u}") {
        Ok(c) => c,
        Err(e) => return bulk(path, BulkOutcome::Error, e),
    };
    if behind == 0 {
        let m = if ahead > 0 {
            msg!("workspace.upToDateToPush", branch = branch, upstream = upstream, count = ahead)
        } else {
            msg!("workspace.upToDate", branch = branch, upstream = upstream)
        };
        return bulk(path, BulkOutcome::UpToDate, m);
    }
    if ahead > 0 {
        return bulk(
            path,
            BulkOutcome::Skipped,
            msg!("workspace.diverged", branch = branch, upstream = upstream, ahead = ahead, behind = behind),
        );
    }
    match run_op(repo, &["merge", "--ff-only", "@{u}"]) {
        Ok(out) => bulk(
            path,
            BulkOutcome::Updated,
            format!("{}\n{out}", msg!("workspace.fastForwarded", branch = branch, upstream = upstream, count = behind)),
        ),
        Err(e) => bulk(path, BulkOutcome::Error, e),
    }
}

/// A repository for Pull All, with the linked worktrees to fast-forward along with it.
#[derive(Deserialize, Debug, Clone)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct PullGroup {
    pub repo: String,
    pub worktrees: Vec<String>,
}

/// Pull All: per repository (`BULK_LIMIT` at a time) fetch once, as its worktrees share the
/// refs, then `pull_ff` it and each of its worktrees in turn. One result per checkout, in order;
/// `done` is called as each checkout finishes. Once cancelled, fetches stop and the checkouts not
/// fast-forwarded yet are skipped; a fast-forward already running finishes.
pub fn pull_all(groups: &[PullGroup], done: impl Fn(&BulkResult) + Sync) -> Vec<BulkResult> {
    for_each_limited(groups, BULK_LIMIT, |g| {
        let fetched = fetch_one(&g.repo);
        let mut out = Vec::with_capacity(1 + g.worktrees.len());
        for (i, p) in std::iter::once(&g.repo).chain(&g.worktrees).enumerate() {
            let r = if fetched.outcome == "error" {
                if i == 0 {
                    bulk(p, BulkOutcome::Error, msg!("workspace.fetchFailed", error = fetched.message))
                } else {
                    bulk(p, BulkOutcome::Skipped, msg!("workspace.fetchFailedIn", repo = g.repo))
                }
            } else if cancel_requested() {
                bulk(p, BulkOutcome::Skipped, cancelled_error())
            } else {
                with_repo_locks(&[p], || pull_ff(Path::new(p)))
            };
            done(&r);
            out.push(r);
        }
        out
    })
    .into_iter()
    .flatten()
    .collect()
}

/// Extra columns for the workspace overview, loaded only while it is open.
#[derive(Serialize, Debug, Clone, Default)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct RepoDetails {
    pub path: String,
    /// committer time of HEAD (0 = no commits)
    pub last_commit: i64,
    /// the branch to compare work against: the one chosen with "Use as Base Branch…", else the
    /// remote's default branch, else main/master
    pub base: Option<String>,
}

/// Two cheap git calls: HEAD's time and a filtered `for-each-ref`.
pub fn repo_details(repo: &Path) -> RepoDetails {
    let last_commit = run_s(repo, &["log", "-1", "--format=%ct"]).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0);
    RepoDetails { path: repo.to_string_lossy().into_owned(), last_commit, base: base_branch(repo) }
}

/// The base branch chosen per repository with "Use as Base Branch…": main checkout path → remote
/// branch (`origin/develop`). It lives in Stashwick's config, not in git (`git remote set-head`
/// would change "the remote's default branch" for every git tool): load_config reads the map from
/// it before the frontend knows any repository, and the frontend sends the whole map again whenever
/// it changes (set_base_branches).
static BASE_BRANCHES: RwLock<Vec<(PathBuf, String)>> = RwLock::new(Vec::new());

pub fn set_base_branches(bases: HashMap<String, String>) {
    let list = bases.into_iter().filter(|(p, b)| !p.is_empty() && !b.is_empty()).map(|(p, b)| (PathBuf::from(p), b)).collect();
    *BASE_BRANCHES.write().unwrap_or_else(|e| e.into_inner()) = list;
}

/// Set or clear (`None`) one repository's base branch and keep the others: tests run in parallel.
#[cfg(test)]
pub(super) fn set_base_for_test(repo: &Path, base: Option<&str>) {
    let mut list = BASE_BRANCHES.write().unwrap_or_else(|e| e.into_inner());
    list.retain(|(p, _)| p != repo);
    list.extend(base.map(|b| (repo.to_path_buf(), b.to_string())));
}

/// The base branch chosen for the repository `repo` belongs to (`origin/develop`), from any of its
/// worktrees, or None (automatic). Runs no git while no repository has a chosen one.
pub(super) fn base_override(repo: &Path) -> Option<String> {
    let list = BASE_BRANCHES.read().unwrap_or_else(|e| e.into_inner()).clone();
    if list.is_empty() {
        return None;
    }
    // the worktrees of a repository share its common git dir (dirs is cached)
    let common = |p: &Path| dirs(p).ok().map(|d| canonical(&d.common_dir));
    let mine = common(repo)?;
    list.into_iter().find(|(p, _)| common(p).as_ref() == Some(&mine)).map(|(_, b)| b)
}

/// The branch work is compared with and merged into (short name, e.g. `origin/main`; see base_ref).
fn base_branch(repo: &Path) -> Option<String> {
    base_ref(repo).map(|r| short_ref(&r).to_string())
}

/// base_branch's full ref name: the chosen base branch (base_override) while it exists, else the
/// automatic one (pick_base).
pub(super) fn base_ref(repo: &Path) -> Option<String> {
    let chosen = base_override(repo).map(|b| format!("refs/remotes/{b}"));
    let pats = ["refs/remotes/*/HEAD", "refs/remotes/*/main", "refs/remotes/*/master", "refs/heads/main", "refs/heads/master"];
    let mut args = vec!["for-each-ref", "--format=%(refname)%00%(symref)"];
    args.extend(pats);
    args.extend(chosen.as_deref());
    let raw = run_s(repo, &args).ok()?;
    // a pattern also matches the refs below it: look for the exact name
    if let Some(c) = chosen.filter(|c| raw.lines().any(|l| l.split_once('\0').is_some_and(|(r, _)| r == c))) {
        return Some(c);
    }
    pick_base(&raw)
}

/// `refs/remotes/origin/main` → `origin/main`, `refs/heads/main` → `main`
fn short_ref(r: &str) -> &str {
    r.strip_prefix("refs/remotes/").or_else(|| r.strip_prefix("refs/heads/")).unwrap_or(r)
}

/// The local branch of the base branch (`origin/main` → `main`), when there is one; else local main/master.
pub(super) fn local_base(repo: &Path) -> Option<String> {
    let base = base_branch(repo)?;
    let local = split_remote_ref(repo, &base).map_or(base, |(_, b)| b);
    if has_branch(repo, &local) {
        return Some(local);
    }
    ["main", "master"].into_iter().find(|b| has_branch(repo, b)).map(String::from)
}

/// From `refname\0symref` lines, a full ref name: origin's default branch (`origin/HEAD`), another
/// remote's, origin/main|master, another remote's main|master, then local main|master.
fn pick_base(raw: &str) -> Option<String> {
    let refs: Vec<(&str, &str)> = raw.lines().filter_map(|l| l.split_once('\0')).collect();
    let is_origin = |r: &str| r == "refs/remotes/origin/HEAD";
    let head = |origin: bool| {
        refs.iter().find(|(r, sym)| r.ends_with("/HEAD") && !sym.is_empty() && is_origin(r) == origin).map(|(_, sym)| sym.to_string())
    };
    let exact = |full: &str| refs.iter().any(|(r, _)| *r == full).then(|| full.to_string());
    let remote =
        |b: &str| refs.iter().find(|(r, _)| r.starts_with("refs/remotes/") && r.ends_with(&format!("/{b}"))).map(|(r, _)| r.to_string());
    head(true)
        .or_else(|| head(false))
        .or_else(|| exact("refs/remotes/origin/main"))
        .or_else(|| exact("refs/remotes/origin/master"))
        .or_else(|| remote("main"))
        .or_else(|| remote("master"))
        .or_else(|| exact("refs/heads/main"))
        .or_else(|| exact("refs/heads/master"))
}

pub fn scan_repos(root: &Path, depth: usize) -> Vec<String> {
    let mut out = Vec::new();
    fn walk(dir: &Path, depth: usize, out: &mut Vec<String>) {
        let dot_git = dir.join(".git");
        if dot_git.exists() {
            // a linked worktree has a `.git` file pointing into <repo>/.git/worktrees/…;
            // list only main checkouts (submodules, also `.git` files, are kept)
            let linked = dot_git.is_file()
                && std::fs::read_to_string(&dot_git).map(|t| t.replace('\\', "/").contains("/worktrees/")).unwrap_or(false);
            if !linked {
                out.push(dir.to_string_lossy().into_owned());
            }
            return;
        }
        if depth == 0 {
            return;
        }
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        let mut entries: Vec<_> = rd.flatten().collect();
        entries.sort_by_key(|e| e.file_name());
        for e in entries {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || ["node_modules", "target", "vendor", "build", "dist"].contains(&name.as_str()) {
                continue;
            }
            if e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                walk(&e.path(), depth - 1, out);
            }
        }
    }
    walk(root, depth, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::test_util::*;
    use crate::i18n::has_msg;
    use std::fs;

    #[test]
    fn scan_skips_linked_worktrees() {
        let root = std::env::temp_dir().join(format!("stashwick-test-scan-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let r = root.join("repo");
        fs::create_dir_all(&r).unwrap();
        sh(&r, &["init", "-q", "-b", "main"]);
        sh(&r, &["-c", "user.name=T", "-c", "user.email=t@example.com", "commit", "-q", "--allow-empty", "-m", "x"]);
        sh(&r, &["worktree", "add", "-q", "-b", "feat", "../repo-feat"]);
        let found = scan_repos(&root, 2);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].ends_with("repo"));
    }

    #[test]
    fn for_each_limited_keeps_order_and_limit() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let items: Vec<usize> = (0..24).collect();
        let (running, peak) = (AtomicUsize::new(0), AtomicUsize::new(0));
        let out = for_each_limited(&items, 3, |&i| {
            let now = running.fetch_add(1, Ordering::SeqCst) + 1;
            peak.fetch_max(now, Ordering::SeqCst);
            std::thread::sleep(std::time::Duration::from_millis(3));
            running.fetch_sub(1, Ordering::SeqCst);
            i * 2
        });
        assert_eq!(out, items.iter().map(|i| i * 2).collect::<Vec<_>>());
        assert!(peak.load(Ordering::SeqCst) <= 3, "peak {}", peak.load(Ordering::SeqCst));
        assert!(for_each_limited(&[] as &[u8], 4, |_| 0).is_empty());
        // limit 0 still runs everything (one worker)
        assert_eq!(for_each_limited(&[1, 2], 0, |x| x + 1), [2, 3]);
    }

    #[test]
    fn base_branch_choice() {
        let l = |v: &[(&str, &str)]| v.iter().map(|(r, s)| format!("{r}\0{s}\n")).collect::<String>();
        let pick_base = |raw: &str| pick_base(raw).map(|r| short_ref(&r).to_string());
        assert_eq!(
            pick_base(&l(&[("refs/heads/main", ""), ("refs/remotes/origin/HEAD", "refs/remotes/origin/develop")])).as_deref(),
            Some("origin/develop")
        );
        assert_eq!(
            pick_base(&l(&[("refs/remotes/up/HEAD", "refs/remotes/up/trunk"), ("refs/remotes/origin/main", "")])).as_deref(),
            Some("up/trunk")
        );
        assert_eq!(pick_base(&l(&[("refs/heads/main", ""), ("refs/remotes/origin/master", "")])).as_deref(), Some("origin/master"));
        assert_eq!(pick_base(&l(&[("refs/heads/master", ""), ("refs/remotes/fork/main", "")])).as_deref(), Some("fork/main"));
        assert_eq!(pick_base(&l(&[("refs/heads/master", "")])).as_deref(), Some("master"));
        assert_eq!(pick_base(""), None);
    }

    /// A chosen base branch comes before origin/HEAD for all five users (Review and Compare through
    /// repo_details, Finish through local_base, protection, the Log's main branches), in every
    /// worktree of the repository; while it is missing, and once reset, the automatic one is back.
    #[test]
    fn chosen_base_branch_first() {
        let r = tmp_repo("base-choice");
        let c1 = commit_with(&r, &[("a.txt", "1\n")], "c1");
        let c2 = commit_with(&r, &[("a.txt", "2\n")], "c2");
        sh(&r, &["remote", "add", "origin", "https://example.invalid/repo.git"]);
        sh(&r, &["update-ref", "refs/remotes/origin/main", &c1]);
        sh(&r, &["update-ref", "refs/remotes/origin/develop", &c2]);
        sh(&r, &["symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/main"]);
        let wt = r.with_file_name(format!("{}-wt", r.file_name().unwrap().to_string_lossy()));
        let _ = fs::remove_dir_all(&wt);
        sh(&r, &["worktree", "add", "-q", "-b", "feature", &wt.to_string_lossy(), "HEAD"]);
        let base = |p: &Path| repo_details(p).base;
        let protected = |b: &str| is_protected(&r, &format!("refs/remotes/{b}")).unwrap();
        let marked = || branches(&r).unwrap().into_iter().filter(|b| b.base).map(|b| b.full).collect::<Vec<_>>();

        // automatic: origin/HEAD
        assert_eq!(base(&r).as_deref(), Some("origin/main"));
        assert_eq!(local_base(&wt).as_deref(), Some("main"));
        assert!(!protected("origin/develop"));
        assert_eq!(marked(), ["refs/remotes/origin/main"]);

        set_base_for_test(&r, Some("origin/develop"));
        assert_eq!(base(&r).as_deref(), Some("origin/develop"));
        assert_eq!(base(&wt).as_deref(), Some("origin/develop"));
        // Finish merges into its local branch, or local main while there is none
        assert_eq!(local_base(&wt).as_deref(), Some("main"));
        sh(&r, &["branch", "develop", &c2]);
        assert_eq!(local_base(&wt).as_deref(), Some("develop"));
        // protected in addition to origin/main, master and origin/HEAD's branch
        assert!(protected("origin/develop") && protected("origin/main") && protected("origin/master"));
        assert_eq!(protected_branch_of(&wt, &c2).unwrap().as_deref(), Some("origin/develop"));
        let defaults = super::super::log::default_branches(&wt);
        assert!(
            defaults.contains(&"refs/remotes/origin/develop".to_string()) && defaults.contains(&"refs/heads/develop".to_string()),
            "{defaults:?}"
        );
        assert_eq!(marked(), ["refs/remotes/origin/develop"]);

        // a chosen branch that is gone (deleted on the remote, fetched with prune): automatic
        set_base_for_test(&r, Some("origin/gone"));
        assert_eq!(base(&r).as_deref(), Some("origin/main"));

        // another repository keeps its own
        let other = tmp_repo("base-choice-other");
        commit_with(&other, &[("a.txt", "1\n")], "c1");
        assert_eq!(base(&other).as_deref(), Some("main"));

        set_base_for_test(&r, None);
        assert_eq!(base(&wt).as_deref(), Some("origin/main"));
        assert!(!protected("origin/develop"));
        fs::remove_dir_all(&wt).ok();
        fs::remove_dir_all(&r).ok();
        fs::remove_dir_all(&other).ok();
    }

    /// A cancelled Pull All: the hanging fetch is stopped, killed when its helper ignores SIGTERM,
    /// and the checkouts left are skipped as cancelled rather than failed.
    #[cfg(unix)]
    #[test]
    fn cancelled_pull_all_stops_the_fetch_and_skips_the_rest() {
        let r = tmp_repo("cancel-pull-all");
        let hang = hanging_remote(&r, true);
        let path = r.to_string_lossy().into_owned();
        let groups = vec![PullGroup { repo: path.clone(), worktrees: vec![format!("{path}-wt")] }];
        let id = 4_000_002;
        let t = std::thread::spawn(move || Cancellable::new(id).run(|| pull_all(&groups, |_| {})));
        let group = hanging_group(&hang);
        let start = std::time::Instant::now();
        assert!(cancel_op(id));
        let res = t.join().unwrap();
        let took = start.elapsed();
        assert!(took >= std::time::Duration::from_millis(1900) && took < std::time::Duration::from_secs(5), "{took:?}");
        assert_eq!(res.len(), 2);
        assert!(res.iter().all(|r| r.outcome == BulkOutcome::Skipped && r.message == cancelled_error()), "{res:?}");
        assert!(!group_alive(group), "a process of the fetch survived");
        assert_eq!(lock_files(&r.join(".git")), Vec::<PathBuf>::new());
        let _ = fs::remove_dir_all(&hang);
        let _ = fs::remove_dir_all(&r);
    }

    #[test]
    fn workspace_fetch_and_pull_all() {
        let root = std::env::temp_dir().join(format!("stashwick-test-bulk-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let bare = root.join("remote.git");
        fs::create_dir_all(&bare).unwrap();
        sh(&bare, &["init", "-q", "--bare", "-b", "main"]);
        let url = bare.to_string_lossy().into_owned();
        let clone = |name: &str| {
            // core.autocrlf set at clone time, before the checkout (Windows runners default to true)
            sh(&root, &["clone", "-q", "-c", "core.autocrlf=false", &url, name]);
            let d = root.join(name);
            for (k, v) in [("user.name", "T"), ("user.email", "t@example.com"), ("commit.gpgsign", "false")] {
                sh(&d, &["config", k, v]);
            }
            d
        };
        let commit_file = |d: &Path, f: &str, text: &str| {
            fs::write(d.join(f), text).unwrap();
            sh(d, &["add", "--", f]);
            sh(d, &["commit", "-q", "-m", text]);
        };
        let head = |d: &Path| run_s(d, &["rev-parse", "HEAD"]).unwrap().trim().to_string();

        // the upstream history: main and a feature branch
        let seed = tmp_repo("bulk-seed");
        commit_file(&seed, "a.txt", "one\n");
        sh(&seed, &["remote", "add", "origin", &url]);
        sh(&seed, &["push", "-q", "origin", "main", "main:feature"]);

        let ff = clone("ff"); // fast-forwardable, with a linked worktree on `feature`
        let wt = root.join("ff-feature");
        sh(&ff, &["worktree", "add", "-q", "--track", "-b", "feature", &wt.to_string_lossy(), "origin/feature"]);
        let diverged = clone("diverged");
        commit_file(&diverged, "local.txt", "mine\n");
        let detached = clone("detached");
        sh(&detached, &["checkout", "-q", "--detach"]);
        let no_up = clone("noup");
        sh(&no_up, &["checkout", "-q", "-b", "local-only"]);
        let dirty = clone("dirty"); // a local edit to the file the upstream changes
        fs::write(dirty.join("a.txt"), "edited\n").unwrap();
        let merging = clone("merging");
        sh(&merging, &["checkout", "-q", "-b", "side"]);
        commit_file(&merging, "a.txt", "side\n");
        sh(&merging, &["checkout", "-q", "main"]);
        commit_file(&merging, "a.txt", "main\n");
        assert!(run(&merging, &["merge", "side"]).is_err());
        let no_remote = tmp_repo("bulk-noremote");
        commit_file(&no_remote, "x.txt", "x\n");
        let broken = clone("broken");
        sh(&broken, &["remote", "set-url", "origin", &root.join("missing.git").to_string_lossy()]);

        // new upstream commits on both branches
        commit_file(&seed, "a.txt", "two\n");
        sh(&seed, &["push", "-q", "origin", "main", "main:feature"]);
        let tip = head(&seed);

        let s = |p: &Path| p.to_string_lossy().into_owned();
        let paths: Vec<String> = [&ff, &diverged, &no_remote, &broken].iter().map(|p| s(p)).collect();
        let calls = Mutex::new(Vec::new());
        let res = fetch_all(&paths, |r| calls.lock().unwrap().push(r.path.clone()));
        let outcomes: Vec<&str> = res.iter().map(|r| r.outcome.as_str()).collect();
        assert_eq!(outcomes, ["fetched", "fetched", "skipped", "error"], "{res:?}");
        assert_eq!(res[2].message, msg!("workspace.noRemotes"));
        assert_eq!(calls.lock().unwrap().len(), 4);
        // fetched, not merged
        assert_eq!(run_s(&ff, &["rev-parse", "origin/main"]).unwrap().trim(), tip);
        assert_ne!(head(&ff), tip);

        let group = |p: &Path, wts: &[&Path]| PullGroup { repo: s(p), worktrees: wts.iter().map(|w| s(w)).collect() };
        let groups = [
            group(&ff, &[&wt]),
            group(&diverged, &[]),
            group(&detached, &[]),
            group(&no_up, &[]),
            group(&dirty, &[]),
            group(&merging, &[]),
            group(&broken, &[]),
        ];
        let n = AtomicCount::default();
        let res = pull_all(&groups, |_| n.bump());
        let got: Vec<(&str, &str)> = res.iter().map(|r| (r.path.rsplit(['/', '\\']).next().unwrap(), r.outcome.as_str())).collect();
        assert_eq!(
            got,
            [
                ("ff", "updated"),
                ("ff-feature", "updated"),
                ("diverged", "skipped"),
                ("detached", "skipped"),
                ("noup", "skipped"),
                ("dirty", "error"),
                ("merging", "skipped"),
                ("broken", "error"),
            ],
            "{res:?}"
        );
        assert_eq!(n.get(), res.len());
        assert_eq!(head(&ff), tip);
        assert_eq!(head(&wt), tip);
        assert!(has_msg(&res[2].message, "workspace.diverged"), "{}", res[2].message);
        assert_eq!(res[3].message, msg!("workspace.detached"));
        assert_eq!(res[4].message, msg!("workspace.noUpstream", branch = "local-only"));
        assert!(res[5].message.contains("would be overwritten"), "{}", res[5].message);
        assert_eq!(res[6].message, msg!("workspace.inProgress", op = msg!("op.merge")));
        assert!(has_msg(&res[7].message, "workspace.fetchFailed"), "{}", res[7].message);
        // nothing was stashed or reset
        assert_eq!(fs::read_to_string(dirty.join("a.txt")).unwrap(), "edited\n");
        assert!(run_s(&dirty, &["stash", "list"]).unwrap().is_empty());
        assert_ne!(head(&diverged), tip);

        // a second run: up to date (and the diverged one still waits)
        let again = pull_ff(&ff);
        assert_eq!(again.outcome, "up-to-date", "{again:?}");
        commit_file(&ff, "b.txt", "b\n");
        let m = pull_ff(&ff).message;
        assert!(has_msg(&m, "workspace.upToDateToPush") && m.contains("\"count\":1"), "{m}");

        // overview details
        let d = repo_details(&ff);
        assert_eq!(d.base.as_deref(), Some("origin/main"));
        // the branch list marks it, and its own local branch for the graph's main line
        let mut marked: Vec<_> = crate::git::branches::branches(&ff)
            .unwrap()
            .into_iter()
            .filter(|b| b.base || b.base_local)
            .map(|b| (b.name, b.base, b.base_local))
            .collect();
        marked.sort();
        assert_eq!(marked, [("main".to_string(), false, true), ("origin/main".to_string(), true, false)]);
        assert!(d.last_commit > 0);
        assert_eq!(repo_details(&no_remote).base.as_deref(), Some("main"));
        assert_eq!(summary(&wt).upstream.as_deref(), Some("origin/feature"));

        for d in [&root, &seed, &no_remote] {
            fs::remove_dir_all(d).ok();
        }
    }

    #[derive(Default)]
    struct AtomicCount(std::sync::atomic::AtomicUsize);
    impl AtomicCount {
        fn bump(&self) {
            self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
        fn get(&self) -> usize {
            self.0.load(std::sync::atomic::Ordering::SeqCst)
        }
    }
}
