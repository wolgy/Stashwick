//! Finish Worktree / Finish Branch: land a checkout's branch on its target branch.

use super::base::local_base;
use super::compare::resolve_commit;
use super::protect::ensure_rebase_keeps_protected;
use super::repo::{changed_count, current_branch, has_conflicts, is_ancestor, left_right, nothing_staged, run_checkout};
use super::*;

str_enum!(
    /// Finish Worktree: how the worktree's branch lands on the target.
    #[derive(Default)]
    FinishMethod { #[default] Merge = "merge", Squash = "squash", Rebase = "rebase" }
);

//
// Land a linked worktree's branch B on a target branch T (by default the local base branch); the
// frontend then removes the worktree, deletes B and pushes T as chosen. `finish_plan` checks
// everything first (read-only), `finish_worktree` checks again under the locks and integrates:
// - "merge": `git merge [--no-ff] B` in T's checkout
// - "squash": `git merge --squash B` in T's checkout, committed as one commit with the given message
// - "rebase": `git rebase T` in the worktree, then T is fast-forwarded to B
// T is updated in the worktree that has it checked out (main or linked; it must be clean). When no
// worktree has T, a fast-forward (rebase, or a merge without --no-ff that can fast-forward) moves
// the ref with `update-ref <new> <old>` (refused if T moved meanwhile) without touching any
// checkout; a merge or squash commit needs a checkout, so T is checked out in the main worktree,
// which must be clean (the dialog says so first). A conflict stops there: that checkout is left in
// its merge / rebase state for the banner and the resolver, and nothing else is done.
//
// The main worktree can be finished too ("Finish Branch" in the UI, `FinishPlan::is_main`). It is
// not removed: it is switched to T instead, so that B can be deleted. When another worktree has T,
// git can't check it out twice: T is updated there and the main worktree stays on B, which is kept.

/// Written next to SQUASH_MSG (`<branch>\n<target>`) when a squash merge started by Finish
/// Worktree stops (conflicts or a failing commit hook): repo_state shows it as a merge and the
/// banner's Continue commits it with the prepared message, Abort resets it.
pub(crate) const SQUASH_MARKER: &str = "stashwick-squash";

/// A squash merge Finish Worktree left for the banner: its branch and target.
pub(super) fn pending_squash(git_dir: &Path) -> Option<(String, String)> {
    if git_dir.join("MERGE_HEAD").exists() || !git_dir.join("SQUASH_MSG").exists() {
        return None;
    }
    let m = std::fs::read_to_string(git_dir.join(SQUASH_MARKER)).ok()?;
    let mut l = m.lines();
    Some((
        l.next().map(String::from).unwrap_or_else(|| msg!("finish.theBranch")),
        l.next().map(String::from).unwrap_or_else(|| msg!("finish.theTarget")),
    ))
}

/// Leave a stopped squash merge of `branch` into `target` for the banner: Continue commits it with
/// `message` (SQUASH_MSG; MERGE_MSG would win over it), Abort resets it (end_pending_squash).
pub(super) fn leave_pending_squash(git_dir: &Path, branch: &str, target: &str, message: &str) -> R<()> {
    std::fs::write(git_dir.join("SQUASH_MSG"), format!("{}\n", message.trim_end())).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(git_dir.join("MERGE_MSG"));
    std::fs::write(git_dir.join(SQUASH_MARKER), format!("{branch}\n{target}\n")).map_err(|e| e.to_string())
}

/// The banner's Continue / Abort for a pending squash (it has no MERGE_HEAD, so `merge --abort`
/// doesn't know it): commit with SQUASH_MSG, or reset like `merge --abort` would. None when there
/// is no pending squash.
pub(super) fn end_pending_squash(repo: &Path, action: SequencerAction) -> R<Option<R<String>>> {
    let gd = git_dir(repo)?;
    if pending_squash(&gd).is_none() {
        return Ok(None);
    }
    let res = match action {
        SequencerAction::Abort => run_op(repo, &["reset", "--merge"]),
        SequencerAction::Continue => run_op(repo, &["commit", "--no-edit"]),
        SequencerAction::Skip => Err(msg!("branches.mergeNoSkip")),
    };
    if res.is_ok() {
        let _ = std::fs::remove_file(gd.join(SQUASH_MARKER));
    }
    Ok(Some(res))
}

/// How `squash_merge` ended; each with git's output (or error).
pub(super) enum Squashed {
    /// committed as one commit
    Committed(String),
    /// the branch brought no changes: nothing to commit
    Empty(String),
    /// stopped on conflicts or a commit hook refusing, and left for the banner
    Stopped(String),
    /// the merge failed without conflicts: nothing changed
    Failed(String),
}

/// Squash-merge `branch` into `target`, which is checked out in `repo`: `git merge --squash`, then
/// one commit with `message`. One that stops is left for the banner (leave_pending_squash). Merge
/// and Finish Worktree both land here; `run` runs a git command in `repo` (Finish logs them).
pub(super) fn squash_merge(
    repo: &Path,
    branch: &str,
    target: &str,
    message: &str,
    mut run: impl FnMut(&[&str], Option<&str>) -> R<String>,
) -> R<Squashed> {
    let gd = git_dir(repo)?;
    let _ = std::fs::remove_file(gd.join(SQUASH_MARKER)); // a leftover from an earlier squash
    let merged = run(&["merge", "--squash", branch], None);
    if has_conflicts(repo)? {
        leave_pending_squash(&gd, branch, target, message)?;
        return Ok(Squashed::Stopped(merged.err().unwrap_or_default()));
    }
    let merged = match merged {
        Ok(out) => out,
        Err(e) => return Ok(Squashed::Failed(e)),
    };
    if nothing_staged(repo)? {
        let _ = std::fs::remove_file(gd.join("SQUASH_MSG"));
        return Ok(Squashed::Empty(merged));
    }
    // "whitespace", not "strip": with no editor involved, strip would delete every line starting
    // with '#' (e.g. "#123 Fix crash")
    match run(&["commit", "--cleanup=whitespace", "-F", "-"], Some(message)) {
        Ok(out) => Ok(Squashed::Committed(out)),
        Err(e) => {
            leave_pending_squash(&gd, branch, target, message)?;
            Ok(Squashed::Stopped(e))
        }
    }
}

#[derive(Serialize, Debug, Clone, Default)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct FinishPlan {
    pub worktree: String,
    /// the main working tree (None for a bare repository)
    pub main: Option<String>,
    /// `worktree` is the main working tree: it is switched to the target instead of removed
    pub is_main: bool,
    /// the worktree's branch (None when detached)
    pub branch: Option<String>,
    /// the default target: the local branch of the base branch
    pub base: Option<String>,
    /// the target the rest is about (the one asked for, else `base`)
    pub target: Option<String>,
    /// local branch names, to pick another target
    pub branches: Vec<String>,
    /// the worktree that has the target checked out
    pub target_checkout: Option<String>,
    /// the main worktree's branch, when the target isn't checked out anywhere
    pub main_branch: Option<String>,
    /// commits on the branch that the target doesn't have, and the other way round
    pub ahead: usize,
    pub behind: usize,
    /// subjects of the `ahead` commits, oldest first
    pub subjects: Vec<String>,
    /// the worktree has uncommitted files; untracked ones count only in a linked worktree, whose
    /// folder is removed
    pub dirty: bool,
    pub locked: bool,
    /// why the worktree can't be finished now (uncommitted changes, detached…)
    pub problems: Vec<String>,
    /// why it can't go into this target now (unknown, the branch itself, its checkout is busy…)
    pub target_problems: Vec<String>,
    /// when the target isn't checked out anywhere: why the main worktree can't check it out
    /// (matters only for a merge commit or a squash; with `is_main`, `problems` has it)
    pub main_problem: Option<String>,
    /// per method: the target isn't checked out anywhere and the method makes a new commit, so
    /// finish_worktree checks it out in the main worktree first (the dialog says so)
    pub main_checkout: FinishCheckouts,
}

