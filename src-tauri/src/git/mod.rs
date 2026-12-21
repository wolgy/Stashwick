//! Thin layer over the user's installed `git` executable.
//! Every function is synchronous; lib.rs runs them on a blocking thread pool.

use crate::lock;
use crate::patch::{self, FileDiff};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex, RwLock};

pub type R<T> = Result<T, String>;

mod base;
mod blame;
mod branches;
mod cache;
mod clone;
mod compare;
mod conflicts;
mod diff;
mod finish;
mod ignore;
mod index;
mod locks;
mod log;
mod protect;
mod rebase;
mod remote;
mod repo;
mod stash;
mod status;
#[cfg(test)]
pub(crate) mod test_util;
mod workspace;
mod worktrees;

pub use base::*;
pub use blame::*;
pub use branches::*;
pub use clone::*;
pub use compare::*;
pub use conflicts::*;
pub use diff::*;
pub use finish::*;
pub use ignore::*;
pub use index::*;
pub use locks::*;
pub use log::*;
pub use protect::*;
pub use rebase::*;
pub use remote::*;
pub use repo::*;
pub use stash::*;
pub use status::*;
pub use workspace::*;
pub use worktrees::*;

static GIT_EXE: RwLock<String> = RwLock::new(String::new());
const MAX_DIFF_BYTES: usize = 8 * 1024 * 1024;

pub fn set_git_exe(path: &str) {
    // a panic elsewhere while holding it leaves a plain string: still usable (like `lock`)
    *GIT_EXE.write().unwrap_or_else(|e| e.into_inner()) = path.trim().to_string();
}

fn exe() -> String {
    let g = GIT_EXE.read().unwrap_or_else(|e| e.into_inner());
    if g.is_empty() { "git".into() } else { g.clone() }
}

/// `git --version` of the git that runs (Settings' path, else the one on PATH).
pub fn version() -> R<String> {
    run_s(&std::env::temp_dir(), &["--version"]).map(|s| s.trim().to_string())
}

/// `p` with links resolved, or as given when it doesn't exist (for comparing paths).
fn canonical(p: &Path) -> PathBuf {
    std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf())
}

/// Whether two paths lead to the same place (links resolved).
fn same_path(a: &str, b: &str) -> bool {
    canonical(Path::new(a)) == canonical(Path::new(b))
}

/// What a git that ran did (`run_full`; see `run` for the other ways to run git).
pub struct Out {
    pub ok: bool,
    pub stdout: Vec<u8>,
    pub stderr: String,
}

pub fn run_full(repo: &Path, args: &[&str], input: Option<Vec<u8>>) -> R<Out> {
    run_full_env(repo, args, input, &[])
}

/// Like `run_full`, with extra environment variables that override the defaults below.
fn run_full_env(repo: &Path, args: &[&str], input: Option<Vec<u8>>, envs: &[(&str, &str)]) -> R<Out> {
    collect(start(git_command(repo, args, input.is_some(), envs), input)?, None)
}

/// How long git's output is still waited for once git itself has exited. git has written all of its
/// output by then, so this only covers what is still on its way through the pipes. But a pipe ends
/// only when every process that has it open has closed it, and a hook can leave one running
/// (post-commit: `npm run watch &`): waiting for the end would make the commit last as long as
/// that process does, holding the repository lock all the while.
const PIPE_GRACE: std::time::Duration = std::time::Duration::from_millis(200);
/// How often a waiting read looks whether git has exited, or the operation was cancelled.
const RUN_TICK: std::time::Duration = std::time::Duration::from_millis(50);

/// A started git (`start`). Two threads read its pipes, so that git never waits on a full one and
/// this side never waits on a pipe that stays open after git has exited (PIPE_GRACE). Read its
/// stdout with `next_chunk` or as a `BufRead`, then call `end`. Dropping it stops a git that still
/// runs (git only, not what a hook left running).
///
/// When the output is given up after PIPE_GRACE, the two threads live on until the process that
/// holds the pipes exits: they read and throw away what it writes. Closing the pipes instead would
/// end that process at its next write (SIGPIPE), and it may be the user's dev server.
struct Running {
    child: std::process::Child,
    /// stdout in pieces; at most 8 wait here, so a git that is read slowly (LogCursor) waits too
    out: std::sync::mpsc::Receiver<Vec<u8>>,
    /// stdout is over: the pipe ended, or PIPE_GRACE of waiting after git exited
    out_ended: bool,
    /// the piece `BufRead` reads from, and how much of it is read
    chunk: Vec<u8>,
    pos: usize,
    /// stderr so far
    err: Arc<Mutex<Vec<u8>>>,
    /// disconnected once stderr has ended
    err_done: std::sync::mpsc::Receiver<()>,
    /// git's exit status, and when it was seen
    exited: Option<(std::process::ExitStatus, std::time::Instant)>,
    /// how long `next_chunk` has waited for output since git exited: PIPE_GRACE of it ends stdout
    waited: std::time::Duration,
}

