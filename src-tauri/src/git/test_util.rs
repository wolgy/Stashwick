//! Throwaway repositories for the tests.

use super::*;
use std::fs;

pub fn sh(repo: &Path, args: &[&str]) {
    run(repo, args).unwrap_or_else(|e| panic!("git {args:?}: {e}"));
}

/// A new repository in the temp folder, on `main`, with a committer and no signing or line ending
/// conversion; the test removes it. TempDir::repo makes one that is removed by itself.
pub fn tmp_repo(name: &str) -> PathBuf {
    let d = empty_dir(&std::env::temp_dir().join(format!("stashwick-test-{name}-{}", std::process::id())));
    sh(&d, &["init", "-q", "-b", "main"]);
    sh(&d, &["config", "user.name", "T"]);
    sh(&d, &["config", "user.email", "t@example.com"]);
    sh(&d, &["config", "commit.gpgsign", "false"]);
    sh(&d, &["config", "core.autocrlf", "false"]);
    d
}

/// `d`, created empty (what an earlier run left there removed).
fn empty_dir(d: &Path) -> PathBuf {
    let _ = fs::remove_dir_all(d);
    fs::create_dir_all(d).unwrap();
    d.to_path_buf()
}

/// A folder of a test (a repository, a bare remote, a worktree), removed when dropped, also when
/// the test fails on the way. Used as its path.
pub struct TempDir(PathBuf);

impl TempDir {
    /// A new repository like tmp_repo's.
    pub fn repo(name: &str) -> Self {
        TempDir(tmp_repo(name))
    }

    /// A new empty folder.
    pub fn empty(name: &str) -> Self {
        TempDir(empty_dir(&std::env::temp_dir().join(format!("stashwick-test-{name}-{}", std::process::id()))))
    }

    /// A new bare repository (a remote to push to and fetch from), its HEAD on `main`.
    pub fn bare(name: &str) -> Self {
        let d = TempDir::empty(name);
        sh(&d, &["init", "-q", "--bare", "-b", "main"]);
        d
    }

    /// A path next to `dir`, named after it with `suffix` (a linked worktree's folder), with
    /// nothing there yet.
    pub fn beside(dir: &Path, suffix: &str) -> Self {
        let p = dir.with_file_name(format!("{}-{suffix}", dir.file_name().unwrap().to_string_lossy()));
        let _ = fs::remove_dir_all(&p);
        TempDir(p)
    }

    /// The path as a string, as the worktree functions take it.
    pub fn text(&self) -> String {
        self.0.to_string_lossy().into_owned()
    }
}

impl std::ops::Deref for TempDir {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

impl AsRef<Path> for TempDir {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The full hash `x` (a revision) names in `r`.
pub fn rev(r: &Path, x: &str) -> String {
    run_s(r, &["rev-parse", x]).unwrap().trim().to_string()
}

/// Commits `files` (name, content) with `msg` and returns the new HEAD.
pub fn commit_with(r: &Path, files: &[(&str, &str)], msg: &str) -> String {
    let files: Vec<(&str, &[u8])> = files.iter().map(|(p, c)| (*p, c.as_bytes())).collect();
    commit_bytes(r, &files, msg)
}

/// commit_with for content that need not be text.
pub fn commit_bytes(r: &Path, files: &[(&str, &[u8])], msg: &str) -> String {
    for (p, c) in files {
        fs::write(r.join(p), c).unwrap();
    }
    stage(r, &files.iter().map(|(p, _)| p.to_string()).collect::<Vec<_>>()).unwrap();
    commit(r, msg, CommitOptions::default()).unwrap();
    rev(r, "HEAD")
}

pub fn subjects_of(r: &Path) -> Vec<String> {
    run_s(r, &["log", "--format=%s", "HEAD"]).unwrap().lines().map(String::from).collect()
}

/// A repository with a linked worktree on the new branch `agent`, two commits ahead of main: the
/// repository, the worktree, and the worktree's path as text.
pub fn finish_setup(name: &str) -> (TempDir, TempDir, String) {
    let r = TempDir::repo(name);
    commit_with(&r, &[("a.txt", "a\n"), ("b.txt", "b\n")], "base");
    let wt = TempDir::beside(&r, "agent");
    let wts = wt.text();
    worktree_add(&r, &wts, WorktreeMode::New, "agent", "main").unwrap();
    commit_with(&wt, &[("a.txt", "a agent\n")], "a1");
    commit_with(&wt, &[("n.txt", "n\n")], "a2");
    (r, wt, wts)
}

/// Gives `d` a remote `origin` whose upload-pack never answers, so a fetch from it hangs: a script
/// that waits on `sleep`, writes its process group id to `<dir>/pgid` once running, and on SIGTERM
/// touches `<dir>/term` and exits, or with `ignore_term` ignores SIGTERM. Returns <dir> (beside `d`).
#[cfg(unix)]
pub fn hanging_remote(d: &Path, ignore_term: bool) -> TempDir {
    use std::os::unix::fs::PermissionsExt;
    let dir = TempDir::beside(d, "hang");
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