/// `FinishPlan::main_checkout` for each method (a merge with and without --no-ff).
#[derive(Serialize, Debug, Clone, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct FinishCheckouts {
    pub merge: bool,
    pub merge_no_ff: bool,
    pub squash: bool,
    pub rebase: bool,
}

/// Finishing with `method` only moves the target to the branch (rebase, or a merge that can
/// fast-forward), so it needs no checkout of the target.
fn finish_fast_forward(plan: &FinishPlan, method: FinishMethod, no_ff: bool) -> bool {
    method == FinishMethod::Rebase || (method == FinishMethod::Merge && !no_ff && plan.behind == 0)
}

fn finish_main_checkout(plan: &FinishPlan, method: FinishMethod, no_ff: bool) -> bool {
    plan.target_checkout.is_none() && plan.ahead > 0 && !finish_fast_forward(plan, method, no_ff)
}

/// Why a checkout can't take a merge now: an operation in progress or changes to tracked files.
/// Untracked files are fine: git itself refuses a merge that would overwrite one.
enum Busy {
    /// the operation's word ("merge", "rebase"…)
    InProgress(String),
    /// the number of changed files
    Dirty(usize),
}

fn checkout_problem(repo: &Path) -> R<Option<Busy>> {
    let st = repo_state(repo)?;
    if st.kind.in_progress() {
        return Ok(Some(Busy::InProgress(st.kind.op())));
    }
    let n = changed_count(repo, false)?;
    Ok((n > 0).then_some(Busy::Dirty(n)))
}

