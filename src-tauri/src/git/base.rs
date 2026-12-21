//! The base branch: the main line that work is compared with, merged into and protected on. Chosen
//! per repository with "Use as Base Branch…", else found among the remotes' default branches and
//! the branches named like MAIN_BRANCH_NAMES.

use super::remote::split_remote_ref;
use super::repo::has_branch;
use super::*;

/// The names a main line has when nothing else says which branch it is (no remote `HEAD`, no
/// chosen base branch), in the order they are looked for.
pub(super) const MAIN_BRANCH_NAMES: [&str; 2] = ["main", "master"];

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
pub(super) fn base_branch(repo: &Path) -> Option<String> {
    base_ref(repo).map(|r| short_ref(&r).to_string())
}

/// base_branch's full ref name: the chosen base branch (base_override) while it exists, else the
/// automatic one (pick_base).
pub(super) fn base_ref(repo: &Path) -> Option<String> {
    let chosen = base_override(repo).map(|b| format!("refs/remotes/{b}"));
    let mut pats = vec!["refs/remotes/*/HEAD".to_string()];
    pats.extend(MAIN_BRANCH_NAMES.map(|b| format!("refs/remotes/*/{b}")));
    pats.extend(MAIN_BRANCH_NAMES.map(|b| format!("refs/heads/{b}")));
    pats.extend(chosen.clone());
    let mut args = vec!["for-each-ref", "--format=%(refname)%00%(symref)"];
    args.extend(pats.iter().map(String::as_str));
    let raw = run_s(repo, &args).ok()?;
    // a pattern also matches the refs below it: look for the exact name
    if let Some(c) = chosen.filter(|c| raw.lines().any(|l| l.split_once('\0').is_some_and(|(r, _)| r == c))) {
        return Some(c);
    }
    pick_base(&raw)
}

/// The local branch of the base branch (`origin/main` → `main`), when there is one; else local main/master.
pub(super) fn local_base(repo: &Path) -> Option<String> {
    let base = base_branch(repo)?;
    let local = split_remote_ref(repo, &base).map_or(base, |(_, b)| b);
    if has_branch(repo, &local) {
        return Some(local);
    }
    MAIN_BRANCH_NAMES.into_iter().find(|b| has_branch(repo, b)).map(String::from)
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
        .or_else(|| MAIN_BRANCH_NAMES.iter().find_map(|b| exact(&format!("refs/remotes/origin/{b}"))))
        .or_else(|| MAIN_BRANCH_NAMES.iter().find_map(|b| remote(b)))
        .or_else(|| MAIN_BRANCH_NAMES.iter().find_map(|b| exact(&format!("refs/heads/{b}"))))
}

/// The remotes' default branches (`origin/HEAD` → `refs/remotes/origin/develop`) and the base
/// branch chosen with "Use as Base Branch…" (base_override), each with the local branch of the same
/// name (`refs/heads/develop`): a repository whose main line is `develop` or `trunk` has it as base
/// branch in Compare and Finish (base_branch), so the Log greys it too and protect.rs protects it.
pub(super) fn default_branches(repo: &Path) -> Vec<String> {
    let mut out = remote_default_branches(repo);
    if let Some(base) = base_override(repo) {
        // its remote may have been removed since: then it has no local branch to add
        if let Ok((_, local)) = split_remote_ref(repo, &base) {
            out.push(format!("refs/heads/{local}"));
        }
        out.push(format!("refs/remotes/{base}"));
    }
    out
}

/// default_branches without the chosen base branch: what the remotes' `HEAD`s point to.
fn remote_default_branches(repo: &Path) -> Vec<String> {
    let raw = run_s(repo, &["for-each-ref", "--format=%(refname)%00%(symref)", "refs/remotes/*/HEAD"]).unwrap_or_default();
    let mut out = Vec::new();
    for (head, target) in raw.lines().filter_map(|l| l.split_once('\0')) {
        let Some(branch) = head.strip_suffix("HEAD").and_then(|remote| target.strip_prefix(remote)) else {
            continue;
        };
        if !branch.is_empty() {
            out.push(format!("refs/heads/{branch}"));
            out.push(target.to_string());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::test_util::*;
    use std::fs;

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
        let defaults = default_branches(&wt);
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
}
