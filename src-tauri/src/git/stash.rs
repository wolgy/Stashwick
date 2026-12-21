//! The stash.

use super::*;

str_enum!(StashAction { #[default] Pop = "pop", Apply = "apply", Drop = "drop" });

#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct StashEntry {
    pub r#ref: String,
    /// the stash's commit: names its content while `stash@{n}` shifts as stashes come and go
    pub hash: String,
    pub time: i64,
    pub message: String,
}

pub fn stash_list(repo: &Path) -> R<Vec<StashEntry>> {
    let raw = run_s(repo, &["stash", "list", "--format=%gd%x1f%H%x1f%ct%x1f%gs"])?;
    Ok(raw
        .lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.splitn(4, '\x1f').collect();
            (f.len() == 4).then(|| StashEntry {
                r#ref: f[0].into(),
                hash: f[1].into(),
                time: f[2].parse().unwrap_or(0),
                message: f[3].into(),
            })
        })
        .collect())
}

/// What a stash holds, to look at before applying it (each file's diff: stash_file_diff).
#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct StashContent {
    /// changes to tracked files (staged or not, as `git stash show`), then the untracked files
    /// (status `?`, at most MAX_UNTRACKED_LISTED)
    pub files: Vec<ChangedFile>,
    /// untracked files left out of `files` past MAX_UNTRACKED_LISTED
    pub untracked_omitted: usize,
}

/// Untracked files a stash's content lists: `stash push --all` can hold a whole node_modules.
const MAX_UNTRACKED_LISTED: usize = 5000;

/// A stash's commits: the commit itself, whose tree is the stashed working tree; the commit the
/// changes were stashed on (first parent); the untracked files' commit (third parent, only with
/// `stash push --include-untracked` or `--all`).
struct StashCommits {
    hash: String,
    base: String,
    untracked: Option<String>,
}

fn stash_commits(repo: &Path, hash: &str) -> R<StashCommits> {
    not_option("stash", hash)?;
    let raw = run_s(repo, &["show", "-s", "--format=%H %P", &format!("{hash}^{{commit}}")])?;
    let f: Vec<&str> = raw.split_whitespace().collect();
    let [hash, base, ..] = f.as_slice() else { return Err(msg!("stash.gone")) };
    Ok(StashCommits { hash: hash.to_string(), base: base.to_string(), untracked: f.get(3).map(|u| u.to_string()) })
}

/// The files a stash changes (see StashContent). `hash`: the stash's commit (StashEntry::hash).
pub fn stash_content(repo: &Path, hash: &str) -> R<StashContent> {
    let c = stash_commits(repo, hash)?;
    let mut files = diff_files(repo, Some(&c.base), &c.hash)?;
    let mut untracked_omitted = 0;
    if let Some(u) = &c.untracked {
        // listed once each and sorted by ls-tree
        let raw = run(repo, &["ls-tree", "-r", "-z", "--name-only", u])?;
        let mut paths = raw.split(|b| *b == 0).filter(|p| !p.is_empty());
        let listed: Vec<String> = paths.by_ref().take(MAX_UNTRACKED_LISTED).map(lossy).collect();
        untracked_omitted = paths.count();
        // the list is keyed by path. A file both deleted from the index and kept on disk
        // (`git rm --cached`) comes back untracked: the untracked entry says so
        files.retain(|f| listed.binary_search(&f.path).is_err());
        files.extend(listed.into_iter().map(|path| ChangedFile { status: "?".into(), path, orig_path: None, ..Default::default() }));
    }
    Ok(StashContent { files, untracked_omitted })
}

/// One file's diff in a stash (`path`, `orig`: a StashContent file): from the commit it was stashed
/// on to the stash, or to the untracked files' commit for an untracked file.
pub fn stash_file_diff(repo: &Path, hash: &str, path: &str, orig: Option<&str>) -> R<FileDiff> {
    let c = stash_commits(repo, hash)?;
    let mut to = c.hash;
    if let Some(u) = c.untracked {
        let raw = run(repo, &["ls-tree", "-z", "--name-only", &u, "--", &lit(path)])?;
        if raw.split(|b| *b == 0).any(|p| p == path.as_bytes()) {
            to = u;
        }
    }
    compare_file_diff(repo, &c.base, Some(&to), path, orig)
}

pub fn stash_push(repo: &Path, message: &str, untracked: bool) -> R<String> {
    let mut a = vec!["stash", "push"];
    if untracked {
        a.push("--include-untracked");
    }
    if !message.trim().is_empty() {
        a.push("-m");
        a.push(message);
    }
    run_op(repo, &a)
}

