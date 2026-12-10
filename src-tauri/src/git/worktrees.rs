//! Linked worktrees.

use super::*;

str_enum!(
    /// worktree_add: a new branch, an existing local one, a remote one (a tracking branch), or detached.
    WorktreeMode { #[default] New = "new", Existing = "existing", Remote = "remote", Detached = "detached" }
);
str_enum!(
    WorktreeAction { #[default] Remove = "remove", ForceRemove = "force-remove", Lock = "lock", Unlock = "unlock", Move = "move", Prune = "prune" }
);

#[derive(Serialize, Debug, Clone, Default)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Worktree {
    pub path: String,
    pub head: Option<String>,
    /// short branch name; None when detached / bare
    pub branch: Option<String>,
    pub bare: bool,
    pub detached: bool,
    /// the main working tree (first entry of `git worktree list`)
    pub main: bool,
    /// the worktree `repo` itself points at
    pub current: bool,
    pub locked: Option<String>,
    pub prunable: Option<String>,
}

pub(crate) fn is_linked_worktree(repo: &Path) -> bool {
    dirs(repo).is_ok_and(|d| d.linked)
}

/// Newest HEAD reflog write across the repo (`common`: its common git dir) and its linked worktrees
/// (that is when commits, checkouts, resets, rebases and pulls happen); falls back to HEAD's commit time.
pub(super) fn last_activity(repo: &Path, common: Option<&Path>) -> i64 {
    let mtime = |p: PathBuf| {
        std::fs::metadata(p).and_then(|m| m.modified()).ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64)
    };
    let mut best = None::<i64>;
    if let Some(common) = common {
        best = mtime(common.join("logs/HEAD"));
        if let Ok(rd) = std::fs::read_dir(common.join("worktrees")) {
            for e in rd.flatten() {
                best = best.max(mtime(e.path().join("logs/HEAD")));
            }
        }
    }
    best.or_else(|| run_s(repo, &["log", "-1", "--format=%ct"]).ok().and_then(|s| s.trim().parse().ok()))
        .unwrap_or(0)
}

/// Path of the main working tree of the repository `repo` belongs to (None for a bare repo).
pub fn main_worktree(repo: &Path) -> Option<String> {
    worktree_list(repo).ok()?.into_iter().find(|w| w.main && !w.bare).map(|w| w.path)
}

pub(super) fn same_path(a: &str, b: &str) -> bool {
    canonical(Path::new(a)) == canonical(Path::new(b))
}

pub fn parse_worktrees(raw: &[u8], current: &str) -> Vec<Worktree> {
    let mut out: Vec<Worktree> = Vec::new();
    for rec in raw.split(|&b| b == 0).collect::<Vec<_>>().split(|l| l.is_empty()) {
        let mut w = Worktree::default();
        for line in rec {
            let line = lossy(line);
            let (k, v) = line.split_once(' ').map(|(k, v)| (k, Some(v.to_string()))).unwrap_or((&line, None));
            match k {
                "worktree" => w.path = v.unwrap_or_default(),
                "HEAD" => w.head = v,
                "branch" => w.branch = v.map(|b| b.trim_start_matches("refs/heads/").to_string()),
                "bare" => w.bare = true,
                "detached" => w.detached = true,
                "locked" => w.locked = Some(v.unwrap_or_default()),
                "prunable" => w.prunable = Some(v.unwrap_or_default()),
                _ => {}
            }
        }
        if w.path.is_empty() {
            continue;
        }
        w.main = out.is_empty();
        w.current = same_path(&w.path, current);
        out.push(w);
    }
    out
}

pub fn worktree_list(repo: &Path) -> R<Vec<Worktree>> {
    let raw = run(repo, &["worktree", "list", "--porcelain", "-z"])?;
    Ok(parse_worktrees(&raw, &repo.to_string_lossy()))
}

/// mode: "new" (create `branch` from `start`), "existing" (check out local `branch`),
/// "remote" (create local tracking branch `branch` from remote `start`), "detached" (at `start`).
pub fn worktree_add(repo: &Path, path: &str, mode: WorktreeMode, branch: &str, start: &str) -> R<String> {
    if path.trim().is_empty() {
        return Err("Worktree path is empty".into());
    }
    not_option("worktree path", path)?;
    let start = if start.trim().is_empty() { "HEAD" } else { not_option("start point", start.trim())? };
    if mode != WorktreeMode::Detached {
        not_option("branch", branch)?;
    }
    match mode {
        WorktreeMode::New => run_op(repo, &["worktree", "add", "-b", branch, path, start]),
        WorktreeMode::Remote => run_op(repo, &["worktree", "add", "--track", "-b", branch, path, start]),
        WorktreeMode::Existing => run_op(repo, &["worktree", "add", path, branch]),
        WorktreeMode::Detached => run_op(repo, &["worktree", "add", "--detach", path, start]),
    }
}

