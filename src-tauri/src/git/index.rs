//! Stage, unstage, roll back and commit.

use super::*;
use super::repo::has_head;

pub fn stage(repo: &Path, paths: &[String]) -> R<String> {
    let specs = lits(paths);
    let mut a = vec!["add", "-A", "--"];
    a.extend(specs.iter().map(String::as_str));
    run_op(repo, &a)
}

pub fn unstage(repo: &Path, paths: &[String]) -> R<String> {
    let specs = lits(paths);
    let mut a: Vec<&str> = if has_head(repo) { vec!["reset", "-q", "HEAD", "--"] } else { vec!["rm", "--cached", "-r", "-q", "--"] };
    a.extend(specs.iter().map(String::as_str));
    run_op(repo, &a)
}

/// IDEA-style "Rollback": bring files back to HEAD (index + worktree).
pub fn rollback(repo: &Path, files: &[FileStatus]) -> R<String> {
    // Validate everything first so a bad entry can't leave a half-done rollback.
    let mut delete: Vec<PathBuf> = Vec::new();
    for f in files.iter().filter(|f| f.untracked) {
        let p = in_repo(repo, &f.path)?;
        if p.is_dir() {
            return Err(msg!("index.isDirectory", path = f.path));
        }
        delete.push(p);
    }
    let mut restore: Vec<&str> = Vec::new();
    let mut remove_idx: Vec<&str> = Vec::new();
    for f in files {
        if f.untracked {
            continue;
        } else if f.index == 'A' {
            remove_idx.push(&f.path);
        } else if f.index == 'R' || f.index == 'C' {
            remove_idx.push(&f.path);
            if let Some(o) = &f.orig_path {
                restore.push(o);
            }
        } else {
            restore.push(&f.path);
        }
    }
    for p in &delete {
        std::fs::remove_file(p).map_err(|e| format!("{}: {e}", p.display()))?;
    }
    let mut out = String::new();
    if !remove_idx.is_empty() {
        let specs = lits(remove_idx);
        let mut a = vec!["rm", "-f", "-q", "--"];
        a.extend(specs.iter().map(String::as_str));
        out.push_str(&run_op(repo, &a)?);
    }
    if !restore.is_empty() {
        let specs = lits(restore);
        let mut a = vec!["restore", "--source=HEAD", "--staged", "--worktree", "--"];
        a.extend(specs.iter().map(String::as_str));
        out.push_str(&run_op(repo, &a)?);
    }
    Ok(out)
}

pub fn commit(repo: &Path, message: &str, amend: bool, signoff: bool) -> R<String> {
    let mut a = vec!["commit"];
    if amend {
        // without a commit there is nothing to check; git says why it can't amend
        if has_head(repo)
            && let Some(branch) = protected_branch_of(repo, "HEAD")?
        {
            return Err(msg!("protect.amend", branch = branch));
        }
        a.push("--amend");
    }
    if signoff {
        a.push("--signoff");
    }
    if amend && message.trim().is_empty() {
        a.push("--no-edit");
        return run_op(repo, &a);
    }
    // "whitespace", not "strip": with no editor involved, strip would delete
    // every line starting with '#' (e.g. "#123 Fix crash").
    a.extend(["--cleanup=whitespace", "-F", "-"]);
    run_op_in(repo, &a, Some(message.as_bytes().to_vec()))
}

pub fn last_message(repo: &Path) -> R<String> {
    Ok(run_s(repo, &["log", "-1", "--format=%B"])?.trim_end().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::test_util::*;
    use std::fs;

    #[test]
    fn paths_with_glob_characters_are_taken_literally() {
        let d = tmp_repo("literal-paths");
        for f in ["a1.txt", "a2.txt", "a[12].txt"] {
            fs::write(d.join(f), "x\n").unwrap();
        }
        sh(&d, &["add", "."]);
        sh(&d, &["commit", "-q", "-m", "init"]);
        for f in ["a1.txt", "a2.txt", "a[12].txt"] {
            fs::write(d.join(f), "y\n").unwrap();
        }
        let glob = "a[12].txt".to_string();
        stage(&d, std::slice::from_ref(&glob)).unwrap();
        let staged = || run_s(&d, &["diff", "--cached", "--name-only"]).unwrap();
        assert_eq!(staged().trim(), "a[12].txt");
        assert!(file_diff(&d, &glob, None, true, false, None).unwrap().header.iter().any(|h| h.contains("a[12].txt")));
        unstage(&d, std::slice::from_ref(&glob)).unwrap();
        assert_eq!(staged().trim(), "");
        let f = status(&d).unwrap().files.into_iter().find(|f| f.path == glob).unwrap();
        rollback(&d, &[f]).unwrap();
        assert_eq!(fs::read_to_string(d.join("a[12].txt")).unwrap(), "x\n");
        assert_eq!(fs::read_to_string(d.join("a1.txt")).unwrap(), "y\n", "rollback discarded another file's change");
        assert_eq!(fs::read_to_string(d.join("a2.txt")).unwrap(), "y\n", "rollback discarded another file's change");
        let _ = fs::remove_dir_all(&d);
    }
}