/// Everything Finish Worktree needs to know about worktree `wt` and target `target` (None = the base).
pub fn finish_plan(wt: &Path, target: Option<&str>) -> R<FinishPlan> {
    let wts = worktree_list(wt)?;
    let is_main = !dirs(wt)?.linked;
    let worktree = wt.to_string_lossy().into_owned();
    let mut p = FinishPlan {
        // not from the list when it is `wt` itself: in a submodule git lists its git dir there
        main: if is_main { Some(worktree.clone()) } else { wts.iter().find(|w| w.main && !w.bare).map(|w| w.path.clone()) },
        is_main,
        worktree,
        branch: current_branch(wt),
        base: local_base(wt),
        branches: run_s(wt, &["for-each-ref", "--format=%(refname:short)", "refs/heads"])?.lines().map(String::from).collect(),
        locked: wts.iter().any(|w| w.current && w.locked.is_some()),
        ..Default::default()
    };
    p.target = target.map(str::trim).filter(|t| !t.is_empty()).map(String::from).or_else(|| p.base.clone());
    if p.branch.is_none() {
        p.problems.push(msg!("finish.detached"));
    }
    let st = repo_state(wt)?;
    if st.kind.in_progress() {
        p.problems.push(msg!("finish.inProgress", op = st.kind.op()));
    }
    let n = changed_count(wt, !is_main)?;
    if n > 0 {
        p.dirty = true;
        p.problems.push(msg!("finish.dirty", count = n));
    }
    let Some(t) = p.target.clone() else {
        p.target_problems.push(msg!("finish.noTarget"));
        return Ok(p);
    };
    if t.starts_with('-') || !p.branches.contains(&t) {
        p.target_problems.push(msg!("finish.noSuchTarget", target = t));
        return Ok(p);
    }
    if let Some(b) = &p.branch {
        if *b == t {
            p.target_problems.push(msg!("finish.targetIsBranch", target = t));
        } else {
            (p.behind, p.ahead) = left_right(wt, &format!("refs/heads/{t}...refs/heads/{b}"))?;
            p.subjects = incoming_subjects(wt, &format!("refs/heads/{t}"), &format!("refs/heads/{b}"))?;
        }
    }
    match wts.iter().find(|w| w.branch.as_deref() == Some(t.as_str()) && !w.bare) {
        Some(w) if w.prunable.is_some() => {
            p.target_problems.push(msg!("finish.targetFolderMissing", target = t, path = w.path));
        }
        Some(w) => {
            p.target_checkout = Some(w.path.clone());
            p.target_problems.extend(checkout_problem(Path::new(&w.path))?.map(|why| match why {
                Busy::InProgress(op) => msg!("finish.targetInProgress", target = t, path = w.path, op = op),
                Busy::Dirty(n) => msg!("finish.targetDirty", target = t, path = w.path, count = n),
            }));
        }
        // `branch` and `problems` already tell about this checkout
        None if is_main => p.main_branch = p.branch.clone(),
        None => {
            p.main_branch = p.main.as_deref().and_then(|m| current_branch(Path::new(m)));
            p.main_problem = match &p.main {
                None => Some(msg!("finish.noMain")),
                Some(m) => checkout_problem(Path::new(m))?.map(|why| match why {
                    Busy::InProgress(op) => msg!("finish.mainInProgress", path = m, op = op),
                    Busy::Dirty(n) => msg!("finish.mainDirty", path = m, count = n),
                }),
            };
        }
    }
    p.main_checkout = FinishCheckouts {
        merge: finish_main_checkout(&p, FinishMethod::Merge, false),
        merge_no_ff: finish_main_checkout(&p, FinishMethod::Merge, true),
        squash: finish_main_checkout(&p, FinishMethod::Squash, false),
        rebase: finish_main_checkout(&p, FinishMethod::Rebase, false),
    };
    Ok(p)
}

/// The checkouts `finish_worktree` may change, to lock them first (see `with_repo_locks`).
pub fn finish_paths(wt: &Path, target: &str) -> Vec<String> {
    let mut v = vec![wt.to_string_lossy().into_owned()];
    for w in worktree_list(wt).unwrap_or_default() {
        if (w.main && !w.bare) || w.branch.as_deref() == Some(target) {
            v.push(w.path);
        }
    }
    v
}

#[derive(Serialize, Debug, Clone, Default)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct FinishResult {
    /// each git command run, where, and its output
    pub log: String,
    /// the checkout left mid-merge / mid-rebase (conflicts, or the squash commit failed); nothing else was done
    pub stopped: Option<String>,
    /// the worktree that has the target checked out now (None: only the ref was moved)
    pub checkout: Option<String>,
}

/// Runs git commands for Finish Worktree and keeps a log of them.
#[derive(Default)]
struct Steps {
    log: String,
}

impl Steps {
    fn run(&mut self, repo: &Path, args: &[&str], input: Option<&str>) -> R<String> {
        self.log.push_str(&format!("$ git {}    ({})\n", args.join(" "), repo.display()));
        let res = run_op_in(repo, args, input.map(|s| s.as_bytes().to_vec()));
        let out = match &res {
            Ok(o) | Err(o) => o.trim(),
        };
        if !out.is_empty() {
            self.log.push_str(out);
            self.log.push('\n');
        }
        res
    }
    fn note(&mut self, s: &str) {
        self.log.push_str(&format!("# {s}\n"));
    }
    /// the error to return: the log so far (it ends with git's message)
    fn fail(&self) -> String {
        self.log.trim_end().to_string()
    }
    /// `run`, failing with the log so far
    fn must(&mut self, repo: &Path, args: &[&str], input: Option<&str>) -> R<String> {
        self.run(repo, args, input).map_err(|_| self.fail())
    }
}

