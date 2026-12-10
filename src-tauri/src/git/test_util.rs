//! Throwaway repositories for the tests.

use super::*;
use std::fs;

pub fn sh(repo: &Path, args: &[&str]) {
    run(repo, args).unwrap_or_else(|e| panic!("git {args:?}: {e}"));
}

pub fn tmp_repo(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("stashwick-test-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    sh(&d, &["init", "-q", "-b", "main"]);
    sh(&d, &["config", "user.name", "T"]);
    sh(&d, &["config", "user.email", "t@example.com"]);
    sh(&d, &["config", "commit.gpgsign", "false"]);
    sh(&d, &["config", "core.autocrlf", "false"]);
    d
}

/// Commits `files` (name, content) with `msg` and returns the new HEAD.
pub fn commit_with(r: &Path, files: &[(&str, &str)], msg: &str) -> String {
    for (p, c) in files {
        fs::write(r.join(p), c).unwrap();
    }
    stage(r, &files.iter().map(|(p, _)| p.to_string()).collect::<Vec<_>>()).unwrap();
    commit(r, msg, false, false).unwrap();
    run_s(r, &["rev-parse", "HEAD"]).unwrap().trim().to_string()
}

pub fn subjects_of(r: &Path) -> Vec<String> {
    run_s(r, &["log", "--format=%s", "HEAD"]).unwrap().lines().map(String::from).collect()
}

/// A repository with a linked worktree on the new branch `agent`, two commits ahead of main.
pub fn finish_setup(name: &str) -> (PathBuf, PathBuf, String) {
    let r = tmp_repo(name);
    commit_with(&r, &[("a.txt", "a\n"), ("b.txt", "b\n")], "base");
    let wt = r.with_file_name(format!("{}-agent", r.file_name().unwrap().to_string_lossy()));
    let _ = fs::remove_dir_all(&wt);
    let wts = wt.to_string_lossy().into_owned();
    worktree_add(&r, &wts, WorktreeMode::New, "agent", "main").unwrap();
    commit_with(&wt, &[("a.txt", "a agent\n")], "a1");
    commit_with(&wt, &[("n.txt", "n\n")], "a2");
    (r, wt, wts)
}
