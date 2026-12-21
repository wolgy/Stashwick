//! Protected branches: a remote's copy of a main branch (`origin/main`, `origin/master`, the
//! branch `origin/HEAD` points to, such as `origin/develop`, or the base branch chosen with "Use as
//! Base Branch…", which adds to these and replaces none). Their commits are shared history, so
//! Stashwick doesn't rewrite them (reword, squash, fixup, undo, amend, interactive rebase, rebase,
//! pull with rebase, Finish Worktree by rebase), force-push to such a branch or delete it on the
//! remote. A local `main` is not protected: commits on it that aren't pushed yet can still be changed.

use super::finish::is_ancestor;
use super::log::default_branches;
use super::*;

/// The protected branches' full ref names, whether they exist or not: `main` and `master` of each
/// remote in `remotes` (their names; matched whole, so `origin/feature/main` is not one) and each
/// remote's default branch and the chosen base branch (`defaults`: see default_branches).
pub(super) fn protected_names(defaults: &[String], remotes: &[String]) -> HashSet<String> {
    let mut set: HashSet<String> = defaults.iter().filter(|r| r.starts_with("refs/remotes/")).cloned().collect();
    for r in remotes {
        set.extend(["main", "master"].map(|b| format!("refs/remotes/{r}/{b}")));
    }
    set
}

/// protected_names of the repository's remotes.
fn protected_set(repo: &Path) -> R<HashSet<String>> {
    Ok(protected_names(&default_branches(repo), &remote_names(repo)?))
}

/// Whether `full_ref` (`refs/remotes/origin/main`) is a protected branch.
pub(super) fn is_protected(repo: &Path, full_ref: &str) -> R<bool> {
    Ok(protected_set(repo)?.contains(full_ref))
}

/// The protected branches that exist (full ref names).
fn protected_refs(repo: &Path) -> R<Vec<String>> {
    let names = protected_set(repo)?;
    let raw = run_s(repo, &["for-each-ref", "--format=%(refname)", "refs/remotes"])?;
    Ok(raw.lines().filter(|r| names.contains(*r)).map(String::from).collect())
}

/// `refs/remotes/origin/main` → `origin/main`
fn short_remote_ref(r: &str) -> &str {
    r.strip_prefix("refs/remotes/").unwrap_or(r)
}

/// The protected branch that has commit `rev` (`origin/main`), or None.
pub fn protected_branch_of(repo: &Path, rev: &str) -> R<Option<String>> {
    not_option("commit", rev)?;
    let names = protected_set(repo)?;
    if names.is_empty() {
        return Ok(None);
    }
    let contains = format!("--contains={rev}");
    let mut a = vec!["for-each-ref", "--format=%(refname)", &contains];
    // names of branches that don't exist match nothing
    a.extend(names.iter().map(String::as_str));
    // a ref is also a pattern for the refs below it: keep the exact names
    Ok(run_s(repo, &a)?.lines().find(|r| names.contains(*r)).map(|r| short_remote_ref(r).to_string()))
}

/// Refuse when commit `rev` is on a protected branch: it is about to be rewritten.
pub(super) fn ensure_not_protected(repo: &Path, rev: &str) -> R<()> {
    match protected_branch_of(repo, rev)? {
        Some(branch) => Err(msg!("protect.commit", commit = short(rev), branch = branch)),
        None => Ok(()),
    }
}

/// Refuse a rebase of HEAD onto `onto` that would rewrite commits of a protected branch: the commits
/// of HEAD that `onto` doesn't have are replayed. Allowed when none of them is protected, or when
/// there is nothing to do (`onto` is already below HEAD on a line without merges).
pub(super) fn ensure_rebase_keeps_protected(repo: &Path, onto: &str) -> R<()> {
    ensure_replay_keeps_protected(repo, onto, true)
}

/// The same for a pull with rebase from `upstream` (as last fetched). The pull fetches first and
/// replays onto what it fetched: "nothing to do" may no longer hold then, so it doesn't count.
pub(super) fn ensure_pull_keeps_protected(repo: &Path, upstream: &str) -> R<()> {
    ensure_replay_keeps_protected(repo, upstream, false)
}