/// Integrate the worktree's branch into `target` with `method` ("merge", "squash", "rebase"); see above.
pub fn finish_worktree(wt: &Path, target: &str, method: FinishMethod, no_ff: bool, message: &str) -> R<FinishResult> {
    let mut s = Steps::default();
    let mut res = finish_steps(&mut s, wt, target, method, no_ff, message)?;
    // the main worktree ends up on the target, unless another worktree has it; after a fast-forward
    // both branches are at the same commit, so no file changes
    if res.checkout.is_none() && res.stopped.is_none() && !dirs(wt)?.linked {
        res.checkout = Some(switch_to(&mut s, wt, target.trim())?);
    }
    res.log = s.log;
    Ok(res)
}

/// Check out `branch` in `repo`; returns `repo` as text.
fn switch_to(s: &mut Steps, repo: &Path, branch: &str) -> R<String> {
    run_checkout(repo, || s.run(repo, &["checkout", branch, "--"], None)).map_err(|_| s.fail())?;
    Ok(repo.to_string_lossy().into_owned())
}

/// `finish_worktree` without the log, which `s` keeps.
fn finish_steps(s: &mut Steps, wt: &Path, target: &str, method: FinishMethod, no_ff: bool, message: &str) -> R<FinishResult> {
    let plan = finish_plan(wt, Some(target))?;
    if !plan.problems.is_empty() || !plan.target_problems.is_empty() {
        return Err([plan.problems.as_slice(), &plan.target_problems].concat().join("\n"));
    }
    let (Some(b), Some(t)) = (plan.branch.clone(), plan.target.clone()) else {
        return Err(msg!("finish.noBranchOrTarget"));
    };
    let mut res = FinishResult { checkout: plan.target_checkout.clone(), ..Default::default() };
    if plan.ahead == 0 {
        s.note(&msg!("finish.nothingToMerge", target = t, branch = b));
        return Ok(res);
    }
    if method == FinishMethod::Squash && message.trim().is_empty() {
        return Err(msg!("rebase.emptyMessage"));
    }
    if method == FinishMethod::Rebase {
        if plan.behind == 0 {
            s.note(&msg!("finish.noRebaseNeeded", branch = b, target = t));
        } else {
            // nothing done yet: refused before the rebase, the worktree and target stay as they are
            ensure_rebase_keeps_protected(wt, &t)?;
            if s.run(wt, &["rebase", &t], None).is_err() {
                if repo_state(wt)?.kind == StateKind::Rebasing {
                    res.stopped = Some(wt.to_string_lossy().into_owned());
                    return Ok(res);
                }
                return Err(s.fail());
            }
        }
    }
    if res.checkout.is_none() && !finish_fast_forward(&plan, method, no_ff) {
        let Some(main) = plan.main.clone().filter(|_| plan.main_problem.is_none()) else {
            let why = plan.main_problem.unwrap_or_default();
            return Err(msg!("finish.cantCheckOut", target = t, reason = why));
        };
        s.note(&msg!("finish.checkingOutInMain", target = t));
        res.checkout = Some(switch_to(s, Path::new(&main), &t)?);
    }
    let Some(c) = res.checkout.clone() else {
        // nobody has the target checked out: move the ref, if it is still where it was
        let new = resolve_commit(wt, &format!("refs/heads/{b}"))?;
        let old = resolve_commit(wt, &format!("refs/heads/{t}"))?;
        if !is_ancestor(wt, &old, &new)? {
            return Err(msg!("finish.cantFastForward", target = t, branch = b));
        }
        s.note(&msg!("finish.fastForwardingRef", target = t));
        let msg = format!("finish worktree: fast-forward to {b}");
        s.must(wt, &["update-ref", "-m", &msg, &format!("refs/heads/{t}"), &new, &old], None)?;
        s.note(&msg!("finish.nowAt", target = t, commit = short(&new)));
        return Ok(res);
    };
    let c = Path::new(&c);
    match land(s, c, &b, &t, method, no_ff, message) {
        Ok(stopped) => res.stopped = res.checkout.clone().filter(|_| stopped),
        Err(e) => {
            // nothing landed: a main worktree switched to the target goes back to its branch
            if let (None, Some(before)) = (&plan.target_checkout, &plan.main_branch) {
                let _ = switch_to(s, c, before);
            }
            return Err(e);
        }
    }
    Ok(res)
}

/// Merge `b` into `t`, which is checked out in `c`. Ok(true): it stopped there, for the banner.
fn land(s: &mut Steps, c: &Path, b: &str, t: &str, method: FinishMethod, no_ff: bool, message: &str) -> R<bool> {
    match method {
        FinishMethod::Rebase => s.must(c, &["merge", "--ff-only", b], None).map(|_| false),
        FinishMethod::Merge => {
            let mut args = vec!["merge", "--no-edit"];
            if no_ff {
                args.push("--no-ff");
            }
            args.push(b);
            if s.run(c, &args, None).is_ok() {
                return Ok(false);
            }
            if repo_state(c)?.kind != StateKind::Merging { Err(s.fail()) } else { Ok(true) }
        }
        FinishMethod::Squash => match squash_merge(c, b, t, message, |args, input| s.run(c, args, input))? {
            Squashed::Committed(_) => Ok(false),
            Squashed::Empty(_) => {
                s.note(&msg!("finish.nothingToCommit", target = t, branch = b));
                Ok(false)
            }
            Squashed::Stopped(_) => Ok(true),
            Squashed::Failed(_) => Err(s.fail()),
        },
    }
}

