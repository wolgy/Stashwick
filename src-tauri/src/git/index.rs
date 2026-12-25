//! Stage, unstage, roll back and commit.

use super::repo::has_head;
use super::*;

pub fn stage(repo: &Path, paths: &[String]) -> R<String> {
    run_op_paths(repo, &["add", "-A"], paths)
}

pub fn unstage(repo: &Path, paths: &[String]) -> R<String> {
    let a: &[&str] = if has_head(repo) { &["reset", "-q", "HEAD"] } else { &["rm", "--cached", "-r", "-q"] };
    run_op_paths(repo, a, paths)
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
    let mut out = Vec::new();
    if !remove_idx.is_empty() {
        out.push(run_op_paths(repo, &["rm", "-f", "-q"], remove_idx)?);
    }
    if !restore.is_empty() {
        out.push(run_op_paths(repo, &["restore", "--source=HEAD", "--staged", "--worktree"], restore)?);
    }
    Ok(join_output(&out))
}

/// How commit makes the commit.
#[derive(Debug, Clone, Copy, Default)]
pub struct CommitOptions {
    /// replace HEAD's commit (`--amend`); an empty message keeps its message
    pub amend: bool,
    /// add a Signed-off-by line (`--signoff`)
    pub signoff: bool,
}

pub fn commit(repo: &Path, message: &str, options: CommitOptions) -> R<String> {
    let CommitOptions { amend, signoff } = options;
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
        let d = TempDir::repo("literal-paths");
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
        assert!(file_diff(&d, &glob, None, LocalChange::Staged, None, false).unwrap().header.iter().any(|h| h.contains("a[12].txt")));
        unstage(&d, std::slice::from_ref(&glob)).unwrap();
        assert_eq!(staged().trim(), "");
        let f = status(&d).unwrap().files.into_iter().find(|f| f.path == glob).unwrap();
        rollback(&d, &[f]).unwrap();
        assert_eq!(fs::read_to_string(d.join("a[12].txt")).unwrap(), "x\n");
        assert_eq!(fs::read_to_string(d.join("a1.txt")).unwrap(), "y\n", "rollback discarded another file's change");
        assert_eq!(fs::read_to_string(d.join("a2.txt")).unwrap(), "y\n", "rollback discarded another file's change");
    }

    /// As arguments, this many paths are more than Windows lets one process take (32,767
    /// characters), and a larger change set is more than macOS and Linux do.
    #[test]
    fn thousands_of_paths_are_staged_unstaged_and_rolled_back_in_one_go() {
        let d = TempDir::repo("many-paths");
        let dir = "a-rather-long-folder-name/with a space";
        fs::create_dir_all(d.join(dir)).unwrap();
        // names git would take as patterns or options, were they not passed literally
        let mut tracked: Vec<String> = ["a[1].txt", "-odd.txt", "名字.txt"].map(String::from).into();
        if !cfg!(windows) {
            tracked.push("*.txt".into()); // not a valid file name on Windows
        }
        tracked.extend((0..3000).map(|i| format!("{dir}/tracked-file-{i:05}.txt")));
        let added: Vec<String> = (0..1000).map(|i| format!("{dir}/added-file-{i:05}.txt")).collect();
        for f in &tracked {
            fs::write(d.join(f), "x\n").unwrap();
        }
        // matched by the patterns above, and never passed: must stay as it is throughout
        fs::write(d.join("a1.txt"), "x\n").unwrap();
        sh(&d, &["add", "."]);
        sh(&d, &["commit", "-q", "-m", "init"]);
        for f in tracked.iter().chain(&added).chain(&["a1.txt".to_string()]) {
            fs::write(d.join(f), "y\n").unwrap();
        }
        let all: Vec<String> = tracked.iter().chain(&added).cloned().collect();
        assert!(all.iter().map(|p| p.len() + 1).sum::<usize>() > 200_000, "the paths must not fit in an argument list");
        let staged = || run_s(&d, &["diff", "--cached", "--name-only", "-z"]).unwrap().split_terminator('\0').count();

        stage(&d, &all).unwrap();
        assert_eq!(staged(), all.len(), "a1.txt was staged too, or a file was left out");
        unstage(&d, &all).unwrap();
        assert_eq!(staged(), 0);

        // roll back with every kind of entry: modified, added to the index, and untracked
        stage(&d, &added[..500]).unwrap();
        let files: Vec<FileStatus> = status(&d).unwrap().files.into_iter().filter(|f| f.path != "a1.txt").collect();
        assert_eq!(files.len(), all.len());
        rollback(&d, &files).unwrap();
        let left: Vec<String> = status(&d).unwrap().files.into_iter().map(|f| f.path).collect();
        assert_eq!(left, ["a1.txt"], "only the file that was not passed keeps its change");
        assert_eq!(fs::read_to_string(d.join("a1.txt")).unwrap(), "y\n");
        assert_eq!(fs::read_to_string(d.join("a[1].txt")).unwrap(), "x\n");
        assert!(!d.join(&added[0]).exists() && !d.join(&added[999]).exists());
    }

    #[test]
    fn many_paths_are_unstaged_before_the_first_commit() {
        let d = TempDir::repo("many-paths-no-head");
        let all: Vec<String> = (0..1500).map(|i| format!("a-file-with-a-rather-long-name-{i:05}.txt")).chain(["a[1].txt".into()]).collect();
        for f in all.iter().chain(&["a1.txt".to_string()]) {
            fs::write(d.join(f), "x\n").unwrap();
        }
        sh(&d, &["add", "."]);
        unstage(&d, &all).unwrap();
        assert_eq!(run_s(&d, &["ls-files"]).unwrap().trim(), "a1.txt");
    }
}
