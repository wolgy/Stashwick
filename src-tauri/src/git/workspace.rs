//! The workspace: Fetch All / Pull All, repository details, finding repositories.

use super::base::base_branch;
use super::branches::parse_track;
use super::repo::{branch_config, current_branch, has_head, left_right};
use super::*;
use std::time::{Duration, Instant};

str_enum!(
    /// What Fetch All / Pull All did in one checkout.
    #[derive(Default)]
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
    /// its remotes were fetched, also when a checkout was then skipped or failed to fast-forward
    pub fetched: bool,
}

fn bulk(path: &str, outcome: BulkOutcome, message: impl Into<String>) -> BulkResult {
    BulkResult { path: path.to_string(), outcome, message: message.into(), fetched: outcome == BulkOutcome::Fetched }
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

/// How long an auto fetch of one repository may take: a dead connection can hang for ever.
const AUTO_FETCH_LIMIT: Duration = Duration::from_secs(300);

/// Auto fetch: Fetch All's fetch, but one that never gets in the user's way. It asks nothing (what
/// needs a sign-in fails), and gives way to the user's operations: `Skipped` when one is running in
/// the repository, or started meanwhile, which stops the fetch. `UpToDate`: there is no remote to
/// fetch from.
pub fn auto_fetch(repo: &Path) -> BulkResult {
    auto_fetch_within(repo, AUTO_FETCH_LIMIT)
}

fn auto_fetch_within(repo: &Path, limit: Duration) -> BulkResult {
    let path = &*repo.to_string_lossy();
    let gave_way = || bulk(path, BulkOutcome::Skipped, cancelled_error());
    try_repo_lock(path, |wanted| {
        match remote_names(repo) {
            Err(e) => return bulk(path, BulkOutcome::Error, e),
            Ok(r) if r.is_empty() => return bulk(path, BulkOutcome::UpToDate, ""),
            Ok(_) => {}
        }
        let start = Instant::now();
        let late = || start.elapsed() > limit;
        // FETCH_HEAD stays what the user's own last fetch left there; submodules have locks of their
        // own, which this one doesn't hold
        let args = ["fetch", "--all", "--prune", "--no-write-fetch-head", "--no-recurse-submodules"];
        match run_full_cancellable_env(repo, &args, None, &crate::askpass::REFUSE, || wanted() || late()).and_then(op_output) {
            // with several remotes git names each, news or not
            Ok(out) => {
                let news: Vec<&str> = out.lines().filter(|l| !l.starts_with("Fetching ")).collect();
                bulk(path, BulkOutcome::Fetched, news.join("\n"))
            }
            Err(_) if wanted() => gave_way(),
            Err(_) if late() => bulk(path, BulkOutcome::Error, msg!("workspace.autoFetchTimeout")),
            Err(e) => bulk(path, BulkOutcome::Error, e),
        }
    })
    .unwrap_or_else(gave_way)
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
            join_output(&[msg!("workspace.fastForwarded", branch = branch, upstream = upstream, count = behind), out]),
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
    /// also fast-forward the repository's local branches that aren't checked out (ff_branches)
    pub branches: bool,
}

/// Fast-forward the local branches that no worktree has checked out to their remote upstreams, as
/// far as fetched, and say which moved (`main` while a feature branch is checked out). One that has
/// commits of its own, or no upstream, stays. git does the moving (`git fetch . <from>:<to>`): it
/// refuses anything but a fast-forward, and a branch a worktree is rebasing or bisecting, which
/// isn't checked out then but moves when that ends. An alias of another branch (a symbolic ref) is
/// left out: git would move the branch it stands for, even a checked-out one, without its files.
fn ff_branches(repo: &Path) -> Vec<String> {
    let format = "--format=%(refname)%00%(upstream)%00%(upstream:track,nobracket)%00%(worktreepath)%00%(symref)";
    let raw = run_s(repo, &["for-each-ref", format, "refs/heads"]).unwrap_or_default();
    let mut moved = Vec::new();
    for line in raw.lines() {
        let Some([branch, upstream, track, worktree, alias]) = fields_by(line, '\0') else { continue };
        // only behind: no commits of its own, and something to move to
        let (0, behind @ 1..) = parse_track(track) else { continue };
        if !worktree.is_empty() || !alias.is_empty() || !upstream.starts_with("refs/remotes/") {
            continue;
        }
        let refspec = format!("{upstream}:{branch}");
        // --show-forced-updates: with fetch.showForcedUpdates=false git doesn't check for a fast-forward
        let args = [
            "fetch",
            "--no-write-fetch-head",
            "--show-forced-updates",
            "--no-tags",
            "--no-prune",
            "--no-recurse-submodules",
            ".",
            &refspec,
        ];
        if run_op(repo, &args).is_ok() {
            moved.push(msg!("workspace.fastForwarded", branch = short_ref(branch), upstream = short_ref(upstream), count = behind));
        }
    }
    moved
}

/// Pull All: per repository (`BULK_LIMIT` at a time) fetch once, as its worktrees share the
/// refs, then `pull_ff` it and each of its worktrees in turn (and `ff_branches`, in the repository's
/// result). One result per checkout, in order;
/// `done` is called as each checkout finishes. Once cancelled, fetches stop and the checkouts not
/// fast-forwarded yet are skipped; a fast-forward already running finishes.
pub fn pull_all(groups: &[PullGroup], done: impl Fn(&BulkResult) + Sync) -> Vec<BulkResult> {
    for_each_limited(groups, BULK_LIMIT, |g| {
        let fetched = fetch_one(&g.repo);
        let mut out = Vec::with_capacity(1 + g.worktrees.len());
        for (i, p) in std::iter::once(&g.repo).chain(&g.worktrees).enumerate() {
            let mut r = if fetched.outcome == BulkOutcome::Error {
                if i == 0 {
                    bulk(p, BulkOutcome::Error, msg!("workspace.fetchFailed", error = fetched.message))
                } else {
                    bulk(p, BulkOutcome::Skipped, msg!("workspace.fetchFailedIn", repo = g.repo))
                }
            } else if cancel_requested() {
                bulk(p, BulkOutcome::Skipped, cancelled_error())
            } else {
                with_repo_locks(&[p], || {
                    let mut r = pull_ff(Path::new(p));
                    let moved = if i == 0 && g.branches { ff_branches(Path::new(p)) } else { vec![] };
                    if !moved.is_empty() {
                        // also when the checkout's branch is unpublished. One skipped for another reason (diverged,
                        // a rebase in progress) stays skipped: that is what needs the user's attention
                        if r.outcome == BulkOutcome::UpToDate || crate::i18n::has_msg(&r.message, "workspace.noUpstream") {
                            r.outcome = BulkOutcome::Updated;
                        }
                        r.message = join_output(&[r.message, moved.join("\n")]);
                    }
                    r
                })
            };
            r.fetched = fetched.fetched;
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
        let root = TempDir::empty("scan");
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

    /// An auto fetch brings the remote's new commits and leaves FETCH_HEAD alone; it doesn't start while
    /// an operation runs in the repository, and one that hangs stops as soon as an operation wants it.
    #[cfg(unix)]
    #[test]
    fn auto_fetch_gives_way_to_operations() {
        let up = TempDir::bare("auto-fetch-up");
        let r = TempDir::repo("auto-fetch");
        commit_with(&r, &[("a.txt", "a\n")], "base");
        let path = r.text();
        assert_eq!(auto_fetch(&r).outcome, BulkOutcome::UpToDate, "no remote");
        // two remotes: git then fetches each with a git of its own, which must get the options too
        sh(&r, &["remote", "add", "origin", &up.text()]);
        sh(&r, &["remote", "add", "second", &up.text()]);
        sh(&r, &["push", "-q", "origin", "HEAD:refs/heads/new"]);
        sh(&r, &["update-ref", "-d", "refs/remotes/origin/new"]);
        let done = auto_fetch(&r);
        assert_eq!(done.outcome, BulkOutcome::Fetched, "{done:?}");
        assert!(done.message.contains("origin/new"), "{done:?}");
        assert_eq!(auto_fetch(&r).message, "", "no news");
        assert_eq!(rev(&r, "origin/new"), rev(&r, "HEAD"));
        assert!(!r.join(".git/FETCH_HEAD").exists());

        with_repo_locks(&[&path], || {
            let p = path.clone();
            let busy = std::thread::spawn(move || auto_fetch(Path::new(&p))).join().unwrap();
            assert_eq!(busy.outcome, BulkOutcome::Skipped);
        });

        let r = TempDir::repo("auto-fetch-hang");
        let hang = hanging_remote(&r, false);
        let path = r.text();
        let late = auto_fetch_within(&r, Duration::from_millis(1500));
        assert!(late.outcome == BulkOutcome::Error && has_msg(&late.message, "workspace.autoFetchTimeout"), "{late:?}");
        let _ = fs::remove_file(hang.join("pgid"));
        let p = path.clone();
        let t = std::thread::spawn(move || auto_fetch(Path::new(&p)));
        let group = hanging_group(&hang);
        let start = Instant::now();
        with_repo_locks(&[&path], || assert!(start.elapsed() < Duration::from_millis(1500), "{:?}", start.elapsed()));
        assert_eq!(t.join().unwrap().outcome, BulkOutcome::Skipped);
        assert!(!group_alive(group), "a process of the fetch survived");
        assert_eq!(lock_files(&r.join(".git")), Vec::<PathBuf>::new());
    }

    /// Pull All moves a branch nobody has checked out when it is only behind, and leaves alone one with
    /// its own commits, one checked out in a worktree and one a worktree is rebasing.
    #[test]
    fn pull_all_fast_forwards_branches_that_are_not_checked_out() {
        let up = TempDir::bare("ff-branches-up");
        let r = TempDir::repo("ff-branches");
        let old = commit_with(&r, &[("a.txt", "a\n")], "base");
        sh(&r, &["remote", "add", "origin", &up.text()]);
        let new = commit_with(&r, &[("a.txt", "b\n")], "new");
        sh(&r, &["push", "-q", "origin", "main", "main:own", "main:wt", "main:rebasing"]);
        sh(&r, &["checkout", "-q", "-b", "work"]);
        for b in ["main", "own", "wt", "rebasing"] {
            sh(&r, &["branch", "-f", b, &old]);
            sh(&r, &["branch", "-q", "--set-upstream-to", &format!("origin/{b}"), b]);
        }
        let mine = commit_with(&r, &[("c.txt", "c\n")], "mine");
        sh(&r, &["branch", "-f", "own", &mine]);
        sh(&r, &["reset", "-q", "--hard", &new]);
        sh(&r, &["update-ref", "refs/remotes/origin/own", &commit_with(&r, &[("d.txt", "d\n")], "theirs")]);
        sh(&r, &["push", "-q", "origin", "refs/remotes/origin/own:refs/heads/own"]);
        let (wt, reb) = (TempDir::beside(&r, "wt"), TempDir::beside(&r, "reb"));
        sh(&r, &["worktree", "add", "-q", &wt.text(), "wt"]);
        sh(&r, &["worktree", "add", "-q", &reb.text(), "rebasing"]);
        // stopped at once: HEAD is detached, `rebasing` counts as not checked out
        assert!(run(&reb, &["rebase", "--exec", "false", "--root"]).is_err());
        assert_eq!(current_branch(&reb), None);

        // an alias of a branch checked out in a worktree, with an upstream of its own
        sh(&r, &["symbolic-ref", "refs/heads/alias", "refs/heads/wt"]);
        sh(&r, &["config", "branch.alias.remote", "origin"]);
        sh(&r, &["config", "branch.alias.merge", "refs/heads/main"]);

        let group = |branches| [PullGroup { repo: r.text(), worktrees: vec![], branches }];
        let res = pull_all(&group(false), |_| {});
        assert_eq!((res[0].outcome, res[0].fetched), (BulkOutcome::Skipped, true));
        assert_eq!(rev(&r, "main"), old, "only when asked for");
        let res = pull_all(&group(true), |_| {});
        assert_eq!(res[0].outcome, BulkOutcome::Updated);
        assert!(has_msg(&res[0].message, "workspace.noUpstream") && res[0].message.contains("origin/main"), "{res:?}");
        assert_eq!(["main", "own", "wt", "rebasing"].map(|b| rev(&r, b)), [new.clone(), mine, old.clone(), old.clone()]);

        // the branch checked out has diverged: that still shows when another one moved
        sh(&r, &["checkout", "-q", "own"]);
        sh(&r, &["branch", "-q", "-f", "main", &old]);
        let res = pull_all(&group(true), |_| {});
        assert_eq!(res[0].outcome, BulkOutcome::Skipped);
        assert!(has_msg(&res[0].message, "workspace.diverged") && has_msg(&res[0].message, "workspace.fastForwarded"), "{res:?}");
        assert_eq!(rev(&r, "main"), new);
    }

    /// A cancelled Pull All: the hanging fetch is stopped, killed when its helper ignores SIGTERM,
    /// and the checkouts left are skipped as cancelled rather than failed.
    #[cfg(unix)]
    #[test]
    fn cancelled_pull_all_stops_the_fetch_and_skips_the_rest() {
        let r = TempDir::repo("cancel-pull-all");
        let hang = hanging_remote(&r, true);
        let path = r.to_string_lossy().into_owned();
        let groups = vec![PullGroup { repo: path.clone(), worktrees: vec![format!("{path}-wt")], branches: true }];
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
    }

    #[test]
    fn workspace_fetch_and_pull_all() {
        // the clones of `bare`, side by side
        let root = TempDir::empty("bulk");
        let bare = TempDir::bare("bulk-remote");
        let url = bare.text();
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
        let head = |d: &Path| rev(d, "HEAD");

        // the upstream history: main and a feature branch
        let seed = TempDir::repo("bulk-seed");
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
        let no_remote = TempDir::repo("bulk-noremote");
        commit_file(&no_remote, "x.txt", "x\n");
        let broken = clone("broken");
        sh(&broken, &["remote", "set-url", "origin", &root.join("missing.git").to_string_lossy()]);

        // new upstream commits on both branches
        commit_file(&seed, "a.txt", "two\n");
        sh(&seed, &["push", "-q", "origin", "main", "main:feature"]);
        let tip = head(&seed);

        let s = |p: &Path| p.to_string_lossy().into_owned();
        let paths = vec![s(&ff), s(&diverged), s(&no_remote), s(&broken)];
        let calls = Mutex::new(Vec::new());
        let res = fetch_all(&paths, |r| calls.lock().unwrap().push(r.path.clone()));
        let outcomes: Vec<&str> = res.iter().map(|r| r.outcome.as_str()).collect();
        assert_eq!(outcomes, ["fetched", "fetched", "skipped", "error"], "{res:?}");
        assert_eq!(res[2].message, msg!("workspace.noRemotes"));
        assert_eq!(calls.lock().unwrap().len(), 4);
        // fetched, not merged
        assert_eq!(rev(&ff, "origin/main"), tip);
        assert_ne!(head(&ff), tip);

        let group = |p: &Path, wts: &[&Path]| PullGroup { repo: s(p), worktrees: wts.iter().map(|w| s(w)).collect(), branches: false };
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