/// Delete the finished branch (after its worktree was removed or switched to `target`). After a
/// merge or fast-forward it must be merged into `target`; git's own `-d` check uses the branch's
/// upstream when it has one (e.g. pushed before a rebase), so `-D` is used when `-d` refuses a
/// branch that `target` contains. After a squash the branch's commits are not in `target`, so it needs `-D`.
pub fn finish_delete_branch(repo: &Path, branch: &str, target: &str, squashed: bool) -> R<String> {
    not_option("branch", branch)?;
    not_option("target", target)?;
    if squashed {
        return run_op(repo, &["branch", "-D", "--", branch]);
    }
    if !is_ancestor(repo, &format!("refs/heads/{branch}"), &format!("refs/heads/{target}"))? {
        return Err(msg!("finish.notMergedKept", branch = branch, target = target));
    }
    match run_op(repo, &["branch", "-d", "--", branch]) {
        Ok(o) => Ok(o),
        Err(e) => run_op(repo, &["branch", "-D", "--", branch])
            .map(|o| join_output(&[e, msg!("finish.forceDeleted", branch = branch, target = target), o])),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::test_util::*;
    use crate::i18n::has_msg;
    use std::fs;

    fn all_problems(p: &FinishPlan) -> Vec<String> {
        [p.problems.as_slice(), &p.target_problems].concat()
    }

    /// The number of parents of the commit `x` names.
    fn parents(r: &Path, x: &str) -> usize {
        commit_parents(r, &rev(r, x)).unwrap().len()
    }

    #[test]
    fn finish_worktree_merge() {
        let (r, wt, wts) = finish_setup("finish-merge");
        commit_with(&r, &[("b.txt", "b main\n")], "m1");
        let p = finish_plan(&wt, None).unwrap();
        assert!(all_problems(&p).is_empty(), "{:?}", all_problems(&p));
        assert_eq!((p.branch.as_deref(), p.base.as_deref(), p.target.as_deref()), (Some("agent"), Some("main"), Some("main")));
        assert_eq!((p.ahead, p.behind, p.subjects.clone()), (2, 1, vec!["a1".to_string(), "a2".to_string()]));
        assert!(same_path(p.target_checkout.as_deref().unwrap(), &r.to_string_lossy()));
        // checked out in the main worktree already: no method checks it out
        assert_eq!(p.main_checkout, FinishCheckouts::default());
        let res = finish_worktree(&wt, "main", FinishMethod::Merge, true, "").unwrap();
        assert!(res.stopped.is_none(), "{}", res.log);
        assert!(res.log.contains("git merge --no-edit --no-ff agent"), "{}", res.log);
        assert_eq!(parents(&r, "main"), 2);
        assert_eq!(fs::read_to_string(r.join("a.txt")).unwrap(), "a agent\n");
        // then the frontend removes the worktree and deletes the branch (-d: it is merged)
        worktree_action(&r, WorktreeAction::Remove, &wts, "").unwrap();
        finish_delete_branch(&r, "agent", "main", false).unwrap();
        assert!(run(&r, &["rev-parse", "--verify", "-q", "refs/heads/agent"]).is_err());
        assert!(!wt.exists());

        // without --no-ff main just moves when it can; with it there is a merge commit anyway
        let (r, wt, _) = finish_setup("finish-merge-ff");
        let res = finish_worktree(&wt, "main", FinishMethod::Merge, false, "").unwrap();
        assert!(res.stopped.is_none());
        assert_eq!(rev(&r, "main"), rev(&wt, "HEAD"));
        commit_with(&wt, &[("n.txt", "n2\n")], "a3");
        finish_worktree(&wt, "main", FinishMethod::Merge, true, "").unwrap();
        assert_eq!(parents(&r, "main"), 2);
        // nothing left to merge: no-op, still fine to clean up
        let again = finish_worktree(&wt, "main", FinishMethod::Merge, true, "").unwrap();
        assert!(again.log.contains(&msg!("finish.nothingToMerge", target = "main", branch = "agent")), "{}", again.log);
        assert!(has_msg(&finish_worktree(&wt, "main", FinishMethod::Squash, false, "").unwrap().log, "finish.nothingToMerge"));
        assert!(is_ancestor(&r, "agent", "main").unwrap());
    }

    #[test]
    fn finish_worktree_squash() {
        let (r, wt, wts) = finish_setup("finish-squash");
        let main_before = rev(&r, "main");
        let msg = "Agent work\n\n* a1\n* a2";
        assert!(finish_worktree(&wt, "main", FinishMethod::Squash, false, " ").unwrap_err() == msg!("rebase.emptyMessage"));
        let res = finish_worktree(&wt, "main", FinishMethod::Squash, false, msg).unwrap();
        assert!(res.stopped.is_none(), "{}", res.log);
        // one new commit with the message, the branch's changes, a single parent
        assert_eq!(commit_parents(&r, &rev(&r, "main")).unwrap(), [main_before]);
        assert_eq!(run_s(&r, &["log", "-1", "--format=%B"]).unwrap().trim_end(), msg);
        assert_eq!(fs::read_to_string(r.join("n.txt")).unwrap(), "n\n");
        assert!(!git_dir(&r).unwrap().join("SQUASH_MSG").exists());
        // the branch isn't merged as far as git can tell: deleting it needs -D
        worktree_action(&r, WorktreeAction::Remove, &wts, "").unwrap();
        assert!(
            finish_delete_branch(&r, "agent", "main", false).unwrap_err()
                == msg!("finish.notMergedKept", branch = "agent", target = "main")
        );
        finish_delete_branch(&r, "agent", "main", true).unwrap();
        assert!(run(&r, &["rev-parse", "--verify", "-q", "refs/heads/agent"]).is_err());
    }

    #[test]
    fn finish_worktree_rebase_then_fast_forward() {
        let (r, wt, wts) = finish_setup("finish-rebase");
        let m1 = commit_with(&r, &[("b.txt", "b main\n")], "m1");
        let res = finish_worktree(&wt, "main", FinishMethod::Rebase, false, "").unwrap();
        assert!(res.stopped.is_none(), "{}", res.log);
        assert_eq!(rev(&r, "main"), rev(&wt, "HEAD"));
        assert_eq!(subjects_of(&r), ["a2", "a1", "m1", "base"]);
        assert!(is_ancestor(&r, &m1, "main").unwrap() && parents(&r, "main") == 1);
        assert_eq!(fs::read_to_string(r.join("n.txt")).unwrap(), "n\n");
        // a rebased branch that was pushed before: -d checks the stale upstream, so -D is used
        worktree_action(&r, WorktreeAction::Remove, &wts, "").unwrap();
        sh(&r, &["remote", "add", "origin", "https://example.invalid/repo.git"]);
        sh(&r, &["update-ref", "refs/remotes/origin/agent", "refs/heads/main~3"]);
        sh(&r, &["config", "branch.agent.remote", "origin"]);
        sh(&r, &["config", "branch.agent.merge", "refs/heads/agent"]);
        let out = finish_delete_branch(&r, "agent", "main", false).unwrap();
        assert!(out.contains(&msg!("finish.forceDeleted", branch = "agent", target = "main")), "{out}");
        assert!(run(&r, &["rev-parse", "--verify", "-q", "refs/heads/agent"]).is_err());
    }

    #[test]
    fn finish_worktree_refuses_dirty_checkouts() {
        let (r, wt, _) = finish_setup("finish-dirty");
        let main_before = rev(&r, "main");
        // an untracked file in the worktree counts as uncommitted
        fs::write(wt.join("notes.txt"), "x").unwrap();
        let p = finish_plan(&wt, None).unwrap();
        assert!(p.dirty && all_problems(&p).contains(&msg!("finish.dirty", count = 1)), "{:?}", all_problems(&p));
        assert!(has_msg(&finish_worktree(&wt, "main", FinishMethod::Merge, true, "").unwrap_err(), "finish.dirty"));
        fs::remove_file(wt.join("notes.txt")).unwrap();
        // the main checkout (where main is checked out) has a modified tracked file
        fs::write(r.join("b.txt"), "local edit\n").unwrap();
        let p = finish_plan(&wt, Some("main")).unwrap();
        assert!(!p.dirty && all_problems(&p).iter().any(|e| has_msg(e, "finish.targetDirty")), "{:?}", all_problems(&p));
        assert!(finish_worktree(&wt, "main", FinishMethod::Squash, false, "m").is_err());
        // untracked files there are fine (git refuses itself if the merge would overwrite one)
        sh(&r, &["checkout", "--", "b.txt"]);
        fs::write(r.join("scratch.txt"), "x").unwrap();
        assert!(all_problems(&finish_plan(&wt, None).unwrap()).is_empty());
        assert_eq!(rev(&r, "main"), main_before);
        // other refusals: detached HEAD, the target itself, an unknown target, an operation in progress
        assert!(finish_plan(&wt, Some("nope")).unwrap().target_problems.contains(&msg!("finish.noSuchTarget", target = "nope")));
        assert!(finish_plan(&wt, Some("agent")).unwrap().target_problems.contains(&msg!("finish.targetIsBranch", target = "agent")));
        sh(&wt, &["checkout", "-q", "--detach"]);
        assert!(all_problems(&finish_plan(&wt, None).unwrap()).contains(&msg!("finish.detached")));
    }

    #[test]
    fn finish_worktree_conflicts_stop_and_keep_everything() {
        // merge: main is left merging, the worktree and branch stay
        let (r, wt, _) = finish_setup("finish-conflict");
        commit_with(&r, &[("a.txt", "a main\n")], "m1");
        let res = finish_worktree(&wt, "main", FinishMethod::Merge, true, "").unwrap();
        assert!(same_path(res.stopped.as_deref().unwrap(), &r.to_string_lossy()), "{}", res.log);
        assert_eq!(repo_state(&r).unwrap().kind, "merging");
        assert!(status(&r).unwrap().files.iter().any(|f| f.conflict));
        assert!(wt.exists() && run(&r, &["rev-parse", "--verify", "-q", "refs/heads/agent"]).is_ok());
        // busy now: a second finish is refused
        assert!(
            all_problems(&finish_plan(&wt, None).unwrap()).iter().any(|e| has_msg(e, "finish.targetInProgress") && has_msg(e, "op.merge"))
        );
        sequencer(&r, SequencerOp::Merge, SequencerAction::Abort).unwrap();

        // squash: shown as a merge with the prepared message; Abort resets, Continue commits it
        let msg = "Agent squashed";
        let res = finish_worktree(&wt, "main", FinishMethod::Squash, false, msg).unwrap();
        assert!(res.stopped.is_some(), "{}", res.log);
        let st = repo_state(&r).unwrap();
        assert!(
            st.kind == "merging" && st.detail.as_deref() == Some(msg!("repo.squashPending", branch = "agent", target = "main").as_str()),
            "{st:?}"
        );
        sequencer(&r, SequencerOp::Merge, SequencerAction::Abort).unwrap();
        assert!(repo_state(&r).unwrap().kind == StateKind::None && status(&r).unwrap().files.is_empty());
        finish_worktree(&wt, "main", FinishMethod::Squash, false, msg).unwrap();
        fs::write(r.join("a.txt"), "a resolved\n").unwrap();
        stage(&r, &["a.txt".into()]).unwrap();
        sequencer(&r, SequencerOp::Merge, SequencerAction::Continue).unwrap();
        assert_eq!(run_s(&r, &["log", "-1", "--format=%B"]).unwrap().trim_end(), msg);
        assert_eq!(parents(&r, "main"), 1);
        assert!(repo_state(&r).unwrap().kind == StateKind::None && !git_dir(&r).unwrap().join(SQUASH_MARKER).exists());

        // rebase: the worktree is left rebasing, main doesn't move
        let (r, wt, _) = finish_setup("finish-conflict-rebase");
        let m1 = commit_with(&r, &[("a.txt", "a main\n")], "m1");
        let res = finish_worktree(&wt, "main", FinishMethod::Rebase, false, "").unwrap();
        assert!(same_path(res.stopped.as_deref().unwrap(), &wt.to_string_lossy()), "{}", res.log);
        assert_eq!(repo_state(&wt).unwrap().kind, "rebasing");
        assert_eq!(rev(&r, "main"), m1);
        sequencer(&wt, SequencerOp::Rebase, SequencerAction::Abort).unwrap();
    }

    #[test]
    fn finish_worktree_target_not_checked_out() {
        // the main worktree is on another branch: a fast-forward only moves the ref
        let (r, wt, _) = finish_setup("finish-nowhere");
        sh(&r, &["checkout", "-q", "-b", "other"]);
        commit_with(&r, &[("o.txt", "o\n")], "o1");
        let other = rev(&r, "HEAD");
        fs::write(r.join("b.txt"), "dirty main checkout\n").unwrap();
        let p = finish_plan(&wt, None).unwrap();
        assert!(all_problems(&p).is_empty() && p.target_checkout.is_none(), "{:?}", all_problems(&p));
        assert_eq!(p.main_branch.as_deref(), Some("other"));
        assert!(has_msg(p.main_problem.as_deref().unwrap(), "finish.mainDirty"));
        // not checked out anywhere and main is behind: a merge can fast-forward, --no-ff and a
        // squash need the main worktree, a rebase never
        assert_eq!(p.main_checkout, FinishCheckouts { merge: false, merge_no_ff: true, squash: true, rebase: false });
        let res = finish_worktree(&wt, "main", FinishMethod::Rebase, false, "").unwrap();
        assert!(res.stopped.is_none() && res.checkout.is_none(), "{}", res.log);
        assert_eq!(rev(&r, "main"), rev(&wt, "HEAD"));
        assert_eq!((rev(&r, "HEAD"), current_branch(&r).unwrap()), (other.clone(), "other".to_string()));
        // a merge commit needs a checkout: refused while the main worktree is dirty...
        commit_with(&wt, &[("n.txt", "n2\n")], "a3");
        let e = finish_worktree(&wt, "main", FinishMethod::Merge, true, "").unwrap_err();
        // the reason (finish.mainDirty) is a message inside the message
        assert!(has_msg(&e, "finish.cantCheckOut") && e.contains("finish.mainDirty"), "{e}");
        // ...and done there once it is clean (main is checked out in it)
        sh(&r, &["checkout", "--", "b.txt"]);
        let res = finish_worktree(&wt, "main", FinishMethod::Merge, true, "").unwrap();
        assert!(same_path(res.checkout.as_deref().unwrap(), &r.to_string_lossy()), "{}", res.log);
        assert_eq!(current_branch(&r).as_deref(), Some("main"));
        assert_eq!(parents(&r, "main"), 2);
    }

    /// The main worktree on the new branch `fix`, two commits ahead of main, with an untracked file.
    fn main_setup(name: &str) -> TempDir {
        let r = TempDir::repo(name);
        commit_with(&r, &[("a.txt", "a\n"), ("b.txt", "b\n")], "base");
        sh(&r, &["checkout", "-q", "-b", "fix"]);
        commit_with(&r, &[("a.txt", "a fix\n")], "f1");
        commit_with(&r, &[("n.txt", "n\n")], "f2");
        fs::write(r.join("scratch.txt"), "x").unwrap();
        r
    }

    /// A commit on main; `r` stays on `fix`.
    fn commit_on_main(r: &TempDir, files: &[(&str, &str)]) {
        sh(r, &["checkout", "-q", "main"]);
        commit_with(r, files, "m1");
        sh(r, &["checkout", "-q", "fix"]);
    }

    #[test]
    fn finish_main_worktree_switches_to_the_target() {
        for (name, method, no_ff, behind) in [
            ("merge", FinishMethod::Merge, true, true),
            ("ff", FinishMethod::Merge, false, false),
            ("squash", FinishMethod::Squash, false, true),
            ("rebase", FinishMethod::Rebase, false, true),
        ] {
            let r = main_setup(&format!("finish-main-{name}"));
            if behind {
                commit_on_main(&r, &[("b.txt", "b main\n")]);
            }
            let p = finish_plan(&r, None).unwrap();
            assert!(p.is_main && p.target_checkout.is_none() && all_problems(&p).is_empty(), "{name}: {:?}", all_problems(&p));
            let res = finish_worktree(&r, "main", method, no_ff, "Fix").unwrap();
            assert!(res.stopped.is_none(), "{name}: {}", res.log);
            assert!(same_path(res.checkout.as_deref().unwrap(), &r.to_string_lossy()), "{name}: {}", res.log);
            assert_eq!(current_branch(&r).as_deref(), Some("main"), "{name}");
            // the files are the target's, with the branch's changes; the untracked file is still there
            assert_eq!(fs::read_to_string(r.join("a.txt")).unwrap(), "a fix\n", "{name}");
            assert_eq!(fs::read_to_string(r.join("b.txt")).unwrap(), if behind { "b main\n" } else { "b\n" }, "{name}");
            assert!(r.join("scratch.txt").exists() && changed_count(&r, false).unwrap() == 0, "{name}");
            finish_delete_branch(&r, "fix", "main", method == FinishMethod::Squash).unwrap();
        }
        // already merged: only switched, so that the branch can be deleted
        let r = main_setup("finish-main-merged");
        sh(&r, &["update-ref", "refs/heads/main", "refs/heads/fix"]);
        finish_worktree(&r, "main", FinishMethod::Merge, true, "").unwrap();
        assert_eq!(current_branch(&r).as_deref(), Some("main"));
        finish_delete_branch(&r, "fix", "main", false).unwrap();
        // changes to tracked files would be mixed into the target: refused
        let r = main_setup("finish-main-dirty");
        fs::write(r.join("b.txt"), "local edit\n").unwrap();
        assert!(has_msg(&finish_worktree(&r, "main", FinishMethod::Rebase, false, "").unwrap_err(), "finish.dirty"));
        assert_eq!(current_branch(&r).as_deref(), Some("fix"));
    }

    #[test]
    fn finish_main_worktree_target_in_another_worktree() {
        let r = main_setup("finish-main-elsewhere");
        let other = TempDir::beside(&r, "other");
        worktree_add(&r, &other.text(), WorktreeMode::Existing, "main", "").unwrap();
        let res = finish_worktree(&r, "main", FinishMethod::Merge, true, "").unwrap();
        assert!(same_path(res.checkout.as_deref().unwrap(), &other.text()), "{}", res.log);
        assert_eq!(fs::read_to_string(other.join("n.txt")).unwrap(), "n\n");
        // git can't check main out twice: the main worktree stays on the branch
        assert_eq!(current_branch(&r).as_deref(), Some("fix"));
        assert!(finish_delete_branch(&r, "fix", "main", false).is_err());
    }

    #[test]
    fn finish_main_worktree_conflict_keeps_the_branch() {
        let r = main_setup("finish-main-conflict");
        commit_on_main(&r, &[("a.txt", "a main\n")]);
        let fix = rev(&r, "fix");
        let res = finish_worktree(&r, "main", FinishMethod::Merge, true, "").unwrap();
        assert!(same_path(res.stopped.as_deref().unwrap(), &r.to_string_lossy()), "{}", res.log);
        assert_eq!((repo_state(&r).unwrap().kind, current_branch(&r)), (StateKind::Merging, Some("main".to_string())));
        assert_eq!(rev(&r, "fix"), fix);
        sequencer(&r, SequencerOp::Merge, SequencerAction::Abort).unwrap();
        // a merge git refuses outright changes nothing: back on the branch
        sh(&r, &["checkout", "-q", "--orphan", "unrelated"]);
        commit(&r, "u1", CommitOptions::default()).unwrap();
        assert!(finish_worktree(&r, "main", FinishMethod::Merge, true, "").is_err());
        assert_eq!(current_branch(&r).as_deref(), Some("unrelated"));
    }
}