/// Start `cmd` (from `git_command`, which pipes stdout and stderr), writing `input` to its stdin.
fn start(mut cmd: Command, input: Option<Vec<u8>>) -> R<Running> {
    use std::io::{ErrorKind, Read};
    let mut child = cmd.spawn().map_err(spawn_error)?;
    if let Some(data) = input {
        let mut stdin = child.stdin.take().unwrap();
        std::thread::spawn(move || stdin.write_all(&data));
    }
    let mut stdout = child.stdout.take().unwrap();
    let (tx, out) = std::sync::mpsc::sync_channel::<Vec<u8>>(8);
    std::thread::spawn(move || {
        let mut buf = vec![0u8; 64 * 1024];
        // None once nobody reads any more: the rest is thrown away
        let mut tx = Some(tx);
        loop {
            match stdout.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    if tx.as_ref().is_some_and(|t| t.send(buf[..n].to_vec()).is_err()) {
                        tx = None;
                    }
                }
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(_) => break,
            }
        }
    });
    let mut stderr = child.stderr.take().unwrap();
    let err = Arc::new(Mutex::new(Vec::new()));
    let kept = Arc::downgrade(&err);
    let (done, err_done) = std::sync::mpsc::channel::<()>();
    std::thread::spawn(move || {
        let _done = done;
        let mut buf = [0u8; 8 * 1024];
        loop {
            match stderr.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    // gone once the Running is dropped: the rest is thrown away
                    if let Some(e) = kept.upgrade() {
                        lock(&e).extend_from_slice(&buf[..n]);
                    }
                }
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(_) => break,
            }
        }
    });
    Ok(Running { child, out, out_ended: false, chunk: Vec::new(), pos: 0, err, err_done, exited: None, waited: std::time::Duration::ZERO })
}

impl Running {
    /// The next piece of stdout; None at its end, or after PIPE_GRACE of waiting for more once git
    /// exited with the pipe still open. With `cancelled`, git is stopped (`stop`) as soon as it says so (asked every
    /// RUN_TICK), with the error `cancelled_error()`.
    fn next_chunk(&mut self, cancelled: Option<&dyn Fn() -> bool>) -> R<Option<Vec<u8>>> {
        use std::sync::mpsc::RecvTimeoutError::{Disconnected, Timeout};
        while !self.out_ended {
            if cancelled.is_some_and(|c| c()) {
                stop(&mut self.child);
                return Err(cancelled_error());
            }
            // After git exited, only the time spent waiting here counts towards PIPE_GRACE: what git
            // wrote before it exited is all in the pipe, and a slow reader (LogCursor, a page at a
            // time) still gets it however long it was away. A process a hook left running that keeps
            // writing makes each wait short, but they add up.
            let exited = self.exited.is_some();
            if exited && self.waited >= PIPE_GRACE {
                self.out_ended = true;
                break;
            }
            let wait = if exited { PIPE_GRACE - self.waited } else { RUN_TICK };
            let since = std::time::Instant::now();
            let got = self.out.recv_timeout(wait);
            if exited {
                self.waited += since.elapsed();
            } else if let Some(s) = self.child.try_wait().map_err(|e| e.to_string())? {
                // looked at on every piece, not only when output pauses: that process may write
                // more often than RUN_TICK
                self.exited = Some((s, std::time::Instant::now()));
            }
            match got {
                Ok(c) => return Ok(Some(c)),
                Err(Disconnected) => self.out_ended = true,
                Err(Timeout) => {}
            }
        }
        Ok(None)
    }

    /// Wait for git to exit: whether it succeeded, and its stderr (what arrived up to PIPE_GRACE
    /// after the exit). Call it after stdout was read to its end: a git that still has output to
    /// write never exits. `cancelled` as for `next_chunk`.
    fn end(&mut self, cancelled: Option<&dyn Fn() -> bool>) -> R<(bool, String)> {
        let (status, at) = match self.exited {
            Some(x) => x,
            None => {
                let status = match cancelled {
                    None => self.child.wait().map_err(|e| e.to_string())?,
                    // stdout has ended, so git is about to exit: a short sleep
                    Some(c) => loop {
                        if let Some(s) = self.child.try_wait().map_err(|e| e.to_string())? {
                            break s;
                        }
                        if c() {
                            stop(&mut self.child);
                            return Err(cancelled_error());
                        }
                        std::thread::sleep(std::time::Duration::from_millis(5));
                    },
                };
                (status, std::time::Instant::now())
            }
        };
        self.exited = Some((status, at));
        // returns at once when stderr has ended (the usual case)
        let _ = self.err_done.recv_timeout(PIPE_GRACE.saturating_sub(at.elapsed()));
        let stderr = lossy(&std::mem::take(&mut *lock(&self.err)));
        Ok((status.success(), stderr))
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        // nothing to stop when git was waited for already (`end`, `stop`)
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl std::io::Read for Running {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        use std::io::BufRead;
        let have = self.fill_buf()?;
        let n = have.len().min(buf.len());
        buf[..n].copy_from_slice(&have[..n]);
        self.consume(n);
        Ok(n)
    }
}

impl std::io::BufRead for Running {
    fn fill_buf(&mut self) -> std::io::Result<&[u8]> {
        if self.pos >= self.chunk.len() {
            self.chunk = self.next_chunk(None).map_err(std::io::Error::other)?.unwrap_or_default();
            self.pos = 0;
        }
        Ok(&self.chunk[self.pos..])
    }