/// Pop, apply or drop the stash whose commit is `hash` (StashEntry::hash): found by it at the
/// time, since its `stash@{n}` shifts when another tool adds or drops a stash.
pub fn stash_action(repo: &Path, action: StashAction, hash: &str) -> R<String> {
    run_op(repo, &["stash", action.as_str(), &stash_ref(repo, hash)?])
}

/// The current `stash@{n}` of the stash whose commit is `hash`.
fn stash_ref(repo: &Path, hash: &str) -> R<String> {
    let Some(s) = stash_list(repo)?.into_iter().find(|s| s.hash == hash) else {
        return Err(msg!("stash.gone"));
    };
    Ok(not_option("stash", &s.r#ref)?.to_string())
}

/// `git stash branch`: a new branch `name` at the commit the stash was made on, checked out, with
/// the stash applied there (always cleanly) and then dropped. For a stash that no longer applies
/// to the current branch. Git refuses when there are uncommitted changes in the way.
pub fn stash_branch(repo: &Path, hash: &str, name: &str) -> R<String> {
    let r = stash_ref(repo, hash)?;
    run_op(repo, &["stash", "branch", not_option("branch", name)?, &r])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::test_util::*;
    use std::fs;

    #[test]
    fn stash_content_lists_tracked_and_untracked_files_with_their_diffs() {
        let d = tmp_repo("stash-content");
        commit_with(&d, &[("a.txt", "one\n")], "base");
        fs::write(d.join("a.txt"), "two\n").unwrap();
        fs::write(d.join("staged.txt"), "s\n").unwrap();
        sh(&d, &["add", "staged.txt"]);
        fs::write(d.join("new.txt"), "untracked\n").unwrap();
        stash_push(&d, "wip", true).unwrap();
        // another stash on top shifts it to stash@{1}: its hash still names it
        fs::write(d.join("a.txt"), "three\n").unwrap();
        stash_push(&d, "later", false).unwrap();
        let wip = stash_list(&d).unwrap().into_iter().find(|s| s.message.ends_with("wip")).unwrap();
        assert_eq!(wip.r#ref, "stash@{1}");

        let c = stash_content(&d, &wip.hash).unwrap();
        let files: Vec<(&str, &str)> = c.files.iter().map(|f| (f.status.as_str(), f.path.as_str())).collect();
        assert_eq!(files, [("M", "a.txt"), ("A", "staged.txt"), ("?", "new.txt")]);
        let added = |hash: &str, path: &str| -> Vec<String> {
            let diff = stash_file_diff(&d, hash, path, None).unwrap();
            diff.hunks.iter().flat_map(|h| h.lines.iter()).filter(|l| l.kind == '+').map(|l| l.text.clone()).collect()
        };
        assert_eq!(added(&wip.hash, "a.txt"), ["two"]);
        assert_eq!(added(&wip.hash, "new.txt"), ["untracked"]);
        // without --include-untracked there are no untracked files
        let later = stash_list(&d).unwrap().remove(0);
        assert_eq!(added(&later.hash, "a.txt"), ["three"]);
        assert!(stash_content(&d, "--output=x").is_err());

        // acting by hash: with newest@{0}, later@{1}, wip@{2}, another tool drops later, so wip
        // moves to stash@{1}, where the panel's list still says stash@{2}; its hash finds it
        fs::write(d.join("a.txt"), "four\n").unwrap();
        stash_push(&d, "newest", false).unwrap();
        sh(&d, &["stash", "drop", "stash@{1}"]);
        stash_action(&d, StashAction::Drop, &wip.hash).unwrap();
        let left: Vec<String> = stash_list(&d).unwrap().into_iter().map(|s| s.message).collect();
        assert_eq!(left.len(), 1);
        assert!(left[0].ends_with("newest"), "{left:?}");
        assert!(stash_action(&d, StashAction::Drop, &wip.hash).is_err(), "gone: nothing else is dropped");

        // a branch from a stash that no longer applies to the current branch: it starts where the
        // stash was made, so it applies there
        commit_with(&d, &[("a.txt", "changed on main\n")], "main moves on");
        let newest = stash_list(&d).unwrap().remove(0);
        let base = run_s(&d, &["rev-parse", &format!("{}^1", newest.hash)]).unwrap();
        stash_branch(&d, &newest.hash, "wip/rescue").unwrap();
        assert_eq!(run_s(&d, &["branch", "--show-current"]).unwrap().trim(), "wip/rescue");
        assert_eq!(run_s(&d, &["rev-parse", "HEAD"]).unwrap(), base);
        assert_eq!(fs::read_to_string(d.join("a.txt")).unwrap(), "four\n");
        assert!(stash_list(&d).unwrap().is_empty(), "applied cleanly, so dropped");
        let _ = fs::remove_dir_all(&d);
    }
}
