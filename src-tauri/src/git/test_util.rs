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
    commit(r, msg, CommitOptions::default()).unwrap();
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

/// Gives `d` a remote `origin` whose upload-pack never answers, so a fetch from it hangs: a script
/// that waits on `sleep`, writes its process group id to `<dir>/pgid` once running, and on SIGTERM
/// touches `<dir>/term` and exits, or with `ignore_term` ignores SIGTERM. Returns <dir> (beside `d`).
#[cfg(unix)]
pub fn hanging_remote(d: &Path, ignore_term: bool) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let dir = d.with_file_name(format!("{}-hang", d.file_name().unwrap().to_string_lossy()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let on_term =
        if ignore_term { "trap '' TERM".to_string() } else { format!("trap 'touch \"{}\"; exit 1' TERM", dir.join("term").display()) };
    let pgid = dir.join("pgid").display().to_string();
    let script = dir.join("upload-pack.sh");
    fs::write(
        &script,
        format!("#!/bin/sh\n{on_term}\nps -o pgid= -p $$ | tr -d ' ' > \"{pgid}.tmp\" && mv \"{pgid}.tmp\" \"{pgid}\"\nsleep 30 &\nwait\n"),
    )
    .unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    sh(d, &["remote", "add", "origin", &d.display().to_string()]);
    sh(d, &["config", "remote.origin.uploadpack", &script.display().to_string()]);
    dir
}

/// The process group of `hanging_remote`'s script, once git has started it (waits up to 10 s).
#[cfg(unix)]
pub fn hanging_group(dir: &Path) -> libc::pid_t {
    for _ in 0..200 {
        if let Some(g) = fs::read_to_string(dir.join("pgid")).ok().and_then(|s| s.trim().parse().ok()) {
            return g;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    panic!("the fetch never reached the remote");
}

/// Whether any process of the group `pgid` is left, waiting up to 2 s for it to empty.
#[cfg(unix)]
pub fn group_alive(pgid: libc::pid_t) -> bool {
    // SAFETY: signal 0 only checks that the group exists
    let alive = || unsafe { libc::kill(-pgid, 0) } == 0;
    (0..40).all(|_| {
        std::thread::sleep(std::time::Duration::from_millis(50));
        alive()
    })
}

/// The `*.lock` files under `dir`, at any depth.
#[cfg(unix)]
pub fn lock_files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            out.extend(lock_files(&p));
        } else if p.extension().is_some_and(|x| x == "lock") {
            out.push(p);
        }
    }
    out
}