    fn consume(&mut self, n: usize) {
        self.pos = (self.pos + n).min(self.chunk.len());
    }
}

/// All of a started git's output, and whether it succeeded. `cancelled` as for `next_chunk`.
fn collect(mut git: Running, cancelled: Option<&dyn Fn() -> bool>) -> R<Out> {
    let mut stdout = Vec::new();
    while let Some(c) = git.next_chunk(cancelled)? {
        if stdout.is_empty() { stdout = c } else { stdout.extend_from_slice(&c) }
    }
    let (ok, stderr) = git.end(cancelled)?;
    Ok(Out { ok, stdout, stderr })
}

/// Like `run`, reading at most `cap` bytes of output: None when there is more (git is stopped then,
/// instead of holding all of a huge diff or file in memory first).
fn run_capped(repo: &Path, args: &[&str], cap: usize) -> R<Option<Vec<u8>>> {
    let mut git = start(git_command(repo, args, false, &[]), None)?;
    let mut stdout = Vec::new();
    while let Some(c) = git.next_chunk(None)? {
        stdout.extend_from_slice(&c);
        if stdout.len() > cap {
            return Ok(None); // dropping `git` stops it
        }
    }
    let (ok, stderr) = git.end(None)?;
    let o = Out { ok, stdout, stderr };
    if o.ok { Ok(Some(o.stdout)) } else { Err(err_of(&o)) }
}

/// Like `run` (with `input` on stdin), stopping git as soon as `cancelled()` (checked every 50 ms)
/// says so: for slow reads the user can move on from, like a blame of a long history.
fn run_cancellable(repo: &Path, args: &[&str], input: Option<Vec<u8>>, cancelled: impl Fn() -> bool) -> R<Vec<u8>> {
    let o = run_full_cancellable(repo, args, input, cancelled)?;
    if o.ok { Ok(o.stdout) } else { Err(err_of(&o)) }
}

/// `run_full` that stops git as soon as `cancelled()` (checked every 50 ms) says so, with the
/// error `cancelled_error()`. On Unix git gets its own process group, so that the stop reaches its
/// helpers (ssh, git-remote-https, upload-pack) too; see `stop`.
fn run_full_cancellable(repo: &Path, args: &[&str], input: Option<Vec<u8>>, cancelled: impl Fn() -> bool) -> R<Out> {
    if cancelled() {
        return Err(cancelled_error());
    }
    let mut cmd = git_command(repo, args, input.is_some(), &[]);
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut cmd, 0);
    collect(start(cmd, input)?, Some(&cancelled))
}

/// Send `sig` to the process group of `pid`, a process started in a group of its own
/// (`process_group(0)`, so the group's id is its pid): it and what it started. False when the
/// group is gone. libc::kill rather than running `kill -TERM -<pgid>`: nothing to start (or find
/// on PATH) while something already hangs, and libc is in the build anyway (tauri, notify use it).
#[cfg(unix)]
pub(crate) fn signal_group(pid: u32, sig: libc::c_int) -> bool {
    // SAFETY: kill() only sends a signal, to that group; it exists until all its processes are reaped
    unsafe { libc::kill(-(pid as libc::pid_t), sig) == 0 }
}