pub fn worktree_action(repo: &Path, action: WorktreeAction, path: &str, arg: &str) -> R<String> {
    use WorktreeAction::*;
    match action {
        Remove => run_op(repo, &["worktree", "remove", path]),
        ForceRemove => run_op(repo, &["worktree", "remove", "--force", "--force", path]),
        Lock if arg.trim().is_empty() => run_op(repo, &["worktree", "lock", path]),
        Lock => run_op(repo, &["worktree", "lock", "--reason", arg, path]),
        Unlock => run_op(repo, &["worktree", "unlock", path]),
        Move => run_op(repo, &["worktree", "move", path, not_option("destination", arg)?]),
        Prune => run_op(repo, &["worktree", "prune", "-v"]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::test_util::*;
    use std::fs;

    #[test]
    fn worktrees() {
        let r = tmp_repo("wt");
        fs::write(r.join("a.txt"), "a\n").unwrap();
        stage(&r, &["a.txt".into()]).unwrap();
        commit(&r, "first", false, false).unwrap();
        let wt = r.with_file_name(format!("{}-feat", r.file_name().unwrap().to_string_lossy()));
        let _ = fs::remove_dir_all(&wt);
        let wts = wt.to_string_lossy().into_owned();
        worktree_add(&r, &wts, WorktreeMode::New, "feat", "main").unwrap();
        let l = worktree_list(&r).unwrap();
        assert_eq!(l.len(), 2);
        assert!(l[0].main && l[0].current && l[0].branch.as_deref() == Some("main"));
        assert!(!l[1].main && !l[1].current && l[1].branch.as_deref() == Some("feat"));
        assert!(is_linked_worktree(&wt) && !is_linked_worktree(&r));
        assert!(same_path(&main_worktree(&wt).unwrap(), &r.to_string_lossy()));
        assert!(summary(&wt).main.is_some() && summary(&r).main.is_none());
        assert!(summary(&r).last_activity > 0);
        assert_eq!(summary(&r).worktrees.len(), 1);
        assert!(summary(&wt).worktrees.is_empty());
        // together, sharing one worktree list: the same answers
        let both = summaries(&[r.to_string_lossy().into_owned(), wt.to_string_lossy().into_owned()]);
        assert!(both[0].main.is_none() && both[0].worktrees.len() == 1);
        assert!(both[1].main.is_some() && both[1].worktrees.is_empty());
        assert!(!both[0].worktrees[0].current, "the shared list is parsed per checkout");
        let b = branches(&r).unwrap();
        let feat = b.iter().find(|b| b.name == "feat").unwrap();
        assert!(same_path(feat.worktree.as_deref().unwrap(), &wts));
        worktree_action(&r, WorktreeAction::Lock, &wts, "usb drive").unwrap();
        assert_eq!(worktree_list(&r).unwrap()[1].locked.as_deref(), Some("usb drive"));
        worktree_action(&r, WorktreeAction::Unlock, &wts, "").unwrap();
        fs::write(wt.join("dirty.txt"), "x").unwrap();
        assert!(worktree_action(&r, WorktreeAction::Remove, &wts, "").is_err());
        // the git dirs, cached per path while `.git` leads to the same git dir
        let (dm, dw) = (dirs(&r).unwrap(), dirs(&wt).unwrap());
        assert!(!dm.linked && dw.linked && same_path(&dw.common_dir.to_string_lossy(), &dm.git_dir.to_string_lossy()));
        assert_eq!(dirs(&wt).unwrap(), dw);
        worktree_action(&r, WorktreeAction::ForceRemove, &wts, "").unwrap();
        assert_eq!(worktree_list(&r).unwrap().len(), 1);
        // a new repository in the removed worktree's folder: not the cached linked worktree
        fs::create_dir_all(&wt).unwrap();
        sh(&wt, &["init", "-q"]);
        let d = dirs(&wt).unwrap();
        assert!(!d.linked && same_path(&d.git_dir.to_string_lossy(), &wt.join(".git").to_string_lossy()));
        fs::remove_dir_all(&wt).ok();
    }
}
