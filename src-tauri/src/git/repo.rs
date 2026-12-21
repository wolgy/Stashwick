//! A checkout's git dirs, what is in progress in it, and the questions about it that several
//! features ask (the current branch, whether one commit contains another…).

use super::finish::pending_squash;
use super::*;

str_enum!(
    /// What is in progress in a checkout (repo_state); `None`: nothing.
    #[derive(Default)]
    StateKind { #[default] None = "", Merging = "merging", Rebasing = "rebasing", CherryPicking = "cherry-picking", Reverting = "reverting" }
);

impl StateKind {
    pub fn in_progress(self) -> bool {
        self != StateKind::None
    }
    /// The operation's name as a message, for the `op` parameter of others: Merging → "merge".
    pub fn op(self) -> String {
        match self {
            StateKind::None => String::new(),
            StateKind::Merging => msg!("op.merge"),
            StateKind::Rebasing => msg!("op.rebase"),
            StateKind::CherryPicking => msg!("op.cherryPick"),
            StateKind::Reverting => msg!("op.revert"),
        }
    }
}

pub fn toplevel(path: &Path) -> R<String> {
    let s = run_s(path, &["rev-parse", "--show-toplevel"]).map_err(|_| msg!("repo.notInRepo", path = path.display().to_string()))?;
    Ok(s.trim().to_string())
}

/// Where a checkout keeps its git data.
#[derive(Debug, Clone, PartialEq)]
pub struct Dirs {
    /// its own git dir (`.git`, or `<common>/worktrees/<name>` for a linked worktree)
    pub git_dir: PathBuf,
    /// the shared git dir (refs, config, the list of linked worktrees)
    pub common_dir: PathBuf,
    /// a linked worktree (not the main working tree)
    pub linked: bool,
}

/// `dirs` per checkout path, valid while `<path>/.git` still leads to the same git dir.
static DIRS: LazyLock<Mutex<HashMap<PathBuf, Dirs>>> = LazyLock::new(Default::default);

/// The checkout's git dirs: one `git rev-parse` the first time, then from the cache.
pub fn dirs(repo: &Path) -> R<Dirs> {
    if let Some(d) = lock(&DIRS).get(repo).filter(|d| dot_git_leads_to(repo, &d.git_dir)).cloned() {
        return Ok(d);
    }
    // (`--path-format=absolute` would need git 2.31: the common dir may be relative to `repo`)
    let out = run_s(repo, &["rev-parse", "--absolute-git-dir", "--git-common-dir"])?;
    let mut l = out.lines();
    let (Some(gd), Some(common)) = (l.next(), l.next()) else {
        return Err(msg!("repo.noGitDir", path = repo.display().to_string()));
    };
    let (git_dir, common_dir) = (PathBuf::from(gd), repo.join(common));
    let d = Dirs { linked: canonical(&git_dir) != canonical(&common_dir), git_dir, common_dir };
    lock(&DIRS).insert(repo.to_path_buf(), d.clone());
    Ok(d)
}

/// Is `<repo>/.git` the folder `git_dir`, or a file pointing to it (linked worktree, submodule)?
/// False when it is missing, e.g. for a subfolder of a working tree (no caching for those).
fn dot_git_leads_to(repo: &Path, git_dir: &Path) -> bool {
    let dot = repo.join(".git");
    let target = if dot.is_dir() {
        dot
    } else {
        let Some(gd) = std::fs::read_to_string(&dot).ok().and_then(|s| s.strip_prefix("gitdir:").map(|g| g.trim().to_string())) else {
            return false;
        };
        repo.join(gd)
    };
    matches!((std::fs::canonicalize(target), std::fs::canonicalize(git_dir)), (Ok(a), Ok(b)) if a == b)
}

pub fn git_dir(repo: &Path) -> R<PathBuf> {
    Ok(dirs(repo)?.git_dir)
}

pub(super) fn has_head(repo: &Path) -> bool {
    run(repo, &["rev-parse", "--verify", "-q", "HEAD"]).is_ok()
}

/// Whether the index holds unmerged entries (a merge, pick or pop stopped on conflicts).
pub(super) fn has_conflicts(repo: &Path) -> R<bool> {
    Ok(!run(repo, &["ls-files", "-u"])?.is_empty())
}

/// Whether the index matches HEAD: nothing is staged, a commit now would be empty.
pub(super) fn nothing_staged(repo: &Path) -> R<bool> {
    Ok(run_full(repo, &["diff", "--cached", "--quiet"], None)?.ok)
}

/// Run `checkout` (a `git checkout` in `repo`). One that switched and then failed, because a
/// post-checkout hook exited non-zero (Git LFS's hook without git-lfs installed), counts as checked
/// out: git can't undo the switch, so reporting a failure would hide that the branch changed.
/// Its error comes back as the output. HEAD's file (`ref: refs/heads/x`, or a hash when detached)
/// tells whether it switched.
pub(super) fn run_checkout(repo: &Path, checkout: impl FnOnce() -> R<String>) -> R<String> {
    let head_file = git_dir(repo)?.join("HEAD");
    let head = || std::fs::read_to_string(&head_file).ok();
    let before = head();
    checkout().or_else(|e| if head() != before { Ok(e) } else { Err(e) })
}

pub(super) fn has_branch(repo: &Path, name: &str) -> bool {
    run(repo, &["rev-parse", "--verify", "-q", &format!("refs/heads/{name}")]).is_ok()
}

/// The current branch's short name; None when HEAD is detached.
pub(super) fn current_branch(repo: &Path) -> Option<String> {
    run_s(repo, &["symbolic-ref", "--short", "-q", "HEAD"]).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// Files `git status` lists: tracked changes, plus untracked files with `untracked`.
pub(super) fn changed_count(repo: &Path, untracked: bool) -> R<usize> {
    let mode = if untracked { "--untracked-files=normal" } else { "--untracked-files=no" };
    let raw = run(repo, &["status", "--porcelain", "-z", mode])?;
    let mut recs = raw.split(|b| *b == 0).filter(|r| !r.is_empty());
    let mut n = 0;
    while let Some(r) = recs.next() {
        n += 1;
        if matches!(r.first(), Some(b'R' | b'C')) {
            recs.next(); // the old path of a rename / copy
        }
    }
    Ok(n)
}

/// Whether commit `a` is in the history of `b` (or is `b`).
pub(super) fn is_ancestor(repo: &Path, a: &str, b: &str) -> R<bool> {
    Ok(run_full(repo, &["merge-base", "--is-ancestor", a, b], None)?.ok)
}

/// The parents of commit `hash` (none for a root commit).
pub(super) fn commit_parents(repo: &Path, hash: &str) -> R<Vec<String>> {
    let s = run_s(repo, &["rev-list", "--parents", "-n", "1", hash])?;
    Ok(s.split_whitespace().skip(1).map(String::from).collect())
}

/// `branch.<branch>.<key>` from the config (None when unset or empty).
pub(super) fn branch_config(repo: &Path, branch: &str, key: &str) -> Option<String> {
    run_s(repo, &["config", "--get", &format!("branch.{branch}.{key}")]).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// Commits only on the left and only on the right of `range` (`A...B`).
pub(super) fn left_right(repo: &Path, range: &str) -> R<(usize, usize)> {
    let counts = run_s(repo, &["rev-list", "--left-right", "--count", range])?;
    let mut n = counts.split_whitespace().map(|x| x.parse::<usize>().unwrap_or(0));
    Ok((n.next().unwrap_or(0), n.next().unwrap_or(0)))
}

/// Which of `paths` (relative to `repo`; a folder with a trailing `/`) git ignores, as given.
pub fn check_ignore<S: AsRef<str>>(repo: &Path, paths: &[S]) -> R<HashSet<String>> {
    let input: Vec<u8> = paths.iter().flat_map(|p| format!("{}\0", p.as_ref()).into_bytes()).collect();
    // exit code 1 = nothing ignored
    let o = run_full(repo, &["check-ignore", "-z", "--stdin"], Some(input))?;
    Ok(o.stdout.split(|b| *b == 0).filter(|s| !s.is_empty()).map(|s| String::from_utf8_lossy(s).into_owned()).collect())
}

#[derive(Serialize, Debug, Clone, Default)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct RepoState {
    pub kind: StateKind,
    pub detail: Option<String>,
    pub ours_label: String,
    pub theirs_label: String,
}

pub fn repo_state(repo: &Path) -> R<RepoState> {
    Ok(repo_state_in(&git_dir(repo)?))
}

/// The state of the checkout whose git dir is `gd`.
pub(super) fn repo_state_in(gd: &Path) -> RepoState {
    let read = |p: &str| std::fs::read_to_string(gd.join(p)).ok().map(|s| s.trim().to_string());
    let branch = |s: String| s.trim_start_matches("refs/heads/").to_string();
    let mut st = RepoState { ours_label: msg!("repo.oursHead"), theirs_label: msg!("repo.theirs"), ..Default::default() };
    for dir in ["rebase-merge", "rebase-apply"] {
        if gd.join(dir).is_dir() && (dir == "rebase-merge" || !gd.join(dir).join("applying").exists()) {
            st.kind = StateKind::Rebasing;
            let head = read(&format!("{dir}/head-name")).map(branch).unwrap_or_else(|| msg!("repo.detached"));
            let onto = read(&format!("{dir}/onto")).map(|s| short(&s).to_string()).unwrap_or_default();
            let (n, e) = if dir == "rebase-merge" {
                (read("rebase-merge/msgnum"), read("rebase-merge/end"))
            } else {
                (read("rebase-apply/next"), read("rebase-apply/last"))
            };
            // an `edit` line stopped it (git writes `amend` with the commit to amend)
            let edit = read("rebase-merge/amend").filter(|_| dir == "rebase-merge").map(|h| short(&h).to_string());
            st.detail = Some(match ((n, e), edit) {
                ((Some(step), Some(total)), Some(commit)) => {
                    msg!("repo.rebasingStepEdit", head = head, onto = onto, step = step, total = total, commit = commit)
                }
                ((Some(step), Some(total)), None) => msg!("repo.rebasingStep", head = head, onto = onto, step = step, total = total),
                (_, Some(commit)) => msg!("repo.rebasingEdit", head = head, onto = onto, commit = commit),
                (_, None) => msg!("repo.rebasing", head = head, onto = onto),
            });
            st.ours_label = msg!("repo.oursUpstream");
            st.theirs_label = msg!("repo.yoursOf", name = head);
            return st;
        }
    }
    if gd.join("MERGE_HEAD").exists() {
        st.kind = StateKind::Merging;
        let msg = read("MERGE_MSG").and_then(|m| m.lines().next().map(|s| s.to_string()));
        st.detail = msg.clone();
        let theirs = msg.as_deref().and_then(|m| m.split('\'').nth(1)).map(|s| s.to_string()).unwrap_or_else(|| msg!("repo.mergedBranch"));
        st.theirs_label = msg!("repo.theirsOf", name = theirs);
    } else if gd.join("CHERRY_PICK_HEAD").exists() {
        st.kind = StateKind::CherryPicking;
        let h = read("CHERRY_PICK_HEAD").unwrap_or_default();
        st.detail = Some(msg!("repo.cherryPicking", commit = short(&h)));
        st.theirs_label = msg!("repo.theirsCherryPick");
    } else if gd.join("REVERT_HEAD").exists() {
        st.kind = StateKind::Reverting;
        let h = read("REVERT_HEAD").unwrap_or_default();
        st.detail = Some(msg!("repo.reverting", commit = short(&h)));
        st.theirs_label = msg!("repo.theirsRevert");
    } else if let Some((b, t)) = pending_squash(gd) {
        // shown as a merge: Continue commits with the prepared message, Abort resets (see sequencer)
        st.kind = StateKind::Merging;
        st.detail = Some(msg!("repo.squashPending", branch = b, target = t));
        st.theirs_label = msg!("repo.theirsOf", name = b);
    }
    st
}