/// Stop a git started by `run_full_cancellable` and wait for it. On Unix: SIGTERM to its process
/// group, so that git's signal handlers remove its lock files (refs/…/*.lock, shallow.lock) and its
/// helpers end too (SIGKILL would orphan them), then SIGKILL to what is left of the group after
/// 2 s. On Windows `kill()`.
fn stop(child: &mut std::process::Child) {
    #[cfg(unix)]
    {
        let pid = child.id();
        let signal = |sig| signal_group(pid, sig);
        if signal(libc::SIGTERM) {
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
            // git is reaped here once it exits (a zombie would keep the group alive); then wait
            // for its helpers
            while (child.try_wait().is_ok_and(|s| s.is_none()) || signal(0)) && std::time::Instant::now() < deadline {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            signal(libc::SIGKILL);
        }
    }
    let _ = child.kill();
    let _ = child.wait();
}

/// The error of a git stopped by `run_full_cancellable`: a newer request replaced it (blame), or
/// the user cancelled it (lib.rs gives it the code `cancelled`).
pub fn cancelled_error() -> String {
    msg!("git.cancelled")
}

// ───────── cancellable operations (fetch, push) ─────────

/// The stop flags of the operations the user can cancel now, by the id the frontend gave them.
static CANCELS: LazyLock<Mutex<HashMap<u32, Arc<AtomicBool>>>> = LazyLock::new(Default::default);

thread_local! {
    /// The stop flag of the cancellable operation running on this thread. `run_op_cancellable`
    /// reads it, so fetch and push keep their signatures, and their other callers can't cancel.
    static CANCEL: std::cell::RefCell<Option<Arc<AtomicBool>>> = const { std::cell::RefCell::new(None) };
}

/// A fetch or push the user can cancel (`cancel_op`), registered under `id` until dropped.
/// lib.rs makes it before the command waits for the repository locks, so a Cancel reaches it then too.
pub struct Cancellable {
    id: u32,
    flag: Arc<AtomicBool>,
}

impl Cancellable {
    pub fn new(id: u32) -> Self {
        let flag = Arc::new(AtomicBool::new(false));
        lock(&CANCELS).insert(id, flag.clone());
        Cancellable { id, flag }
    }

    /// Run `f` on this thread as this operation: its `run_op_cancellable` gits stop on a cancel.
    pub fn run<T>(&self, f: impl FnOnce() -> T) -> T {
        with_cancel(Some(self.flag.clone()), f)
    }
}

impl Drop for Cancellable {
    fn drop(&mut self) {
        let mut m = lock(&CANCELS);
        if m.get(&self.id).is_some_and(|f| Arc::ptr_eq(f, &self.flag)) {
            m.remove(&self.id);
        }
    }
}

/// Cancel the running operation `id`; false when there is none (it ended). Takes no repository lock.
pub fn cancel_op(id: u32) -> bool {
    lock(&CANCELS).get(&id).map(|f| f.store(true, Ordering::Relaxed)).is_some()
}

/// The stop flag of the operation running on this thread, to hand on to worker threads (with_cancel).
fn cancel_flag() -> Option<Arc<AtomicBool>> {
    CANCEL.with_borrow(|c| c.clone())
}

/// Was the operation running on this thread cancelled?
fn cancel_requested() -> bool {
    CANCEL.with_borrow(|c| c.as_ref().is_some_and(|f| f.load(Ordering::Relaxed)))
}

/// Run `f` with `flag` as this thread's stop flag; the previous one is back afterwards, also after
/// a panic (the blocking pool reuses its threads).
fn with_cancel<T>(flag: Option<Arc<AtomicBool>>, f: impl FnOnce() -> T) -> T {
    struct Restore(Option<Arc<AtomicBool>>);
    impl Drop for Restore {
        fn drop(&mut self) {
            CANCEL.set(self.0.take());
        }
    }
    let _restore = Restore(CANCEL.replace(flag));
    f()
}

/// `run_op` that stops when the operation it runs in (Cancellable::run) is cancelled: for the
/// network commands that can hang (fetch, push), which a stop leaves without a half-done change.
fn run_op_cancellable(repo: &Path, args: &[&str]) -> R<String> {
    match cancel_flag() {
        Some(f) => op_output(run_full_cancellable(repo, args, None, || f.load(Ordering::Relaxed))?),
        None => run_op(repo, args),
    }
}

fn spawn_error(e: std::io::Error) -> String {
    msg!("git.spawnFailed", exe = exe(), error = e.to_string())
}

/// The git command for `args` with the settings every call gets; stdout and stderr piped.
fn git_command(repo: &Path, args: &[&str], input: bool, envs: &[(&str, &str)]) -> Command {
    // the login shell's variables first: the settings below and `envs` override them
    let mut cmd = crate::env::command_with_shell_env(&exe());
    cmd.arg("-C")
        .arg(repo)
        .args(["-c", "core.quotepath=false", "-c", "color.ui=never", "-c", "log.showSignature=false"])
        // Read-only commands must not write: `git status` and `git diff` refresh the index's stat
        // data when they can, and the file watcher would see that as a change (a refresh loop).
        // `git diff` does it even with GIT_OPTIONAL_LOCKS=0; this setting stops it. Operations that
        // change the repository still take their locks and refresh the index as usual.
        .args(["-c", "diff.autoRefreshIndex=false"])
        // A changed submodule shows as its two commit ids, whatever the repository's or the user's
        // `diff.submodule` says: with `log` or `diff` git runs another git inside the submodule's
        // folder for every diff, for a log or diff that Stashwick doesn't show.
        .args(["-c", "diff.submodule=short"])
        // Stashwick reads and writes commit messages as UTF-8. The user's config may say otherwise
        // (`i18n.logOutputEncoding=gbk`, or `i18n.commitEncoding=gbk`, which is also the default
        // for the log output): a Chinese subject then comes out of `git log` as GBK bytes. Both
        // are set: with only the output forced, a message committed here as UTF-8 but labelled
        // gbk by the user's `i18n.commitEncoding` would be converted a second time.
        .args(["-c", "i18n.logOutputEncoding=UTF-8", "-c", "i18n.commitEncoding=UTF-8"])
        .args(if fsmonitor_allowed(repo, args) { &[][..] } else { &["-c", "core.fsmonitor=false"][..] })
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_EDITOR", "true")
        .env("GIT_SEQUENCE_EDITOR", "true")
        .env("GIT_MERGE_AUTOEDIT", "no")
        .env("GIT_PAGER", "cat")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("LANGUAGE", "C")
        .env("LC_MESSAGES", "C")
        .env_remove("LC_ALL") // would override LC_MESSAGES; we parse some git messages
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .stdin(if input { Stdio::piped() } else { Stdio::null() });
    // sign-in prompts go to the app's window (askpass.rs)
    cmd.envs(crate::askpass::env().iter().map(|(k, v)| (*k, v.as_str())));
    cmd.envs(envs.iter().copied());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    cmd
}

/// May git use the user's `core.fsmonitor` in `repo`? It saves the whole-tree scan on every status
/// of a large repository. But `core.fsmonitor=<cmd>` in a downloaded repository's .git/config would
/// run <cmd> on open (status, diff, blame, check-attr, check-ignore and ls-files all start the
/// monitor), so it is turned off when the repository's own config (local or worktree scope) sets
/// it to anything but a boolean: git's built-in monitor (`true`), or a hook command from the
/// user's global or system config, is used as configured.
fn fsmonitor_allowed(repo: &Path, args: &[&str]) -> bool {
    // the lookup's own calls, and calls outside a repository: nothing to monitor
    if matches!(args.first(), None | Some(&("rev-parse" | "config" | "--version" | "clone" | "init" | "ls-remote"))) {
        return false;
    }
    // a checkout's root only (`dirs` caches those; a subfolder would cost a rev-parse per call)
    if !repo.join(".git").exists() {
        return false;
    }
    let Ok(d) = dirs(repo) else { return false };
    let mtime = |p: PathBuf| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    // the repository's config files as they are now; the global config is read again every 5 min
    let key = (mtime(d.common_dir.join("config")), mtime(d.git_dir.join("config.worktree")));
    if let Some((k, at, ok)) = lock(&FSMONITOR).get(repo)
        && *k == key
        && at.elapsed() < std::time::Duration::from_secs(300)
    {
        return *ok;
    }
    let ok = match run_full(repo, &["config", "--show-scope", "--get-all", "core.fsmonitor"], None) {
        // exit 1: not set anywhere
        Ok(o) if o.ok || (o.stdout.is_empty() && o.stderr.trim().is_empty()) => fsmonitor_safe(&lossy(&o.stdout)),
        _ => false,
    };
    lock(&FSMONITOR).insert(repo.to_path_buf(), (key, std::time::Instant::now(), ok));
    ok
}

/// The modification times of a checkout's config and config.worktree.
type ConfigStamp = (Option<std::time::SystemTime>, Option<std::time::SystemTime>);
/// `fsmonitor_allowed` per checkout: the config it was read from, when, and the answer.
type FsmonitorEntry = (ConfigStamp, std::time::Instant, bool);
static FSMONITOR: LazyLock<Mutex<HashMap<PathBuf, FsmonitorEntry>>> = LazyLock::new(Default::default);

/// From `git config --show-scope --get-all core.fsmonitor`: no local or worktree value other than
/// a boolean.
fn fsmonitor_safe(scoped: &str) -> bool {
    scoped.lines().all(|l| match l.split_once('\t') {
        Some(("local" | "worktree", v)) => {
            matches!(v.trim().to_ascii_lowercase().as_str(), "true" | "false" | "yes" | "no" | "on" | "off" | "1" | "0" | "")
        }
        _ => true,
    })
}

fn err_of(o: &Out) -> String {
    let e = o.stderr.trim();
    if !e.is_empty() {
        return e.to_string();
    }
    let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
    if s.is_empty() { msg!("git.commandFailed") } else { s }
}

/// Run `git <args>` in `repo`: its stdout, or its stderr as the error when it fails.
///
/// The other ways to run git are named by what they return and what they add:
/// - `run_s`: `run` with stdout as text
/// - `run_full`: the whole `Out` (success, stdout, stderr); git failing is no error, only not
///   starting it is
/// - `run_op`: for operations whose output the user sees: stdout and stderr as one text, as the
///   result or as the error (op_output)
///
/// and suffixed with what they add to those: `_in` input on stdin, `_env` environment variables,
/// `_paths` paths given on stdin however many, `_capped` a limit on the output read,
/// `_cancellable` stopping git when asked to (a stop condition, or the running Cancellable).
pub fn run(repo: &Path, args: &[&str]) -> R<Vec<u8>> {
    let o = run_full(repo, args, None)?;
    if o.ok { Ok(o.stdout) } else { Err(err_of(&o)) }
}

pub fn run_s(repo: &Path, args: &[&str]) -> R<String> {
    run(repo, args).map(|b| String::from_utf8_lossy(&b).into_owned())
}

/// Run and return combined stdout+stderr (for user-facing output of mutating ops).
pub fn run_op(repo: &Path, args: &[&str]) -> R<String> {
    run_op_in(repo, args, None)
}

fn run_op_in(repo: &Path, args: &[&str], input: Option<Vec<u8>>) -> R<String> {
    run_op_env(repo, args, input, &[])
}

fn run_op_env(repo: &Path, args: &[&str], input: Option<Vec<u8>>, envs: &[(&str, &str)]) -> R<String> {
    op_output(run_full_env(repo, args, input, envs)?)
}

/// What run_op returns for a git that ran: its stdout and stderr together, or them as the error.
fn op_output(o: Out) -> R<String> {
    let s = join_output(&[String::from_utf8_lossy(&o.stdout).trim(), o.stderr.trim()]);
    if o.ok { Ok(s) } else { Err(if s.is_empty() { msg!("git.commandFailed") } else { s }) }
}

/// The output of several steps as one text for the user: a line break between them, empty ones left out.
fn join_output<S: AsRef<str>>(parts: &[S]) -> String {
    parts.iter().map(AsRef::as_ref).filter(|p| !p.is_empty()).collect::<Vec<_>>().join("\n")
}

fn lossy(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

/// Between the fields of a record in the formats Stashwick asks git for (`%x1f`, `%1f`): a
/// character that no name, subject or path contains.
const FIELD_SEP: char = '\x1f';
/// After each record whose last field can span lines, such as a commit message (`%x1e`).
const RECORD_SEP: char = '\x1e';

/// The `N` fields of `rec`, split at FIELD_SEP; None when it has fewer. The last field keeps any
/// separators after it, so a format can end with free text (`%s`, `%B`).
fn fields<const N: usize>(rec: &str) -> Option<[&str; N]> {
    fields_by(rec, FIELD_SEP)
}

/// `fields` split at `sep`, for git's own fixed formats (`status --porcelain=v2`, `diff --raw`).
fn fields_by<const N: usize>(rec: &str, sep: char) -> Option<[&str; N]> {
    let mut parts = rec.splitn(N, sep);
    let mut out = [""; N];
    for f in &mut out {
        *f = parts.next()?;
    }
    Some(out)
}

/// Resolve a repo-relative path, refusing anything that would escape the
/// working tree (absolute paths, `..`, drive prefixes). `Path::join` silently
/// discards the base for absolute input, so every filesystem access to a
/// caller-supplied path must go through here.
pub fn in_repo(repo: &Path, rel: &str) -> R<PathBuf> {
    use std::path::Component;
    let p = Path::new(rel);
    if rel.is_empty() || p.components().any(|c| !matches!(c, Component::Normal(_) | Component::CurDir)) {
        return Err(msg!("git.outsideRepo", path = rel));
    }
    Ok(repo.join(p))
}

/// `path` as a pathspec git takes literally: a file named `a[12].txt` would otherwise also match
/// `a1.txt` and `a2.txt` (and a rollback would discard their changes too). Per path instead of
/// GIT_LITERAL_PATHSPECS, which git would pass on to the user's hooks.
fn lit(path: &str) -> String {
    format!(":(literal){path}")
}

/// `s` with the glob characters `*`, `?`, `[` and `\` escaped: in a `.gitignore` line or a
/// `:(glob)` pathspec it then matches only itself.
fn escape_glob(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if matches!(c, '*' | '?' | '[' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

fn lits<S: AsRef<str>>(paths: impl IntoIterator<Item = S>) -> Vec<String> {
    paths.into_iter().map(|p| lit(p.as_ref())).collect()
}

/// `run_op` for a git command that works on `paths`, however many: git reads them from stdin
/// (`--pathspec-from-file`, in add, reset and restore since git 2.25 and in rm since 2.26) instead
/// of taking them as arguments. All arguments of one process share a size limit (about 1 MB on
/// macOS, 32,767 characters on Windows, which a few hundred paths reach), and past it git does not
/// start at all. Each path is still a literal pathspec, see `lit`. Like `git <args> --` with no
/// path after it, an empty `paths` leaves the choice to git: add and reset take every file,
/// restore and rm refuse.
fn run_op_paths<S: AsRef<str>>(repo: &Path, args: &[&str], paths: impl IntoIterator<Item = S>) -> R<String> {
    let mut input = Vec::new();
    for p in paths {
        input.extend_from_slice(lit(p.as_ref()).as_bytes());
        input.push(0);
    }
    let mut a = args.to_vec();
    a.extend(["--pathspec-from-file=-", "--pathspec-file-nul"]);
    run_op_in(repo, &a, Some(input))
}

/// How `git cat-file` and `git show` name `path`'s blob in the index: stage 0 named, or `:1:x` would
/// be stage 1 of `x` for a file named `1:x`.
fn index_blob(path: &str) -> String {
    format!(":0:{path}")
}

/// Refuse user-supplied names/revisions that git would parse as an option.
fn not_option<'a>(what: &str, v: &'a str) -> R<&'a str> {
    if !v.starts_with('-') {
        return Ok(v);
    }
    // one message per kind of value, so each language can word it whole
    Err(match what {
        "branch" => msg!("git.badBranch", value = v),
        "branch name" => msg!("git.badBranchName", value = v),
        "commit" => msg!("git.badCommit", value = v),
        "destination" => msg!("git.badDestination", value = v),
        "folder name" => msg!("git.badFolderName", value = v),
        "remote" => msg!("git.badRemote", value = v),
        "remote name" => msg!("git.badRemoteName", value = v),
        "revision" => msg!("git.badRevision", value = v),
        "start point" => msg!("git.badStartPoint", value = v),
        "stash" => msg!("git.badStash", value = v),
        "tag name" => msg!("git.badTagName", value = v),
        "target" => msg!("git.badTarget", value = v),
        "URL" => msg!("git.badUrl", value = v),
        "worktree path" => msg!("git.badWorktreePath", value = v),
        _ => msg!("git.badValue", what = what, value = v),
    })
}

/// `refs/remotes/origin/main` → `origin/main`, `refs/heads/main` → `main`
fn short_ref(r: &str) -> &str {
    r.strip_prefix("refs/remotes/").or_else(|| r.strip_prefix("refs/heads/")).unwrap_or(r)
}

/// A hash shortened to 8 characters for messages.
fn short(h: &str) -> &str {
    h.char_indices().nth(8).map_or(h, |(i, _)| &h[..i])
}

#[cfg(test)]
mod tests {
    use super::repo::changed_count;
    use super::*;
    use crate::git::test_util::*;
    use std::fs;

    /// With `i18n.commitEncoding=gbk` in the user's config, a commit made in GBK by the git command
    /// line and one made here both read back as UTF-8.
    #[test]
    fn log_is_utf8_whatever_the_configured_encoding() {
        let d = tmp_repo("encoding");
        sh(&d, &["config", "i18n.commitEncoding", "gbk"]);
        // the command line's commit: the message in GBK ("中文"), recorded as `encoding gbk`
        let mut c = Command::new("git");
        c.arg("-C").arg(&d).args(["commit", "-q", "--allow-empty", "-F", "-"]).stdin(Stdio::piped());
        let mut child = c.spawn().unwrap();
        child.stdin.take().unwrap().write_all(&[0xD6, 0xD0, 0xCE, 0xC4, b'\n']).unwrap();
        assert!(child.wait().unwrap().success());
        commit_with(&d, &[("a.txt", "a\n")], "提交");
        assert_eq!(subjects_of(&d), ["提交", "中文"]);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn repository_fsmonitor_command_never_runs() {
        let d = tmp_repo("fsmonitor");
        fs::write(d.join("a.txt"), "a\n").unwrap();
        sh(&d, &["add", "a.txt"]);
        sh(&d, &["commit", "-q", "-m", "init"]);
        fs::write(d.join("a.txt"), "b\n").unwrap();
        let marker = d.join(".git").join("RAN");
        // what a downloaded repository's .git/config could hold
        sh(&d, &["config", "core.fsmonitor", &format!("touch '{}'; false", marker.display())]);
        status(&d).unwrap();
        file_diff(&d, "a.txt", None, LocalChange::Unstaged, None).unwrap();
        blame(&d, "a.txt", None, "").unwrap();
        run(&d, &["check-ignore", "-q", "a.txt"]).ok();
        assert!(!marker.exists(), "the repository's core.fsmonitor command ran");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn fsmonitor_is_used_unless_the_repository_sets_a_command() {
        assert!(fsmonitor_safe(""));
        assert!(fsmonitor_safe("local\ttrue\n"));
        assert!(fsmonitor_safe("global\t/usr/local/bin/query-watchman\nlocal\tOn\n"));
        assert!(fsmonitor_safe("command\tfalse\n"));
        assert!(!fsmonitor_safe("local\t.git/hooks/query-watchman\n"));
        assert!(!fsmonitor_safe("global\ttrue\nworktree\ttouch x\n"));

        let d = tmp_repo("fsmonitor-allowed");
        assert!(fsmonitor_allowed(&d, &["status"]));
        sh(&d, &["config", "core.fsmonitor", "true"]);
        assert!(fsmonitor_allowed(&d, &["status"]));
        sh(&d, &["config", "core.fsmonitor", "touch x"]);
        assert!(!fsmonitor_allowed(&d, &["status"]), "the config change is noticed");
        assert!(!fsmonitor_allowed(&d, &["rev-parse", "HEAD"]));
        let _ = fs::remove_dir_all(&d);
    }

    /// A hook can leave a process running that keeps git's output pipes open (a watcher, a dev
    /// server): the commit ends when git does, not when that process does, and leaves it running.
    #[cfg(unix)]
    #[test]
    fn commit_does_not_wait_for_what_a_hook_left_running() {
        use std::os::unix::fs::PermissionsExt;
        let d = tmp_repo("hook-background");
        let hooks = d.join(".git").join("hooks");
        fs::create_dir_all(&hooks).unwrap();
        // not the user's global core.hooksPath
        sh(&d, &["config", "core.hooksPath", &hooks.display().to_string()]);
        let hook = hooks.join("post-commit");
        let pid_file = d.join(".git").join("sleep.pid");
        // the loop inherits the hook's stdout and stderr, which are git's, and keeps writing to them:
        // more often than git's exit is looked at while output is still coming
        let script = format!(
            "#!/bin/sh\necho from-hook\necho hook-warning >&2\n(while :; do echo tick; sleep 0.01; done) &\necho $! > '{}'\n",
            pid_file.display()
        );
        fs::write(&hook, script).unwrap();
        fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
        fs::write(d.join("a.txt"), "a\n").unwrap();
        stage(&d, &["a.txt".into()]).unwrap();
        let start = std::time::Instant::now();
        let out = commit(&d, "with a hook", CommitOptions::default()).unwrap();
        let took = start.elapsed();
        let pid: libc::pid_t = fs::read_to_string(&pid_file).unwrap().trim().parse().unwrap();
        // SAFETY: kill() only sends a signal (0: none, it asks whether the process exists)
        let signal = |sig| unsafe { libc::kill(pid, sig) } == 0;
        assert!(signal(0), "the hook's process was stopped");
        signal(libc::SIGKILL);
        // the loop never ends; alone the commit takes 0.3 s, but macOS can take seconds to start
        // a new script while the other tests run
        assert!(took < std::time::Duration::from_secs(20), "the commit waited for the hook's process: {took:?}");
        // what git and the hook wrote before git exited is all there
        assert!(out.contains("with a hook") && out.contains("from-hook") && out.contains("hook-warning"), "{out}");
        assert_eq!(subjects_of(&d), ["with a hook"]);
        // a git that fails is still seen to fail
        assert!(commit(&d, "nothing to commit", CommitOptions::default()).is_err());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn capped_output_stops_past_the_cap() {
        let d = tmp_repo("capped");
        fs::write(d.join("f.txt"), "x".repeat(100_000)).unwrap();
        sh(&d, &["add", "f.txt"]);
        sh(&d, &["commit", "-q", "-m", "init"]);
        assert_eq!(run_capped(&d, &["show", "HEAD:f.txt"], 1000), Ok(None));
        assert_eq!(run_capped(&d, &["show", "HEAD:f.txt"], 100_000).unwrap().map(|v| v.len()), Some(100_000));
        assert!(run_capped(&d, &["show", "HEAD:nope.txt"], 1000).unwrap_err().contains("nope.txt"));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn rejects_escaping_paths_and_option_names() {
        let r = tmp_repo("guard");
        fs::write(r.join("a"), "a\n").unwrap();
        stage(&r, &["a".into()]).unwrap();
        commit(&r, "init", CommitOptions::default()).unwrap();
        assert!(in_repo(&r, "/etc/passwd").is_err());
        assert!(in_repo(&r, "../x").is_err());
        assert!(in_repo(&r, "sub/../../x").is_err());
        assert!(in_repo(&r, "sub/file.txt").is_ok());
        assert!(resolve_conflict(&r, "/tmp/stashwick-should-not-exist", "x").is_err());
        assert!(file_diff(&r, "../../etc/hosts", None, LocalChange::Untracked, None).is_err());
        assert!(create_tag(&r, "-d", "HEAD", "").is_err());
        assert!(create_branch(&r, "--force", "", false).is_err());
        assert!(serde_json::from_str::<SequencerOp>("\"gc\"").is_err());
        assert!(serde_json::from_str::<ResetMode>("\"bogus\"").is_err());
        // untracked fingerprint is stable, so polling doesn't re-render
        fs::write(r.join("u.txt"), "u\n").unwrap();
        let a = file_diff(&r, "u.txt", None, LocalChange::Untracked, None).unwrap();
        assert!(!a.fingerprint.is_empty());
        assert_eq!(a.fingerprint, file_diff(&r, "u.txt", None, LocalChange::Untracked, None).unwrap().fingerprint);
        // force-delete detection relies on this (English) message
        create_branch(&r, "side", "", true).unwrap();
        fs::write(r.join("a"), "b\n").unwrap();
        stage(&r, &["a".into()]).unwrap();
        commit(&r, "side", CommitOptions::default()).unwrap();
        checkout(&r, "main", CheckoutKind::Local).unwrap();
        let e = delete_branch(&r, "side", BranchScope::Local, false).unwrap_err();
        assert!(e.contains("not fully merged"), "{e}");
        delete_branch(&r, "side", BranchScope::Local, true).unwrap();
        fs::remove_dir_all(&r).ok();
    }

    /// The file watcher refreshes on index writes, so refreshing must not write the index.
    #[test]
    fn reads_leave_the_index_alone() {
        let r = tmp_repo("reads-no-write");
        fs::write(r.join("a.txt"), "a\n").unwrap();
        fs::write(r.join("b.txt"), "b\n").unwrap();
        sh(&r, &["add", "."]);
        commit(&r, "base", CommitOptions::default()).unwrap();
        // same content, newer stat data: git would like to refresh the index
        std::thread::sleep(std::time::Duration::from_millis(1100));
        fs::write(r.join("a.txt"), "a\n").unwrap();
        fs::write(r.join("b.txt"), "b changed\n").unwrap();
        let idx = r.join(".git/index");
        let before = fs::metadata(&idx).unwrap().modified().unwrap();
        assert_eq!(status(&r).unwrap().files.len(), 1);
        summary(&r);
        assert!(file_diff(&r, "a.txt", None, LocalChange::Unstaged, None).unwrap().hunks.is_empty());
        assert!(!file_diff(&r, "b.txt", None, LocalChange::Unstaged, None).unwrap().hunks.is_empty());
        let paths = |c: CompareFiles| c.files.into_iter().map(|f| f.path).collect::<Vec<_>>();
        assert_eq!(paths(compare_files(&r, "HEAD", None, CompareMode::Direct).unwrap()), ["b.txt"]);
        compare_file_diff(&r, "HEAD", None, "a.txt", None).unwrap();
        changed_count(&r, true).unwrap();
        assert_eq!(fs::metadata(&idx).unwrap().modified().unwrap(), before, "the index was rewritten");
        // until it is saved on purpose: a.txt's stat data refreshed, so git doesn't re-read it
        save_index(&r).unwrap();
        assert_ne!(fs::metadata(&idx).unwrap().modified().unwrap(), before, "save_index wrote the index");
        assert_eq!(status(&r).unwrap().files.len(), 1);
    }
}