/// `onto_stays`: git replays onto `onto` as it is now (a pull's fetch may move it first).
fn ensure_replay_keeps_protected(repo: &Path, onto: &str, onto_stays: bool) -> R<()> {
    not_option("revision", onto)?;
    let protected = protected_refs(repo)?;
    if protected.is_empty() {
        return Ok(());
    }
    // how many commits of HEAD neither `onto` nor `also` has
    let count = |also: &[&str]| -> R<usize> {
        let mut a = vec!["rev-list", "--count", "HEAD", "--not", onto];
        a.extend(also);
        a.push("--");
        run_s(repo, &a)?.trim().parse().map_err(|e: std::num::ParseIntError| e.to_string())
    };
    let replayed = count(&[])?;
    let all: Vec<&str> = protected.iter().map(String::as_str).collect();
    if replayed == 0 || count(&all)? == replayed {
        return Ok(());
    }
    if onto_stays && is_ancestor(repo, onto, "HEAD")? {
        let merges = run_s(repo, &["rev-list", "--count", "--merges", &format!("{onto}..HEAD"), "--"])?;
        if merges.trim() == "0" {
            return Ok(());
        }
    }
    // refused: name a protected branch that has some of them
    for p in &all {
        if count(&[p])? < replayed {
            return Err(msg!("protect.rebase", onto = onto, branch = short_remote_ref(p)));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::test_util::*;
    use crate::i18n::has_msg;
    use std::fs;

    #[test]
    fn protected_branches() {
        let r = tmp_repo("protect");
        let c1 = commit_with(&r, &[("a.txt", "1\n")], "c1");
        let c2 = commit_with(&r, &[("a.txt", "2\n")], "c2");
        sh(&r, &["remote", "add", "origin", "https://example.invalid/repo.git"]);
        // no remote branch: a local main protects nothing
        assert_eq!(protected_branch_of(&r, &c1).unwrap(), None);
        sh(&r, &["update-ref", "refs/remotes/origin/main", &c1]);
        sh(&r, &["update-ref", "refs/remotes/origin/feature", &c2]);
        // a branch named like a main one further down is a feature branch
        sh(&r, &["update-ref", "refs/remotes/origin/team/main", &c2]);
        assert_eq!(protected_branch_of(&r, &c1).unwrap().as_deref(), Some("origin/main"));
        assert_eq!(protected_branch_of(&r, &c2).unwrap(), None);
        assert!(ensure_not_protected(&r, &c2).is_ok());
        assert!(ensure_not_protected(&r, &c1).is_err());
        assert!(!is_protected(&r, "refs/remotes/origin/team/main").unwrap());
        // the remote's default branch counts whatever its name
        sh(&r, &["symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/feature"]);
        assert_eq!(protected_branch_of(&r, &c2).unwrap().as_deref(), Some("origin/feature"));
        assert!(is_protected(&r, "refs/remotes/origin/master").unwrap());
        assert!(!is_protected(&r, "refs/heads/main").unwrap() && !is_protected(&r, "refs/remotes/origin/HEAD").unwrap());
        fs::remove_dir_all(&r).ok();
    }

    /// Every way of changing history refuses commits on a protected branch, and allows the others.
    #[test]
    fn protected_commits_stay() {
        let r = tmp_repo("protect-ops");
        let c1 = commit_with(&r, &[("a.txt", "1\n")], "c1");
        let c2 = commit_with(&r, &[("a.txt", "2\n")], "c2");
        sh(&r, &["remote", "add", "origin", "https://example.invalid/repo.git"]);
        sh(&r, &["update-ref", "refs/remotes/origin/main", &c2]);
        sh(&r, &["config", "branch.main.remote", "origin"]);
        sh(&r, &["config", "branch.main.merge", "refs/heads/main"]);
        let refused = |res: R<String>, key: &str| {
            let e = res.expect_err("should be refused");
            assert!(has_msg(&e, key), "{e}");
        };
        refused(reword(&r, &c2, "new"), "protect.commit");
        refused(reword(&r, &c1, "new"), "protect.commit");
        refused(undo_commit(&r, &c2), "protect.commit");
        refused(squash(&r, &[c1.clone(), c2.clone()], "both"), "protect.commit");
        refused(interactive_rebase(&r, &c1, &[]), "protect.commit");
        assert!(rebase_plan(&r, &c1).is_err());
        fs::write(r.join("b.txt"), "b\n").unwrap();
        stage(&r, &["b.txt".into()]).unwrap();
        refused(fixup_commit(&r, &c2), "protect.commit");
        refused(commit(&r, "amended", true, false), "protect.amend");
        refused(push(&r, Some("main"), true, false, None), "protect.forcePush");
        refused(delete_branch(&r, "origin/main", BranchScope::Remote, false), "protect.delete");
        // a commit not pushed yet can still be changed
        let c3 = commit_with(&r, &[("c.txt", "3\n")], "c3");
        reword(&r, &c3, "c3 reworded").unwrap();
        commit(&r, "c3 amended", true, false).unwrap();
        // rebasing main (its pushed commits) onto another line would rewrite them, as would pulling
        // that line into main with rebase (checked before anything is fetched)
        create_branch(&r, "side", &c1, true).unwrap();
        commit_with(&r, &[("s.txt", "s\n")], "s1");
        sh(&r, &["update-ref", "refs/remotes/origin/side", "HEAD"]);
        checkout(&r, "main", CheckoutKind::Local).unwrap();
        refused(rebase(&r, "side"), "protect.rebase");
        refused(pull_branch(&r, "origin/side", BranchScope::Remote, true), "protect.rebase");
        // the other way round only replays side's own commit
        checkout(&r, "side", CheckoutKind::Local).unwrap();
        rebase(&r, "main").unwrap();
        // onto an older commit of the same straight line: git has nothing to do, so it is allowed
        checkout(&r, "main", CheckoutKind::Local).unwrap();
        rebase(&r, &c1).unwrap();
        fs::remove_dir_all(&r).ok();
    }

    /// A pull fetches before it rebases: the upstream may move, so "nothing to do" as last fetched
    /// doesn't make it safe.
    #[test]
    fn pull_with_rebase_keeps_protected_when_the_upstream_moves() {
        let up = tmp_repo("protect-pull-up");
        commit_with(&up, &[("a.txt", "1\n")], "c1");
        sh(&up, &["branch", "feat"]);
        let c2 = commit_with(&up, &[("a.txt", "2\n")], "c2");
        let r = tmp_repo("protect-pull");
        sh(&r, &["remote", "add", "origin", &up.display().to_string()]);
        sh(&r, &["fetch", "-q", "origin"]);
        // feat follows origin/feat (c1) and was fast-forwarded to origin/main (c2)
        sh(&r, &["checkout", "-q", "-b", "feat", "--track", "origin/feat"]);
        sh(&r, &["merge", "-q", "--ff-only", "origin/main"]);
        // meanwhile someone pushed to feat: the rebase would replay c2 onto it
        sh(&up, &["checkout", "-q", "feat"]);
        commit_with(&up, &[("f.txt", "f\n")], "f1");
        let head = |r: &Path| run_s(r, &["rev-parse", "HEAD"]).unwrap().trim().to_string();
        for res in [pull(&r, true), pull_branch(&r, "origin/feat", BranchScope::Remote, true)] {
            assert!(has_msg(&res.expect_err("should be refused"), "protect.rebase"));
            assert_eq!(head(&r), c2);
        }
        // merging it in rewrites nothing
        pull(&r, false).unwrap();
        assert!(is_ancestor(&r, &c2, "HEAD").unwrap());
        fs::remove_dir_all(&r).ok();
        fs::remove_dir_all(&up).ok();
    }
}
