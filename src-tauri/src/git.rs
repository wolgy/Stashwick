//! Thin layer over the user's installed `git` executable.
//! Every function is synchronous; lib.rs runs them on a blocking thread pool.

use crate::lock;
use crate::patch::{self, FileDiff};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, LazyLock, Mutex, RwLock};

pub type R<T> = Result<T, String>;

str_enum!(
    /// What is in progress in a checkout (repo_state); `None`: nothing.
    StateKind { #[default] None = "", Merging = "merging", Rebasing = "rebasing", CherryPicking = "cherry-picking", Reverting = "reverting" }
);

str_enum!(
    /// A ref label on a commit in the Log.
    RefKind { #[default] Head = "head", Local = "local", Remote = "remote", Tag = "tag" }
);
str_enum!(
    /// A branch list entry: `Stash` is refs/stash (the latest stash; the frontend only keeps its hash).
    BranchKind { #[default] Local = "local", Remote = "remote", Tag = "tag", Stash = "stash" }
);
str_enum!(
    /// What Fetch All / Pull All did in one checkout.
    BulkOutcome { #[default] Fetched = "fetched", Updated = "updated", UpToDate = "up-to-date", Skipped = "skipped", Error = "error" }
);
str_enum!(
    /// Compare A with B: "merge-base" diffs merge-base(A, B) → B, "direct" diffs A → B.
    CompareMode { #[default] MergeBase = "merge-base", Direct = "direct" }
);
str_enum!(
    /// A row of the interactive rebase's todo list.
    RebaseAction { #[default] Pick = "pick", Reword = "reword", Edit = "edit", Squash = "squash", Fixup = "fixup", Drop = "drop" }
);

// what the commands are asked to do (the frontend's api.ts uses the generated types)
str_enum!(
    /// apply_lines: stage the selected lines, unstage them, or discard them from the working tree.
    LineMode { #[default] Stage = "stage", Unstage = "unstage", Discard = "discard" }
);
str_enum!(
    /// What checkout is given: a local or remote branch, a tag or any commit (the last two detach).
    CheckoutKind { #[default] Local = "local", Remote = "remote", Tag = "tag", Commit = "commit" }
);
str_enum!(
    /// A local branch, or a remote-tracking one (delete it on the server, pull it into the current one).
    BranchScope { #[default] Local = "local", Remote = "remote" }
);
str_enum!(ResetMode { #[default] Mixed = "mixed", Soft = "soft", Keep = "keep", Hard = "hard" });
str_enum!(
    /// What the banner continues, skips or aborts.
    SequencerOp { #[default] Merge = "merge", Rebase = "rebase", CherryPick = "cherry-pick", Revert = "revert" }
);
str_enum!(SequencerAction { #[default] Continue = "continue", Abort = "abort", Skip = "skip" });
str_enum!(StashAction { #[default] Pop = "pop", Apply = "apply", Drop = "drop" });
str_enum!(ConflictSide { #[default] Ours = "ours", Theirs = "theirs" });
str_enum!(
    /// worktree_add: a new branch, an existing local one, a remote one (a tracking branch), or detached.
    WorktreeMode { #[default] New = "new", Existing = "existing", Remote = "remote", Detached = "detached" }
);
str_enum!(
    WorktreeAction { #[default] Remove = "remove", ForceRemove = "force-remove", Lock = "lock", Unlock = "unlock", Move = "move", Prune = "prune" }
);
str_enum!(
    /// Finish Worktree: how the worktree's branch lands on the target.
    FinishMethod { #[default] Merge = "merge", Squash = "squash", Rebase = "rebase" }
);

impl StateKind {
    pub fn in_progress(self) -> bool {
        self != StateKind::None
    }
    /// The word in messages: Merging → "merge".
    pub fn op(self) -> &'static str {
        match self {
            StateKind::None => "",
            StateKind::Merging => "merge",
            StateKind::Rebasing => "rebase",
            StateKind::CherryPicking => "cherry-pick",
            StateKind::Reverting => "revert",
        }
    }
}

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

/// Locks for Stashwick's mutating git commands, so they run one at a time instead of racing for
/// git's own lock files: one per checkout (`checkout:`, its index and working tree) and one per
/// repository (`repo:` + its common dir: refs, the stash, config, shared by all its worktrees).
/// Read-only commands (status, diff, log…) take none, so polling never waits on a push.
static REPO_LOCKS: LazyLock<Mutex<HashMap<String, Arc<Mutex<()>>>>> = LazyLock::new(Default::default);

/// The lock keys for changing the checkouts `paths`; `shared`: also their repositories' refs,
/// stash and config. Sorted: every caller takes its locks in the same order, so none deadlock.
fn lock_keys(paths: &[&str], shared: bool) -> Vec<String> {
    let mut keys = Vec::new();
    for p in paths {
        let path = Path::new(p);
        keys.push(format!("checkout:{}", canonical(path).display()));
        if shared && let Ok(d) = dirs(path) {
            keys.push(format!("repo:{}", canonical(&d.common_dir).display()));
        }
    }
    keys.sort_unstable();
    keys.dedup();
    keys
}

fn with_locks<S: AsRef<str>, T>(paths: &[S], shared: bool, f: impl FnOnce() -> T) -> T {
    let paths: Vec<&str> = paths.iter().map(|p| p.as_ref()).collect();
    let locks: Vec<Arc<Mutex<()>>> = lock_keys(&paths, shared).into_iter().map(|k| lock(&REPO_LOCKS).entry(k).or_default().clone()).collect();
    let _guards: Vec<_> = locks.iter().map(|l| lock(l)).collect();
    let _own: Vec<_> = paths.iter().map(|p| crate::watch::own_op(p)).collect();
    f()
}

/// Run `f` changing the checkouts `paths` and what their repositories share (refs, stash, config),
/// holding their locks, marked as Stashwick's own operation: the file watcher doesn't report it.
pub fn with_repo_locks<S: AsRef<str>, T>(paths: &[S], f: impl FnOnce() -> T) -> T {
    with_locks(paths, true, f)
}

/// `with_repo_locks` for commands that change only the checkouts' index and files (staging,
/// rollback, conflict resolution): a fetch or push in another worktree doesn't hold them up.
pub fn with_checkout_locks<S: AsRef<str>, T>(paths: &[S], f: impl FnOnce() -> T) -> T {
    with_locks(paths, false, f)
}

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
    let mut child = git_command(repo, args, input.is_some(), envs).spawn().map_err(spawn_error)?;
    let writer = if let Some(data) = input {
        let mut stdin = child.stdin.take().unwrap();
        Some(std::thread::spawn(move || {
            let _ = stdin.write_all(&data);
        }))
    } else {
        None
    };
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if let Some(w) = writer {
        let _ = w.join();
    }
    Ok(Out {
        ok: out.status.success(),
        stdout: out.stdout,
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    })
}

/// Like `run`, reading at most `cap` bytes of output: None when there is more (git is stopped then,
/// instead of holding all of a huge diff or file in memory first).
fn run_capped(repo: &Path, args: &[&str], cap: usize) -> R<Option<Vec<u8>>> {
    use std::io::Read;
    let mut child = git_command(repo, args, false, &[]).spawn().map_err(spawn_error)?;
    // stderr is read alongside: a full pipe would stop git before stdout ends
    let mut stderr = child.stderr.take().unwrap();
    let errs = std::thread::spawn(move || {
        let mut e = Vec::new();
        let _ = stderr.read_to_end(&mut e);
        e
    });
    let mut stdout = Vec::new();
    let read = child.stdout.take().unwrap().take(cap as u64 + 1).read_to_end(&mut stdout);
    let over = stdout.len() > cap;
    if over {
        let _ = child.kill();
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    let stderr = lossy(&errs.join().unwrap_or_default());
    read.map_err(|e| e.to_string())?;
    if over {
        return Ok(None);
    }
    let o = Out { ok: status.success(), stdout, stderr };
    if o.ok { Ok(Some(o.stdout)) } else { Err(err_of(&o)) }
}

fn spawn_error(e: std::io::Error) -> String {
    format!("Could not run git ({}): {e}. Is git installed / is the path in Settings correct?", exe())
}

/// The git command for `args` with the settings every call gets; stdout and stderr piped.
fn git_command(repo: &Path, args: &[&str], input: bool, envs: &[(&str, &str)]) -> Command {
    let mut cmd = Command::new(exe());
    cmd.arg("-C")
        .arg(repo)
        .args(["-c", "core.quotepath=false", "-c", "color.ui=never", "-c", "log.showSignature=false"])
        // Read-only commands must not write: `git status` and `git diff` refresh the index's stat
        // data when they can, and the file watcher would see that as a change (a refresh loop).
        // `git diff` does it even with GIT_OPTIONAL_LOCKS=0; this setting stops it. Operations that
        // change the repository still take their locks and refresh the index as usual.
        .args(["-c", "diff.autoRefreshIndex=false"])
        // `core.fsmonitor=<cmd>` in a downloaded repository's .git/config would run <cmd> on open:
        // status, diff, blame, check-attr, check-ignore and ls-files all start the monitor
        .args(["-c", "core.fsmonitor=false"])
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
    cmd.envs(envs.iter().copied());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    cmd
}

fn err_of(o: &Out) -> String {
    let e = o.stderr.trim();
    if !e.is_empty() {
        return e.to_string();
    }
    let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
    if s.is_empty() { "git command failed".into() } else { s }
}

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
    let o = run_full_env(repo, args, input, envs)?;
    let mut s = String::from_utf8_lossy(&o.stdout).trim().to_string();
    let e = o.stderr.trim();
    if !e.is_empty() {
        if !s.is_empty() {
            s.push('\n');
        }
        s.push_str(e);
    }
    if o.ok { Ok(s) } else { Err(if s.is_empty() { "git command failed".into() } else { s }) }
}

fn lossy(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

/// Resolve a repo-relative path, refusing anything that would escape the
/// working tree (absolute paths, `..`, drive prefixes). `Path::join` silently
/// discards the base for absolute input, so every filesystem access to a
/// caller-supplied path must go through here.
pub fn in_repo(repo: &Path, rel: &str) -> R<PathBuf> {
    use std::path::Component;
    let p = Path::new(rel);
    if rel.is_empty() || p.components().any(|c| !matches!(c, Component::Normal(_) | Component::CurDir)) {
        return Err(format!("{rel}: path is outside the repository"));
    }
    Ok(repo.join(p))
}

/// `path` as a pathspec git takes literally: a file named `a[12].txt` would otherwise also match
/// `a1.txt` and `a2.txt` (and a rollback would discard their changes too). Per path instead of
/// GIT_LITERAL_PATHSPECS, which git would pass on to the user's hooks.
fn lit(path: &str) -> String {
    format!(":(literal){path}")
}

fn lits<S: AsRef<str>>(paths: impl IntoIterator<Item = S>) -> Vec<String> {
    paths.into_iter().map(|p| lit(p.as_ref())).collect()
}

/// Refuse user-supplied names/revisions that git would parse as an option.
fn not_option<'a>(what: &str, v: &'a str) -> R<&'a str> {
    if v.starts_with('-') { Err(format!("Invalid {what} \"{v}\": must not start with '-'")) } else { Ok(v) }
}

/// A hash shortened to 8 characters for messages.
fn short(h: &str) -> &str {
    h.char_indices().nth(8).map_or(h, |(i, _)| &h[..i])
}

/// `n word` or `n words`.
fn plural(n: usize, word: &str) -> String {
    format!("{n} {word}{}", if n == 1 { "" } else { "s" })
}

// ───────────────────────────── repository ─────────────────────────────

pub fn toplevel(path: &Path) -> R<String> {
    let s = run_s(path, &["rev-parse", "--show-toplevel"]).map_err(|_| format!("{} is not inside a git repository", path.display()))?;
    Ok(s.trim().to_string())
}

/// Where a checkout keeps its git data.
#[derive(Debug, Clone, PartialEq)]
pub struct Dirs {
    /// its own git dir (`.git`, or `<common>/worktrees/<name>` for a linked worktree)
    pub git_dir: PathBuf,
    /// the shared git dir (refs, config, the list of linked worktrees)
    pub common_dir: PathBuf,
    /// a linked worktree (not the main working tree)
    pub linked: bool,
}

/// `dirs` per checkout path, valid while `<path>/.git` still leads to the same git dir.
static DIRS: LazyLock<Mutex<HashMap<PathBuf, Dirs>>> = LazyLock::new(Default::default);

/// The checkout's git dirs: one `git rev-parse` the first time, then from the cache.
pub fn dirs(repo: &Path) -> R<Dirs> {
    if let Some(d) = lock(&DIRS).get(repo).filter(|d| dot_git_leads_to(repo, &d.git_dir)).cloned() {
        return Ok(d);
    }
    // (`--path-format=absolute` would need git 2.31: the common dir may be relative to `repo`)
    let out = run_s(repo, &["rev-parse", "--absolute-git-dir", "--git-common-dir"])?;
    let mut l = out.lines();
    let (Some(gd), Some(common)) = (l.next(), l.next()) else {
        return Err(format!("{}: could not find the git dir", repo.display()));
    };
    let (git_dir, common_dir) = (PathBuf::from(gd), repo.join(common));
    let d = Dirs { linked: canonical(&git_dir) != canonical(&common_dir), git_dir, common_dir };
    lock(&DIRS).insert(repo.to_path_buf(), d.clone());
    Ok(d)
}

/// Is `<repo>/.git` the folder `git_dir`, or a file pointing to it (linked worktree, submodule)?
/// False when it is missing, e.g. for a subfolder of a working tree (no caching for those).
fn dot_git_leads_to(repo: &Path, git_dir: &Path) -> bool {
    let dot = repo.join(".git");
    let target = if dot.is_dir() {
        dot
    } else {
        let Some(gd) = std::fs::read_to_string(&dot).ok().and_then(|s| s.strip_prefix("gitdir:").map(|g| g.trim().to_string())) else {
            return false;
        };
        repo.join(gd)
    };
    matches!((std::fs::canonicalize(target), std::fs::canonicalize(git_dir)), (Ok(a), Ok(b)) if a == b)
}

pub fn git_dir(repo: &Path) -> R<PathBuf> {
    Ok(dirs(repo)?.git_dir)
}

fn has_head(repo: &Path) -> bool {
    run(repo, &["rev-parse", "--verify", "-q", "HEAD"]).is_ok()
}

fn has_branch(repo: &Path, name: &str) -> bool {
    run(repo, &["rev-parse", "--verify", "-q", &format!("refs/heads/{name}")]).is_ok()
}

/// Which of `paths` (relative to `repo`; a folder with a trailing `/`) git ignores, as given.
pub fn check_ignore<S: AsRef<str>>(repo: &Path, paths: &[S]) -> R<HashSet<String>> {
    let input: Vec<u8> = paths.iter().flat_map(|p| format!("{}\0", p.as_ref()).into_bytes()).collect();
    // exit code 1 = nothing ignored
    let o = run_full(repo, &["check-ignore", "-z", "--stdin"], Some(input))?;
    Ok(o.stdout.split(|b| *b == 0).filter(|s| !s.is_empty()).map(|s| String::from_utf8_lossy(s).into_owned()).collect())
}

#[derive(Serialize, Debug, Clone, Default)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct RepoState {
    pub kind: StateKind,
    pub detail: Option<String>,
    pub ours_label: String,
    pub theirs_label: String,
}

pub fn repo_state(repo: &Path) -> R<RepoState> {
    Ok(repo_state_in(&git_dir(repo)?))
}

/// The state of the checkout whose git dir is `gd`.
fn repo_state_in(gd: &Path) -> RepoState {
    let read = |p: &str| std::fs::read_to_string(gd.join(p)).ok().map(|s| s.trim().to_string());
    let branch = |s: String| s.trim_start_matches("refs/heads/").to_string();
    let mut st = RepoState {
        ours_label: "Yours (HEAD)".into(),
        theirs_label: "Theirs".into(),
        ..Default::default()
    };
    for dir in ["rebase-merge", "rebase-apply"] {
        if gd.join(dir).is_dir() && (dir == "rebase-merge" || !gd.join(dir).join("applying").exists()) {
            st.kind = StateKind::Rebasing;
            let head = read(&format!("{dir}/head-name")).map(branch).unwrap_or_else(|| "detached".into());
            let onto = read(&format!("{dir}/onto")).map(|s| short(&s).to_string()).unwrap_or_default();
            let (n, e) = if dir == "rebase-merge" {
                (read("rebase-merge/msgnum"), read("rebase-merge/end"))
            } else {
                (read("rebase-apply/next"), read("rebase-apply/last"))
            };
            let step = match (n, e) {
                (Some(n), Some(e)) => format!(" (step {n}/{e})"),
                _ => String::new(),
            };
            // an `edit` line stopped it (git writes `amend` with the commit to amend)
            let edit = read("rebase-merge/amend")
                .filter(|_| dir == "rebase-merge")
                .map(|h| format!(" — stopped to edit {}: amend it, then Continue", short(&h)))
                .unwrap_or_default();
            st.detail = Some(format!("Rebasing {head} onto {onto}{step}{edit}"));
            st.ours_label = "Upstream (rebasing onto)".into();
            st.theirs_label = format!("Yours ({head})");
            return st;
        }
    }
    if gd.join("MERGE_HEAD").exists() {
        st.kind = StateKind::Merging;
        let msg = read("MERGE_MSG").and_then(|m| m.lines().next().map(|s| s.to_string()));
        st.detail = msg.clone();
        let theirs = msg
            .as_deref()
            .and_then(|m| m.split('\'').nth(1))
            .map(|s| s.to_string())
            .unwrap_or_else(|| "merged branch".into());
        st.theirs_label = format!("Theirs ({theirs})");
    } else if gd.join("CHERRY_PICK_HEAD").exists() {
        st.kind = StateKind::CherryPicking;
        let h = read("CHERRY_PICK_HEAD").unwrap_or_default();
        st.detail = Some(format!("Cherry-picking {}", short(&h)));
        st.theirs_label = "Cherry-picked commit".into();
    } else if gd.join("REVERT_HEAD").exists() {
        st.kind = StateKind::Reverting;
        let h = read("REVERT_HEAD").unwrap_or_default();
        st.detail = Some(format!("Reverting {}", short(&h)));
        st.theirs_label = "Reverted commit (inverse)".into();
    } else if let Some((b, t)) = pending_squash(gd) {
        // shown as a merge: Continue commits with the prepared message, Abort resets (see sequencer)
        st.kind = StateKind::Merging;
        st.detail = Some(format!("Squash merge of {b} into {t} (Finish Worktree): resolve the conflicts, then Continue to commit"));
        st.theirs_label = format!("Theirs ({b})");
    }
    st
}

// ───────────────────────────── status ─────────────────────────────

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct FileStatus {
    pub path: String,
    pub orig_path: Option<String>,
    pub index: char,
    pub worktree: char,
    pub conflict: bool,
    pub untracked: bool,
    /// the name isn't valid UTF-8 (possible on Linux): `path` has U+FFFD in its place, which git
    /// can't find, so the app can't act on the file
    #[serde(default)]
    pub bad_name: bool,
}

#[derive(Serialize, Debug, Clone, Default)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct RepoStatus {
    pub branch: Option<String>,
    pub head: Option<String>,
    pub upstream: Option<String>,
    pub ahead: i64,
    pub behind: i64,
    pub files: Vec<FileStatus>,
    pub state: RepoState,
}

fn xy(c: char) -> char {
    if c == '.' { ' ' } else { c }
}

/// The two status letters of a record's `XY` field; blanks if git ever sent fewer.
fn xy_code(f: &str) -> [char; 2] {
    let mut c = f.chars();
    [c.next().unwrap_or(' '), c.next().unwrap_or(' ')]
}

fn parse_status(raw: &[u8]) -> RepoStatus {
    let mut st = RepoStatus::default();
    let raws: Vec<&[u8]> = raw.split(|b| *b == 0).collect();
    let recs: Vec<String> = raws.iter().map(|r| lossy(r)).collect();
    let bad = |i: usize| raws.get(i).is_some_and(|r| std::str::from_utf8(r).is_err());
    let mut i = 0;
    while i < recs.len() {
        let r = &recs[i];
        let bad_name = bad(i);
        i += 1;
        if r.is_empty() {
            continue;
        }
        if let Some(h) = r.strip_prefix("# branch.head ") {
            st.branch = if h == "(detached)" { None } else { Some(h.to_string()) };
        } else if let Some(h) = r.strip_prefix("# branch.oid ") {
            st.head = if h == "(initial)" { None } else { Some(h.to_string()) };
        } else if let Some(u) = r.strip_prefix("# branch.upstream ") {
            st.upstream = Some(u.to_string());
        } else if let Some(ab) = r.strip_prefix("# branch.ab ") {
            for p in ab.split(' ') {
                if let Some(a) = p.strip_prefix('+') {
                    st.ahead = a.parse().unwrap_or(0);
                } else if let Some(b) = p.strip_prefix('-') {
                    st.behind = b.parse().unwrap_or(0);
                }
            }
        } else if r.starts_with("1 ") {
            let f: Vec<&str> = r.splitn(9, ' ').collect();
            if f.len() == 9 {
                let c = xy_code(f[1]);
                st.files.push(FileStatus {
                    path: f[8].into(),
                    orig_path: None,
                    index: xy(c[0]),
                    worktree: xy(c[1]),
                    conflict: false,
                    untracked: false,
                    bad_name,
                });
            }
        } else if r.starts_with("2 ") {
            let f: Vec<&str> = r.splitn(10, ' ').collect();
            let orig = recs.get(i).cloned();
            let bad_name = bad_name || bad(i);
            i += 1;
            if f.len() == 10 {
                let c = xy_code(f[1]);
                st.files.push(FileStatus {
                    path: f[9].into(),
                    orig_path: orig,
                    index: xy(c[0]),
                    worktree: xy(c[1]),
                    conflict: false,
                    untracked: false,
                    bad_name,
                });
            }
        } else if r.starts_with("u ") {
            let f: Vec<&str> = r.splitn(11, ' ').collect();
            if f.len() == 11 {
                let c = xy_code(f[1]);
                st.files.push(FileStatus {
                    path: f[10].into(),
                    orig_path: None,
                    index: c[0],
                    worktree: c[1],
                    conflict: true,
                    untracked: false,
                    bad_name,
                });
            }
        } else if let Some(p) = r.strip_prefix("? ") {
            st.files.push(FileStatus {
                path: p.into(),
                orig_path: None,
                index: '?',
                worktree: '?',
                conflict: false,
                untracked: true,
                bad_name,
            });
        }
    }
    st
}

pub fn status(repo: &Path) -> R<RepoStatus> {
    let raw = run(repo, &["--no-optional-locks", "status", "--porcelain=v2", "-z", "--branch", "--untracked-files=all"])?;
    let mut st = parse_status(&raw);
    st.state = repo_state(repo)?;
    Ok(st)
}

#[derive(Serialize, Debug, Clone, Default)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct RepoSummary {
    pub path: String,
    pub branch: Option<String>,
    /// the current branch's upstream (e.g. `origin/main`); None when detached or not tracking
    pub upstream: Option<String>,
    pub ahead: i64,
    pub behind: i64,
    /// changed files, each untracked file counted (like the commit panel, which replaces it for the
    /// active repository)
    pub changes: usize,
    pub conflicts: usize,
    pub state: StateKind,
    pub error: Option<String>,
    /// true when this checkout is a linked worktree (not the main working tree)
    pub linked: bool,
    /// for a linked worktree: the main working tree it belongs to
    pub main: Option<String>,
    /// unix time of the last commit / checkout / reset / pull in this repo or any of its worktrees
    pub last_activity: i64,
    /// for a main checkout: its linked worktrees (not the main one, not bare)
    pub worktrees: Vec<Worktree>,
}

#[cfg(test)]
pub fn summary(repo: &Path) -> RepoSummary {
    summaries(&[repo.to_string_lossy().into_owned()]).remove(0)
}

/// Sidebar summaries of `paths`, `BULK_LIMIT` at a time. The checkouts of one repository share its
/// worktree list: one `git worktree list` per repository rather than one per checkout.
pub fn summaries(paths: &[String]) -> Vec<RepoSummary> {
    type Shared = Arc<std::sync::OnceLock<Option<Vec<u8>>>>;
    let lists: Mutex<HashMap<PathBuf, Shared>> = Mutex::default();
    let list = |repo: &Path, common: Option<&Path>| {
        let Some(common) = common else {
            return run(repo, &["worktree", "list", "--porcelain", "-z"]).ok();
        };
        let key = canonical(common);
        let once = lock(&lists).entry(key).or_default().clone();
        once.get_or_init(|| run(repo, &["worktree", "list", "--porcelain", "-z"]).ok()).clone()
    };
    for_each_limited(paths, BULK_LIMIT, |p| summary_with(Path::new(p), list))
}

/// `worktree_list`: the raw `git worktree list` of `repo` (whose common dir is the second argument).
fn summary_with(repo: &Path, worktree_list: impl Fn(&Path, Option<&Path>) -> Option<Vec<u8>>) -> RepoSummary {
    let mut s = RepoSummary { path: repo.to_string_lossy().into_owned(), ..Default::default() };
    match run(repo, &["--no-optional-locks", "status", "--porcelain=v2", "-z", "--branch", "--untracked-files=all"]) {
        Ok(raw) => {
            let st = parse_status(&raw);
            s.branch = st.branch.or(st.head.map(|h| format!("({})", short(&h))));
            s.upstream = st.upstream;
            s.ahead = st.ahead;
            s.behind = st.behind;
            s.changes = st.files.len();
            s.conflicts = st.files.iter().filter(|f| f.conflict).count();
            let dirs = dirs(repo).ok();
            if let Some(d) = &dirs {
                s.state = repo_state_in(&d.git_dir).kind;
                s.linked = d.linked;
            }
            let raw = worktree_list(repo, dirs.as_ref().map(|d| d.common_dir.as_path()));
            let wts = raw.map(|r| parse_worktrees(&r, &repo.to_string_lossy())).unwrap_or_default();
            if s.linked {
                s.main = wts.into_iter().find(|w| w.main && !w.bare).map(|w| w.path);
            } else {
                s.worktrees = wts.into_iter().filter(|w| !w.main && !w.bare).collect();
            }
            s.last_activity = last_activity(repo, dirs.as_ref().map(|d| d.common_dir.as_path()));
        }
        Err(e) => s.error = Some(e),
    }
    s
}

// ───────────────────────────── diffs ─────────────────────────────

const DIFF_OPTS: [&str; 6] = ["--no-color", "--no-ext-diff", "--src-prefix=a/", "--dst-prefix=b/", "-U3", "--no-renames"];

/// The diff of one file in the working tree or the index; None when it is over MAX_DIFF_BYTES.
fn worktree_raw_diff(repo: &Path, path: &str, orig: Option<&str>, staged: bool) -> R<Option<patch::RawDiff>> {
    let mut args: Vec<&str> = vec!["diff"];
    args.extend_from_slice(&DIFF_OPTS);
    if staged {
        args.pop(); // drop --no-renames so staged renames show as renames
        args.push("-M");
        args.push("--cached");
    }
    args.push("--");
    let specs = lits(orig.filter(|_| staged).into_iter().chain([path]));
    args.extend(specs.iter().map(String::as_str));
    Ok(run_capped(repo, &args, MAX_DIFF_BYTES)?.map(|bytes| patch::parse(&bytes)))
}

pub fn file_diff(repo: &Path, path: &str, orig: Option<&str>, staged: bool, untracked: bool) -> R<FileDiff> {
    if untracked {
        let full = in_repo(repo, path)?;
        let meta = std::fs::metadata(&full).map_err(|e| e.to_string())?;
        if meta.is_dir() {
            return Ok(FileDiff { untracked: true, note: Some("Directory (nested repository or submodule)".into()), ..Default::default() });
        }
        if meta.len() as usize > MAX_DIFF_BYTES {
            return Ok(FileDiff { untracked: true, too_large: true, ..Default::default() });
        }
        let content = std::fs::read(&full).map_err(|e| e.to_string())?;
        return Ok(patch::untracked_view(&content));
    }
    match worktree_raw_diff(repo, path, orig, staged)? {
        Some(raw) => Ok(raw.to_view()),
        None => Ok(FileDiff { too_large: true, ..Default::default() }),
    }
}

#[derive(Deserialize, Debug)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct LineSel {
    pub hunk: usize,
    pub line: usize,
}

/// mode: "stage" (worktree diff → index), "unstage" (cached diff, reversed),
/// "discard" (worktree diff, reversed into worktree)
pub fn apply_lines(repo: &Path, path: &str, orig: Option<&str>, mode: LineMode, fingerprint: &str, sel: Vec<LineSel>) -> R<String> {
    let staged = mode == LineMode::Unstage;
    let raw = worktree_raw_diff(repo, path, orig, staged)?.ok_or("The diff is too large to stage or roll back lines.")?;
    if raw.fingerprint != fingerprint {
        return Err("The file changed since the diff was shown. Refreshed — please select again.".into());
    }
    let set: HashSet<(usize, usize)> = sel.into_iter().map(|s| (s.hunk, s.line)).collect();
    let reverse = mode != LineMode::Stage;
    let p = raw.build_partial(&set, reverse).ok_or("Nothing selected")?;
    let mut args = vec!["apply", "--whitespace=nowarn", "--recount"];
    if mode != LineMode::Discard {
        args.push("--cached");
    }
    if reverse {
        args.push("-R");
    }
    args.push("-");
    run_op_in(repo, &args, Some(p))
}

/// `git diff` between two commits (`new` None = the working tree), with renames.
fn tree_diff<'a>(old: &'a str, new: Option<&'a str>) -> Vec<&'a str> {
    let mut a = vec!["diff"];
    a.extend_from_slice(&DIFF_OPTS[..5]);
    a.extend(["-M", old]);
    a.extend(new);
    a
}

/// One file's diff (`orig`: its path on the old side after a rename) from the diff command `args`.
fn diff_view(repo: &Path, args: &[&str], path: &str, orig: Option<&str>) -> R<FileDiff> {
    let mut a = args.to_vec();
    a.push("--");
    let specs = lits(orig.filter(|o| *o != path).into_iter().chain([path]));
    a.extend(specs.iter().map(String::as_str));
    match run_capped(repo, &a, MAX_DIFF_BYTES)? {
        Some(bytes) => Ok(patch::parse(&bytes).to_view()),
        None => Ok(FileDiff { too_large: true, ..Default::default() }),
    }
}

/// One file's change in commit `hash`, against its first parent. `parents`: the commit's parents
/// when the caller knows them (empty for a root commit), else they are looked up.
pub fn commit_file_diff(repo: &Path, hash: &str, parents: Option<Vec<String>>, path: &str, orig: Option<&str>) -> R<FileDiff> {
    not_option("commit", hash)?;
    let parents = match parents {
        Some(p) => p,
        None => commit_parents(repo, hash)?,
    };
    match parents.first() {
        Some(p) => diff_view(repo, &tree_diff(not_option("commit", p)?, Some(hash)), path, orig),
        None => {
            let root = ["diff-tree", "--root", "-p", "--no-commit-id", "-M", "--no-color", "--no-ext-diff", "--src-prefix=a/", "--dst-prefix=b/", hash];
            diff_view(repo, &root, path, orig)
        }
    }
}

// ───────────────────────────── blame ─────────────────────────────

/// Files with more lines are annotated only up to here (`-L 1,N`), which also keeps blame fast.
const MAX_BLAME_LINES: usize = 50_000;

#[derive(Serialize, Debug, Clone, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct BlameCommit {
    /// all zeros for lines that are not committed yet
    pub hash: String,
    pub author: String,
    pub email: String,
    pub time: i64,
    pub summary: String,
    /// path of the file in this commit (differs from the annotated path after a rename)
    pub path: String,
    /// parent commit and the file's path there, for "Annotate Previous Revision"
    pub previous: Option<String>,
    pub previous_path: Option<String>,
    pub uncommitted: bool,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct BlameLine {
    /// index into `Blame::commits`
    pub commit: usize,
    /// line number in that commit's version of the file
    pub orig: u32,
    /// first of a run of consecutive lines from the same commit
    pub first: bool,
    /// line text without its line ending (non-UTF-8 bytes replaced)
    pub text: String,
}

#[derive(Serialize, Debug, Clone, Default)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Blame {
    pub commits: Vec<BlameCommit>,
    pub lines: Vec<BlameLine>,
    /// lines in the whole file; more than `lines.len()` when truncated
    pub total_lines: usize,
    pub truncated: bool,
    pub binary: bool,
    /// shown instead of the lines (binary, too large…)
    pub note: Option<String>,
}

/// Undo git's C-style quoting of a path (`"a\tb\303\251"`); unquoted input is returned as is.
fn unquote_path(s: &str) -> String {
    let Some(inner) = s.strip_prefix('"').and_then(|x| x.strip_suffix('"')) else { return s.to_string() };
    let b = inner.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] != b'\\' || i + 1 == b.len() {
            out.push(b[i]);
            i += 1;
            continue;
        }
        let c = b[i + 1];
        i += 2;
        match c {
            b'0'..=b'7' => {
                let mut v = u32::from(c - b'0');
                for _ in 0..2 {
                    if i < b.len() && (b'0'..=b'7').contains(&b[i]) {
                        v = v * 8 + u32::from(b[i] - b'0');
                        i += 1;
                    }
                }
                out.push(v as u8);
            }
            b'a' => out.push(7),
            b'b' => out.push(8),
            b't' => out.push(b'\t'),
            b'n' => out.push(b'\n'),
            b'v' => out.push(11),
            b'f' => out.push(12),
            b'r' => out.push(b'\r'),
            other => out.push(other),
        }
    }
    lossy(&out)
}

/// Parse `git blame --porcelain` output (raw bytes: line text may be in any encoding).
fn parse_blame(raw: &[u8]) -> (Vec<BlameCommit>, Vec<BlameLine>) {
    let mut commits: Vec<BlameCommit> = Vec::new();
    let mut index: std::collections::HashMap<String, usize> = Default::default();
    let mut lines: Vec<BlameLine> = Vec::new();
    let mut cur: Option<usize> = None;
    let mut orig = 0u32;
    for l in raw.split(|&b| b == b'\n') {
        if let Some(text) = l.strip_prefix(b"\t") {
            if let Some(ci) = cur {
                let text = text.strip_suffix(b"\r").unwrap_or(text);
                let first = lines.last().is_none_or(|p| p.commit != ci);
                lines.push(BlameLine { commit: ci, orig, first, text: lossy(text) });
            }
            continue;
        }
        let s = String::from_utf8_lossy(l);
        let (key, val) = s.split_once(' ').unwrap_or((&s, ""));
        // "<hash> <orig line> <final line> [<lines in group>]" starts every line's entry
        if key.len() >= 40 && key.bytes().all(|b| b.is_ascii_hexdigit()) {
            orig = val.split(' ').next().and_then(|n| n.parse().ok()).unwrap_or(0);
            let ci = *index.entry(key.to_string()).or_insert_with(|| {
                let uncommitted = key.bytes().all(|b| b == b'0');
                commits.push(BlameCommit { hash: key.to_string(), uncommitted, ..Default::default() });
                commits.len() - 1
            });
            cur = Some(ci);
            continue;
        }
        let Some(ci) = cur else { continue };
        let c = &mut commits[ci];
        match key {
            "author" => c.author = val.to_string(),
            "author-mail" => c.email = val.trim_start_matches('<').trim_end_matches('>').to_string(),
            "author-time" => c.time = val.parse().unwrap_or(0),
            "summary" => c.summary = val.to_string(),
            "filename" => c.path = unquote_path(val),
            "previous" => {
                let (h, p) = val.split_once(' ').unwrap_or((val, ""));
                c.previous = Some(h.to_string());
                c.previous_path = Some(unquote_path(p));
            }
            _ => {}
        }
    }
    for c in commits.iter_mut().filter(|c| c.uncommitted) {
        c.summary = "Not committed yet".into();
    }
    (commits, lines)
}

/// Every line attributed to "not committed yet" (new file in a repository without commits).
fn uncommitted_blame(path: &str, content: &[u8], cap: usize) -> (Vec<BlameCommit>, Vec<BlameLine>) {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let c = BlameCommit {
        hash: "0".repeat(40),
        author: "Not Committed Yet".into(),
        time: now,
        summary: "Not committed yet".into(),
        path: path.to_string(),
        uncommitted: true,
        ..Default::default()
    };
    let body = content.strip_suffix(b"\n").unwrap_or(content);
    let lines = if content.is_empty() { vec![] } else { body.split(|&b| b == b'\n').take(cap).collect() };
    let lines = lines
        .into_iter()
        .enumerate()
        .map(|(i, t)| BlameLine { commit: 0, orig: i as u32 + 1, first: i == 0, text: lossy(t.strip_suffix(b"\r").unwrap_or(t)) })
        .collect();
    (vec![c], lines)
}

/// The file's bytes in the working tree (`rev` None) or at `rev`; None when it is too large.
fn blame_content(repo: &Path, path: &str, rev: Option<&str>) -> R<Option<Vec<u8>>> {
    let full = in_repo(repo, path)?;
    match rev {
        None => {
            let meta = std::fs::metadata(&full).map_err(|e| format!("{path}: {e}"))?;
            if meta.is_dir() {
                return Err(format!("{path} is a directory"));
            }
            if meta.len() as usize > MAX_DIFF_BYTES {
                return Ok(None);
            }
            std::fs::read(&full).map(Some).map_err(|e| format!("{path}: {e}"))
        }
        Some(r) => {
            let spec = format!("{r}:{path}");
            let size: usize = run_s(repo, &["cat-file", "-s", &spec])?.trim().parse().unwrap_or(0);
            if size > MAX_DIFF_BYTES {
                return Ok(None);
            }
            run(repo, &["cat-file", "blob", &spec]).map(Some)
        }
    }
}

/// `git blame --porcelain` of a file in the working tree (`rev` None, uncommitted lines included)
/// or at a revision. Binary and very large files get a note instead of lines; files with more
/// than 50,000 lines are annotated up to there.
pub fn blame(repo: &Path, path: &str, rev: Option<&str>) -> R<Blame> {
    blame_capped(repo, path, rev, MAX_BLAME_LINES)
}

fn blame_capped(repo: &Path, path: &str, rev: Option<&str>, cap: usize) -> R<Blame> {
    let rev = rev.map(str::trim).filter(|r| !r.is_empty());
    if let Some(r) = rev {
        not_option("revision", r)?;
    }
    let Some(content) = blame_content(repo, path, rev)? else {
        return Ok(Blame { note: Some(format!("File too large to annotate (over {} MB)", MAX_DIFF_BYTES >> 20)), ..Default::default() });
    };
    // like git: a NUL in the first 8000 bytes, or a `binary` / `-diff` attribute
    let attr = run_s(repo, &["check-attr", "diff", "--", path]).unwrap_or_default();
    if content.iter().take(8000).any(|&b| b == 0) || attr.trim_end().ends_with(": diff: unset") {
        return Ok(Blame { binary: true, note: Some("Binary file: nothing to annotate".into()), ..Default::default() });
    }
    let total_lines = content.iter().filter(|&&b| b == b'\n').count() + usize::from(content.last().is_some_and(|&b| b != b'\n'));
    let truncated = total_lines > cap;
    let done = |(commits, lines): (Vec<BlameCommit>, Vec<BlameLine>)| Ok(Blame { commits, lines, total_lines, truncated, ..Default::default() });
    if total_lines == 0 {
        return done((vec![], vec![]));
    }
    if rev.is_none() && !has_head(repo) {
        return done(uncommitted_blame(path, &content, cap));
    }
    let range = format!("-L1,{cap}");
    let mut args = vec!["blame", "--porcelain"];
    if truncated {
        args.push(&range);
    }
    if let Some(r) = rev {
        args.push(r);
    }
    args.extend(["--", path]);
    match run(repo, &args) {
        Ok(raw) => done(parse_blame(&raw)),
        // older git: a file added to the index but never committed
        Err(e) if rev.is_none() && e.contains("no such path") => done(uncommitted_blame(path, &content, cap)),
        Err(e) => Err(e),
    }
}

// ───────────────────────────── index ops ─────────────────────────────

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
            return Err(format!("{}: is a directory (nested repository?) — remove it manually", f.path));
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

// ───────────────────────────── ignore ─────────────────────────────

/// Escape gitignore glob characters so a file name matches literally.
fn ignore_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if matches!(c, '*' | '?' | '[' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    // trailing spaces are dropped by git unless escaped
    let kept = out.trim_end_matches(' ').len();
    let spaces = out.len() - kept;
    out.truncate(kept);
    out.push_str(&"\\ ".repeat(spaces));
    out
}

/// The `.gitignore` line for a repo-relative path (as git status prints it):
/// - `file`: `/dir/name` (anchored to the repository root)
/// - `dir`:  `/dir/sub/` (the path is a folder)
/// - `ext`:  `*.ext` anywhere; `None` when the file name has no extension (`Makefile`, `.env`)
pub fn ignore_pattern(path: &str, kind: &str) -> Option<String> {
    let p = if cfg!(windows) { path.replace('\\', "/") } else { path.to_string() };
    let p = p.trim_start_matches("./").trim_matches('/');
    if p.is_empty() || p.split('/').any(|s| s == ".." || s.contains(['\n', '\r'])) {
        return None;
    }
    match kind {
        "file" => Some(format!("/{}", p.split('/').map(ignore_escape).collect::<Vec<_>>().join("/"))),
        "dir" => Some(format!("/{}/", p.split('/').map(ignore_escape).collect::<Vec<_>>().join("/"))),
        "ext" => {
            let name = p.rsplit('/').next().unwrap_or(p);
            match name.rsplit_once('.') {
                Some((stem, ext)) if !stem.is_empty() && !ext.is_empty() => Some(format!("*.{}", ignore_escape(ext))),
                _ => None,
            }
        }
        _ => None,
    }
}

/// Distinct patterns for `paths` (paths without one for `kind` are skipped).
pub fn ignore_patterns(paths: &[String], kind: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for p in paths.iter().filter_map(|p| ignore_pattern(p, kind)) {
        if !out.contains(&p) {
            out.push(p);
        }
    }
    out
}

/// Append the lines that are not in `file` yet (creating it and its folder if needed).
/// Keeps the file's line ending style; adds a newline first if the last line lacks one.
/// Returns how many lines were added.
pub fn append_ignore_lines(file: &Path, patterns: &[String]) -> R<usize> {
    let old = match std::fs::read(file) {
        Ok(b) => lossy(&b),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("{}: {e}", file.display())),
    };
    let have: HashSet<&str> = old.lines().map(str::trim_end).collect();
    let mut add: Vec<&str> = Vec::new();
    for p in patterns {
        let p = p.trim_end();
        if p.is_empty() || p.contains(['\n', '\r']) {
            return Err(format!("Invalid ignore pattern {p:?}"));
        }
        if !have.contains(p) && !add.contains(&p) {
            add.push(p);
        }
    }
    if add.is_empty() {
        return Ok(0);
    }
    let eol = if old.contains("\r\n") { "\r\n" } else { "\n" };
    let mut text = String::new();
    if !old.is_empty() && !old.ends_with('\n') {
        text.push_str(eol);
    }
    for p in &add {
        text.push_str(p);
        text.push_str(eol);
    }
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(file).map_err(|e| format!("{}: {e}", file.display()))?;
    f.write_all(text.as_bytes()).map_err(|e| format!("{}: {e}", file.display()))?;
    Ok(add.len())
}

/// Add patterns to the repository root `.gitignore`, or with `local` to `.git/info/exclude`
/// (not shared; for a linked worktree that is the main repository's file).
pub fn add_to_ignore(repo: &Path, patterns: &[String], local: bool) -> R<String> {
    let (file, label) = if local {
        let p = run_s(repo, &["rev-parse", "--git-path", "info/exclude"])?;
        (repo.join(p.trim()), ".git/info/exclude")
    } else {
        (repo.join(".gitignore"), ".gitignore")
    };
    Ok(match append_ignore_lines(&file, patterns)? {
        0 => format!("Already in {label}"),
        n => format!("Added {} to {label}", plural(n, "line")),
    })
}

pub fn commit(repo: &Path, message: &str, amend: bool, signoff: bool) -> R<String> {
    let mut a = vec!["commit"];
    if amend {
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

// ───────────────────────────── log ─────────────────────────────

#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct RefLabel {
    pub name: String,
    pub kind: RefKind,
    pub current: bool,
}

#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Commit {
    pub hash: String,
    pub parents: Vec<String>,
    pub author: String,
    pub time: i64,
    pub subject: String,
    pub refs: Vec<RefLabel>,
    /// Reachable from main/master (local or a remote's), i.e. already merged. Only filled when
    /// asked for (`LogQuery::in_main`), else false.
    pub in_main: bool,
}

#[derive(Deserialize, Debug, Default)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct LogQuery {
    #[cfg_attr(test, ts(optional = nullable))]
    pub branch: Option<String>,
    #[cfg_attr(test, ts(optional = nullable))]
    pub author: Option<String>,
    #[cfg_attr(test, ts(optional = nullable))]
    pub text: Option<String>,
    #[cfg_attr(test, ts(optional = nullable))]
    pub path: Option<String>,
    pub skip: usize,
    /// at most this many commits; 0 = all of them
    pub limit: usize,
    /// fill `Commit::in_main` (costs a cheap git call, and a walk of all the branches when a ref moved
    /// since the last query; only the Log's graph shows it)
    #[serde(default)]
    #[cfg_attr(test, ts(as = "Option<bool>", optional))]
    pub in_main: bool,
}

fn parse_refs(d: &str) -> Vec<RefLabel> {
    let mut out = Vec::new();
    for item in d.split(", ").filter(|s| !s.is_empty()) {
        if item == "HEAD" {
            out.push(RefLabel { name: "HEAD".into(), kind: RefKind::Head, current: true });
        } else if let Some(r) = item.strip_prefix("HEAD -> ") {
            out.push(RefLabel { name: r.trim_start_matches("refs/heads/").into(), kind: RefKind::Local, current: true });
        } else if let Some(r) = item.strip_prefix("tag: ") {
            out.push(RefLabel { name: r.trim_start_matches("refs/tags/").into(), kind: RefKind::Tag, current: false });
        } else if let Some(r) = item.strip_prefix("refs/heads/") {
            out.push(RefLabel { name: r.into(), kind: RefKind::Local, current: false });
        } else if let Some(r) = item.strip_prefix("refs/remotes/")
            && !r.ends_with("/HEAD")
        {
            out.push(RefLabel { name: r.into(), kind: RefKind::Remote, current: false });
        }
    }
    out
}

pub fn log(repo: &Path, q: &LogQuery) -> R<Vec<Commit>> {
    let mut a: Vec<String> = vec![
        "log".into(),
        "--topo-order".into(),
        "--decorate=full".into(),
        "--format=%H%x1f%P%x1f%an%x1f%at%x1f%D%x1f%s%x1e".into(),
    ];
    let author = q.author.as_ref().map(|s| s.trim()).filter(|s| !s.is_empty());
    let text = q.text.as_ref().map(|s| s.trim()).filter(|s| !s.is_empty());
    if let Some(au) = author {
        a.push(format!("--author={au}"));
    }
    if let Some(t) = text {
        a.push(format!("--grep={t}"));
    }
    // plain text for both filters (`dependabot[bot]`, `foo(`): --fixed-strings covers --author too
    if author.is_some() || text.is_some() {
        a.push("--regexp-ignore-case".into());
        a.push("--fixed-strings".into());
    }
    // every ref and HEAD with its commit (show-ref exits 1 when there are none): whether HEAD and
    // any branch exist, the key of a kept `git log` (log_page) and of the in-main set
    let refs = run_s(repo, &["show-ref", "--head"]).unwrap_or_default();
    let revs: Vec<String> = match q.branch.as_ref().filter(|s| !s.is_empty()) {
        // a ref name from the repository (`--output=…` is a valid tag name) must not become an option
        Some(b) => vec![not_option("revision", b)?.to_string()],
        None => {
            let head = refs.lines().any(|l| l.ends_with(" HEAD"));
            if !head && !refs.lines().any(|l| l.contains(" refs/heads/") || l.contains(" refs/remotes/")) {
                return Ok(vec![]);
            }
            let mut v: Vec<String> = ["--branches", "--remotes", "--tags"].map(String::from).into();
            if head {
                v.push("HEAD".into());
            }
            v
        }
    };
    a.extend(revs.iter().cloned());
    a.push("--".into());
    if let Some(p) = q.path.as_ref().filter(|s| !s.trim().is_empty()) {
        a.push(p.trim().into());
    }
    // the in-main check runs alongside the log
    let (raw, outside_main) = std::thread::scope(|s| -> R<_> {
        let check = q.in_main.then(|| s.spawn(|| not_in_main(repo, &revs, &refs)));
        let raw = log_page(repo, &a, &refs, q.skip, q.limit)?;
        let outside_main = match check {
            Some(t) => t.join().map_err(|_| "The in-main check failed.".to_string())??,
            None => Arc::new(None),
        };
        Ok((raw, outside_main))
    })?;
    let outside_main: Option<&HashSet<String>> = (*outside_main).as_ref();
    let mut out = Vec::new();
    for rec in raw.split('\x1e') {
        let rec = rec.trim_start_matches('\n');
        if rec.is_empty() {
            continue;
        }
        let f: Vec<&str> = rec.splitn(6, '\x1f').collect();
        if f.len() < 6 {
            continue;
        }
        out.push(Commit {
            hash: f[0].into(),
            parents: f[1].split(' ').filter(|s| !s.is_empty()).map(String::from).collect(),
            author: f[2].into(),
            time: f[3].parse().unwrap_or(0),
            refs: parse_refs(f[4]),
            subject: f[5].into(),
            in_main: outside_main.is_some_and(|o| !o.contains(f[0])),
        });
    }
    Ok(out)
}

/// A `git log` kept running between pages of the Log: the next page reads on where the previous
/// one stopped. With `--skip` instead, every page walked all the commits before it again, and
/// without a commit-graph file `--topo-order` walks the whole history before printing anything.
struct LogCursor {
    /// repository, arguments and refs (`show-ref --head`): any change starts a new `git log`
    key: u64,
    /// commits read so far
    next: usize,
    used: std::time::Instant,
    child: std::process::Child,
    out: std::io::BufReader<std::process::ChildStdout>,
}

impl Drop for LogCursor {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

static LOG_CURSORS: LazyLock<Mutex<Vec<LogCursor>>> = LazyLock::new(|| {
    // an idle `git log` holds pack files open (Windows can't delete them in a gc meanwhile)
    std::thread::Builder::new()
        .name("log-cursors".into())
        .spawn(|| {
            loop {
                std::thread::sleep(std::time::Duration::from_secs(10));
                lock(&LOG_CURSORS).retain(|c| c.used.elapsed() < LOG_CURSOR_IDLE);
            }
        })
        .ok();
    Mutex::default()
});
const LOG_CURSORS_KEPT: usize = 2;
const LOG_CURSOR_IDLE: std::time::Duration = std::time::Duration::from_secs(30);

/// Up to `limit` records (0 = all) of `git <args>` after the first `skip`, raw. Continues a kept
/// `git log` when the previous page of the same query and refs ended at `skip`.
fn log_page(repo: &Path, args: &[String], refs: &str, skip: usize, limit: usize) -> R<String> {
    use std::hash::{Hash, Hasher};
    use std::io::{BufRead, Read};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (repo, args, refs).hash(&mut h);
    let key = h.finish();
    let found = {
        let mut kept = lock(&LOG_CURSORS);
        kept.iter().position(|c| c.key == key && c.next == skip).map(|i| kept.remove(i))
    };
    let mut c = match found {
        Some(c) => c,
        None => {
            let mut a: Vec<&str> = vec![args[0].as_str()];
            let skip_arg = format!("--skip={skip}");
            a.push(&skip_arg);
            a.extend(args[1..].iter().map(String::as_str));
            let mut child = git_command(repo, &a, false, &[]).spawn().map_err(spawn_error)?;
            let out = std::io::BufReader::new(child.stdout.take().unwrap());
            LogCursor { key, next: skip, used: std::time::Instant::now(), child, out }
        }
    };
    let mut raw = Vec::new();
    let mut n = 0;
    let mut ended = false;
    while limit == 0 || n < limit {
        let before = raw.len();
        if c.out.read_until(0x1e, &mut raw).map_err(|e| e.to_string())? == 0 {
            ended = true;
            break;
        }
        if raw[before..].iter().any(|b| !b.is_ascii_whitespace() && *b != 0x1e) {
            n += 1;
        }
    }
    c.next += n;
    c.used = std::time::Instant::now();
    if ended {
        let status = c.child.wait().map_err(|e| e.to_string())?;
        if !status.success() {
            let mut err = String::new();
            if let Some(mut e) = c.child.stderr.take() {
                let _ = e.read_to_string(&mut err);
            }
            return Err(if err.trim().is_empty() { "git log failed".into() } else { err.trim().to_string() });
        }
    } else {
        let mut kept = lock(&LOG_CURSORS);
        if kept.len() >= LOG_CURSORS_KEPT {
            kept.remove(0);
        }
        kept.push(c);
    }
    Ok(lossy(&raw))
}

type NotInMain = Arc<Option<HashSet<String>>>;
/// Recent not_in_main results by repository, revisions and ref tips (most recent last): the Log asks
/// for every page and after every filter change, and the rev-list walks all the branches.
static NOT_IN_MAIN: LazyLock<Mutex<Vec<(u64, NotInMain)>>> = LazyLock::new(Default::default);
const NOT_IN_MAIN_KEPT: usize = 4;

/// Commits of `revs` that are not reachable from the main branches (local or remote: main, master
/// and each remote's default branch, see default_branches), or None when the repository has none.
/// Reused until HEAD or a ref moves.
/// `refs`: `git show-ref --head`, the cache key and where the main branches are found.
fn not_in_main(repo: &Path, revs: &[String], refs: &str) -> R<NotInMain> {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (repo, revs, refs).hash(&mut h);
    let key = h.finish();
    if let Some((_, hit)) = lock(&NOT_IN_MAIN).iter().find(|(k, _)| *k == key) {
        return Ok(hit.clone());
    }
    let defaults = default_branches(repo);
    let mains: Vec<&str> = refs.lines().filter_map(|l| l.split_once(' ')).map(|(_, r)| r).filter(|r| is_main_ref(r) || defaults.iter().any(|d| d == r)).collect();
    let set = if mains.is_empty() || revs.is_empty() {
        None
    } else {
        let mut a: Vec<&str> = vec!["rev-list"];
        a.extend(revs.iter().map(|s| s.as_str()));
        a.push("--not");
        a.extend(mains);
        a.push("--");
        Some(run_s(repo, &a)?.lines().map(String::from).collect())
    };
    let set = Arc::new(set);
    let mut kept = lock(&NOT_IN_MAIN);
    if kept.len() >= NOT_IN_MAIN_KEPT {
        kept.remove(0);
    }
    kept.push((key, set.clone()));
    Ok(set)
}

/// refs/heads/main or master, or a remote's main or master (refs/remotes/<remote>/main)
fn is_main_ref(r: &str) -> bool {
    let main = |b: &str| b == "main" || b == "master";
    match (r.strip_prefix("refs/heads/"), r.strip_prefix("refs/remotes/").and_then(|x| x.rsplit_once('/'))) {
        (Some(b), _) => main(b),
        (_, Some((remote, b))) => !remote.is_empty() && main(b),
        _ => false,
    }
}

/// The remotes' default branches (`origin/HEAD` → `refs/remotes/origin/develop`) and the local
/// branches of the same name (`refs/heads/develop`): a repository whose main line is `develop` or
/// `trunk` has it as base branch in Compare and Finish (base_branch), so the Log greys it too.
fn default_branches(repo: &Path) -> Vec<String> {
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

fn commit_parents(repo: &Path, hash: &str) -> R<Vec<String>> {
    let s = run_s(repo, &["rev-list", "--parents", "-n", "1", hash])?;
    Ok(s.split_whitespace().skip(1).map(String::from).collect())
}

#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct ChangedFile {
    pub status: String,
    pub path: String,
    pub orig_path: Option<String>,
    /// compare only: identifies this file's change (both sides' mode and blob), so a review can
    /// tell when a file marked as viewed changed since
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub fingerprint: Option<String>,
}

#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct CommitDetail {
    pub hash: String,
    pub parents: Vec<String>,
    pub author: String,
    pub email: String,
    pub author_time: i64,
    pub committer: String,
    pub committer_email: String,
    pub commit_time: i64,
    pub message: String,
    pub files: Vec<ChangedFile>,
}

fn parse_name_status(raw: &[u8]) -> Vec<ChangedFile> {
    let recs: Vec<String> = raw.split(|b| *b == 0).map(lossy).collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < recs.len() {
        let s = recs[i].trim().to_string();
        i += 1;
        if s.is_empty() {
            continue;
        }
        let code = s.chars().next().unwrap();
        if code == 'R' || code == 'C' {
            let (o, n) = (recs.get(i).cloned().unwrap_or_default(), recs.get(i + 1).cloned().unwrap_or_default());
            i += 2;
            out.push(ChangedFile { status: code.to_string(), path: n, orig_path: Some(o), fingerprint: None });
        } else {
            let p = recs.get(i).cloned().unwrap_or_default();
            i += 1;
            out.push(ChangedFile { status: code.to_string(), path: p, orig_path: None, fingerprint: None });
        }
    }
    out
}

pub fn commit_detail(repo: &Path, hash: &str) -> R<CommitDetail> {
    not_option("commit", hash)?;
    let raw = run_s(repo, &["show", "-s", "--format=%H%x1f%P%x1f%an%x1f%ae%x1f%at%x1f%cn%x1f%ce%x1f%ct%x1f%B", hash])?;
    let f: Vec<&str> = raw.splitn(9, '\x1f').collect();
    if f.len() < 9 {
        return Err("Could not read commit".into());
    }
    let parents: Vec<String> = f[1].split(' ').filter(|s| !s.is_empty()).map(String::from).collect();
    let files_raw = match parents.first() {
        Some(p) => run(repo, &["diff", "--no-ext-diff", "-z", "--name-status", "-M", p, hash])?,
        None => run(repo, &["diff-tree", "--root", "--no-commit-id", "-r", "-z", "--name-status", "-M", hash])?,
    };
    Ok(CommitDetail {
        hash: f[0].into(),
        parents,
        author: f[2].into(),
        email: f[3].into(),
        author_time: f[4].parse().unwrap_or(0),
        committer: f[5].into(),
        committer_email: f[6].into(),
        commit_time: f[7].parse().unwrap_or(0),
        message: f[8].trim_end().into(),
        files: parse_name_status(&files_raw),
    })
}

// ───────────────────────────── compare ─────────────────────────────
//
// Compare two revisions A and B, where B may be the working tree (`b` None: tracked changes plus
// untracked files; its commits are HEAD's). Used by the Compare tab, and meant to be reused for
// reviewing a worktree's branch against its base branch. Three read-only calls take the same A/B:
// - `compare_commits(a, b)`: commits only in B (`A..B`) and only in A (`B..A`)
// - `compare_files(a, b, mode)`: changed files. mode "merge-base" diffs merge-base(A, B) → B, i.e.
//   what B adds since it forked from A (`git diff A...B`, for reviewing a branch); "direct" diffs
//   the two trees (`git diff A B`). Without a common ancestor "merge-base" falls back to "direct".
// - `compare_file_diff(base, b, path, orig)`: one file's diff between the two sides `compare_files`
//   resolved (its `base` and `b`), so it matches the list and needs no merge-base of its own
// Pass the resolved hashes from a previous result to keep the sides stable while refs move.

/// Each commit list is capped here (`more_*` tells when there are more).
const MAX_COMPARE_COMMITS: usize = 1000;

/// Full hash of the commit a user-supplied revision (branch, tag, hash, `HEAD~2`…) points to.
fn resolve_commit(repo: &Path, rev: &str) -> R<String> {
    let rev = rev.trim();
    if rev.is_empty() {
        return Err("No revision given".into());
    }
    not_option("revision", rev)?;
    match run_s(repo, &["rev-parse", "--verify", "--quiet", &format!("{rev}^{{commit}}")]) {
        Ok(h) if !h.trim().is_empty() => Ok(h.trim().to_string()),
        _ => Err(format!("Unknown revision \"{rev}\"")),
    }
}

/// The best common ancestor of two commits, or None for unrelated histories.
fn merge_base(repo: &Path, a: &str, b: &str) -> R<Option<String>> {
    let o = run_full(repo, &["merge-base", a, b], None)?;
    let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
    if o.ok && !s.is_empty() {
        Ok(Some(s))
    } else if o.stderr.trim().is_empty() {
        Ok(None) // exit 1 without a message: no common ancestor
    } else {
        Err(err_of(&o))
    }
}

/// B's commit: the revision itself, or HEAD for the working tree.
fn compare_tip(repo: &Path, b: Option<&str>) -> R<String> {
    match b {
        Some(b) => resolve_commit(repo, b),
        None => resolve_commit(repo, "HEAD").map_err(|_| "The current branch has no commits yet".to_string()),
    }
}

#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct CompareCommits {
    pub a: String,
    /// B's commit (HEAD when B is the working tree)
    pub b: String,
    pub merge_base: Option<String>,
    /// commits in B that are not in A (newest first)
    pub only_b: Vec<Commit>,
    /// commits in A that are not in B (newest first)
    pub only_a: Vec<Commit>,
    pub more_b: bool,
    pub more_a: bool,
}

fn range_commits(repo: &Path, from: &str, to: &str) -> R<(Vec<Commit>, bool)> {
    if from == to {
        return Ok((vec![], false));
    }
    let q = LogQuery { branch: Some(format!("{from}..{to}")), limit: MAX_COMPARE_COMMITS + 1, ..Default::default() };
    let mut v = log(repo, &q)?;
    let more = v.len() > MAX_COMPARE_COMMITS;
    v.truncate(MAX_COMPARE_COMMITS);
    Ok((v, more))
}

pub fn compare_commits(repo: &Path, a: &str, b: Option<&str>) -> R<CompareCommits> {
    let a = resolve_commit(repo, a)?;
    let b = compare_tip(repo, b)?;
    let merge_base = merge_base(repo, &a, &b)?;
    let (only_b, more_b) = range_commits(repo, &a, &b)?;
    let (only_a, more_a) = range_commits(repo, &b, &a)?;
    Ok(CompareCommits { a, b, merge_base, only_b, only_a, more_b, more_a })
}

/// The two sides of a comparison: the diff runs from `base` to `b` (None = working tree).
#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct CompareFiles {
    pub a: String,
    pub b: Option<String>,
    /// old side of the diff: the merge base, or A itself in direct mode
    pub base: String,
    pub merge_base: Option<String>,
    /// the mode actually used: Direct when MergeBase was asked for but there is no common ancestor
    pub mode: CompareMode,
    pub note: Option<String>,
    pub files: Vec<ChangedFile>,
}

fn compare_sides(repo: &Path, a: &str, b: Option<&str>, mode: CompareMode) -> R<CompareFiles> {
    let direct = mode == CompareMode::Direct;
    let a = resolve_commit(repo, a)?;
    let b = b.map(|b| resolve_commit(repo, b)).transpose()?;
    let side = |base: String, merge_base: Option<String>, mode: CompareMode, note: Option<&str>| CompareFiles {
        a: a.clone(),
        b: b.clone(),
        base,
        merge_base,
        mode,
        note: note.map(String::from),
        files: vec![],
    };
    if direct {
        return Ok(side(a.clone(), None, CompareMode::Direct, None));
    }
    // B's commit: B itself (resolved above), or HEAD for the working tree
    let tip = match &b {
        Some(b) => b.clone(),
        None => match compare_tip(repo, None) {
            Ok(head) => head,
            Err(_) => return Ok(side(a.clone(), None, CompareMode::Direct, Some("The current branch has no commits yet: showing the direct diff"))),
        },
    };
    Ok(match merge_base(repo, &a, &tip)? {
        Some(mb) => side(mb.clone(), Some(mb), CompareMode::MergeBase, None),
        None => side(a.clone(), None, CompareMode::Direct, Some("No common ancestor (unrelated histories): showing the direct diff")),
    })
}

pub fn compare_files(repo: &Path, a: &str, b: Option<&str>, mode: CompareMode) -> R<CompareFiles> {
    let mut s = compare_sides(repo, a, b, mode)?;
    let mut args: Vec<&str> = vec!["diff", "--no-ext-diff", "-z", "--raw", "--no-abbrev", "-M", &s.base];
    if let Some(b) = &s.b {
        args.push(b);
    }
    args.push("--");
    let mut changes = parse_raw(&run(repo, &args)?);
    if s.b.is_none() {
        let seen: HashSet<String> = changes.iter().map(|c| c.file.path.clone()).collect();
        let raw = run(repo, &["ls-files", "-z", "--others", "--exclude-standard"])?;
        changes.extend(raw.split(|c| *c == 0).filter(|p| !p.is_empty()).map(lossy).filter(|p| !seen.contains(p)).map(|path| RawChange {
            file: ChangedFile { status: "?".into(), path, orig_path: None, fingerprint: None },
            src: "untracked".into(),
            dst: None,
            dst_mode: String::new(),
        }));
        changes.sort_by(|x, y| x.file.path.cmp(&y.file.path));
        // the new side is the working tree: hash what git didn't (modified or untracked files)
        let todo: Vec<String> = changes.iter().filter(|c| c.dst.is_none() && c.file.status != "D").map(|c| c.file.path.clone()).collect();
        let hashed = hash_worktree_files(repo, &todo);
        // only the file's stat data changed (touched, or rewritten with the same content): with
        // diff.autoRefreshIndex off (see run_full_env) git lists it, the content is the same
        changes.retain(|c| {
            let same = |(_, blob): &(String, String)| c.src == format!("{}:{}", c.dst_mode, &blob[..blob.len().min(16)]);
            !(c.dst.is_none() && c.file.status == "M" && hashed.get(&c.file.path).is_some_and(same))
        });
        for c in changes.iter_mut().filter(|c| c.dst.is_none()) {
            c.dst = Some(match hashed.get(&c.file.path) {
                _ if c.file.status == "D" => "deleted".into(),
                // tracked: the mode git reported for the working tree file
                Some((mode, blob)) => format!("{}:{blob}", if c.dst_mode.is_empty() { mode } else { &c.dst_mode }),
                None => "missing".into(),
            });
        }
    }
    s.files = changes
        .into_iter()
        .map(|c| ChangedFile { fingerprint: Some(format!("{}>{}", c.src, c.dst.unwrap_or_default())), ..c.file })
        .collect();
    Ok(s)
}

/// A file from `git diff --raw`, with its old side (`mode:blob`) and new side;
/// `dst` None = not known yet (a working tree file git didn't hash, or untracked).
struct RawChange {
    file: ChangedFile,
    src: String,
    dst: Option<String>,
    /// new side's mode (empty for untracked files)
    dst_mode: String,
}

/// Parse `git diff --raw -z --no-abbrev`: `:<mode> <mode> <blob> <blob> <status>\0<path>\0` (two paths for R/C).
fn parse_raw(raw: &[u8]) -> Vec<RawChange> {
    let recs: Vec<String> = raw.split(|b| *b == 0).map(lossy).collect();
    let side = |mode: &str, blob: &str| format!("{mode}:{}", &blob[..blob.len().min(16)]);
    let mut out = Vec::new();
    let mut i = 0;
    while i < recs.len() {
        let rec = &recs[i];
        i += 1;
        let Some(meta) = rec.strip_prefix(':') else { continue };
        let f: Vec<&str> = meta.split(' ').collect();
        if f.len() < 5 {
            continue;
        }
        let code = f[4].chars().next().unwrap_or('M');
        let (orig, path) = if code == 'R' || code == 'C' {
            i += 2;
            (recs.get(i - 2).cloned(), recs.get(i - 1).cloned().unwrap_or_default())
        } else {
            i += 1;
            (None, recs.get(i - 1).cloned().unwrap_or_default())
        };
        // all zeros on the new side: a deleted file, or a working tree file that differs from the index
        let dst = (!f[3].bytes().all(|c| c == b'0')).then(|| side(f[1], f[3]));
        out.push(RawChange {
            file: ChangedFile { status: code.to_string(), path, orig_path: orig, fingerprint: None },
            src: side(f[0], f[2]),
            dst,
            dst_mode: f[1].to_string(),
        });
    }
    out
}

/// `(mode, blob id)` of working tree files, the blob as `git add` would store it (clean filters and
/// line endings applied, so a file reads the same whether or not its index entry is fresh; 16 hex
/// digits like `parse_raw`). Symlinks hash their target, folders (nested repositories) get a
/// constant; files that vanished are left out.
fn hash_worktree_files(repo: &Path, paths: &[String]) -> HashMap<String, (String, String)> {
    let mut out = HashMap::new();
    let mut files = Vec::new();
    let mut stats: HashMap<String, (u64, std::time::SystemTime)> = HashMap::new();
    for p in paths {
        let Ok(full) = in_repo(repo, p) else { continue };
        match std::fs::symlink_metadata(&full) {
            Ok(m) if m.file_type().is_symlink() => {
                let target = std::fs::read_link(&full).map(|t| t.to_string_lossy().into_owned()).unwrap_or_default();
                out.insert(p.clone(), ("120000".into(), format!("link-{}", patch::fingerprint(target.as_bytes()))));
            }
            Ok(m) if m.is_file() => {
                let mode = file_mode(&m);
                match m.modified() {
                    Ok(t) => {
                        let key = (repo.to_path_buf(), p.clone());
                        match lock(&WORKTREE_HASHES).get(&key) {
                            Some((len, at, md, h)) if *len == m.len() && *at == t && *md == mode => {
                                out.insert(p.clone(), (mode, h.clone()));
                            }
                            _ => {
                                stats.insert(p.clone(), (m.len(), t));
                                files.push((p.clone(), mode));
                            }
                        }
                    }
                    Err(_) => files.push((p.clone(), mode)),
                }
            }
            Ok(_) => {
                out.insert(p.clone(), ("160000".into(), "dir".into()));
            }
            Err(_) => {}
        }
    }
    // one hash-object for all; it reads a path per line, so odd names are hashed here instead
    let (batch, mut rest): (Vec<_>, Vec<_>) = files.into_iter().partition(|(p, _)| !p.contains('\n') && !p.starts_with('"'));
    if !batch.is_empty() {
        let input = batch.iter().map(|(p, _)| format!("{p}\n")).collect::<String>().into_bytes();
        match run_full(repo, &["hash-object", "--stdin-paths"], Some(input)) {
            Ok(o) if o.ok && String::from_utf8_lossy(&o.stdout).lines().count() == batch.len() => {
                for ((p, mode), h) in batch.iter().zip(String::from_utf8_lossy(&o.stdout).lines()) {
                    out.insert(p.clone(), (mode.clone(), h[..h.len().min(16)].to_string()));
                }
            }
            // e.g. a file vanished meanwhile: fall back to hashing the bytes here
            _ => rest.extend(batch),
        }
    }
    for (p, mode) in rest {
        if let Some(c) = in_repo(repo, &p).ok().and_then(|f| std::fs::read(f).ok()) {
            out.insert(p, (mode, format!("bytes-{}", patch::fingerprint(&c))));
        }
    }
    // keep what was hashed, except files written in the last 2 s: another write within the same
    // mtime tick and with the same size would go unnoticed (git's "racy" files)
    let now = std::time::SystemTime::now();
    let mut kept = lock(&WORKTREE_HASHES);
    if kept.len() > WORKTREE_HASHES_KEPT {
        kept.clear();
    }
    for (p, (len, at)) in stats {
        let settled = now.duration_since(at).is_ok_and(|d| d.as_secs() >= 2);
        if let (true, Some((mode, h))) = (settled, out.get(&p)) {
            kept.insert((repo.to_path_buf(), p), (len, at, mode.clone(), h.clone()));
        }
    }
    out
}

/// Hashes of working tree files by repository and path, with the size and modification time and
/// mode they were taken at: Compare against the working tree reloads up to once a second, and
/// reading and hashing every modified and untracked file each time costs most of it.
type WorktreeHash = (u64, std::time::SystemTime, String, String);
static WORKTREE_HASHES: LazyLock<Mutex<HashMap<(PathBuf, String), WorktreeHash>>> = LazyLock::new(Default::default);
const WORKTREE_HASHES_KEPT: usize = 20_000;

/// The mode git would record for a regular file (no executable bit on Windows).
fn file_mode(m: &std::fs::Metadata) -> String {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if m.permissions().mode() & 0o111 != 0 {
            return "100755".into();
        }
    }
    let _ = m;
    "100644".into()
}

fn is_untracked(repo: &Path, path: &str) -> R<bool> {
    let raw = run(repo, &["ls-files", "-z", "--others", "--exclude-standard", "--", &lit(path)])?;
    Ok(raw.split(|c| *c == 0).any(|p| p == path.as_bytes()))
}

/// One file's diff from `base` to `b` (None = the working tree): `CompareFiles::base` and `b`.
pub fn compare_file_diff(repo: &Path, base: &str, b: Option<&str>, path: &str, orig: Option<&str>) -> R<FileDiff> {
    not_option("revision", base)?;
    b.map(|b| not_option("revision", b)).transpose()?;
    let d = diff_view(repo, &tree_diff(base, b), path, orig)?;
    // no output at all: maybe an untracked file of the working tree
    if b.is_none() && !d.too_large && d.header.is_empty() && is_untracked(repo, path)? {
        return file_diff(repo, path, None, false, true);
    }
    Ok(d)
}

// ───────────────────────────── branches ─────────────────────────────

#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct BranchInfo {
    pub name: String,
    pub full: String,
    pub kind: BranchKind,
    pub hash: String,
    pub upstream: Option<String>,
    /// a remote-tracking branch's remote (names may contain '/', so don't split `name` at the first one)
    pub remote: Option<String>,
    pub ahead: i64,
    pub behind: i64,
    pub gone: bool,
    pub current: bool,
    /// the creator date: the tagger's for an annotated tag, else the commit's
    pub time: i64,
    /// Path of the worktree that has this branch checked out (local branches only).
    pub worktree: Option<String>,
    /// tags only: an annotated tag (vs a lightweight one)
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(test, ts(as = "Option<bool>", optional))]
    pub annotated: bool,
    /// tags only: subject of the tag message (annotated) or of the commit (lightweight)
    #[serde(skip_serializing_if = "String::is_empty")]
    #[cfg_attr(test, ts(as = "Option<String>", optional))]
    pub subject: String,
}

const BRANCH_FORMAT: &str = "--format=%(refname)%1f%(if)%(*objectname)%(then)%(*objectname)%(else)%(objectname)%(end)%1f%(upstream:short)%1f%(upstream:track,nobracket)%1f%(HEAD)%1f%(creatordate:unix)%1f%(worktreepath)%1f%(objecttype)%1f%(if:equals=refs/tags)%(refname:rstrip=-2)%(then)%(contents:subject)%(end)";

/// The tags' entries by repository, with the tag list (names and ids) they were read for: the
/// branches are read again on every ref move, and each tag's date and subject mean reading its
/// tag object, thousands of them in some repositories, while the tags themselves rarely change.
type KeptTags = (PathBuf, String, Vec<BranchInfo>);
static TAGS: LazyLock<Mutex<Vec<KeptTags>>> = LazyLock::new(Default::default);
const TAGS_KEPT: usize = 8;

fn tags(repo: &Path) -> R<Vec<BranchInfo>> {
    // only the refs themselves, no objects read
    let list = run_s(repo, &["for-each-ref", "--format=%(refname) %(objectname)", "refs/tags"])?;
    if let Some((_, _, t)) = lock(&TAGS).iter().find(|(r, l, _)| r == repo && *l == list) {
        return Ok(t.clone());
    }
    let t = parse_branches(&run_s(repo, &["for-each-ref", BRANCH_FORMAT, "refs/tags"])?, &[]);
    let mut kept = lock(&TAGS);
    kept.retain(|(r, _, _)| r != repo);
    if kept.len() >= TAGS_KEPT {
        kept.remove(0);
    }
    kept.push((repo.to_path_buf(), list, t.clone()));
    Ok(t)
}

pub fn branches(repo: &Path) -> R<Vec<BranchInfo>> {
    let raw = run_s(repo, &["for-each-ref", BRANCH_FORMAT, "refs/heads", "refs/remotes", "refs/stash"])?;
    let remotes = if raw.lines().any(|l| l.starts_with("refs/remotes/")) { remote_names(repo)? } else { Vec::new() };
    let mut out = parse_branches(&raw, &remotes);
    out.extend(tags(repo)?);
    // newest first, like for-each-ref --sort=-creatordate (ties by name)
    out.sort_by(|a, b| b.time.cmp(&a.time).then_with(|| a.full.cmp(&b.full)));
    Ok(out)
}

/// for-each-ref lines in BRANCH_FORMAT; `remotes`: the remote names, to split remote branches.
fn parse_branches(raw: &str, remotes: &[String]) -> Vec<BranchInfo> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let f: Vec<&str> = line.splitn(9, '\x1f').collect();
        if f.len() < 9 {
            continue;
        }
        let full = f[0];
        let (kind, name) = if let Some(n) = full.strip_prefix("refs/heads/") {
            (BranchKind::Local, n)
        } else if let Some(n) = full.strip_prefix("refs/remotes/") {
            if n.ends_with("/HEAD") {
                continue;
            }
            (BranchKind::Remote, n)
        } else if let Some(n) = full.strip_prefix("refs/tags/") {
            (BranchKind::Tag, n)
        } else if full == "refs/stash" {
            (BranchKind::Stash, "stash")
        } else {
            continue;
        };
        let (mut ahead, mut behind) = (0, 0);
        for p in f[3].split(", ") {
            if let Some(a) = p.strip_prefix("ahead ") {
                ahead = a.parse().unwrap_or(0);
            } else if let Some(b) = p.strip_prefix("behind ") {
                behind = b.parse().unwrap_or(0);
            }
        }
        out.push(BranchInfo {
            name: name.into(),
            full: full.into(),
            kind,
            hash: f[1].into(),
            upstream: if f[2].is_empty() { None } else { Some(f[2].into()) },
            remote: if kind == BranchKind::Remote { split_remote(remotes, name).map(|(r, _)| r.to_string()) } else { None },
            ahead,
            behind,
            gone: f[3] == "gone",
            current: f[4] == "*",
            time: f[5].parse().unwrap_or(0),
            worktree: if f[6].is_empty() { None } else { Some(f[6].into()) },
            annotated: kind == BranchKind::Tag && f[7] == "tag",
            subject: f[8].into(),
        });
    }
    out
}

/// The names of the configured remotes (remote_list has their URLs too).
pub fn remote_names(repo: &Path) -> R<Vec<String>> {
    Ok(run_s(repo, &["remote"])?.lines().map(String::from).filter(|s| !s.is_empty()).collect())
}

pub fn checkout(repo: &Path, name: &str, kind: CheckoutKind) -> R<String> {
    not_option("branch", name)?;
    if kind == CheckoutKind::Remote {
        let (_, local) = split_remote_ref(repo, name)?;
        // `origin/--x` passes the check above; its branch half becomes an argument of its own
        not_option("branch", &local)?;
        if has_branch(repo, &local) {
            return run_op(repo, &["checkout", &local]);
        }
        return run_op(repo, &["checkout", "-b", &local, "--track", name]);
    }
    if matches!(kind, CheckoutKind::Tag | CheckoutKind::Commit) {
        return run_op(repo, &["checkout", "--detach", name]);
    }
    run_op(repo, &["checkout", name])
}

pub fn create_branch(repo: &Path, name: &str, start: &str, do_checkout: bool) -> R<String> {
    not_option("branch name", name)?;
    let start = if start.is_empty() { "HEAD" } else { not_option("start point", start)? };
    if do_checkout {
        run_op(repo, &["checkout", "-b", name, start])
    } else {
        run_op(repo, &["branch", name, start])
    }
}

pub fn delete_branch(repo: &Path, name: &str, kind: BranchScope, force: bool) -> R<String> {
    match kind {
        BranchScope::Remote => {
            let (r, b) = split_remote_ref(repo, name).map_err(|_| format!("{name}: not a remote branch"))?;
            run_op(repo, &["push", not_option("remote", &r)?, "--delete", &format!("refs/heads/{b}")])
        }
        BranchScope::Local => run_op(repo, &["branch", if force { "-D" } else { "-d" }, "--", name]),
    }
}

pub fn delete_tag(repo: &Path, name: &str) -> R<String> {
    run_op(repo, &["tag", "-d", "--", name])
}

pub fn rename_branch(repo: &Path, old: &str, new: &str) -> R<String> {
    run_op(repo, &["branch", "-m", "--", old, not_option("branch name", new)?])
}

pub fn merge(repo: &Path, rev: &str) -> R<String> {
    run_op(repo, &["merge", "--no-edit", not_option("revision", rev)?])
}

pub fn rebase(repo: &Path, onto: &str) -> R<String> {
    run_op(repo, &["rebase", not_option("revision", onto)?])
}

/// op: merge | rebase | cherry-pick | revert ; action: continue | abort | skip
pub fn sequencer(repo: &Path, op: SequencerOp, action: SequencerAction) -> R<String> {
    if op == SequencerOp::Merge {
        if let Some(res) = end_pending_squash(repo, action)? {
            return res;
        }
        return match action {
            SequencerAction::Abort => run_op(repo, &["merge", "--abort"]),
            SequencerAction::Continue => run_op(repo, &["commit", "--no-edit"]),
            SequencerAction::Skip => Err("A merge can't be skipped.".into()),
        };
    }
    run_op(repo, &[op.as_str(), &format!("--{action}")])
}

pub fn cherry_pick(repo: &Path, hash: &str) -> R<String> {
    not_option("commit", hash)?;
    if commit_parents(repo, hash)?.len() > 1 {
        run_op(repo, &["cherry-pick", "-m", "1", hash])
    } else {
        run_op(repo, &["cherry-pick", hash])
    }
}

pub fn revert(repo: &Path, hash: &str) -> R<String> {
    not_option("commit", hash)?;
    if commit_parents(repo, hash)?.len() > 1 {
        run_op(repo, &["revert", "--no-edit", "-m", "1", hash])
    } else {
        run_op(repo, &["revert", "--no-edit", hash])
    }
}

pub fn reset(repo: &Path, hash: &str, mode: ResetMode) -> R<String> {
    run_op(repo, &["reset", &format!("--{mode}"), not_option("commit", hash)?, "--"])
}

/// Quote for the POSIX shell git uses for editors and `exec` lines (also on Windows, with `/`).
fn sh_quote(s: &str) -> String {
    crate::cli::sh_quote(&if cfg!(windows) { s.replace('\\', "/") } else { s.to_string() })
}

/// Refuse to rewrite history while a merge / rebase / cherry-pick / revert is in progress.
fn ensure_idle(repo: &Path) -> R<()> {
    if repo_state(repo)?.kind.in_progress() {
        return Err("Finish or abort the current merge / rebase / cherry-pick first.".into());
    }
    Ok(())
}

/// Full hash of commit `rev`, which must be on the current branch (an ancestor of HEAD).
fn commit_on_head(repo: &Path, rev: &str) -> R<String> {
    not_option("commit", rev)?;
    let full = resolve_commit(repo, rev).map_err(|_| format!("Unknown commit {rev}"))?;
    if !is_ancestor(repo, &full, "HEAD")? {
        return Err(format!("Commit {} is not on the current branch.", short(&full)));
    }
    Ok(full)
}

/// Squash commits of the current branch into one, with `message`.
///
/// The commits don't have to be adjacent: the later ones are moved up to the
/// oldest selected commit (like IntelliJ), and the commits in between are
/// replayed after it. Runs `git rebase -i` with a prepared todo list, so a
/// conflict stops the rebase normally and can be resolved / continued / aborted.
pub fn squash(repo: &Path, hashes: &[String], message: &str) -> R<String> {
    if message.trim().is_empty() {
        return Err("The commit message is empty.".into());
    }
    ensure_idle(repo)?;
    let mut sel: Vec<String> = Vec::new();
    for h in hashes {
        let full = commit_on_head(repo, h)?;
        if !sel.contains(&full) {
            sel.push(full);
        }
    }
    if sel.len() < 2 {
        return Err("Select at least two commits to squash.".into());
    }
    rewrite_commits(repo, &sel, message, "squashed")
}

/// Change the message of one commit on the current branch. HEAD is amended in
/// place (staged changes stay staged); older commits are rewritten with a rebase.
pub fn reword(repo: &Path, hash: &str, message: &str) -> R<String> {
    if message.trim().is_empty() {
        return Err("The commit message is empty.".into());
    }
    ensure_idle(repo)?;
    let full = commit_on_head(repo, hash)?;
    if resolve_commit(repo, "HEAD").is_ok_and(|head| head == full) {
        // --only with no paths: amend just the message, leave the index alone
        return run_op_in(
            repo,
            &["commit", "--amend", "--only", "--no-verify", "--allow-empty", "--cleanup=whitespace", "-F", "-"],
            Some(message.as_bytes().to_vec()),
        );
    }
    rewrite_commits(repo, &[full], message, "reworded")
}

/// The commits a rebase starting at `from` (inclusive) rewrites, oldest first, and
/// the base it replays them onto (None: `from` is a root commit, use `--root`).
/// `what` completes "merge commits can't be …" in the errors.
fn rebase_range(repo: &Path, from: &str, what: &str) -> R<(Option<String>, Vec<String>)> {
    let full = commit_on_head(repo, from)?;
    let base = commit_parents(repo, &full)?;
    if base.len() > 1 {
        return Err(format!("{} is a merge commit; merge commits can't be {what}.", short(&full)));
    }
    let range_spec = base.first().map(|p| format!("{p}..HEAD")).unwrap_or_else(|| "HEAD".into());
    let mut range = Vec::new();
    for line in run_s(repo, &["rev-list", "--reverse", "--parents", &range_spec])?.lines() {
        let mut it = line.split_whitespace();
        let Some(h) = it.next() else { continue };
        if it.count() > 1 {
            return Err(format!(
                "There is a merge commit ({}) between {} and HEAD; history with merges can't be {what}.",
                short(h),
                short(&full)
            ));
        }
        range.push(h.to_string());
    }
    Ok((base.into_iter().next(), range))
}

/// One line of a generated rebase todo list.
enum Todo {
    /// a plain command such as `pick <hash>`
    Line(String),
    /// set the message of the commit just made (amends HEAD; no editor)
    Message(String),
}

/// Run `git rebase -i --autostash` onto `base` (None = `--root`) with a prepared todo
/// list instead of opening an editor. Messages are written to files and applied by
/// `exec git commit --amend -F <file>` lines. The files are moved into the rebase's
/// own state directory when it starts, so git deletes them when the rebase ends,
/// whether it finishes, is aborted, or is continued in a terminal. A conflict or an
/// `edit` line stops the rebase normally (rebase banner: continue / skip / abort).
fn run_rebase_todo(repo: &Path, base: Option<&str>, todo: &[Todo]) -> R<String> {
    let gd = git_dir(repo)?;
    let stage = gd.join("stashwick-rebase");
    let dest = gd.join("rebase-merge").join("stashwick");
    let _ = std::fs::remove_dir_all(&stage);
    std::fs::create_dir_all(&stage).map_err(|e| e.to_string())?;
    let mut text = String::new();
    let mut n = 0;
    for t in todo {
        match t {
            Todo::Line(l) => text.push_str(l),
            Todo::Message(m) => {
                n += 1;
                let name = format!("msg-{n}");
                std::fs::write(stage.join(&name), format!("{}\n", m.trim_end())).map_err(|e| e.to_string())?;
                // --no-verify: the content was already committed; a failing pre-commit hook would only strand the rebase
                text.push_str(&format!(
                    "exec {} commit --amend --no-verify --allow-empty --cleanup=whitespace -F {}",
                    sh_quote(&exe()),
                    sh_quote(&dest.join(&name).to_string_lossy())
                ));
            }
        }
        text.push('\n');
    }
    std::fs::write(stage.join("todo"), text).map_err(|e| e.to_string())?;
    // git runs the editor through its POSIX shell (Git's own sh on Windows) as `<editor> "$@"`
    // with the todo file as $1; the trailing `:` swallows that argument
    let editor = format!(
        "cp {} \"$1\" && mv {} {} && :",
        sh_quote(&stage.join("todo").to_string_lossy()),
        sh_quote(&stage.to_string_lossy()),
        sh_quote(&dest.to_string_lossy())
    );
    let mut args = vec!["rebase", "-i", "--autostash"];
    match base {
        Some(p) => args.push(p),
        None => args.push("--root"),
    }
    let res = run_op_env(repo, &args, None, &[("GIT_SEQUENCE_EDITOR", &editor)]);
    // still here only if git refused to start
    let _ = std::fs::remove_dir_all(&stage);
    res
}

/// Rebase that folds `sel` (full hashes, all ancestors of HEAD) into the oldest of
/// them with `message`, replaying the other commits after it. With a single
/// commit this just rewords it.
fn rewrite_commits(repo: &Path, sel: &[String], message: &str, what: &str) -> R<String> {
    // the oldest selected commit is the one furthest from HEAD
    let mut oldest = (0usize, String::new());
    for h in sel {
        let d: usize = run_s(repo, &["rev-list", "--count", &format!("{h}..HEAD")])?.trim().parse().unwrap_or(0);
        if d >= oldest.0 {
            oldest = (d, h.clone());
        }
    }
    let oldest = oldest.1;
    let (base, range) = rebase_range(repo, &oldest, what)?;
    if let Some(h) = sel.iter().find(|h| !range.contains(h)) {
        return Err(format!("Commit {} is not on the current branch.", short(h)));
    }
    let mut todo = vec![Todo::Line(format!("pick {oldest}"))];
    for h in range.iter().filter(|h| **h != oldest && sel.contains(h)) {
        todo.push(Todo::Line(format!("fixup {h}")));
    }
    todo.push(Todo::Message(message.to_string()));
    for h in range.iter().filter(|h| !sel.contains(h)) {
        todo.push(Todo::Line(format!("pick {h}")));
    }
    run_rebase_todo(repo, base.as_deref(), &todo)
}

// ───────────────────────────── interactive rebase ─────────────────────────────

#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct RebaseCommit {
    pub hash: String,
    pub author: String,
    pub time: i64,
    pub subject: String,
    /// full message
    pub message: String,
}

/// The commits an interactive rebase from `from` (inclusive) up to HEAD would rewrite, oldest first.
pub fn rebase_plan(repo: &Path, from: &str) -> R<Vec<RebaseCommit>> {
    let (base, range) = rebase_range(repo, from, "rebased interactively")?;
    // the range is linear, so this lists the same commits in the same order
    let spec = base.map(|p| format!("{p}..HEAD")).unwrap_or_else(|| "HEAD".into());
    let raw = run_s(repo, &["log", "--reverse", "--format=%H%x1f%an%x1f%at%x1f%s%x1f%B%x1e", &spec, "--"])?;
    let list: Vec<RebaseCommit> = raw
        .split('\x1e')
        .filter_map(|rec| {
            let f: Vec<&str> = rec.trim_start_matches('\n').splitn(5, '\x1f').collect();
            (f.len() == 5).then(|| RebaseCommit {
                hash: f[0].into(),
                author: f[1].into(),
                time: f[2].parse().unwrap_or(0),
                subject: f[3].into(),
                message: f[4].trim_end().into(),
            })
        })
        .collect();
    if list.iter().map(|c| &c.hash).ne(range.iter()) {
        return Err("Could not list the commits to rebase.".into());
    }
    Ok(list)
}

#[derive(Deserialize, Debug, Clone)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct RebaseStep {
    pub hash: String,
    pub action: RebaseAction,
    /// For the first commit of a group (it and the squash/fixup rows after it): the
    /// group's final message. Required when it is reworded or the group has a squash.
    #[serde(default)]
    pub message: Option<String>,
}

/// Interactive rebase of the commits from `from` (inclusive) to HEAD, in the order and
/// with the actions of `steps` (which must list each of those commits exactly once).
///
/// No editor is opened: reword and squash become `pick` / `fixup` followed by an
/// `exec git commit --amend -F <file>` with the message chosen in the dialog, so
/// they behave the same with any `core.editor`. `edit` stops the rebase after
/// that commit; conflicts stop it as usual. Uncommitted changes are autostashed.
pub fn interactive_rebase(repo: &Path, from: &str, steps: &[RebaseStep]) -> R<String> {
    ensure_idle(repo)?;
    for s in steps {
        not_option("commit", &s.hash)?;
    }
    let (base, range) = rebase_range(repo, from, "rebased interactively")?;
    let mut seen = HashSet::new();
    if steps.len() != range.len() || steps.iter().any(|s| !range.contains(&s.hash) || !seen.insert(s.hash.as_str())) {
        return Err("The branch changed since the list was made. Open Interactively Rebase from Here… again.".into());
    }
    let empty_msg = |s: &RebaseStep| s.message.as_deref().is_none_or(|m| m.trim().is_empty());
    let mut todo = Vec::new();
    // the first row of the current group (pick / reword / edit) and whether the group has a squash
    let mut lead: Option<(&RebaseStep, bool)> = None;
    let close = |lead: Option<(&RebaseStep, bool)>, todo: &mut Vec<Todo>| -> R<()> {
        if let Some((l, squashed)) = lead
            && (l.action == RebaseAction::Reword || squashed)
        {
            if empty_msg(l) {
                return Err(format!("The message for {} is empty.", short(&l.hash)));
            }
            todo.push(Todo::Message(l.message.clone().unwrap_or_default()));
        }
        Ok(())
    };
    for s in steps {
        use RebaseAction::*;
        match s.action {
            Drop => todo.push(Todo::Line(format!("drop {}", s.hash))),
            Squash | Fixup => {
                let Some(l) = lead.as_mut() else {
                    return Err(format!("{} can't be {}: there is no commit before it to combine it into.", short(&s.hash), s.action));
                };
                l.1 |= s.action == Squash;
                // squash too: its message is part of the one the dialog sends
                todo.push(Todo::Line(format!("fixup {}", s.hash)));
            }
            Pick | Reword | Edit => {
                close(lead.take(), &mut todo)?;
                lead = Some((s, false));
                todo.push(Todo::Line(format!("{} {}", if s.action == Edit { "edit" } else { "pick" }, s.hash)));
            }
        }
    }
    if lead.is_none() {
        return Err("All commits are dropped. Keep at least one (or use Reset instead).".into());
    }
    close(lead, &mut todo)?;
    run_rebase_todo(repo, base.as_deref(), &todo)
}

pub fn create_tag(repo: &Path, name: &str, rev: &str, message: &str) -> R<String> {
    not_option("tag name", name)?;
    not_option("revision", rev)?;
    if message.trim().is_empty() {
        run_op(repo, &["tag", name, rev])
    } else {
        run_op(repo, &["tag", "-a", name, "-m", message, rev])
    }
}

fn tag_args<'a>(remote: &'a str, name: &str) -> R<(&'a str, String)> {
    let name = not_option("tag name", name.trim())?;
    if name.is_empty() {
        return Err("No tag name given.".into());
    }
    Ok((not_option("remote", remote)?, format!("refs/tags/{name}")))
}

/// `git push <remote> refs/tags/<name>`
pub fn push_tag(repo: &Path, remote: &str, name: &str) -> R<String> {
    let (remote, refspec) = tag_args(remote, name)?;
    run_op(repo, &["push", remote, &refspec])
}

/// Delete the tag on the remote (`git push <remote> --delete refs/tags/<name>`); the local tag stays.
pub fn delete_remote_tag(repo: &Path, remote: &str, name: &str) -> R<String> {
    let (remote, refspec) = tag_args(remote, name)?;
    run_op(repo, &["push", remote, "--delete", &refspec])
}

// ───────────────────────────── remote ops ─────────────────────────────

pub fn fetch(repo: &Path) -> R<String> {
    run_op(repo, &["fetch", "--all", "--prune", "--progress"])
}

/// `git pull` merging or rebasing, whatever `pull.rebase` says.
fn pull_args(rebase: bool) -> &'static [&'static str] {
    if rebase { &["pull", "--rebase"] } else { &["pull", "--no-rebase", "--no-edit"] }
}

pub fn pull(repo: &Path, rebase: bool) -> R<String> {
    run_op(repo, pull_args(rebase))
}

/// `branch.<branch>.<key>` from the config (None when unset or empty).
fn branch_config(repo: &Path, branch: &str, key: &str) -> Option<String> {
    run_s(repo, &["config", "--get", &format!("branch.{branch}.{key}")]).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// Split `<remote>/<branch>` at the longest configured remote that prefixes it (remote names may
/// contain '/'), or None when no remote does.
fn split_remote<'a>(remotes: &[String], name: &'a str) -> Option<(&'a str, &'a str)> {
    let r = remotes
        .iter()
        .filter(|r| name.len() > r.len() + 1 && name.starts_with(r.as_str()) && name.as_bytes()[r.len()] == b'/')
        .max_by_key(|r| r.len())?;
    Some((&name[..r.len()], &name[r.len() + 1..]))
}

/// A remote-tracking branch's remote and branch name: `origin/feature/x` → (`origin`, `feature/x`).
fn split_remote_ref(repo: &Path, name: &str) -> R<(String, String)> {
    let rs = remote_names(repo)?;
    let (r, b) = split_remote(&rs, name).ok_or_else(|| format!("No remote found for {name}"))?;
    Ok((r.to_string(), b.to_string()))
}

/// Commits only on the left and only on the right of `range` (`A...B`).
fn left_right(repo: &Path, range: &str) -> R<(usize, usize)> {
    let counts = run_s(repo, &["rev-list", "--left-right", "--count", range])?;
    let mut n = counts.split_whitespace().map(|x| x.parse::<usize>().unwrap_or(0));
    Ok((n.next().unwrap_or(0), n.next().unwrap_or(0)))
}

/// Pull from the branch context menu.
/// - `remote` branch: pull it into the current branch (merge or rebase).
/// - `local`, non-current branch: fast-forward it from its upstream without checking it out.
/// - current branch: plain `pull`.
pub fn pull_branch(repo: &Path, name: &str, kind: BranchScope, rebase: bool) -> R<String> {
    not_option("branch", name)?;
    match kind {
        BranchScope::Remote => {
            let (remote, branch) = split_remote_ref(repo, name)?;
            // `origin/--upload-pack=<cmd>` passes the check above, its branch half would run <cmd>
            not_option("branch", &branch)?;
            let mut a = pull_args(rebase).to_vec();
            a.extend([remote.as_str(), &branch]);
            run_op(repo, &a)
        }
        BranchScope::Local => {
            if current_branch(repo).as_deref() == Some(name) {
                return pull(repo, rebase);
            }
            let (Some(remote), Some(merge)) = (branch_config(repo, name, "remote"), branch_config(repo, name, "merge")) else {
                return Err(format!("{name} has no upstream branch to pull from."));
            };
            // No leading '+': git refuses anything but a fast-forward.
            run_op(repo, &["fetch", not_option("remote", &remote)?, &format!("{merge}:refs/heads/{name}")])
        }
    }
}

/// Push `branch` (None = current). Sets upstream when missing.
pub fn push(repo: &Path, branch: Option<&str>, force: bool, tags: bool) -> R<String> {
    let br = match branch.map(String::from).or_else(|| current_branch(repo)) {
        Some(b) if !b.is_empty() => b,
        _ => return Err("HEAD is detached — create a branch first.".into()),
    };
    let (up_remote, up_merge) = (branch_config(repo, &br, "remote"), branch_config(repo, &br, "merge"));
    let mut a: Vec<String> = vec!["push".into(), "--porcelain".into()];
    if force {
        a.push("--force-with-lease".into());
    }
    if tags {
        a.push("--follow-tags".into());
    }
    match (up_remote, up_merge) {
        // Remote names may contain '/', so read the config instead of splitting `@{upstream}`.
        (Some(remote), Some(merge)) if remote != "." => {
            not_option("remote", &remote)?;
            a.push(remote);
            a.push(format!("refs/heads/{br}:{merge}"));
        }
        (local_upstream, _) => {
            let rs = remote_names(repo)?;
            let remote = if rs.iter().any(|r| r == "origin") { "origin".to_string() } else { rs.first().cloned().ok_or("No remote configured")? };
            // Publishing: set upstream, unless the branch deliberately tracks a local branch.
            if local_upstream.is_none() {
                a.push("-u".into());
            }
            a.push(remote);
            a.push(format!("refs/heads/{br}:refs/heads/{br}"));
        }
    }
    let args: Vec<&str> = a.iter().map(|s| s.as_str()).collect();
    run_op(repo, &args)
}

// ───────────────────────────── workspace: fetch all / pull all / overview ─────────────────────────────

/// How many repositories Fetch All, Pull All and the summaries work on at once: enough to
/// overlap network waits, few enough not to spawn dozens of git processes in a big workspace.
pub const BULK_LIMIT: usize = 4;

/// Run `f` on every item on at most `limit` threads. Results come back in input order.
pub fn for_each_limited<T: Sync, U: Send>(items: &[T], limit: usize, f: impl Fn(&T) -> U + Sync) -> Vec<U> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let next = AtomicUsize::new(0);
    let out: Mutex<Vec<Option<U>>> = Mutex::new(items.iter().map(|_| None).collect());
    std::thread::scope(|s| {
        for _ in 0..limit.max(1).min(items.len()) {
            s.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(item) = items.get(i) else { break };
                let r = f(item);
                lock(&out)[i] = Some(r);
            });
        }
    });
    out.into_inner().unwrap_or_else(|e| e.into_inner()).into_iter().map(|r| r.expect("every item was processed")).collect()
}

/// What Fetch All / Pull All did in one repository or worktree.
#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct BulkResult {
    pub path: String,
    pub outcome: BulkOutcome,
    /// git's output, or why it was skipped or failed
    pub message: String,
}

fn bulk(path: &str, outcome: BulkOutcome, message: impl Into<String>) -> BulkResult {
    BulkResult { path: path.to_string(), outcome, message: message.into() }
}

/// `git fetch --all --prune` (like the toolbar's Fetch) under the repository's lock.
fn fetch_one(path: &str) -> BulkResult {
    with_repo_locks(&[path], || {
        let repo = Path::new(path);
        match remote_names(repo) {
            Err(e) => bulk(path, BulkOutcome::Error, e),
            Ok(r) if r.is_empty() => bulk(path, BulkOutcome::Skipped, "no remotes"),
            Ok(_) => match run_op(repo, &["fetch", "--all", "--prune"]) {
                Ok(out) => bulk(path, BulkOutcome::Fetched, out),
                Err(e) => bulk(path, BulkOutcome::Error, e),
            },
        }
    })
}

/// Fetch every repository, `BULK_LIMIT` at a time; `done` is called as each one finishes.
pub fn fetch_all(paths: &[String], done: impl Fn(&BulkResult) + Sync) -> Vec<BulkResult> {
    for_each_limited(paths, BULK_LIMIT, |p| {
        let r = fetch_one(p);
        done(&r);
        r
    })
}

/// Fast-forward the current branch to its upstream when that is safe, or say why not:
/// skipped when detached, without an upstream, during a merge/rebase/cherry-pick/revert,
/// or when the branch has diverged. Doesn't fetch (callers fetch first) and never stashes:
/// if local changes would be overwritten, git refuses and that is reported as an error.
pub fn pull_ff(repo: &Path) -> BulkResult {
    let path = &repo.to_string_lossy();
    match repo_state(repo) {
        Err(e) => return bulk(path, BulkOutcome::Error, e),
        Ok(s) if s.kind.in_progress() => return bulk(path, BulkOutcome::Skipped, format!("{} in progress", s.kind.op())),
        Ok(_) => {}
    }
    let Some(branch) = current_branch(repo) else {
        return bulk(path, BulkOutcome::Skipped, "detached HEAD");
    };
    if !has_head(repo) {
        return bulk(path, BulkOutcome::Skipped, format!("{branch} has no commits yet"));
    }
    let upstream = match run_s(repo, &["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"]) {
        Ok(u) => u.trim().to_string(),
        Err(_) => {
            let tracking = branch_config(repo, &branch, "merge").is_some();
            let why = if tracking { "its upstream branch is gone" } else { "no upstream branch" };
            return bulk(path, BulkOutcome::Skipped, format!("{branch}: {why}"));
        }
    };
    let (ahead, behind) = match left_right(repo, "HEAD...@{u}") {
        Ok(c) => c,
        Err(e) => return bulk(path, BulkOutcome::Error, e),
    };
    if behind == 0 {
        let push = if ahead > 0 { format!(" ({} to push)", plural(ahead, "commit")) } else { String::new() };
        return bulk(path, BulkOutcome::UpToDate, format!("{branch} is up to date with {upstream}{push}"));
    }
    if ahead > 0 {
        return bulk(
            path,
            BulkOutcome::Skipped,
            format!("{branch} and {upstream} have diverged ({ahead} ahead, {behind} behind): needs merge or rebase"),
        );
    }
    match run_op(repo, &["merge", "--ff-only", "@{u}"]) {
        Ok(out) => bulk(path, BulkOutcome::Updated, format!("{branch}: fast-forwarded {} from {upstream}\n{out}", plural(behind, "commit"))),
        Err(e) => bulk(path, BulkOutcome::Error, e),
    }
}

/// A repository for Pull All, with the linked worktrees to fast-forward along with it.
#[derive(Deserialize, Debug, Clone)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct PullGroup {
    pub repo: String,
    pub worktrees: Vec<String>,
}

/// Pull All: per repository (`BULK_LIMIT` at a time) fetch once, as its worktrees share the
/// refs, then `pull_ff` it and each of its worktrees in turn. One result per checkout, in order;
/// `done` is called as each checkout finishes.
pub fn pull_all(groups: &[PullGroup], done: impl Fn(&BulkResult) + Sync) -> Vec<BulkResult> {
    for_each_limited(groups, BULK_LIMIT, |g| {
        let fetched = fetch_one(&g.repo);
        let mut out = Vec::with_capacity(1 + g.worktrees.len());
        for (i, p) in std::iter::once(&g.repo).chain(&g.worktrees).enumerate() {
            let r = if fetched.outcome == "error" {
                if i == 0 {
                    bulk(p, BulkOutcome::Error, format!("fetch failed: {}", fetched.message))
                } else {
                    bulk(p, BulkOutcome::Skipped, format!("fetch failed in {}", g.repo))
                }
            } else {
                with_repo_locks(&[p], || pull_ff(Path::new(p)))
            };
            done(&r);
            out.push(r);
        }
        out
    })
    .into_iter()
    .flatten()
    .collect()
}

/// Extra columns for the workspace overview, loaded only while it is open.
#[derive(Serialize, Debug, Clone, Default)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct RepoDetails {
    pub path: String,
    /// committer time of HEAD (0 = no commits)
    pub last_commit: i64,
    /// the branch to compare work against: the remote's default branch, else main/master
    pub base: Option<String>,
}

/// Two cheap git calls: HEAD's time and a filtered `for-each-ref`.
pub fn repo_details(repo: &Path) -> RepoDetails {
    let last_commit = run_s(repo, &["log", "-1", "--format=%ct"]).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0);
    RepoDetails { path: repo.to_string_lossy().into_owned(), last_commit, base: base_branch(repo) }
}

/// The branch work is compared with and merged into (short name, e.g. `origin/main`; see pick_base).
fn base_branch(repo: &Path) -> Option<String> {
    let pats = ["refs/remotes/*/HEAD", "refs/remotes/*/main", "refs/remotes/*/master", "refs/heads/main", "refs/heads/master"];
    let mut args = vec!["for-each-ref", "--format=%(refname)%00%(symref)"];
    args.extend(pats);
    run_s(repo, &args).ok().and_then(|raw| pick_base(&raw))
}

/// The local branch of the base branch (`origin/main` → `main`), when there is one; else local main/master.
fn local_base(repo: &Path) -> Option<String> {
    let base = base_branch(repo)?;
    let local = split_remote_ref(repo, &base).map_or(base, |(_, b)| b);
    if has_branch(repo, &local) {
        return Some(local);
    }
    ["main", "master"].into_iter().find(|b| has_branch(repo, b)).map(String::from)
}

/// From `refname\0symref` lines: origin's default branch (`origin/HEAD`), another remote's,
/// origin/main|master, another remote's main|master, then local main|master.
fn pick_base(raw: &str) -> Option<String> {
    let refs: Vec<(&str, &str)> = raw.lines().filter_map(|l| l.split_once('\0')).collect();
    let name = |r: &str| r.strip_prefix("refs/remotes/").or_else(|| r.strip_prefix("refs/heads/")).unwrap_or(r).to_string();
    let is_origin = |r: &str| r == "refs/remotes/origin/HEAD";
    let head = |origin: bool| refs.iter().find(|(r, sym)| r.ends_with("/HEAD") && !sym.is_empty() && is_origin(r) == origin).map(|(_, sym)| name(sym));
    let exact = |full: &str| refs.iter().any(|(r, _)| *r == full).then(|| name(full));
    let remote = |b: &str| refs.iter().find(|(r, _)| r.starts_with("refs/remotes/") && r.ends_with(&format!("/{b}"))).map(|(r, _)| name(r));
    head(true)
        .or_else(|| head(false))
        .or_else(|| exact("refs/remotes/origin/main"))
        .or_else(|| exact("refs/remotes/origin/master"))
        .or_else(|| remote("main"))
        .or_else(|| remote("master"))
        .or_else(|| exact("refs/heads/main"))
        .or_else(|| exact("refs/heads/master"))
}

// ───────────────────────────── remotes ─────────────────────────────

#[derive(Serialize, Debug, Clone, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Remote {
    pub name: String,
    /// `remote.<name>.url` (fetch, and push when there is no push URL)
    pub urls: Vec<String>,
    /// `remote.<name>.pushurl`; empty = pushes go to the fetch URL
    pub push_urls: Vec<String>,
}

/// Configured remotes with their URLs as written in the config (before `insteadOf` rewriting).
pub fn remote_list(repo: &Path) -> R<Vec<Remote>> {
    let mut out: Vec<Remote> = remote_names(repo)?.into_iter().map(|name| Remote { name, ..Default::default() }).collect();
    // exit code 1 = no URL configured at all
    let o = run_full(repo, &["config", "-z", "--get-regexp", r"^remote\..*\.(url|pushurl)$"], None)?;
    for rec in o.stdout.split(|&b| b == 0).filter(|r| !r.is_empty()) {
        let rec = lossy(rec);
        let (key, val) = rec.split_once('\n').unwrap_or((&rec, ""));
        let Some(k) = key.strip_prefix("remote.") else { continue };
        let (name, push) = match (k.strip_suffix(".pushurl"), k.strip_suffix(".url")) {
            (Some(n), _) => (n, true),
            (_, Some(n)) => (n, false),
            _ => continue,
        };
        if let Some(r) = out.iter_mut().find(|r| r.name == name) {
            if push { &mut r.push_urls } else { &mut r.urls }.push(val.to_string());
        }
    }
    Ok(out)
}

pub fn remote_add(repo: &Path, name: &str, url: &str) -> R<String> {
    let (name, url) = (name.trim(), url.trim());
    if name.is_empty() || url.is_empty() {
        return Err("Enter a name and a URL for the remote.".into());
    }
    run_op(repo, &["remote", "add", "--", not_option("remote name", name)?, not_option("URL", url)?])
}

/// Renames the remote, its remote-tracking branches and the upstream config of branches that track it.
pub fn remote_rename(repo: &Path, old: &str, new: &str) -> R<String> {
    let new = new.trim();
    if new.is_empty() {
        return Err("Enter the new remote name.".into());
    }
    run_op(repo, &["remote", "rename", "--", not_option("remote", old)?, not_option("remote name", new)?])
}

/// Removes the remote and its remote-tracking branches (nothing on the server).
pub fn remote_remove(repo: &Path, name: &str) -> R<String> {
    run_op(repo, &["remote", "remove", "--", not_option("remote", name)?])
}

/// Set the fetch URL, or with `push` the push URL; an empty push URL clears it (push to the fetch URL).
pub fn remote_set_url(repo: &Path, name: &str, url: &str, push: bool) -> R<String> {
    not_option("remote", name)?;
    let url = not_option("URL", url.trim())?;
    if !remote_names(repo)?.iter().any(|r| r == name) {
        return Err(format!("No such remote: {name}"));
    }
    if !push {
        if url.is_empty() {
            return Err("The URL is empty.".into());
        }
        return run_op(repo, &["remote", "set-url", "--", name, url]);
    }
    // replace every push URL (`set-url --push` refuses to overwrite several)
    let key = format!("remote.{name}.pushurl");
    if run(repo, &["config", "--get-all", &key]).is_ok() {
        run_op(repo, &["config", "--unset-all", &key])?;
    }
    if url.is_empty() {
        return Ok(String::new());
    }
    run_op(repo, &["remote", "set-url", "--push", "--", name, url])
}

// ───────────────────────────── stash ─────────────────────────────

#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct StashEntry {
    pub r#ref: String,
    pub time: i64,
    pub message: String,
}

pub fn stash_list(repo: &Path) -> R<Vec<StashEntry>> {
    let raw = run_s(repo, &["stash", "list", "--format=%gd%x1f%ct%x1f%gs"])?;
    Ok(raw
        .lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.splitn(3, '\x1f').collect();
            (f.len() == 3).then(|| StashEntry { r#ref: f[0].into(), time: f[1].parse().unwrap_or(0), message: f[2].into() })
        })
        .collect())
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

pub fn stash_action(repo: &Path, action: StashAction, r: &str) -> R<String> {
    run_op(repo, &["stash", action.as_str(), not_option("stash", r)?])
}

// ───────────────────────────── conflicts ─────────────────────────────

#[derive(Serialize, Debug, Clone, Default)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct ConflictVersions {
    pub base: Option<String>,
    pub ours: Option<String>,
    pub theirs: Option<String>,
    pub working: Option<String>,
    pub binary: bool,
    pub ours_label: String,
    pub theirs_label: String,
}

pub fn conflict_versions(repo: &Path, path: &str) -> R<ConflictVersions> {
    // a version over MAX_DIFF_BYTES isn't read: the file is resolved by picking a side, like binary
    let mut too_large = false;
    let mut stage = |n: u8| match run_capped(repo, &["show", &format!(":{n}:{path}")], MAX_DIFF_BYTES) {
        Ok(Some(v)) => Some(v),
        Ok(None) => {
            too_large = true;
            Some(Vec::new())
        }
        Err(_) => None,
    };
    let (b, o, t) = (stage(1), stage(2), stage(3));
    let full = in_repo(repo, path)?;
    let w = match std::fs::metadata(&full) {
        Ok(m) if m.len() as usize > MAX_DIFF_BYTES => {
            too_large = true;
            Some(Vec::new())
        }
        _ => std::fs::read(&full).ok(),
    };
    // Non-UTF-8 text (Latin-1, GBK…) would be corrupted by the lossy round
    // trip through the editor, so treat it like binary: pick a side only.
    let binary = too_large || [&b, &o, &t, &w].iter().any(|x| x.as_ref().is_some_and(|v| v.contains(&0) || std::str::from_utf8(v).is_err()));
    let st = repo_state(repo)?;
    let s = |v: Option<Vec<u8>>| v.map(|x| lossy(&x));
    Ok(ConflictVersions {
        base: s(b),
        ours: s(o),
        theirs: s(t),
        working: s(w),
        binary,
        ours_label: st.ours_label,
        theirs_label: st.theirs_label,
    })
}

pub fn resolve_conflict(repo: &Path, path: &str, content: &str) -> R<String> {
    std::fs::write(in_repo(repo, path)?, content.as_bytes()).map_err(|e| e.to_string())?;
    run_op(repo, &["add", "--", &lit(path)])
}

pub fn accept_side(repo: &Path, path: &str, side: ConflictSide) -> R<String> {
    // the index stage holding that side's version
    let n = if side == ConflictSide::Ours { 2 } else { 3 };
    if run(repo, &["cat-file", "-e", &format!(":{n}:{path}")]).is_ok() {
        run_op(repo, &["checkout", &format!("--{side}"), "--", &lit(path)])?;
        run_op(repo, &["add", "--", &lit(path)])
    } else {
        run_op(repo, &["rm", "-q", "--", &lit(path)])
    }
}

// ───────────────────────────── worktrees ─────────────────────────────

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
fn last_activity(repo: &Path, common: Option<&Path>) -> i64 {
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

fn same_path(a: &str, b: &str) -> bool {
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

// ───────────────────────────── finish a worktree ─────────────────────────────
//
// Land a linked worktree's branch B on a target branch T (by default the local base branch); the
// frontend then removes the worktree, deletes B and pushes T as chosen. `finish_plan` checks
// everything first (read-only), `finish_worktree` checks again under the locks and integrates:
// - "merge": `git merge [--no-ff] B` in T's checkout
// - "squash": `git merge --squash B` in T's checkout, committed as one commit with the given message
// - "rebase": `git rebase T` in the worktree, then T is fast-forwarded to B
// T is updated in the worktree that has it checked out (main or linked; it must be clean). When no
// worktree has T, a fast-forward (rebase, or a merge without --no-ff that can fast-forward) moves
// the ref with `update-ref <new> <old>` (refused if T moved meanwhile) without touching any
// checkout; a merge or squash commit needs a checkout, so T is checked out in the main worktree,
// which must be clean (the dialog says so first). A conflict stops there: that checkout is left in
// its merge / rebase state for the banner and the resolver, and nothing else is done.

/// Written next to SQUASH_MSG (`<branch>\n<target>`) when a squash merge started by Finish
/// Worktree stops (conflicts or a failing commit hook): repo_state shows it as a merge and the
/// banner's Continue commits it with the prepared message, Abort resets it.
pub(crate) const SQUASH_MARKER: &str = "stashwick-squash";

/// A squash merge Finish Worktree left for the banner: its branch and target.
fn pending_squash(git_dir: &Path) -> Option<(String, String)> {
    if git_dir.join("MERGE_HEAD").exists() || !git_dir.join("SQUASH_MSG").exists() {
        return None;
    }
    let m = std::fs::read_to_string(git_dir.join(SQUASH_MARKER)).ok()?;
    let mut l = m.lines();
    Some((l.next().unwrap_or("the branch").to_string(), l.next().unwrap_or("the target").to_string()))
}

/// Leave a stopped squash merge of `branch` into `target` for the banner: Continue commits it with
/// `message` (SQUASH_MSG; MERGE_MSG would win over it), Abort resets it (end_pending_squash).
fn leave_pending_squash(git_dir: &Path, branch: &str, target: &str, message: &str) -> R<()> {
    std::fs::write(git_dir.join("SQUASH_MSG"), format!("{}\n", message.trim_end())).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(git_dir.join("MERGE_MSG"));
    std::fs::write(git_dir.join(SQUASH_MARKER), format!("{branch}\n{target}\n")).map_err(|e| e.to_string())
}

/// The banner's Continue / Abort for a pending squash (it has no MERGE_HEAD, so `merge --abort`
/// doesn't know it): commit with SQUASH_MSG, or reset like `merge --abort` would. None when there
/// is no pending squash.
fn end_pending_squash(repo: &Path, action: SequencerAction) -> R<Option<R<String>>> {
    let gd = git_dir(repo)?;
    if pending_squash(&gd).is_none() {
        return Ok(None);
    }
    let res = match action {
        SequencerAction::Abort => run_op(repo, &["reset", "--merge"]),
        SequencerAction::Continue => run_op(repo, &["commit", "--no-edit"]),
        SequencerAction::Skip => Err("A merge can't be skipped.".into()),
    };
    if res.is_ok() {
        let _ = std::fs::remove_file(gd.join(SQUASH_MARKER));
    }
    Ok(Some(res))
}

#[derive(Serialize, Debug, Clone, Default)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct FinishPlan {
    pub worktree: String,
    /// the main working tree (None for a bare repository)
    pub main: Option<String>,
    /// the worktree's branch (None when detached)
    pub branch: Option<String>,
    /// the default target: the local branch of the base branch
    pub base: Option<String>,
    /// the target the rest is about (the one asked for, else `base`)
    pub target: Option<String>,
    /// local branch names, to pick another target
    pub branches: Vec<String>,
    /// the worktree that has the target checked out
    pub target_checkout: Option<String>,
    /// the main worktree's branch, when the target isn't checked out anywhere
    pub main_branch: Option<String>,
    /// commits on the branch that the target doesn't have, and the other way round
    pub ahead: usize,
    pub behind: usize,
    /// subjects of the `ahead` commits, oldest first
    pub subjects: Vec<String>,
    /// the worktree has uncommitted or untracked files
    pub dirty: bool,
    pub locked: bool,
    /// why the worktree can't be finished now (uncommitted changes, detached…)
    pub problems: Vec<String>,
    /// why it can't go into this target now (unknown, the branch itself, its checkout is busy…)
    pub target_problems: Vec<String>,
    /// when the target isn't checked out anywhere: why the main worktree can't check it out
    /// (matters only for a merge commit or a squash)
    pub main_problem: Option<String>,
    /// per method: the target isn't checked out anywhere and the method makes a new commit, so
    /// finish_worktree checks it out in the main worktree first (the dialog says so)
    pub main_checkout: FinishCheckouts,
}

/// `FinishPlan::main_checkout` for each method (a merge with and without --no-ff).
#[derive(Serialize, Debug, Clone, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct FinishCheckouts {
    pub merge: bool,
    pub merge_no_ff: bool,
    pub squash: bool,
    pub rebase: bool,
}

/// Finishing with `method` only moves the target to the branch (rebase, or a merge that can
/// fast-forward), so it needs no checkout of the target.
fn finish_fast_forward(plan: &FinishPlan, method: FinishMethod, no_ff: bool) -> bool {
    method == FinishMethod::Rebase || (method == FinishMethod::Merge && !no_ff && plan.behind == 0)
}

fn finish_main_checkout(plan: &FinishPlan, method: FinishMethod, no_ff: bool) -> bool {
    plan.target_checkout.is_none() && plan.ahead > 0 && !finish_fast_forward(plan, method, no_ff)
}

fn current_branch(repo: &Path) -> Option<String> {
    run_s(repo, &["symbolic-ref", "--short", "-q", "HEAD"]).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// Files `git status` lists: tracked changes, plus untracked files with `untracked`.
fn changed_count(repo: &Path, untracked: bool) -> R<usize> {
    let mode = if untracked { "--untracked-files=normal" } else { "--untracked-files=no" };
    let raw = run(repo, &["status", "--porcelain", "-z", mode])?;
    let mut recs = raw.split(|b| *b == 0).filter(|r| !r.is_empty());
    let mut n = 0;
    while let Some(r) = recs.next() {
        n += 1;
        if matches!(r.first(), Some(b'R' | b'C')) {
            recs.next(); // the old path of a rename / copy
        }
    }
    Ok(n)
}

/// Why a checkout can't take a merge now: an operation in progress or changes to tracked files.
/// Untracked files are fine: git itself refuses a merge that would overwrite one.
fn checkout_problem(repo: &Path) -> R<Option<String>> {
    let st = repo_state(repo)?;
    if st.kind.in_progress() {
        return Ok(Some(format!("has a {} in progress", st.kind.op())));
    }
    let n = changed_count(repo, false)?;
    Ok((n > 0).then(|| format!("has uncommitted changes ({})", plural(n, "file"))))
}

fn is_ancestor(repo: &Path, a: &str, b: &str) -> R<bool> {
    Ok(run_full(repo, &["merge-base", "--is-ancestor", a, b], None)?.ok)
}

/// Everything Finish Worktree needs to know about worktree `wt` and target `target` (None = the base).
pub fn finish_plan(wt: &Path, target: Option<&str>) -> R<FinishPlan> {
    let wts = worktree_list(wt)?;
    let me = wts.iter().find(|w| w.current);
    let mut p = FinishPlan {
        worktree: wt.to_string_lossy().into_owned(),
        main: wts.iter().find(|w| w.main && !w.bare).map(|w| w.path.clone()),
        branch: current_branch(wt),
        base: local_base(wt),
        branches: run_s(wt, &["for-each-ref", "--format=%(refname:short)", "refs/heads"])?.lines().map(String::from).collect(),
        locked: me.is_some_and(|w| w.locked.is_some()),
        ..Default::default()
    };
    p.target = target.map(str::trim).filter(|t| !t.is_empty()).map(String::from).or_else(|| p.base.clone());
    if me.is_none_or(|w| w.main) {
        p.problems.push("This is the main worktree: Finish Worktree lands a linked worktree's branch.".into());
    }
    if p.branch.is_none() {
        p.problems.push("The worktree is on a detached HEAD: create a branch for its commits first.".into());
    }
    let st = repo_state(wt)?;
    if st.kind.in_progress() {
        p.problems.push(format!("A {} is in progress in the worktree: finish or abort it first.", st.kind.op()));
    }
    let n = changed_count(wt, true)?;
    if n > 0 {
        p.dirty = true;
        p.problems.push(format!("The worktree has uncommitted changes ({}): commit or discard them first.", plural(n, "file")));
    }
    let Some(t) = p.target.clone() else {
        p.target_problems.push("No target branch: there is no local main or master (or local branch of the remote's default branch).".into());
        return Ok(p);
    };
    if t.starts_with('-') || !p.branches.contains(&t) {
        p.target_problems.push(format!("There is no local branch \"{t}\" to merge into."));
        return Ok(p);
    }
    if let Some(b) = &p.branch {
        if *b == t {
            p.target_problems.push(format!("The worktree is on {t}, the target branch itself."));
        } else {
            (p.behind, p.ahead) = left_right(wt, &format!("refs/heads/{t}...refs/heads/{b}"))?;
            let only_b = format!("refs/heads/{t}..refs/heads/{b}");
            p.subjects = run_s(wt, &["log", "--reverse", "--format=%s", &only_b, "--"])?.lines().map(String::from).collect();
        }
    }
    match wts.iter().find(|w| w.branch.as_deref() == Some(t.as_str()) && !w.bare) {
        Some(w) if w.prunable.is_some() => {
            p.target_problems.push(format!("{t} is checked out in {}, whose folder is missing: prune the worktrees first.", w.path));
        }
        Some(w) => {
            p.target_checkout = Some(w.path.clone());
            if let Some(why) = checkout_problem(Path::new(&w.path))? {
                p.target_problems.push(format!("{t} is checked out in {}, which {why}.", w.path));
            }
        }
        None => {
            p.main_branch = p.main.as_deref().and_then(|m| current_branch(Path::new(m)));
            p.main_problem = match &p.main {
                None => Some("the repository has no main worktree".into()),
                Some(m) => checkout_problem(Path::new(m))?.map(|why| format!("the main worktree {m} {why}")),
            };
        }
    }
    p.main_checkout = FinishCheckouts {
        merge: finish_main_checkout(&p, FinishMethod::Merge, false),
        merge_no_ff: finish_main_checkout(&p, FinishMethod::Merge, true),
        squash: finish_main_checkout(&p, FinishMethod::Squash, false),
        rebase: finish_main_checkout(&p, FinishMethod::Rebase, false),
    };
    Ok(p)
}

/// The checkouts `finish_worktree` may change, to lock them first (see `with_repo_locks`).
pub fn finish_paths(wt: &Path, target: &str) -> Vec<String> {
    let mut v = vec![wt.to_string_lossy().into_owned()];
    for w in worktree_list(wt).unwrap_or_default() {
        if (w.main && !w.bare) || w.branch.as_deref() == Some(target) {
            v.push(w.path);
        }
    }
    v
}

#[derive(Serialize, Debug, Clone, Default)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct FinishResult {
    /// each git command run, where, and its output
    pub log: String,
    /// the checkout left mid-merge / mid-rebase (conflicts, or the squash commit failed); nothing else was done
    pub stopped: Option<String>,
    /// the worktree that has the target checked out now (None: only the ref was moved)
    pub checkout: Option<String>,
}

/// Runs git commands for Finish Worktree and keeps a log of them.
#[derive(Default)]
struct Steps {
    log: String,
}

impl Steps {
    fn run(&mut self, repo: &Path, args: &[&str], input: Option<&str>) -> R<String> {
        self.log.push_str(&format!("$ git {}    ({})\n", args.join(" "), repo.display()));
        let res = run_op_in(repo, args, input.map(|s| s.as_bytes().to_vec()));
        let out = match &res {
            Ok(o) | Err(o) => o.trim(),
        };
        if !out.is_empty() {
            self.log.push_str(out);
            self.log.push('\n');
        }
        res
    }
    fn note(&mut self, s: &str) {
        self.log.push_str(&format!("# {s}\n"));
    }
    /// the error to return: the log so far (it ends with git's message)
    fn fail(&self) -> String {
        self.log.trim_end().to_string()
    }
    /// `run`, failing with the log so far
    fn must(&mut self, repo: &Path, args: &[&str], input: Option<&str>) -> R<String> {
        self.run(repo, args, input).map_err(|_| self.fail())
    }
}

/// Integrate the worktree's branch into `target` with `method` ("merge", "squash", "rebase"); see above.
pub fn finish_worktree(wt: &Path, target: &str, method: FinishMethod, no_ff: bool, message: &str) -> R<FinishResult> {
    let mut s = Steps::default();
    let mut res = finish_steps(&mut s, wt, target, method, no_ff, message)?;
    res.log = s.log;
    Ok(res)
}

/// `finish_worktree` without the log, which `s` keeps.
fn finish_steps(s: &mut Steps, wt: &Path, target: &str, method: FinishMethod, no_ff: bool, message: &str) -> R<FinishResult> {
    let plan = finish_plan(wt, Some(target))?;
    if !plan.problems.is_empty() || !plan.target_problems.is_empty() {
        return Err([plan.problems.as_slice(), &plan.target_problems].concat().join("\n"));
    }
    let (Some(b), Some(t)) = (plan.branch.clone(), plan.target.clone()) else {
        return Err("No branch or target".into());
    };
    let mut res = FinishResult { checkout: plan.target_checkout.clone(), ..Default::default() };
    if plan.ahead == 0 {
        s.note(&format!("{t} already has every commit of {b}: nothing to merge"));
        return Ok(res);
    }
    if method == FinishMethod::Squash && message.trim().is_empty() {
        return Err("The commit message is empty.".into());
    }
    if method == FinishMethod::Rebase {
        if plan.behind == 0 {
            s.note(&format!("{b} is already based on {t}: no rebase needed"));
        } else if s.run(wt, &["rebase", &t], None).is_err() {
            if repo_state(wt)?.kind == StateKind::Rebasing {
                res.stopped = Some(wt.to_string_lossy().into_owned());
                return Ok(res);
            }
            return Err(s.fail());
        }
    }
    let fast_forward = finish_fast_forward(&plan, method, no_ff);
    let checkout = match &plan.target_checkout {
        Some(c) => Some(PathBuf::from(c)),
        None if fast_forward => None,
        None => {
            let Some(main) = plan.main.clone().filter(|_| plan.main_problem.is_none()) else {
                let why = plan.main_problem.unwrap_or_default();
                return Err(format!("{t} is not checked out anywhere, and it can't be checked out in the main worktree: {why}."));
            };
            s.note(&format!("{t} is not checked out anywhere: checking it out in the main worktree"));
            s.must(Path::new(&main), &["checkout", &t, "--"], None)?;
            Some(PathBuf::from(main))
        }
    };
    res.checkout = checkout.as_ref().map(|c| c.to_string_lossy().into_owned());
    let Some(c) = checkout else {
        // nobody has the target checked out: move the ref, if it is still where it was
        let new = resolve_commit(wt, &format!("refs/heads/{b}"))?;
        let old = resolve_commit(wt, &format!("refs/heads/{t}"))?;
        if !is_ancestor(wt, &old, &new)? {
            return Err(format!("{t} can't be fast-forwarded to {b}."));
        }
        s.note(&format!("{t} is not checked out anywhere: fast-forwarding the branch itself"));
        let msg = format!("finish worktree: fast-forward to {b}");
        s.must(wt, &["update-ref", "-m", &msg, &format!("refs/heads/{t}"), &new, &old], None)?;
        s.note(&format!("{t} is now at {}", short(&new)));
        return Ok(res);
    };
    match method {
        FinishMethod::Rebase => {
            s.must(&c, &["merge", "--ff-only", &b], None)?;
        }
        FinishMethod::Merge => {
            let mut args = vec!["merge", "--no-edit"];
            if no_ff {
                args.push("--no-ff");
            }
            args.push(&b);
            if s.run(&c, &args, None).is_err() {
                if repo_state(&c)?.kind != StateKind::Merging {
                    return Err(s.fail());
                }
                res.stopped = res.checkout.clone();
            }
        }
        FinishMethod::Squash => {
            let gd = git_dir(&c)?;
            let _ = std::fs::remove_file(gd.join(SQUASH_MARKER)); // a leftover from an earlier squash
            let merged = s.run(&c, &["merge", "--squash", &b], None).is_ok();
            let unmerged = !run(&c, &["ls-files", "-u"])?.is_empty();
            if !merged && !unmerged {
                return Err(s.fail());
            }
            if !unmerged && run_full(&c, &["diff", "--cached", "--quiet"], None)?.ok {
                s.note(&format!("{t} already has all the changes of {b}: nothing to commit"));
                let _ = std::fs::remove_file(gd.join("SQUASH_MSG"));
            } else if unmerged || s.run(&c, &["commit", "--cleanup=whitespace", "-F", "-"], Some(message)).is_err() {
                // leave it for the banner: Continue commits with this message
                leave_pending_squash(&gd, &b, &t, message)?;
                res.stopped = res.checkout.clone();
            }
        }
    }
    Ok(res)
}

/// Delete the finished branch (after its worktree was removed). After a merge or fast-forward
/// it must be merged into `target`; git's own `-d` check uses the branch's upstream when it has
/// one (e.g. pushed before a rebase), so `-D` is used when `-d` refuses a branch that `target`
/// contains. After a squash the branch's commits are not in `target`, so it needs `-D`.
pub fn finish_delete_branch(repo: &Path, branch: &str, target: &str, squashed: bool) -> R<String> {
    not_option("branch", branch)?;
    not_option("target", target)?;
    if squashed {
        return run_op(repo, &["branch", "-D", "--", branch]);
    }
    if !is_ancestor(repo, &format!("refs/heads/{branch}"), &format!("refs/heads/{target}"))? {
        return Err(format!("{branch} is not merged into {target}, so it was kept."));
    }
    match run_op(repo, &["branch", "-d", "--", branch]) {
        Ok(o) => Ok(o),
        Err(e) => run_op(repo, &["branch", "-D", "--", branch])
            .map(|o| format!("{e}\n{branch} is merged into {target}: deleted with -D\n{o}")),
    }
}

// ───────────────────────────── clone / init ─────────────────────────────

/// The folder name `git clone` would pick for a URL or path:
/// `git@host:org/foo.git`, `https://host/org/foo/`, `/srv/foo/.git`, `C:\repos\foo` → `foo`.
pub fn clone_dir_name(url: &str) -> String {
    let seps = ['/', '\\'];
    let mut s = url.trim().trim_end_matches(seps);
    if let Some(x) = s.strip_suffix("/.git").or_else(|| s.strip_suffix("\\.git")) {
        s = x.trim_end_matches(seps);
    }
    let (scheme, rest) = match s.split_once("://") {
        Some((_, r)) => (true, r),
        None => (false, s),
    };
    let name = if rest.contains(seps) {
        rest.rsplit(seps).next().unwrap_or("")
    } else if scheme {
        // host only (`https://user@host:8080`): the host name
        let host = rest.rsplit('@').next().unwrap_or("");
        host.split(':').next().unwrap_or("")
    } else {
        // scp-like `host:foo.git`, or a plain folder name
        rest.rsplit(':').next().unwrap_or("")
    };
    let name = name.strip_suffix(".git").or_else(|| name.strip_suffix(".bundle")).unwrap_or(name);
    if name.is_empty() { "repo".into() } else { name.to_string() }
}

/// Clone `url` into `parent/name` (`name` empty = derived from the URL). Returns git's output.
/// Credentials come from the credential helper / SSH agent; git never prompts (GIT_TERMINAL_PROMPT=0).
pub fn clone_repo(parent: &Path, url: &str, name: &str) -> R<String> {
    let url = not_option("URL", url.trim())?;
    if url.is_empty() {
        return Err("Enter the URL or path of the repository to clone.".into());
    }
    if !parent.is_dir() {
        return Err(format!("{}: folder does not exist", parent.display()));
    }
    let name = match name.trim() {
        "" => clone_dir_name(url),
        n => n.to_string(),
    };
    not_option("folder name", &name)?;
    let mut comps = Path::new(&name).components();
    if !matches!((comps.next(), comps.next()), (Some(std::path::Component::Normal(_)), None)) {
        return Err(format!("Invalid folder name \"{name}\""));
    }
    let target = parent.join(&name);
    if target.is_file() || std::fs::read_dir(&target).map(|mut d| d.next().is_some()).unwrap_or(false) {
        return Err(format!("{} already exists and is not empty.", target.display()));
    }
    run_op(parent, &["clone", "--", url, &name])
}

/// `git init` in `dir` (respects `init.defaultBranch`). Does nothing when `dir` already is the top
/// of a repository. A folder inside another repository is only initialised with `nested`.
pub fn init_repo(dir: &Path, nested: bool) -> R<String> {
    if !dir.is_dir() {
        return Err(format!("{}: folder does not exist", dir.display()));
    }
    if let Ok(top) = toplevel(dir) {
        if same_path(&top, &dir.to_string_lossy()) {
            return Ok(format!("{} is already a Git repository", dir.display()));
        }
        if !nested {
            return Err(format!("{} is inside the repository {top}", dir.display()));
        }
    }
    run_op(dir, &["init"])
}

// ───────────────────────────── discovery ─────────────────────────────

pub fn scan_repos(root: &Path, depth: usize) -> Vec<String> {
    let mut out = Vec::new();
    fn walk(dir: &Path, depth: usize, out: &mut Vec<String>) {
        let dot_git = dir.join(".git");
        if dot_git.exists() {
            // a linked worktree has a `.git` file pointing into <repo>/.git/worktrees/…;
            // list only main checkouts (submodules, also `.git` files, are kept)
            let linked = dot_git.is_file()
                && std::fs::read_to_string(&dot_git)
                    .map(|t| t.replace('\\', "/").contains("/worktrees/"))
                    .unwrap_or(false);
            if !linked {
                out.push(dir.to_string_lossy().into_owned());
            }
            return;
        }
        if depth == 0 {
            return;
        }
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        let mut entries: Vec<_> = rd.flatten().collect();
        entries.sort_by_key(|e| e.file_name());
        for e in entries {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || ["node_modules", "target", "vendor", "build", "dist"].contains(&name.as_str()) {
                continue;
            }
            if e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                walk(&e.path(), depth - 1, out);
            }
        }
    }
    walk(root, depth, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn sh(repo: &Path, args: &[&str]) {
        run(repo, args).unwrap_or_else(|e| panic!("git {args:?}: {e}"));
    }

    fn tmp_repo(name: &str) -> PathBuf {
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

    #[test]
    fn log_refuses_a_ref_name_that_looks_like_an_option() {
        let d = tmp_repo("log-option-ref");
        sh(&d, &["commit", "-q", "--allow-empty", "-m", "init"]);
        let target = d.join("clobbered");
        let tag = format!("--output={}", target.display());
        // a valid ref name: `git clone` brings it along
        sh(&d, &["update-ref", &format!("refs/tags/{tag}"), "HEAD"]);
        assert!(log(&d, &LogQuery { branch: Some(tag), ..Default::default() }).is_err());
        assert!(!target.exists(), "git log wrote the file named by the ref");
        assert!(commit_detail(&d, "--output=x").is_err());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn pull_refuses_a_remote_branch_that_looks_like_an_option() {
        let up = tmp_repo("pull-option-up");
        sh(&up, &["commit", "-q", "--allow-empty", "-m", "init"]);
        let marker = up.join("PWNED");
        let evil = format!("--upload-pack=touch${{IFS}}{};false", marker.display()); // no spaces in ref names
        sh(&up, &["update-ref", &format!("refs/heads/{evil}"), "HEAD"]);
        let d = tmp_repo("pull-option");
        sh(&d, &["remote", "add", "origin", &up.display().to_string()]);
        sh(&d, &["fetch", "-q", "origin"]);
        let name = format!("origin/{evil}");
        assert!(pull_branch(&d, &name, BranchScope::Remote, false).is_err());
        assert!(checkout(&d, &name, CheckoutKind::Remote).is_err());
        assert!(!marker.exists(), "git pull ran the command in the branch name");
        let _ = fs::remove_dir_all(&d);
        let _ = fs::remove_dir_all(&up);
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
        file_diff(&d, "a.txt", None, false, false).unwrap();
        blame(&d, "a.txt", None).unwrap();
        run(&d, &["check-ignore", "-q", "a.txt"]).ok();
        assert!(!marker.exists(), "the repository's core.fsmonitor command ran");
        let _ = fs::remove_dir_all(&d);
    }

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
        assert!(file_diff(&d, &glob, None, true, false).unwrap().header.iter().any(|h| h.contains("a[12].txt")));
        unstage(&d, std::slice::from_ref(&glob)).unwrap();
        assert_eq!(staged().trim(), "");
        let f = status(&d).unwrap().files.into_iter().find(|f| f.path == glob).unwrap();
        rollback(&d, &[f]).unwrap();
        assert_eq!(fs::read_to_string(d.join("a[12].txt")).unwrap(), "x\n");
        assert_eq!(fs::read_to_string(d.join("a1.txt")).unwrap(), "y\n", "rollback discarded another file's change");
        assert_eq!(fs::read_to_string(d.join("a2.txt")).unwrap(), "y\n", "rollback discarded another file's change");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn log_author_filter_is_plain_text() {
        let d = tmp_repo("log-author");
        sh(&d, &["-c", "user.name=dependabot[bot]", "commit", "-q", "--allow-empty", "-m", "bump"]);
        sh(&d, &["commit", "-q", "--allow-empty", "-m", "other"]);
        let by = |author: &str, text: Option<&str>| {
            log(&d, &LogQuery { author: Some(author.into()), text: text.map(String::from), ..Default::default() }).map(|cs| cs.len())
        };
        assert_eq!(by("dependabot[bot]", None), Ok(1));
        assert_eq!(by("DEPENDABOT[bot]", Some("bump")), Ok(1));
        assert_eq!(by("foo[", None), Ok(0), "an unbalanced bracket is no regex error");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn status_flags_names_that_are_not_utf8() {
        let raw = b"1 .M N... 100644 100644 100644 0000 0000 ok.txt\0? bad\xff.txt\0? \xe2\x9c\x93.txt\0";
        let st = parse_status(raw);
        let flags: Vec<(&str, bool)> = st.files.iter().map(|f| (f.path.as_str(), f.bad_name)).collect();
        assert_eq!(flags, [("ok.txt", false), ("bad\u{FFFD}.txt", true), ("\u{2713}.txt", false)]);
    }

    #[test]
    fn status_survives_a_short_xy_field() {
        let st = parse_status(b"1 M N... 100644 100644 100644 0000 0000 a.txt\0u U N... 1 2 3 4 0 0 0 b.txt\0");
        assert_eq!(st.files.iter().map(|f| (f.index, f.worktree)).collect::<Vec<_>>(), [('M', ' '), ('U', ' ')]);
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
    fn worktree_hashes_are_kept_until_the_file_changes() {
        let d = tmp_repo("wt-hashes");
        let f = d.join("a.txt");
        let set_time = |t: std::time::SystemTime| fs::File::options().write(true).open(&f).unwrap().set_modified(t).unwrap();
        let hour_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
        let hash = || hash_worktree_files(&d, &["a.txt".to_string()])["a.txt"].1.clone();
        fs::write(&f, "one\n").unwrap();
        set_time(hour_ago);
        let first = hash();
        // same size and time: taken from what was kept, without reading the file
        fs::write(&f, "two\n").unwrap();
        set_time(hour_ago);
        assert_eq!(hash(), first);
        // written again (a new time): hashed again
        set_time(hour_ago + std::time::Duration::from_secs(1));
        assert_ne!(hash(), first);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn log_pages_continue_where_the_previous_one_stopped() {
        let d = tmp_repo("log-pages");
        for i in 0..25 {
            sh(&d, &["commit", "-q", "--allow-empty", "-m", &format!("c{i}")]);
        }
        let page = |skip: usize, limit: usize| log(&d, &LogQuery { skip, limit, ..Default::default() }).unwrap().into_iter().map(|c| c.subject).collect::<Vec<_>>();
        let all = page(0, 0);
        assert_eq!(all.len(), 25);
        // in order (continuing a kept git log), out of order and again (a new one with --skip)
        let mut paged = Vec::new();
        for skip in [0, 10, 20] {
            paged.extend(page(skip, 10));
        }
        assert_eq!(paged, all);
        assert_eq!(page(20, 10), all[20..]);
        assert_eq!(page(5, 3), all[5..8]);
        assert_eq!(page(8, 3), all[8..11]);
        // a ref moved: not continued from the kept one
        sh(&d, &["commit", "-q", "--allow-empty", "-m", "new"]);
        assert_eq!(page(0, 2), ["new", "c24"]);
        assert_eq!(page(2, 2), ["c23", "c22"]);
        // a bad revision still reports git's error
        assert!(log(&d, &LogQuery { branch: Some("nope".into()), limit: 5, ..Default::default() }).is_err());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn branches_list_tags_read_once_per_tag_list() {
        let d = tmp_repo("branch-tags");
        sh(&d, &["commit", "-q", "--allow-empty", "-m", "one"]);
        sh(&d, &["tag", "-a", "v1", "-m", "first release"]);
        let tags = |d: &Path| branches(d).unwrap().into_iter().filter(|b| b.kind == "tag").map(|b| (b.name, b.annotated, b.subject)).collect::<Vec<_>>();
        assert_eq!(tags(&d), [("v1".to_string(), true, "first release".to_string())]);
        assert_eq!(tags(&d).len(), 1, "from what was kept");
        // a new tag, and one moved: read again
        sh(&d, &["tag", "light"]);
        sh(&d, &["commit", "-q", "--allow-empty", "-m", "two"]);
        sh(&d, &["tag", "-f", "-a", "v1", "-m", "moved"]);
        let mut t = tags(&d);
        t.sort();
        assert_eq!(t, [("light".to_string(), false, "one".to_string()), ("v1".to_string(), true, "moved".to_string())]); // a light tag: its commit's subject
        // local branches still come along, newest first overall
        let all = branches(&d).unwrap();
        assert!(all.iter().any(|b| b.kind == "local" && b.name == "main" && b.current));
        assert!(all.windows(2).all(|w| w[0].time >= w[1].time));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn locks_are_shared_by_a_repository_and_its_worktrees() {
        let (r, wt, wts) = finish_setup("locks");
        let main = r.to_string_lossy().into_owned();
        let keys = |paths: &[&str], shared| lock_keys(paths, shared);
        // both checkouts lock the same repository; the index-only kind only their own checkout
        let a = keys(&[&main], true);
        let b = keys(&[&wts], true);
        assert_eq!(a.len(), 2);
        assert_eq!(a.iter().find(|k| k.starts_with("repo:")), b.iter().find(|k| k.starts_with("repo:")));
        assert_eq!(keys(&[&wts], false).len(), 1);
        // one key per checkout, however it was written, and the repository once
        let same = format!("{}/", wt.display());
        assert_eq!(keys(&[&main, &wts, &same], true).len(), 3);
        // a pull in the main checkout waits for an operation in the worktree, staging doesn't
        let (tx, rx) = std::sync::mpsc::channel();
        let held = std::sync::Arc::new(std::sync::Barrier::new(2));
        let h = held.clone();
        let w = wts.clone();
        let tx1 = tx.clone();
        let t = std::thread::spawn(move || {
            with_repo_locks(&[&w], || {
                h.wait();
                std::thread::sleep(std::time::Duration::from_millis(300));
                tx1.send("worktree op done").unwrap();
            })
        });
        held.wait();
        let tx2 = tx.clone();
        with_checkout_locks(&[&main], || tx2.send("stage").unwrap());
        with_repo_locks(&[&main], || tx.send("pull").unwrap());
        t.join().unwrap();
        assert_eq!(rx.try_iter().collect::<Vec<_>>(), ["stage", "worktree op done", "pull"]);
        let _ = fs::remove_dir_all(&wt);
        let _ = fs::remove_dir_all(&r);
    }

    #[test]
    fn clone_dir_names() {
        for (url, want) in [
            ("git@github.com:org/foo.git", "foo"),
            ("git@host:foo.git", "foo"),
            ("https://host/org/foo", "foo"),
            ("https://host/org/foo.git/", "foo"),
            ("ssh://git@host:2222/org/foo.git", "foo"),
            ("https://user@host:8080", "host"),
            ("file:///srv/git/foo.git", "foo"),
            ("/srv/git/foo/.git", "foo"),
            ("../foo", "foo"),
            ("C:\\repos\\foo\\", "foo"),
            ("  https://host/foo.bundle  ", "foo"),
            ("foo", "foo"),
            ("", "repo"),
        ] {
            assert_eq!(clone_dir_name(url), want, "{url}");
        }
    }

    #[test]
    fn clone_and_init() {
        let src = tmp_repo("clone-src");
        fs::write(src.join("a.txt"), "a\n").unwrap();
        stage(&src, &["a.txt".into()]).unwrap();
        commit(&src, "first", false, false).unwrap();
        let parent = std::env::temp_dir().join(format!("stashwick-test-clone-dst-{}", std::process::id()));
        let _ = fs::remove_dir_all(&parent);
        fs::create_dir_all(&parent).unwrap();
        let url = src.to_string_lossy().into_owned();
        // empty name: derived from the URL
        clone_repo(&parent, &url, "").unwrap();
        let dst = parent.join(clone_dir_name(&url));
        assert!(dst.join("a.txt").is_file());
        assert!(same_path(&toplevel(&dst).unwrap(), &dst.to_string_lossy()));
        assert_eq!(run_s(&dst, &["log", "--format=%s"]).unwrap(), "first\n");
        // the target exists and is not empty
        assert!(clone_repo(&parent, &url, "").unwrap_err().contains("not empty"));
        // an empty folder is fine; bad names are refused
        fs::create_dir(parent.join("empty")).unwrap();
        clone_repo(&parent, &url, "empty").unwrap();
        assert!(parent.join("empty/a.txt").is_file());
        assert!(clone_repo(&parent, &url, "-x").is_err());
        assert!(clone_repo(&parent, &url, "../x").is_err());
        assert!(clone_repo(&parent, "--upload-pack=x", "y").is_err());

        // init: a new repo, then "already a repo"; a folder inside a repo needs `nested`
        let fresh = parent.join("fresh");
        fs::create_dir(&fresh).unwrap();
        init_repo(&fresh, false).unwrap();
        assert!(same_path(&toplevel(&fresh).unwrap(), &fresh.to_string_lossy()));
        assert!(init_repo(&fresh, false).unwrap().contains("already"));
        let sub = fresh.join("sub");
        fs::create_dir(&sub).unwrap();
        assert!(init_repo(&sub, false).unwrap_err().contains("inside the repository"));
        init_repo(&sub, true).unwrap();
        assert!(same_path(&toplevel(&sub).unwrap(), &sub.to_string_lossy()));
        assert!(init_repo(&parent.join("missing"), false).is_err());
        fs::remove_dir_all(&src).ok();
        fs::remove_dir_all(&parent).ok();
    }

    #[test]
    fn ignore_patterns_anchor_and_escape() {
        assert_eq!(ignore_pattern("a.log", "file").unwrap(), "/a.log");
        assert_eq!(ignore_pattern("src/lib/a.log", "file").unwrap(), "/src/lib/a.log");
        assert_eq!(ignore_pattern("src/lib", "dir").unwrap(), "/src/lib/");
        assert_eq!(ignore_pattern("src/lib/", "dir").unwrap(), "/src/lib/");
        assert_eq!(ignore_pattern("src/lib/a.tar.gz", "ext").unwrap(), "*.gz");
        assert_eq!(ignore_pattern("#notes", "file").unwrap(), "/#notes");
        assert_eq!(ignore_pattern("!x", "file").unwrap(), "/!x");
        assert_eq!(ignore_pattern("a[1]*?.txt", "file").unwrap(), "/a\\[1]\\*\\?.txt");
        assert_eq!(ignore_pattern("dir/trail  ", "file").unwrap(), "/dir/trail\\ \\ ");
        assert_eq!(ignore_pattern(".env", "ext"), None);
        assert_eq!(ignore_pattern("dir/Makefile", "ext"), None);
        assert_eq!(ignore_pattern("dir.d/x", "ext"), None);
        assert_eq!(ignore_pattern("", "file"), None);
        assert_eq!(ignore_pattern("../x", "file"), None);
        assert_eq!(ignore_pattern("a\nb", "file"), None);
        assert_eq!(ignore_patterns(&["a/x.log".into(), "b/y.log".into(), "c.txt".into(), "Makefile".into()], "ext"), ["*.log", "*.txt"]);
    }

    #[test]
    fn add_to_ignore_files() {
        let r = tmp_repo("ignore");
        fs::create_dir_all(r.join("build/out")).unwrap();
        fs::write(r.join("build/out/a.o"), "x").unwrap();
        fs::write(r.join("notes.txt"), "x").unwrap();
        let untracked = |r: &Path| status(r).unwrap().files.into_iter().filter(|f| f.untracked).map(|f| f.path).collect::<Vec<_>>();
        assert_eq!(untracked(&r), ["build/out/a.o", "notes.txt"]);

        // creates the file; the anchored nested path ignores only that file
        let gi = r.join(".gitignore");
        assert_eq!(add_to_ignore(&r, &ignore_patterns(&["build/out/a.o".into()], "file"), false).unwrap(), "Added 1 line to .gitignore");
        assert_eq!(fs::read_to_string(&gi).unwrap(), "/build/out/a.o\n");
        assert_eq!(untracked(&r), [".gitignore", "notes.txt"]);
        // no duplicates, also within one call
        assert_eq!(add_to_ignore(&r, &["/build/out/a.o".into()], false).unwrap(), "Already in .gitignore");
        add_to_ignore(&r, &["*.txt".into(), "*.txt".into(), "/build/out/a.o".into()], false).unwrap();
        assert_eq!(fs::read_to_string(&gi).unwrap(), "/build/out/a.o\n*.txt\n");
        assert_eq!(untracked(&r), [".gitignore"]);

        // a last line without newline gets one first; CRLF files stay CRLF
        fs::write(&gi, "a").unwrap();
        append_ignore_lines(&gi, &["b".into()]).unwrap();
        assert_eq!(fs::read_to_string(&gi).unwrap(), "a\nb\n");
        fs::write(&gi, "a\r\nb").unwrap();
        assert_eq!(append_ignore_lines(&gi, &["b".into(), "c".into()]).unwrap(), 1);
        assert_eq!(fs::read_to_string(&gi).unwrap(), "a\r\nb\r\nc\r\n");
        fs::write(&gi, "a\r\n").unwrap();
        assert_eq!(append_ignore_lines(&gi, &["a".into()]).unwrap(), 0);
        assert!(append_ignore_lines(&gi, &["x\ny".into()]).is_err());
        assert!(append_ignore_lines(&gi, &[" ".into()]).is_err());
        assert_eq!(fs::read_to_string(&gi).unwrap(), "a\r\n");

        // local: .git/info/exclude, also when info/ is missing; .gitignore is untouched
        fs::remove_file(&gi).unwrap();
        fs::remove_dir_all(r.join(".git/info")).ok();
        add_to_ignore(&r, &["/build/".into()], true).unwrap();
        assert_eq!(fs::read_to_string(r.join(".git/info/exclude")).unwrap(), "/build/\n");
        assert!(!gi.exists());
        assert_eq!(untracked(&r), ["notes.txt"]);
        fs::remove_dir_all(&r).ok();
    }

    #[test]
    fn blame_files() {
        let r = tmp_repo("blame");
        let head = |r: &Path| run_s(r, &["rev-parse", "HEAD"]).unwrap().trim().to_string();
        let texts = |b: &Blame| b.lines.iter().map(|l| l.text.clone()).collect::<Vec<_>>();
        let hashes = |b: &Blame| b.lines.iter().map(|l| b.commits[l.commit].hash.clone()).collect::<Vec<_>>();

        // no commits yet: everything is "not committed yet"
        fs::write(r.join("f.txt"), "one\ntwo\r\nthree\n").unwrap();
        stage(&r, &["f.txt".into()]).unwrap();
        let b = blame(&r, "f.txt", None).unwrap();
        assert_eq!(texts(&b), ["one", "two", "three"]);
        assert!(b.commits.len() == 1 && b.commits[0].uncommitted);
        commit(&r, "first", false, false).unwrap();
        let c1 = head(&r);

        // lines from two commits, grouped into runs; CRLF stripped
        fs::write(r.join("f.txt"), "one\nTWO\nthree\n").unwrap();
        stage(&r, &["f.txt".into()]).unwrap();
        commit(&r, "second", false, false).unwrap();
        let c2 = head(&r);
        let b = blame(&r, "f.txt", None).unwrap();
        assert_eq!(texts(&b), ["one", "TWO", "three"]);
        assert_eq!(hashes(&b), [c1.as_str(), &c2, &c1]);
        assert_eq!(b.commits.len(), 2);
        assert_eq!(b.lines.iter().map(|l| l.first).collect::<Vec<_>>(), [true, true, true]);
        assert_eq!((b.total_lines, b.truncated, b.binary), (3, false, false));
        let second = &b.commits[b.lines[1].commit];
        assert_eq!((second.summary.as_str(), second.author.as_str(), second.email.as_str()), ("second", "T", "t@example.com"));
        assert!(second.time > 0);
        assert_eq!((second.previous.as_deref(), second.previous_path.as_deref()), (Some(c1.as_str()), Some("f.txt")));
        assert_eq!(second.path, "f.txt");

        // uncommitted modifications, a non-UTF-8 line and a missing final newline
        fs::write(r.join("f.txt"), b"one\nTWO\nthree\ncaf\xe9\nlast").unwrap();
        let b = blame(&r, "f.txt", None).unwrap();
        assert_eq!(texts(&b), ["one", "TWO", "three", "caf\u{fffd}", "last"]);
        let un = &b.commits[b.lines[3].commit];
        assert!(un.uncommitted && un.hash.bytes().all(|c| c == b'0'));
        assert_eq!(un.summary, "Not committed yet");
        assert_eq!(un.previous.as_deref(), Some(c2.as_str()));
        assert_eq!(b.lines.iter().map(|l| l.first).collect::<Vec<_>>(), [true, true, true, true, false]);

        // at a specific revision (also its parent, as "Annotate Previous Revision" does)
        let b = blame(&r, "f.txt", Some(&c2)).unwrap();
        assert_eq!(texts(&b), ["one", "TWO", "three"]);
        let b = blame(&r, "f.txt", Some(&format!("{c2}^"))).unwrap();
        assert_eq!(texts(&b), ["one", "two", "three"]);
        assert_eq!(hashes(&b), [c1.as_str(), &c1, &c1]);
        assert_eq!(b.lines.iter().map(|l| l.first).collect::<Vec<_>>(), [true, false, false]);

        // truncated to the cap
        let b = blame_capped(&r, "f.txt", Some(&c2), 2).unwrap();
        assert_eq!((b.lines.len(), b.total_lines, b.truncated), (2, 3, true));

        // follows a rename: old lines keep their commit and old path
        fs::write(r.join("f.txt"), "one\nTWO\nthree\n").unwrap();
        sh(&r, &["mv", "f.txt", "g.txt"]);
        commit(&r, "rename", false, false).unwrap();
        let b = blame(&r, "g.txt", None).unwrap();
        assert_eq!(hashes(&b), [c1.as_str(), &c2, &c1]);
        assert_eq!(b.commits[b.lines[0].commit].path, "f.txt");

        // added to the index but never committed
        fs::write(r.join("new.txt"), "n\n").unwrap();
        stage(&r, &["new.txt".into()]).unwrap();
        let b = blame(&r, "new.txt", None).unwrap();
        assert_eq!(texts(&b), ["n"]);
        assert!(b.commits[0].uncommitted);

        // binary file: a note, no lines
        fs::write(r.join("bin.dat"), b"a\0b\n").unwrap();
        stage(&r, &["bin.dat".into()]).unwrap();
        commit(&r, "bin", false, false).unwrap();
        let b = blame(&r, "bin.dat", None).unwrap();
        assert!(b.binary && b.lines.is_empty() && b.note.is_some());
        assert!(blame(&r, "bin.dat", Some("HEAD")).unwrap().binary);

        // empty file
        fs::write(r.join("empty"), "").unwrap();
        let b = blame(&r, "empty", None).unwrap();
        assert!(b.lines.is_empty() && b.note.is_none());

        // paths that look like options, odd names, escaping paths, option-like revisions
        fs::write(r.join("-n.txt"), "dash\n").unwrap();
        stage(&r, &["-n.txt".into()]).unwrap();
        commit(&r, "dash name", false, false).unwrap();
        let b = blame(&r, "-n.txt", None).unwrap();
        assert_eq!(texts(&b), ["dash"]);
        assert_eq!(blame(&r, "-n.txt", Some("HEAD")).unwrap().commits[0].path, "-n.txt");
        #[cfg(not(windows))] // tabs aren't allowed in Windows file names; git quotes them in its output
        {
            fs::write(r.join("tab\there.txt"), "tab\n").unwrap();
            stage(&r, &["tab\there.txt".into()]).unwrap();
            commit(&r, "tab name", false, false).unwrap();
            assert_eq!(blame(&r, "tab\there.txt", None).unwrap().commits[0].path, "tab\there.txt");
        }
        assert!(blame(&r, "f.txt", Some("--reverse")).is_err());
        assert!(blame(&r, "../x", None).is_err());
        assert!(blame(&r, "missing.txt", None).is_err());
        assert!(blame(&r, "missing.txt", Some("HEAD")).is_err());
        fs::remove_dir_all(&r).ok();
    }

    #[test]
    fn unquote_paths() {
        assert_eq!(unquote_path("plain name"), "plain name");
        assert_eq!(unquote_path("\"a\\tb\\\"c\\\\d\""), "a\tb\"c\\d");
        assert_eq!(unquote_path("\"caf\\303\\251\""), "café");
    }

    #[test]
    fn manage_tags() {
        let r = tmp_repo("tags");
        fs::write(r.join("a.txt"), "a\n").unwrap();
        stage(&r, &["a.txt".into()]).unwrap();
        commit(&r, "first", false, false).unwrap();
        let c1 = run_s(&r, &["rev-parse", "HEAD"]).unwrap().trim().to_string();
        create_tag(&r, "light", "HEAD", "").unwrap();
        create_tag(&r, "v1", "HEAD", "Release one\n\nNotes").unwrap();
        fs::write(r.join("a.txt"), "b\n").unwrap();
        stage(&r, &["a.txt".into()]).unwrap();
        commit(&r, "second", false, false).unwrap();
        let c2 = run_s(&r, &["rev-parse", "HEAD"]).unwrap().trim().to_string();
        create_tag(&r, "rel/v2", "HEAD", "Release two").unwrap();

        // lightweight vs annotated: the hash is the commit, the subject the tag message or commit subject
        let tag_list = |r: &Path| branches(r).unwrap().into_iter().filter(|b| b.kind == "tag").collect::<Vec<_>>();
        let tags = tag_list(&r);
        let get = |l: &[BranchInfo], n: &str| l.iter().find(|t| t.name == n).map(|t| (t.hash.clone(), t.annotated, t.time, t.subject.clone()));
        let names = |l: &[BranchInfo]| { let mut v: Vec<String> = l.iter().map(|t| t.name.clone()).collect(); v.sort(); v };
        assert_eq!(names(&tags), ["light", "rel/v2", "v1"]);
        let light = get(&tags, "light").unwrap();
        assert_eq!((light.0.as_str(), light.1, light.3.as_str()), (c1.as_str(), false, "first"));
        assert!(light.2 > 0);
        let v1 = get(&tags, "v1").unwrap();
        assert_eq!((v1.0.as_str(), v1.1, v1.3.as_str()), (c1.as_str(), true, "Release one"));
        assert_eq!(get(&tags, "rel/v2").unwrap().0, c2);
        // branches get neither
        let main = branches(&r).unwrap().into_iter().find(|b| b.kind == "local").unwrap();
        assert!(!main.annotated && main.subject.is_empty());

        // push to a bare remote: annotated tags stay annotated
        let bare = std::env::temp_dir().join(format!("stashwick-test-tags-bare-{}", std::process::id()));
        let _ = fs::remove_dir_all(&bare);
        fs::create_dir_all(&bare).unwrap();
        sh(&bare, &["init", "-q", "--bare"]);
        remote_add(&r, "origin", &bare.to_string_lossy()).unwrap();
        push_tag(&r, "origin", "v1").unwrap();
        push_tag(&r, "origin", "light").unwrap();
        push_tag(&r, "origin", "rel/v2").unwrap();
        let remote = tag_list(&bare);
        assert_eq!(names(&remote), ["light", "rel/v2", "v1"]);
        assert_eq!(get(&remote, "v1").unwrap(), v1);
        assert!(push_tag(&r, "origin", "missing").is_err());
        assert!(push_tag(&r, "-x", "v1").is_err());
        assert!(push_tag(&r, "origin", "--all").is_err());
        assert!(push_tag(&r, "origin", " ").is_err());

        // delete on the remote keeps the local tag; deleting it again is harmless (git only warns)
        delete_remote_tag(&r, "origin", "v1").unwrap();
        assert_eq!(names(&tag_list(&bare)), ["light", "rel/v2"]);
        assert!(get(&tag_list(&r), "v1").is_some());
        delete_remote_tag(&r, "origin", "v1").unwrap();
        assert!(get(&tag_list(&bare), "v1").is_none());
        assert!(delete_remote_tag(&r, "nope", "light").is_err());
        assert!(delete_remote_tag(&r, "--x", "light").is_err());

        // delete locally keeps the remote tag
        delete_tag(&r, "light").unwrap();
        assert_eq!(names(&tag_list(&r)), ["rel/v2", "v1"]);
        assert!(get(&tag_list(&bare), "light").is_some());
        assert!(serde_json::from_str::<BranchScope>("\"tag\"").is_err(), "a tag isn't deleted as a branch");
        fs::remove_dir_all(&r).ok();
        fs::remove_dir_all(&bare).ok();
    }

    #[test]
    fn manage_remotes() {
        let up = tmp_repo("remotes-up");
        fs::write(up.join("a.txt"), "a\n").unwrap();
        stage(&up, &["a.txt".into()]).unwrap();
        commit(&up, "first", false, false).unwrap();
        let r = tmp_repo("remotes");
        assert!(remote_list(&r).unwrap().is_empty());
        let url = up.to_string_lossy().into_owned();
        remote_add(&r, "origin", &url).unwrap();
        remote_add(&r, "other", "https://example.com/x.git").unwrap();
        assert!(remote_add(&r, "origin", &url).is_err());
        assert!(remote_add(&r, "-x", &url).is_err());
        assert!(remote_add(&r, "x", "--upload-pack=y").is_err());
        assert!(remote_add(&r, "", &url).is_err());
        let l = remote_list(&r).unwrap();
        assert_eq!(l.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["origin", "other"]);
        assert_eq!(l[0].urls, std::slice::from_ref(&url));
        assert!(l[0].push_urls.is_empty());

        // push URL: set, replace (also when there are several), clear
        remote_set_url(&r, "other", "https://example.com/push.git", true).unwrap();
        sh(&r, &["remote", "set-url", "--add", "--push", "other", "https://example.com/push2.git"]);
        remote_set_url(&r, "other", "https://example.com/push3.git", true).unwrap();
        let other = |r: &Path| remote_list(r).unwrap().into_iter().find(|x| x.name == "other").unwrap();
        assert_eq!(other(&r).push_urls, ["https://example.com/push3.git"]);
        remote_set_url(&r, "other", "", true).unwrap();
        assert!(other(&r).push_urls.is_empty());
        remote_set_url(&r, "other", "https://example.com/y.git", false).unwrap();
        assert_eq!(other(&r).urls, ["https://example.com/y.git"]);
        assert!(remote_set_url(&r, "other", "", false).is_err());
        assert!(remote_set_url(&r, "nope", "https://example.com/z.git", false).is_err());
        assert!(remote_set_url(&r, "-x", "https://example.com/z.git", false).is_err());

        // rename moves the remote-tracking branches; remove deletes them
        sh(&r, &["fetch", "-q", "origin"]);
        let remote_branches = |r: &Path| {
            branches(r).unwrap().into_iter().filter(|b| b.kind == "remote").map(|b| b.name).collect::<Vec<_>>()
        };
        assert_eq!(remote_branches(&r), ["origin/main"]);
        remote_rename(&r, "origin", "upstream").unwrap();
        assert_eq!(remote_branches(&r), ["upstream/main"]);
        assert!(remote_rename(&r, "upstream", "-x").is_err());
        assert!(remote_rename(&r, "upstream", " ").is_err());
        remote_remove(&r, "upstream").unwrap();
        assert!(remote_branches(&r).is_empty());
        assert!(remote_remove(&r, "upstream").is_err());
        assert!(remote_remove(&r, "--all").is_err());
        assert_eq!(remote_list(&r).unwrap().len(), 1);
        fs::remove_dir_all(&up).ok();
        fs::remove_dir_all(&r).ok();
    }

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

    #[test]
    fn status_log_and_line_staging() {
        let r = tmp_repo("stage");
        // empty repo log
        assert!(log(&r, &LogQuery::default()).unwrap().is_empty());
        fs::write(r.join("a.txt"), "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n").unwrap();
        fs::write(r.join("new file.txt"), "x\n").unwrap();
        let st = status(&r).unwrap();
        assert_eq!(st.files.len(), 2);
        assert!(st.files.iter().all(|f| f.untracked));
        stage(&r, &["a.txt".into(), "new file.txt".into()]).unwrap();
        commit(&r, "first\n\nbody", false, false).unwrap();

        fs::write(r.join("a.txt"), "1\nTWO\n3\n4\n5\n6\n7\n8\n9\n10\nELEVEN\n12\n").unwrap();
        let d = file_diff(&r, "a.txt", None, false, false).unwrap();
        assert_eq!(d.hunks.len(), 2);
        // stage only the second hunk's changes
        let sel: Vec<LineSel> = d.hunks[1]
            .lines
            .iter()
            .enumerate()
            .filter(|(_, l)| l.kind != ' ')
            .map(|(i, _)| LineSel { hunk: 1, line: i })
            .collect();
        apply_lines(&r, "a.txt", None, LineMode::Stage, &d.fingerprint, sel).unwrap();
        let staged = file_diff(&r, "a.txt", None, true, false).unwrap();
        assert_eq!(staged.hunks.len(), 1);
        assert!(staged.hunks[0].lines.iter().any(|l| l.text == "ELEVEN"));
        let unstaged = file_diff(&r, "a.txt", None, false, false).unwrap();
        assert_eq!(unstaged.hunks.len(), 1);
        assert!(unstaged.hunks[0].lines.iter().any(|l| l.text == "TWO"));

        // unstage single '+' line (and its '-') back
        let sel: Vec<LineSel> = staged.hunks[0]
            .lines
            .iter()
            .enumerate()
            .filter(|(_, l)| l.kind != ' ')
            .map(|(i, _)| LineSel { hunk: 0, line: i })
            .collect();
        apply_lines(&r, "a.txt", None, LineMode::Unstage, &staged.fingerprint, sel).unwrap();
        assert!(file_diff(&r, "a.txt", None, true, false).unwrap().hunks.is_empty());

        // discard just the "TWO" change
        let d = file_diff(&r, "a.txt", None, false, false).unwrap();
        let sel: Vec<LineSel> = d.hunks[0].lines.iter().enumerate().filter(|(_, l)| l.kind != ' ').map(|(i, _)| LineSel { hunk: 0, line: i }).collect();
        apply_lines(&r, "a.txt", None, LineMode::Discard, &d.fingerprint, sel).unwrap();
        assert!(fs::read_to_string(r.join("a.txt")).unwrap().contains("\n2\n"));
        assert!(fs::read_to_string(r.join("a.txt")).unwrap().contains("ELEVEN"));

        let commits = log(&r, &LogQuery::default()).unwrap();
        assert_eq!(commits.len(), 1);
        assert_eq!(commits[0].refs[0].name, "main");
        assert!(commits[0].refs[0].current);
        let det = commit_detail(&r, &commits[0].hash).unwrap();
        assert_eq!(det.files.len(), 2);
        assert_eq!(det.message, "first\n\nbody");
        let fd = commit_file_diff(&r, &commits[0].hash, None, "a.txt", None).unwrap();
        assert_eq!(commit_file_diff(&r, &commits[0].hash, Some(commits[0].parents.clone()), "a.txt", None).unwrap().hunks.len(), fd.hunks.len());
        assert_eq!(fd.hunks[0].lines.len(), 12);
        fs::remove_dir_all(&r).ok();
    }

    #[test]
    fn merge_conflict_flow() {
        let r = tmp_repo("conflict");
        fs::write(r.join("f.txt"), "a\nb\nc\n").unwrap();
        stage(&r, &["f.txt".into()]).unwrap();
        commit(&r, "base", false, false).unwrap();
        create_branch(&r, "feature", "", true).unwrap();
        fs::write(r.join("f.txt"), "a\nFEATURE\nc\n").unwrap();
        stage(&r, &["f.txt".into()]).unwrap();
        commit(&r, "feat", false, false).unwrap();
        checkout(&r, "main", CheckoutKind::Local).unwrap();
        fs::write(r.join("f.txt"), "a\nMAIN\nc\n").unwrap();
        stage(&r, &["f.txt".into()]).unwrap();
        commit(&r, "main change", false, false).unwrap();

        assert!(merge(&r, "feature").is_err());
        let st = status(&r).unwrap();
        assert_eq!(st.state.kind, "merging");
        assert!(st.files[0].conflict);
        let d = file_diff(&r, "f.txt", None, false, false).unwrap();
        assert!(d.note.is_some()); // combined diff not parsed
        let v = conflict_versions(&r, "f.txt").unwrap();
        assert_eq!(v.base.as_deref(), Some("a\nb\nc\n"));
        assert_eq!(v.ours.as_deref(), Some("a\nMAIN\nc\n"));
        assert_eq!(v.theirs.as_deref(), Some("a\nFEATURE\nc\n"));
        assert!(v.theirs_label.contains("feature"));
        resolve_conflict(&r, "f.txt", "a\nMAIN+FEATURE\nc\n").unwrap();
        sequencer(&r, SequencerOp::Merge, SequencerAction::Continue).unwrap();
        let st = status(&r).unwrap();
        assert_eq!(st.state.kind, "");
        let b = branches(&r).unwrap();
        assert!(b.iter().any(|x| x.name == "main" && x.current));
        let lg = log(&r, &LogQuery::default()).unwrap();
        assert_eq!(lg[0].parents.len(), 2);
        fs::remove_dir_all(&r).ok();
    }
    #[test]
    fn edge_cases_crlf_no_eol_new_file() {
        let r = tmp_repo("edge");
        sh(&r, &["config", "core.autocrlf", "false"]);
        fs::write(r.join("w.txt"), "one\r\ntwo\r\nthree\r\n").unwrap();
        fs::write(r.join("n.txt"), "x\ny").unwrap(); // no trailing newline
        stage(&r, &["w.txt".into(), "n.txt".into()]).unwrap();
        commit(&r, "init", false, false).unwrap();
        // CRLF: change two lines in separate hunks? one hunk; stage only first change
        fs::write(r.join("w.txt"), "ONE\r\ntwo\r\nTHREE\r\n").unwrap();
        let d = file_diff(&r, "w.txt", None, false, false).unwrap();
        let idx: Vec<usize> = d.hunks[0].lines.iter().enumerate().filter(|(_, l)| l.text == "one" || l.text == "ONE").map(|(i, _)| i).collect();
        apply_lines(&r, "w.txt", None, LineMode::Stage, &d.fingerprint, idx.into_iter().map(|line| LineSel { hunk: 0, line }).collect()).unwrap();
        let idx_content = run_s(&r, &["show", ":w.txt"]).unwrap();
        assert_eq!(idx_content, "ONE\r\ntwo\r\nthree\r\n");
        // no-EOL: modify last line, stage it
        fs::write(r.join("n.txt"), "x\nY").unwrap();
        let d = file_diff(&r, "n.txt", None, false, false).unwrap();
        let idx: Vec<LineSel> = d.hunks[0].lines.iter().enumerate().filter(|(_, l)| l.kind == '+' || l.kind == '-').map(|(i, _)| LineSel { hunk: 0, line: i }).collect();
        apply_lines(&r, "n.txt", None, LineMode::Stage, &d.fingerprint, idx).unwrap();
        assert_eq!(run_s(&r, &["show", ":n.txt"]).unwrap(), "x\nY");
        // staged new file: unstage only one of its lines
        fs::write(r.join("z.txt"), "l1\nl2\nl3\n").unwrap();
        stage(&r, &["z.txt".into()]).unwrap();
        let d = file_diff(&r, "z.txt", None, true, false).unwrap();
        let sel = vec![LineSel { hunk: 0, line: 1 }];
        apply_lines(&r, "z.txt", None, LineMode::Unstage, &d.fingerprint, sel).unwrap();
        assert_eq!(run_s(&r, &["show", ":z.txt"]).unwrap(), "l1\nl3\n");
        // rollback a modified + an untracked file
        fs::write(r.join("u.txt"), "u").unwrap();
        let st = status(&r).unwrap();
        let files: Vec<FileStatus> = st.files.into_iter().filter(|f| f.path == "u.txt" || f.path == "w.txt").collect();
        rollback(&r, &files).unwrap();
        assert!(!r.join("u.txt").exists());
        assert_eq!(fs::read_to_string(r.join("w.txt")).unwrap(), "one\r\ntwo\r\nthree\r\n");
        fs::remove_dir_all(&r).ok();
    }

    fn sel_where(d: &FileDiff, pred: impl Fn(&patch::DiffLine) -> bool) -> Vec<LineSel> {
        d.hunks.iter().enumerate().flat_map(|(hi, h)| h.lines.iter().enumerate().filter(|(_, l)| pred(l)).map(move |(li, _)| LineSel { hunk: hi, line: li })).collect()
    }

    #[test]
    fn commit_keeps_hash_lines() {
        let r = tmp_repo("hash");
        fs::write(r.join("a"), "a\n").unwrap();
        stage(&r, &["a".into()]).unwrap();
        commit(&r, "#123 Fix crash\n\nbody", false, false).unwrap();
        assert_eq!(last_message(&r).unwrap().trim(), "#123 Fix crash\n\nbody");
        fs::remove_dir_all(&r).ok();
    }

    #[test]
    fn partial_next_to_missing_eol() {
        let r = tmp_repo("noeol");
        fs::write(r.join("n.txt"), "x\ny").unwrap();
        stage(&r, &["n.txt".into()]).unwrap();
        commit(&r, "init", false, false).unwrap();
        fs::write(r.join("n.txt"), "x\nY").unwrap();
        // stage only the addition: index gets both lines
        let d = file_diff(&r, "n.txt", None, false, false).unwrap();
        apply_lines(&r, "n.txt", None, LineMode::Stage, &d.fingerprint, sel_where(&d, |l| l.kind == '+')).unwrap();
        assert_eq!(run_s(&r, &["show", ":n.txt"]).unwrap(), "x\ny\nY");
        // unstage only the addition again: back to HEAD
        let d = file_diff(&r, "n.txt", None, true, false).unwrap();
        let plus = sel_where(&d, |l| l.kind == '+' && l.text == "Y");
        apply_lines(&r, "n.txt", None, LineMode::Unstage, &d.fingerprint, plus).unwrap();
        // only "Y" goes; the separate "-y / +y" change (adding y's newline) stays staged
        assert_eq!(run_s(&r, &["show", ":n.txt"]).unwrap(), "x\ny\n");
        // discard only the deletion: worktree gets the old line back, keeps the new one
        let d = file_diff(&r, "n.txt", None, false, false).unwrap();
        apply_lines(&r, "n.txt", None, LineMode::Discard, &d.fingerprint, sel_where(&d, |l| l.kind == '-')).unwrap();
        assert_eq!(fs::read_to_string(r.join("n.txt")).unwrap(), "x\ny\nY");
        fs::remove_dir_all(&r).ok();
    }

    #[test]
    fn partial_unstage_keeps_rename() {
        let r = tmp_repo("rename");
        let body: String = (1..=20).map(|i| format!("line {i}\n")).collect();
        fs::write(r.join("f.txt"), &body).unwrap();
        stage(&r, &["f.txt".into()]).unwrap();
        commit(&r, "init", false, false).unwrap();
        sh(&r, &["mv", "f.txt", "g.txt"]);
        fs::write(r.join("g.txt"), body.replace("line 2\n", "LINE 2\n").replace("line 19\n", "LINE 19\n")).unwrap();
        stage(&r, &["g.txt".into()]).unwrap();
        let st = status(&r).unwrap();
        let g = st.files.iter().find(|f| f.path == "g.txt").unwrap();
        assert_eq!(g.index, 'R');
        let d = file_diff(&r, "g.txt", Some("f.txt"), true, false).unwrap();
        assert_eq!(d.hunks.len(), 2);
        let first: Vec<LineSel> = sel_where(&d, |l| l.kind != ' ').into_iter().filter(|s| s.hunk == 0).collect();
        apply_lines(&r, "g.txt", Some("f.txt"), LineMode::Unstage, &d.fingerprint, first).unwrap();
        let st = status(&r).unwrap();
        let g = st.files.iter().find(|f| f.path == "g.txt").unwrap();
        assert_eq!(g.index, 'R', "{:?}", st.files);
        assert!(run_s(&r, &["show", ":g.txt"]).unwrap().contains("line 2\n"));
        assert!(run_s(&r, &["show", ":g.txt"]).unwrap().contains("LINE 19\n"));
        fs::remove_dir_all(&r).ok();
    }

    #[test]
    fn rejects_escaping_paths_and_option_names() {
        let r = tmp_repo("guard");
        fs::write(r.join("a"), "a\n").unwrap();
        stage(&r, &["a".into()]).unwrap();
        commit(&r, "init", false, false).unwrap();
        assert!(in_repo(&r, "/etc/passwd").is_err());
        assert!(in_repo(&r, "../x").is_err());
        assert!(in_repo(&r, "sub/../../x").is_err());
        assert!(in_repo(&r, "sub/file.txt").is_ok());
        assert!(resolve_conflict(&r, "/tmp/stashwick-should-not-exist", "x").is_err());
        assert!(file_diff(&r, "../../etc/hosts", None, false, true).is_err());
        assert!(create_tag(&r, "-d", "HEAD", "").is_err());
        assert!(create_branch(&r, "--force", "", false).is_err());
        assert!(serde_json::from_str::<SequencerOp>("\"gc\"").is_err());
        assert!(serde_json::from_str::<ResetMode>("\"bogus\"").is_err());
        // untracked fingerprint is stable, so polling doesn't re-render
        fs::write(r.join("u.txt"), "u\n").unwrap();
        let a = file_diff(&r, "u.txt", None, false, true).unwrap();
        assert!(!a.fingerprint.is_empty());
        assert_eq!(a.fingerprint, file_diff(&r, "u.txt", None, false, true).unwrap().fingerprint);
        // force-delete detection relies on this (English) message
        create_branch(&r, "side", "", true).unwrap();
        fs::write(r.join("a"), "b\n").unwrap();
        stage(&r, &["a".into()]).unwrap();
        commit(&r, "side", false, false).unwrap();
        checkout(&r, "main", CheckoutKind::Local).unwrap();
        let e = delete_branch(&r, "side", BranchScope::Local, false).unwrap_err();
        assert!(e.contains("not fully merged"), "{e}");
        delete_branch(&r, "side", BranchScope::Local, true).unwrap();
        fs::remove_dir_all(&r).ok();
    }

    #[test]
    fn non_utf8_conflict_is_binary() {
        let r = tmp_repo("latin1");
        fs::write(r.join("f.txt"), b"a\nb\n").unwrap();
        stage(&r, &["f.txt".into()]).unwrap();
        commit(&r, "base", false, false).unwrap();
        create_branch(&r, "feature", "", true).unwrap();
        fs::write(r.join("f.txt"), b"a\ncaf\xe9\n").unwrap();
        stage(&r, &["f.txt".into()]).unwrap();
        commit(&r, "feat", false, false).unwrap();
        checkout(&r, "main", CheckoutKind::Local).unwrap();
        fs::write(r.join("f.txt"), b"a\nMAIN\n").unwrap();
        stage(&r, &["f.txt".into()]).unwrap();
        commit(&r, "main", false, false).unwrap();
        assert!(merge(&r, "feature").is_err());
        assert!(conflict_versions(&r, "f.txt").unwrap().binary);
        fs::remove_dir_all(&r).ok();
    }

    #[test]
    fn reword_commits() {
        let r = tmp_repo("reword");
        for i in 1..=3 {
            fs::write(r.join(format!("f{i}.txt")), format!("{i}\n")).unwrap();
            stage(&r, &[format!("f{i}.txt")]).unwrap();
            commit(&r, &format!("c{i}"), false, false).unwrap();
        }
        let subjects = |r: &Path| log(r, &LogQuery { branch: Some("HEAD".into()), ..Default::default() }).unwrap().into_iter().map(|c| c.subject).collect::<Vec<_>>();
        let tree = run_s(&r, &["rev-parse", "HEAD^{tree}"]).unwrap();
        // HEAD: amended in place, staged changes stay staged and out of the commit
        fs::write(r.join("f1.txt"), "staged\n").unwrap();
        stage(&r, &["f1.txt".into()]).unwrap();
        let head = run_s(&r, &["rev-parse", "HEAD"]).unwrap().trim().to_string();
        reword(&r, &head, "c3 new\n\n#7 body").unwrap();
        assert_eq!(subjects(&r), ["c3 new", "c2", "c1"]);
        assert_eq!(run_s(&r, &["log", "-1", "--format=%B"]).unwrap().trim_end(), "c3 new\n\n#7 body");
        assert_eq!(run_s(&r, &["rev-parse", "HEAD^{tree}"]).unwrap(), tree);
        assert!(status(&r).unwrap().files.iter().any(|f| f.path == "f1.txt" && f.index == 'M'));
        // older commit: rewritten by rebase, working tree changes survive
        let c1 = run_s(&r, &["rev-parse", "HEAD~2"]).unwrap().trim().to_string();
        reword(&r, &c1, "c1 new").unwrap();
        assert_eq!(subjects(&r), ["c3 new", "c2", "c1 new"]);
        assert_eq!(run_s(&r, &["rev-parse", "HEAD^{tree}"]).unwrap(), tree);
        assert_eq!(fs::read_to_string(r.join("f1.txt")).unwrap(), "staged\n");
        assert_eq!(status(&r).unwrap().state.kind, "");
        assert!(reword(&r, "HEAD", "  ").is_err());
    }

    #[test]
    fn scan_skips_linked_worktrees() {
        let root = std::env::temp_dir().join(format!("stashwick-test-scan-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let r = root.join("repo");
        fs::create_dir_all(&r).unwrap();
        sh(&r, &["init", "-q", "-b", "main"]);
        sh(&r, &["-c", "user.name=T", "-c", "user.email=t@example.com", "commit", "-q", "--allow-empty", "-m", "x"]);
        sh(&r, &["worktree", "add", "-q", "-b", "feat", "../repo-feat"]);
        let found = scan_repos(&root, 2);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].ends_with("repo"));
    }

    #[test]
    fn squash_commits() {
        let r = tmp_repo("squash");
        let mut ids = Vec::new();
        for i in 1..=5 {
            fs::write(r.join(format!("f{i}.txt")), format!("{i}\n")).unwrap();
            stage(&r, &[format!("f{i}.txt")]).unwrap();
            commit(&r, &format!("c{i}"), false, false).unwrap();
            ids.push(run_s(&r, &["rev-parse", "HEAD"]).unwrap().trim().to_string());
        }
        let tree = |r: &Path| run_s(r, &["rev-parse", "HEAD^{tree}"]).unwrap();
        let subjects = |r: &Path| log(r, &LogQuery { branch: Some("HEAD".into()), ..Default::default() }).unwrap().into_iter().map(|c| c.subject).collect::<Vec<_>>();
        let before = tree(&r);
        // uncommitted changes survive (autostash)
        fs::write(r.join("f1.txt"), "dirty\n").unwrap();

        // not adjacent: c4 moves up into c2, c3 and c5 are replayed after it
        squash(&r, &[ids[3].clone(), ids[1].clone()], "c2+c4\n\n#123 body").unwrap();
        assert_eq!(subjects(&r), ["c5", "c3", "c2+c4", "c1"]);
        assert_eq!(tree(&r), before);
        assert_eq!(run_s(&r, &["log", "-1", "--format=%B", "HEAD~2"]).unwrap().trim_end(), "c2+c4\n\n#123 body");
        assert_eq!(fs::read_to_string(r.join("f1.txt")).unwrap(), "dirty\n");
        assert_eq!(status(&r).unwrap().state.kind, "");
        assert!(!git_dir(&r).unwrap().join("stashwick-rebase").exists());

        // including the root commit
        let h = |rev: &str| run_s(&r, &["rev-parse", rev]).unwrap().trim().to_string();
        squash(&r, &[h("HEAD~3"), h("HEAD~2")], "start").unwrap();
        assert_eq!(subjects(&r), ["c5", "c3", "start"]);
        assert_eq!(tree(&r), before);

        // refused: one commit, empty message, commit not on the branch, merge in the range
        assert!(squash(&r, &[h("HEAD")], "x").is_err());
        assert!(squash(&r, &[h("HEAD"), h("HEAD~1")], "  ").is_err());
        create_branch(&r, "side", "HEAD~1", true).unwrap();
        fs::write(r.join("side.txt"), "s\n").unwrap();
        stage(&r, &["side.txt".into()]).unwrap();
        commit(&r, "side", false, false).unwrap();
        let side = h("HEAD");
        checkout(&r, "main", CheckoutKind::Local).unwrap();
        assert!(squash(&r, &[side.clone(), h("HEAD")], "x").unwrap_err().contains("not on the current branch"));
        merge(&r, "side").unwrap();
        assert!(squash(&r, &[h("HEAD~1"), h("HEAD~2")], "x").unwrap_err().contains("merge"));
        fs::remove_dir_all(&r).ok();
    }

    #[test]
    fn squash_conflict_then_continue() {
        let r = tmp_repo("squash-conflict");
        let mut ids = Vec::new();
        for (i, v) in ["a", "b", "c", "d"].iter().enumerate() {
            fs::write(r.join("f.txt"), format!("{v}\n")).unwrap();
            stage(&r, &["f.txt".into()]).unwrap();
            commit(&r, &format!("c{}", i + 1), false, false).unwrap();
            ids.push(run_s(&r, &["rev-parse", "HEAD"]).unwrap().trim().to_string());
        }
        // moving c4 (c->d) up to c2 (a->b) can't apply without c3
        assert!(squash(&r, &[ids[1].clone(), ids[3].clone()], "b and d").is_err());
        assert_eq!(status(&r).unwrap().state.kind, "rebasing");
        resolve_conflict(&r, "f.txt", "d\n").unwrap();
        sequencer(&r, SequencerOp::Rebase, SequencerAction::Continue).unwrap_or_else(|e| {
            // c3 (b->c) now conflicts too; keep "d"
            assert!(e.contains("onflict"), "{e}");
            resolve_conflict(&r, "f.txt", "d\n").unwrap();
            sequencer(&r, SequencerOp::Rebase, SequencerAction::Continue).unwrap()
        });
        assert_eq!(status(&r).unwrap().state.kind, "");
        // the pending exec still applied the new message (c3 became empty with "d" kept, so git dropped it)
        assert_eq!(run_s(&r, &["log", "--format=%s", "HEAD"]).unwrap(), "b and d\nc1\n");
        assert!(!git_dir(&r).unwrap().join("stashwick-rebase").exists());
        fs::remove_dir_all(&r).ok();
    }

    /// Commits `files` (name, content) with `msg` and returns the new HEAD.
    fn commit_with(r: &Path, files: &[(&str, &str)], msg: &str) -> String {
        for (p, c) in files {
            fs::write(r.join(p), c).unwrap();
        }
        stage(r, &files.iter().map(|(p, _)| p.to_string()).collect::<Vec<_>>()).unwrap();
        commit(r, msg, false, false).unwrap();
        run_s(r, &["rev-parse", "HEAD"]).unwrap().trim().to_string()
    }

    fn step(hash: &str, action: &str, message: Option<&str>) -> RebaseStep {
        RebaseStep { hash: hash.into(), action: action.parse().unwrap(), message: message.map(String::from) }
    }

    fn subjects_of(r: &Path) -> Vec<String> {
        run_s(r, &["log", "--format=%s", "HEAD"]).unwrap().lines().map(String::from).collect()
    }

    fn rebase_leftovers(r: &Path) -> bool {
        let gd = git_dir(r).unwrap();
        gd.join("stashwick-rebase").exists() || gd.join("rebase-merge").exists()
    }

    #[test]
    fn interactive_rebase_reorder_drop_reword() {
        let r = tmp_repo("irebase");
        commit_with(&r, &[("base.txt", "0\n")], "c0");
        let ids: Vec<String> = (1..=5).map(|i| commit_with(&r, &[(&format!("f{i}.txt"), &format!("{i}\n"))], &format!("c{i}"))).collect();
        // the plan: oldest first, with full messages
        let plan = rebase_plan(&r, &ids[0]).unwrap();
        assert_eq!(plan.iter().map(|c| c.hash.clone()).collect::<Vec<_>>(), ids);
        assert_eq!((plan[0].subject.as_str(), plan[0].message.as_str(), plan[0].author.as_str()), ("c1", "c1", "T"));
        assert_eq!(rebase_plan(&r, "HEAD").unwrap().len(), 1);
        // uncommitted changes survive (autostash)
        fs::write(r.join("f1.txt"), "dirty\n").unwrap();
        fs::write(r.join("untracked.txt"), "u\n").unwrap();

        let steps = [
            step(&ids[2], "pick", None),
            step(&ids[0], "reword", Some("c1 new\n\n#5 body\n")),
            step(&ids[1], "drop", None),
            step(&ids[4], "pick", Some("ignored: not reworded")),
            step(&ids[3], "pick", None),
        ];
        interactive_rebase(&r, &ids[0], &steps).unwrap();
        assert_eq!(subjects_of(&r), ["c4", "c5", "c1 new", "c3", "c0"]);
        assert_eq!(run_s(&r, &["log", "-1", "--format=%B", "HEAD~2"]).unwrap().trim_end(), "c1 new\n\n#5 body");
        assert!(run(&r, &["cat-file", "-e", "HEAD:f2.txt"]).is_err(), "c2 was dropped");
        assert_eq!(fs::read_to_string(r.join("f1.txt")).unwrap(), "dirty\n");
        assert!(r.join("untracked.txt").exists());
        assert_eq!(status(&r).unwrap().state.kind, "");
        assert!(!rebase_leftovers(&r));

        // from the root commit (--root): c0 moves to the top
        let all = rebase_plan(&r, run_s(&r, &["rev-list", "--max-parents=0", "HEAD"]).unwrap().trim()).unwrap();
        assert_eq!(all.len(), 5);
        let mut steps: Vec<RebaseStep> = all.iter().skip(1).map(|c| step(&c.hash, "pick", None)).collect();
        steps.push(step(&all[0].hash, "pick", None));
        interactive_rebase(&r, &all[0].hash, &steps).unwrap();
        assert_eq!(subjects_of(&r), ["c0", "c4", "c5", "c1 new", "c3"]);
        assert_eq!(fs::read_to_string(r.join("f1.txt")).unwrap(), "dirty\n");
        fs::remove_dir_all(&r).ok();
    }

    #[test]
    fn interactive_rebase_squash_and_fixup() {
        let r = tmp_repo("irebase-squash");
        commit_with(&r, &[("base.txt", "0\n")], "c0");
        let ids: Vec<String> = (1..=5).map(|i| commit_with(&r, &[(&format!("f{i}.txt"), &format!("{i}\n"))], &format!("c{i}\n\nbody {i}"))).collect();
        let tree = run_s(&r, &["rev-parse", "HEAD^{tree}"]).unwrap();
        let steps = [
            step(&ids[0], "pick", Some("c1 + c2\n\nbody 1\n\nbody 2")),
            step(&ids[1], "squash", None),
            step(&ids[2], "reword", Some("c3 + c4 fixed")),
            step(&ids[3], "fixup", None),
            step(&ids[4], "fixup", None),
        ];
        interactive_rebase(&r, &ids[0], &steps).unwrap();
        assert_eq!(subjects_of(&r), ["c3 + c4 fixed", "c1 + c2", "c0"]);
        assert_eq!(run_s(&r, &["log", "-1", "--format=%B", "HEAD~1"]).unwrap().trim_end(), "c1 + c2\n\nbody 1\n\nbody 2");
        assert_eq!(run_s(&r, &["log", "-1", "--format=%B", "HEAD"]).unwrap().trim_end(), "c3 + c4 fixed");
        assert_eq!(run_s(&r, &["rev-parse", "HEAD^{tree}"]).unwrap(), tree);
        assert!(!rebase_leftovers(&r));

        // fixup only: the first commit keeps its message
        let h = |rev: &str| run_s(&r, &["rev-parse", rev]).unwrap().trim().to_string();
        let (a, b) = (h("HEAD~1"), h("HEAD"));
        interactive_rebase(&r, &a, &[step(&a, "pick", None), step(&b, "fixup", None)]).unwrap();
        assert_eq!(subjects_of(&r), ["c1 + c2", "c0"]);
        assert_eq!(run_s(&r, &["rev-parse", "HEAD^{tree}"]).unwrap(), tree);
        fs::remove_dir_all(&r).ok();
    }

    #[test]
    fn interactive_rebase_edit_stops_then_continue() {
        let r = tmp_repo("irebase-edit");
        commit_with(&r, &[("base.txt", "0\n")], "c0");
        let ids: Vec<String> = (1..=3).map(|i| commit_with(&r, &[(&format!("f{i}.txt"), &format!("{i}\n"))], &format!("c{i}"))).collect();
        // a squash after the edited commit still gets its message once the rebase goes on
        let steps = [step(&ids[0], "edit", Some("c1 and c3")), step(&ids[2], "squash", None), step(&ids[1], "pick", None)];
        let out = interactive_rebase(&r, &ids[0], &steps).unwrap();
        assert!(out.contains("Stopped"), "{out}");
        let st = status(&r).unwrap().state;
        assert_eq!(st.kind, "rebasing");
        assert!(st.detail.as_deref().unwrap_or("").contains("stopped to edit"), "{:?}", st.detail);
        assert_eq!(subjects_of(&r), ["c1", "c0"]);
        // amend the stopped commit, then continue
        fs::write(r.join("f1.txt"), "1 edited\n").unwrap();
        stage(&r, &["f1.txt".into()]).unwrap();
        sequencer(&r, SequencerOp::Rebase, SequencerAction::Continue).unwrap();
        assert_eq!(status(&r).unwrap().state.kind, "");
        assert_eq!(subjects_of(&r), ["c2", "c1 and c3", "c0"]);
        assert_eq!(run_s(&r, &["show", "HEAD~1:f1.txt"]).unwrap(), "1 edited\n");
        assert_eq!(run_s(&r, &["show", "HEAD~1:f3.txt"]).unwrap(), "3\n");
        assert!(!rebase_leftovers(&r));
        fs::remove_dir_all(&r).ok();
    }

    #[test]
    fn interactive_rebase_conflict_stops_then_abort() {
        let r = tmp_repo("irebase-conflict");
        commit_with(&r, &[("f.txt", "a\n")], "c0");
        let ids: Vec<String> = ["b", "c", "d"].iter().enumerate().map(|(i, v)| commit_with(&r, &[("f.txt", &format!("{v}\n"))], &format!("c{}", i + 1))).collect();
        let head = ids[2].clone();
        fs::write(r.join("dirty.txt"), "x\n").unwrap();
        stage(&r, &["dirty.txt".into()]).unwrap();
        // c3 (c -> d) can't apply before c2 (b -> c)
        let steps = [step(&ids[0], "pick", None), step(&ids[2], "reword", Some("c3 first")), step(&ids[1], "pick", None)];
        assert!(interactive_rebase(&r, &ids[0], &steps).is_err());
        let st = status(&r).unwrap();
        assert_eq!(st.state.kind, "rebasing");
        assert!(st.files.iter().any(|f| f.path == "f.txt" && f.conflict), "{:?}", st.files);
        // the pending message is kept with the rebase state
        assert!(git_dir(&r).unwrap().join("rebase-merge/stashwick/msg-1").exists());
        sequencer(&r, SequencerOp::Rebase, SequencerAction::Abort).unwrap();
        assert_eq!(status(&r).unwrap().state.kind, "");
        assert_eq!(run_s(&r, &["rev-parse", "HEAD"]).unwrap().trim(), head);
        assert_eq!(fs::read_to_string(r.join("dirty.txt")).unwrap(), "x\n");
        assert!(!rebase_leftovers(&r));
        fs::remove_dir_all(&r).ok();
    }

    #[test]
    fn interactive_rebase_rejects_bad_plans() {
        let r = tmp_repo("irebase-bad");
        commit_with(&r, &[("base.txt", "0\n")], "c0");
        let ids: Vec<String> = (1..=3).map(|i| commit_with(&r, &[(&format!("f{i}.txt"), &format!("{i}\n"))], &format!("c{i}"))).collect();
        let head = ids[2].clone();
        let all = |a: [&str; 3]| ids.iter().zip(a).map(|(h, a)| step(h, a, None)).collect::<Vec<_>>();
        let err = |from: &str, steps: &[RebaseStep]| interactive_rebase(&r, from, steps).unwrap_err();
        // option-like hashes
        assert!(err("--root", &all(["pick"; 3])).contains("must not start with '-'"));
        assert!(rebase_plan(&r, "--all").is_err());
        let mut s = all(["pick"; 3]);
        s[1].hash = "--exec=touch pwned".into();
        assert!(err(&ids[0], &s).contains("must not start with '-'"));
        // nothing before a squash / fixup, all dropped, empty or missing messages, unknown action
        assert!(err(&ids[0], &all(["squash", "pick", "pick"])).contains("no commit before"));
        assert!(err(&ids[0], &all(["drop", "fixup", "pick"])).contains("no commit before"));
        assert!(err(&ids[0], &all(["drop"; 3])).contains("Keep at least one"));
        assert!(err(&ids[0], &all(["reword", "pick", "pick"])).contains("message"));
        assert!(err(&ids[0], &all(["pick", "squash", "pick"])).contains("message"));
        // an unknown action is refused when the command's arguments are read
        assert!(serde_json::from_str::<RebaseStep>(r#"{"hash":"x","action":"exec"}"#).is_err());
        // the list must name each commit in the range exactly once
        assert!(err(&ids[0], &all(["pick"; 3])[..2]).contains("changed"));
        let mut dup = all(["pick"; 3]);
        dup[2].hash = ids[0].clone();
        assert!(err(&ids[0], &dup).contains("changed"));
        assert!(err(&ids[1], &all(["pick"; 3])).contains("changed"));
        // merges in the range are refused
        create_branch(&r, "side", &ids[1], true).unwrap();
        commit_with(&r, &[("side.txt", "s\n")], "side");
        checkout(&r, "main", CheckoutKind::Local).unwrap();
        merge(&r, "side").unwrap();
        assert!(rebase_plan(&r, &ids[0]).unwrap_err().contains("merge"));
        assert!(rebase_plan(&r, "HEAD").unwrap_err().contains("merge commit"));
        sh(&r, &["reset", "-q", "--hard", &head]);
        assert_eq!(run_s(&r, &["rev-parse", "HEAD"]).unwrap().trim(), head);
        assert_eq!(status(&r).unwrap().state.kind, "");
        assert!(!rebase_leftovers(&r));
        fs::remove_dir_all(&r).ok();
    }

    #[test]
    fn log_marks_commits_in_main() {
        let r = tmp_repo("inmain");
        let c = |r: &Path, msg: &str| {
            fs::write(r.join("f.txt"), msg).unwrap();
            stage(r, &["f.txt".into()]).unwrap();
            commit(r, msg, false, false).unwrap();
        };
        c(&r, "m1");
        c(&r, "m2");
        create_branch(&r, "feat", "", true).unwrap();
        c(&r, "f1");
        c(&r, "f2");
        // f1 reached main on a remote only
        sh(&r, &["update-ref", "refs/remotes/origin/main", "HEAD~1"]);
        let in_main = |r: &Path| {
            log(r, &LogQuery { in_main: true, ..Default::default() }).unwrap().into_iter().map(|c| (c.subject, c.in_main)).collect::<Vec<_>>()
        };
        let pairs = |v: &[(&str, bool)]| v.iter().map(|(s, b)| (s.to_string(), *b)).collect::<Vec<_>>();
        assert_eq!(in_main(&r), pairs(&[("f2", false), ("f1", true), ("m2", true), ("m1", true)]));
        // a filtered query still gets the flag
        let q = LogQuery { branch: Some("feat".into()), skip: 1, limit: 1, in_main: true, ..Default::default() };
        assert!(log(&r, &q).unwrap()[0].in_main);
        // only when asked for
        assert!(log(&r, &LogQuery::default()).unwrap().iter().all(|c| !c.in_main));
        // a ref moved: computed again, not taken from the previous query
        sh(&r, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
        assert_eq!(in_main(&r), pairs(&[("f2", true), ("f1", true), ("m2", true), ("m1", true)]));
        sh(&r, &["update-ref", "-d", "refs/remotes/origin/main"]);
        sh(&r, &["branch", "-q", "-D", "main"]);
        assert_eq!(in_main(&r), pairs(&[("f2", false), ("f1", false), ("m2", false), ("m1", false)]));
        assert!(is_main_ref("refs/heads/master") && is_main_ref("refs/remotes/up/stream/main"));
        assert!(!is_main_ref("refs/heads/feat/main") && !is_main_ref("refs/remotes/main") && !is_main_ref("refs/tags/main"));

        // no main/master branch at all: nothing is marked
        let t = tmp_repo("inmain-trunk");
        sh(&t, &["checkout", "-q", "-b", "trunk"]);
        c(&t, "t1");
        assert_eq!(in_main(&t), pairs(&[("t1", false)]));
        // trunk is the remote's default branch: it counts, on the remote and locally
        c(&t, "t2");
        sh(&t, &["update-ref", "refs/remotes/origin/trunk", "HEAD~1"]);
        sh(&t, &["symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/trunk"]);
        create_branch(&t, "feat", "", true).unwrap();
        c(&t, "t3");
        assert_eq!(in_main(&t), pairs(&[("t3", false), ("t2", true), ("t1", true)]));
        fs::remove_dir_all(&r).ok();
        fs::remove_dir_all(&t).ok();
    }

    #[test]
    fn compare_refs() {
        let r = tmp_repo("compare");
        let commit_files = |r: &Path, files: &[(&str, &[u8])], msg: &str| {
            for (p, c) in files {
                fs::write(r.join(p), c).unwrap();
            }
            stage(r, &files.iter().map(|(p, _)| p.to_string()).collect::<Vec<_>>()).unwrap();
            commit(r, msg, false, false).unwrap();
            run_s(r, &["rev-parse", "HEAD"]).unwrap().trim().to_string()
        };
        let long = (1..=20).map(|i| format!("line {i}\n")).collect::<String>();
        let base = commit_files(&r, &[("a.txt", b"a\n"), ("b.txt", b"b\n"), ("r.txt", long.as_bytes())], "base");

        // feat: changes a.txt, adds new.txt, renames r.txt → s.txt, adds a binary file
        create_branch(&r, "feat", "", true).unwrap();
        commit_files(&r, &[("a.txt", b"a feat\n"), ("new.txt", b"new\n")], "f1");
        sh(&r, &["mv", "r.txt", "s.txt"]);
        fs::write(r.join("s.txt"), format!("{long}line 21\n")).unwrap();
        commit_files(&r, &[("s.txt", format!("{long}line 21\n").as_bytes()), ("img.bin", b"\x00\x01\x02bin")], "f2");
        // main moves on after the fork: changes b.txt
        checkout(&r, "main", CheckoutKind::Local).unwrap();
        commit_files(&r, &[("b.txt", b"b main\n")], "m1");

        // commits ahead / behind
        let c = compare_commits(&r, "main", Some("feat")).unwrap();
        let subjects = |v: &[Commit]| v.iter().map(|c| c.subject.clone()).collect::<Vec<_>>();
        assert_eq!(subjects(&c.only_b), ["f2", "f1"]);
        assert_eq!(subjects(&c.only_a), ["m1"]);
        assert_eq!(c.merge_base.as_deref(), Some(base.as_str()));
        assert!(!c.more_a && !c.more_b);
        let swapped = compare_commits(&r, "feat", Some("main")).unwrap();
        assert_eq!((subjects(&swapped.only_b), subjects(&swapped.only_a)), (vec!["m1".to_string()], vec!["f2".to_string(), "f1".to_string()]));

        // merge-base mode shows only what feat added; direct mode also shows main's b.txt change (reversed)
        let list = |f: &CompareFiles| f.files.iter().map(|x| format!("{} {}{}", x.status, x.orig_path.as_deref().map(|o| format!("{o} → ")).unwrap_or_default(), x.path)).collect::<Vec<_>>();
        let mb = compare_files(&r, "main", Some("feat"), CompareMode::MergeBase).unwrap();
        assert_eq!((mb.mode.as_str(), mb.base.as_str(), mb.note.is_none()), ("merge-base", base.as_str(), true));
        assert_eq!(list(&mb), ["M a.txt", "A img.bin", "A new.txt", "R r.txt → s.txt"]);
        let direct = compare_files(&r, "main", Some("feat"), CompareMode::Direct).unwrap();
        assert_eq!(direct.mode, "direct");
        assert_eq!(list(&direct), ["M a.txt", "M b.txt", "A img.bin", "A new.txt", "R r.txt → s.txt"]);
        // the diff of one file between the sides compare_files resolved
        let file_diff = |a: &str, b: Option<&str>, mode: &str, path: &str, orig: Option<&str>| {
            let s = compare_files(&r, a, b, mode.parse().unwrap()).unwrap();
            compare_file_diff(&r, &s.base, s.b.as_deref(), path, orig).unwrap()
        };
        let d = file_diff("main", Some("feat"), "direct", "b.txt", None);
        let lines = |d: &FileDiff| d.hunks.iter().flat_map(|h| h.lines.iter().map(|l| format!("{}{}", l.kind, l.text))).collect::<Vec<_>>();
        assert_eq!(lines(&d), ["-b main", "+b"]);
        assert!(file_diff("main", Some("feat"), "merge-base", "b.txt", None).hunks.is_empty());
        // a rename keeps its history and shows only the changed line; binary files are flagged
        let d = file_diff("main", Some("feat"), "merge-base", "s.txt", Some("r.txt"));
        assert!(d.header.iter().any(|h| h == "rename from r.txt"), "{:?}", d.header);
        assert_eq!(lines(&d).iter().filter(|l| !l.starts_with(' ')).collect::<Vec<_>>(), ["+line 21"]);
        assert!(file_diff("main", Some("feat"), "merge-base", "img.bin", None).binary);

        // identical refs: nothing on either side
        let same = compare_commits(&r, "feat", Some(&c.b)).unwrap();
        assert!(same.a == same.b && same.only_a.is_empty() && same.only_b.is_empty());
        assert!(compare_files(&r, "feat", Some("feat"), CompareMode::MergeBase).unwrap().files.is_empty());

        // working tree (on main): a modification, a staged new file and an untracked one
        fs::write(r.join("a.txt"), "a local\n").unwrap();
        fs::write(r.join("staged.txt"), "s\n").unwrap();
        stage(&r, &["staged.txt".into()]).unwrap();
        fs::write(r.join("u.txt"), "u1\nu2\n").unwrap();
        let wt = compare_files(&r, &base, None, CompareMode::Direct).unwrap();
        assert_eq!(wt.b, None);
        assert_eq!(list(&wt), ["M a.txt", "M b.txt", "A staged.txt", "? u.txt"]);
        let d = file_diff(&base, None, "direct", "a.txt", None);
        assert_eq!(lines(&d), ["-a", "+a local"]);
        let d = file_diff(&base, None, "direct", "u.txt", None);
        assert!(d.untracked);
        assert_eq!(lines(&d), ["+u1", "+u2"]);
        // feat vs the working tree since they forked: main's commit plus the local changes, not feat's
        let wt = compare_files(&r, "feat", None, CompareMode::MergeBase).unwrap();
        assert_eq!(wt.base, base);
        assert_eq!(list(&wt), ["M a.txt", "M b.txt", "A staged.txt", "? u.txt"]);
        let wc = compare_commits(&r, "feat", None).unwrap();
        assert_eq!((subjects(&wc.only_b), wc.only_a.len()), (vec!["m1".to_string()], 2));

        // unrelated histories: no merge base, falls back to the direct diff with a note
        sh(&r, &["stash", "-u"]);
        assert!(branches(&r).unwrap().iter().any(|b| b.kind == "stash" && !b.hash.is_empty()));
        sh(&r, &["checkout", "-q", "--orphan", "other"]);
        sh(&r, &["rm", "-rfq", "."]);
        commit_files(&r, &[("o.txt", b"o\n")], "o1");
        let u = compare_files(&r, "main", Some("other"), CompareMode::MergeBase).unwrap();
        assert_eq!((u.mode.as_str(), u.merge_base.is_none(), u.note.is_some()), ("direct", true, true));
        assert!(list(&u).contains(&"A o.txt".to_string()) && list(&u).contains(&"D a.txt".to_string()));
        let uc = compare_commits(&r, "main", Some("other")).unwrap();
        assert_eq!((uc.merge_base, subjects(&uc.only_b)), (None, vec!["o1".to_string()]));

        // option-like or unknown refs and bad modes are rejected
        assert!(compare_commits(&r, "--output=/tmp/x", Some("main")).is_err());
        assert!(compare_commits(&r, "main", Some("-p")).is_err());
        assert!(compare_files(&r, "main", Some("--no-index"), CompareMode::Direct).is_err());
        assert!(compare_file_diff(&r, "-R", None, "a.txt", None).is_err());
        assert!(compare_file_diff(&r, "main", Some("--output=x"), "a.txt", None).is_err());
        assert!(serde_json::from_str::<CompareMode>("\"sideways\"").is_err(), "refused when the command's arguments are read");
        let e = compare_files(&r, "no-such-branch", Some("main"), CompareMode::Direct).unwrap_err();
        assert!(e.contains("Unknown revision"), "{e}");
        fs::remove_dir_all(&r).ok();
    }

    /// The file watcher refreshes on index writes, so refreshing must not write the index.
    #[test]
    fn reads_leave_the_index_alone() {
        let r = tmp_repo("reads-no-write");
        fs::write(r.join("a.txt"), "a\n").unwrap();
        fs::write(r.join("b.txt"), "b\n").unwrap();
        sh(&r, &["add", "."]);
        commit(&r, "base", false, false).unwrap();
        // same content, newer stat data: git would like to refresh the index
        std::thread::sleep(std::time::Duration::from_millis(1100));
        fs::write(r.join("a.txt"), "a\n").unwrap();
        fs::write(r.join("b.txt"), "b changed\n").unwrap();
        let idx = r.join(".git/index");
        let before = fs::metadata(&idx).unwrap().modified().unwrap();
        assert_eq!(status(&r).unwrap().files.len(), 1);
        summary(&r);
        assert!(file_diff(&r, "a.txt", None, false, false).unwrap().hunks.is_empty());
        assert!(!file_diff(&r, "b.txt", None, false, false).unwrap().hunks.is_empty());
        let paths = |c: CompareFiles| c.files.into_iter().map(|f| f.path).collect::<Vec<_>>();
        assert_eq!(paths(compare_files(&r, "HEAD", None, CompareMode::Direct).unwrap()), ["b.txt"]);
        compare_file_diff(&r, "HEAD", None, "a.txt", None).unwrap();
        changed_count(&r, true).unwrap();
        assert_eq!(fs::metadata(&idx).unwrap().modified().unwrap(), before, "the index was rewritten");
    }

    #[test]
    fn compare_fingerprints_follow_file_changes() {
        let r = tmp_repo("fingerprint");
        for (p, c) in [("a.txt", "a\n"), ("b.txt", "b\n"), ("gone.txt", "g\n")] {
            fs::write(r.join(p), c).unwrap();
        }
        sh(&r, &["add", "."]);
        commit(&r, "base", false, false).unwrap();
        // an agent's worktree: one commit, then uncommitted, deleted and untracked files
        let wt = r.with_file_name(format!("{}-agent", r.file_name().unwrap().to_string_lossy()));
        let _ = fs::remove_dir_all(&wt);
        worktree_add(&r, &wt.to_string_lossy(), WorktreeMode::New, "agent", "main").unwrap();
        fs::write(wt.join("a.txt"), "a agent\n").unwrap();
        sh(&wt, &["commit", "-qam", "agent a"]);
        fs::write(wt.join("b.txt"), "b local\n").unwrap();
        fs::remove_file(wt.join("gone.txt")).unwrap();
        fs::write(wt.join("new.txt"), "n1\n").unwrap();
        let fps = |wt: &Path| -> HashMap<String, String> {
            let f = compare_files(wt, "main", None, CompareMode::MergeBase).unwrap();
            f.files.into_iter().map(|f| (format!("{} {}", f.status, f.path), f.fingerprint.expect("compare files have a fingerprint"))).collect()
        };
        let first = fps(&wt);
        let mut keys: Vec<_> = first.keys().cloned().collect();
        keys.sort();
        assert_eq!(keys, ["? new.txt", "D gone.txt", "M a.txt", "M b.txt"]);
        // stable while nothing changes
        assert_eq!(fps(&wt), first);
        // an untracked file changes: only its fingerprint changes
        fs::write(wt.join("new.txt"), "n1\nn2\n").unwrap();
        let second = fps(&wt);
        assert_ne!(second["? new.txt"], first["? new.txt"]);
        assert_eq!((&second["M a.txt"], &second["M b.txt"], &second["D gone.txt"]), (&first["M a.txt"], &first["M b.txt"], &first["D gone.txt"]));
        // a modified tracked file changes; staging it (same content) keeps its fingerprint
        fs::write(wt.join("b.txt"), "b local 2\n").unwrap();
        let third = fps(&wt);
        assert_ne!(third["M b.txt"], second["M b.txt"]);
        sh(&wt, &["add", "b.txt"]);
        assert_eq!(fps(&wt)["M b.txt"], third["M b.txt"]);
        // committing a change keeps the fingerprint (same content), a new commit to a.txt changes it
        sh(&wt, &["commit", "-qm", "b"]);
        assert_eq!(fps(&wt)["M b.txt"], third["M b.txt"]);
        fs::write(wt.join("a.txt"), "a agent 2\n").unwrap();
        sh(&wt, &["commit", "-qam", "agent a 2"]);
        let fourth = fps(&wt);
        assert_ne!(fourth["M a.txt"], first["M a.txt"]);
        assert_eq!(fourth["? new.txt"], second["? new.txt"]);
        // the same file content compared as a branch (committed side) matches across calls too
        let committed = |r: &Path| compare_files(r, "main", Some("agent"), CompareMode::MergeBase).unwrap().files.into_iter().map(|f| (f.path, f.fingerprint.unwrap())).collect::<HashMap<_, _>>();
        assert_eq!(committed(&r), committed(&r));
        let before = committed(&r)["a.txt"].clone();
        fs::write(wt.join("a.txt"), "a agent 3\n").unwrap();
        sh(&wt, &["commit", "-qam", "agent a 3"]);
        assert_ne!(committed(&r)["a.txt"], before);
        // name-status users don't get one
        assert!(commit_detail(&r, "main").unwrap().files.iter().all(|f| f.fingerprint.is_none()));
        worktree_action(&r, WorktreeAction::ForceRemove, &wt.to_string_lossy(), "").unwrap();
        fs::remove_dir_all(&r).ok();
    }

    /// A repository on main (a.txt, b.txt) with a linked worktree on `agent`: a1 changes a.txt, a2 adds n.txt.
    fn finish_setup(name: &str) -> (PathBuf, PathBuf, String) {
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

    fn all_problems(p: &FinishPlan) -> Vec<String> {
        [p.problems.as_slice(), &p.target_problems].concat()
    }

    fn finish_cleanup(r: &Path, wt: &Path) {
        let _ = worktree_action(r, WorktreeAction::ForceRemove, &wt.to_string_lossy(), "");
        let _ = fs::remove_dir_all(wt);
        fs::remove_dir_all(r).ok();
    }

    fn rev(r: &Path, rev: &str) -> String {
        run_s(r, &["rev-parse", rev]).unwrap().trim().to_string()
    }

    fn parents(r: &Path, rev: &str) -> usize {
        commit_parents(r, &self::tests::rev(r, rev)).unwrap().len()
    }

    #[test]
    fn finish_worktree_merge() {
        let (r, wt, wts) = finish_setup("finish-merge");
        commit_with(&r, &[("b.txt", "b main\n")], "m1");
        let p = finish_plan(&wt, None).unwrap();
        assert!(all_problems(&p).is_empty(), "{:?}", all_problems(&p));
        assert_eq!((p.branch.as_deref(), p.base.as_deref(), p.target.as_deref()), (Some("agent"), Some("main"), Some("main")));
        assert_eq!((p.ahead, p.behind, p.subjects.clone()), (2, 1, vec!["a1".to_string(), "a2".to_string()]));
        assert!(same_path(p.target_checkout.as_deref().unwrap(), &r.to_string_lossy()));
        // checked out in the main worktree already: no method checks it out
        assert_eq!(p.main_checkout, FinishCheckouts::default());
        let res = finish_worktree(&wt, "main", FinishMethod::Merge, true, "").unwrap();
        assert!(res.stopped.is_none(), "{}", res.log);
        assert!(res.log.contains("git merge --no-edit --no-ff agent"), "{}", res.log);
        assert_eq!(parents(&r, "main"), 2);
        assert_eq!(fs::read_to_string(r.join("a.txt")).unwrap(), "a agent\n");
        // then the frontend removes the worktree and deletes the branch (-d: it is merged)
        worktree_action(&r, WorktreeAction::Remove, &wts, "").unwrap();
        finish_delete_branch(&r, "agent", "main", false).unwrap();
        assert!(run(&r, &["rev-parse", "--verify", "-q", "refs/heads/agent"]).is_err());
        assert!(!wt.exists());
        fs::remove_dir_all(&r).ok();

        // without --no-ff main just moves when it can; with it there is a merge commit anyway
        let (r, wt, _) = finish_setup("finish-merge-ff");
        let res = finish_worktree(&wt, "main", FinishMethod::Merge, false, "").unwrap();
        assert!(res.stopped.is_none());
        assert_eq!(rev(&r, "main"), rev(&wt, "HEAD"));
        commit_with(&wt, &[("n.txt", "n2\n")], "a3");
        finish_worktree(&wt, "main", FinishMethod::Merge, true, "").unwrap();
        assert_eq!(parents(&r, "main"), 2);
        // nothing left to merge: no-op, still fine to clean up
        let again = finish_worktree(&wt, "main", FinishMethod::Merge, true, "").unwrap();
        assert!(again.log.contains("nothing to merge"), "{}", again.log);
        assert!(finish_worktree(&wt, "main", FinishMethod::Squash, false, "").unwrap().log.contains("nothing to merge"));
        assert!(is_ancestor(&r, "agent", "main").unwrap());
        finish_cleanup(&r, &wt);
    }

    #[test]
    fn finish_worktree_squash() {
        let (r, wt, wts) = finish_setup("finish-squash");
        let main_before = rev(&r, "main");
        let msg = "Agent work\n\n* a1\n* a2";
        assert!(finish_worktree(&wt, "main", FinishMethod::Squash, false, " ").unwrap_err().contains("empty"));
        let res = finish_worktree(&wt, "main", FinishMethod::Squash, false, msg).unwrap();
        assert!(res.stopped.is_none(), "{}", res.log);
        // one new commit with the message, the branch's changes, a single parent
        assert_eq!(commit_parents(&r, &rev(&r, "main")).unwrap(), [main_before]);
        assert_eq!(run_s(&r, &["log", "-1", "--format=%B"]).unwrap().trim_end(), msg);
        assert_eq!(fs::read_to_string(r.join("n.txt")).unwrap(), "n\n");
        assert!(!git_dir(&r).unwrap().join("SQUASH_MSG").exists());
        // the branch isn't merged as far as git can tell: deleting it needs -D
        worktree_action(&r, WorktreeAction::Remove, &wts, "").unwrap();
        assert!(finish_delete_branch(&r, "agent", "main", false).unwrap_err().contains("not merged"));
        finish_delete_branch(&r, "agent", "main", true).unwrap();
        assert!(run(&r, &["rev-parse", "--verify", "-q", "refs/heads/agent"]).is_err());
        finish_cleanup(&r, &wt);
    }

    #[test]
    fn finish_worktree_rebase_then_fast_forward() {
        let (r, wt, wts) = finish_setup("finish-rebase");
        let m1 = commit_with(&r, &[("b.txt", "b main\n")], "m1");
        let res = finish_worktree(&wt, "main", FinishMethod::Rebase, false, "").unwrap();
        assert!(res.stopped.is_none(), "{}", res.log);
        assert_eq!(rev(&r, "main"), rev(&wt, "HEAD"));
        assert_eq!(subjects_of(&r), ["a2", "a1", "m1", "base"]);
        assert!(is_ancestor(&r, &m1, "main").unwrap() && parents(&r, "main") == 1);
        assert_eq!(fs::read_to_string(r.join("n.txt")).unwrap(), "n\n");
        // a rebased branch that was pushed before: -d checks the stale upstream, so -D is used
        worktree_action(&r, WorktreeAction::Remove, &wts, "").unwrap();
        sh(&r, &["remote", "add", "origin", "https://example.invalid/repo.git"]);
        sh(&r, &["update-ref", "refs/remotes/origin/agent", "refs/heads/main~3"]);
        sh(&r, &["config", "branch.agent.remote", "origin"]);
        sh(&r, &["config", "branch.agent.merge", "refs/heads/agent"]);
        let out = finish_delete_branch(&r, "agent", "main", false).unwrap();
        assert!(out.contains("deleted with -D"), "{out}");
        assert!(run(&r, &["rev-parse", "--verify", "-q", "refs/heads/agent"]).is_err());
        finish_cleanup(&r, &wt);
    }

    #[test]
    fn finish_worktree_refuses_dirty_checkouts() {
        let (r, wt, _) = finish_setup("finish-dirty");
        let main_before = rev(&r, "main");
        // an untracked file in the worktree counts as uncommitted
        fs::write(wt.join("notes.txt"), "x").unwrap();
        let p = finish_plan(&wt, None).unwrap();
        assert!(p.dirty && all_problems(&p).iter().any(|e| e.contains("uncommitted changes (1 file)")), "{:?}", all_problems(&p));
        assert!(finish_worktree(&wt, "main", FinishMethod::Merge, true, "").unwrap_err().contains("uncommitted"));
        fs::remove_file(wt.join("notes.txt")).unwrap();
        // the main checkout (where main is checked out) has a modified tracked file
        fs::write(r.join("b.txt"), "local edit\n").unwrap();
        let p = finish_plan(&wt, Some("main")).unwrap();
        assert!(!p.dirty && all_problems(&p).iter().any(|e| e.contains("which has uncommitted changes")), "{:?}", all_problems(&p));
        assert!(finish_worktree(&wt, "main", FinishMethod::Squash, false, "m").is_err());
        // untracked files there are fine (git refuses itself if the merge would overwrite one)
        sh(&r, &["checkout", "--", "b.txt"]);
        fs::write(r.join("scratch.txt"), "x").unwrap();
        assert!(all_problems(&finish_plan(&wt, None).unwrap()).is_empty());
        assert_eq!(rev(&r, "main"), main_before);
        // other refusals: detached HEAD, the target itself, the main worktree, an unknown target, an operation in progress
        assert!(all_problems(&finish_plan(&r, None).unwrap()).iter().any(|e| e.contains("main worktree")));
        assert!(finish_plan(&wt, Some("nope")).unwrap().target_problems.iter().any(|e| e.contains("no local branch")));
        assert!(finish_plan(&wt, Some("agent")).unwrap().target_problems.iter().any(|e| e.contains("target branch itself")));
        sh(&wt, &["checkout", "-q", "--detach"]);
        assert!(all_problems(&finish_plan(&wt, None).unwrap()).iter().any(|e| e.contains("detached")));
        finish_cleanup(&r, &wt);
    }

    #[test]
    fn finish_worktree_conflicts_stop_and_keep_everything() {
        // merge: main is left merging, the worktree and branch stay
        let (r, wt, _) = finish_setup("finish-conflict");
        commit_with(&r, &[("a.txt", "a main\n")], "m1");
        let res = finish_worktree(&wt, "main", FinishMethod::Merge, true, "").unwrap();
        assert!(same_path(res.stopped.as_deref().unwrap(), &r.to_string_lossy()), "{}", res.log);
        assert_eq!(repo_state(&r).unwrap().kind, "merging");
        assert!(status(&r).unwrap().files.iter().any(|f| f.conflict));
        assert!(wt.exists() && run(&r, &["rev-parse", "--verify", "-q", "refs/heads/agent"]).is_ok());
        // busy now: a second finish is refused
        assert!(all_problems(&finish_plan(&wt, None).unwrap()).iter().any(|e| e.contains("merge in progress")));
        sequencer(&r, SequencerOp::Merge, SequencerAction::Abort).unwrap();

        // squash: shown as a merge with the prepared message; Abort resets, Continue commits it
        let msg = "Agent squashed";
        let res = finish_worktree(&wt, "main", FinishMethod::Squash, false, msg).unwrap();
        assert!(res.stopped.is_some(), "{}", res.log);
        let st = repo_state(&r).unwrap();
        assert!(st.kind == "merging" && st.detail.as_deref().unwrap().contains("Squash merge of agent into main"), "{st:?}");
        sequencer(&r, SequencerOp::Merge, SequencerAction::Abort).unwrap();
        assert!(repo_state(&r).unwrap().kind == StateKind::None && status(&r).unwrap().files.is_empty());
        finish_worktree(&wt, "main", FinishMethod::Squash, false, msg).unwrap();
        fs::write(r.join("a.txt"), "a resolved\n").unwrap();
        stage(&r, &["a.txt".into()]).unwrap();
        sequencer(&r, SequencerOp::Merge, SequencerAction::Continue).unwrap();
        assert_eq!(run_s(&r, &["log", "-1", "--format=%B"]).unwrap().trim_end(), msg);
        assert_eq!(parents(&r, "main"), 1);
        assert!(repo_state(&r).unwrap().kind == StateKind::None && !git_dir(&r).unwrap().join(SQUASH_MARKER).exists());
        finish_cleanup(&r, &wt);

        // rebase: the worktree is left rebasing, main doesn't move
        let (r, wt, _) = finish_setup("finish-conflict-rebase");
        let m1 = commit_with(&r, &[("a.txt", "a main\n")], "m1");
        let res = finish_worktree(&wt, "main", FinishMethod::Rebase, false, "").unwrap();
        assert!(same_path(res.stopped.as_deref().unwrap(), &wt.to_string_lossy()), "{}", res.log);
        assert_eq!(repo_state(&wt).unwrap().kind, "rebasing");
        assert_eq!(rev(&r, "main"), m1);
        sequencer(&wt, SequencerOp::Rebase, SequencerAction::Abort).unwrap();
        finish_cleanup(&r, &wt);
    }

    #[test]
    fn finish_worktree_target_not_checked_out() {
        // the main worktree is on another branch: a fast-forward only moves the ref
        let (r, wt, _) = finish_setup("finish-nowhere");
        sh(&r, &["checkout", "-q", "-b", "other"]);
        commit_with(&r, &[("o.txt", "o\n")], "o1");
        let other = rev(&r, "HEAD");
        fs::write(r.join("b.txt"), "dirty main checkout\n").unwrap();
        let p = finish_plan(&wt, None).unwrap();
        assert!(all_problems(&p).is_empty() && p.target_checkout.is_none(), "{:?}", all_problems(&p));
        assert_eq!(p.main_branch.as_deref(), Some("other"));
        assert!(p.main_problem.as_deref().unwrap().contains("uncommitted"));
        // not checked out anywhere and main is behind: a merge can fast-forward, --no-ff and a
        // squash need the main worktree, a rebase never
        assert_eq!(p.main_checkout, FinishCheckouts { merge: false, merge_no_ff: true, squash: true, rebase: false });
        let res = finish_worktree(&wt, "main", FinishMethod::Rebase, false, "").unwrap();
        assert!(res.stopped.is_none() && res.checkout.is_none(), "{}", res.log);
        assert_eq!(rev(&r, "main"), rev(&wt, "HEAD"));
        assert_eq!((rev(&r, "HEAD"), current_branch(&r).unwrap()), (other.clone(), "other".to_string()));
        // a merge commit needs a checkout: refused while the main worktree is dirty...
        commit_with(&wt, &[("n.txt", "n2\n")], "a3");
        let e = finish_worktree(&wt, "main", FinishMethod::Merge, true, "").unwrap_err();
        assert!(e.contains("main worktree") && e.contains("uncommitted"), "{e}");
        // ...and done there once it is clean (main is checked out in it)
        sh(&r, &["checkout", "--", "b.txt"]);
        let res = finish_worktree(&wt, "main", FinishMethod::Merge, true, "").unwrap();
        assert!(same_path(res.checkout.as_deref().unwrap(), &r.to_string_lossy()), "{}", res.log);
        assert_eq!(current_branch(&r).as_deref(), Some("main"));
        assert_eq!(parents(&r, "main"), 2);
        finish_cleanup(&r, &wt);
    }

    #[test]
    fn for_each_limited_keeps_order_and_limit() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let items: Vec<usize> = (0..24).collect();
        let (running, peak) = (AtomicUsize::new(0), AtomicUsize::new(0));
        let out = for_each_limited(&items, 3, |&i| {
            let now = running.fetch_add(1, Ordering::SeqCst) + 1;
            peak.fetch_max(now, Ordering::SeqCst);
            std::thread::sleep(std::time::Duration::from_millis(3));
            running.fetch_sub(1, Ordering::SeqCst);
            i * 2
        });
        assert_eq!(out, items.iter().map(|i| i * 2).collect::<Vec<_>>());
        assert!(peak.load(Ordering::SeqCst) <= 3, "peak {}", peak.load(Ordering::SeqCst));
        assert!(for_each_limited(&[] as &[u8], 4, |_| 0).is_empty());
        // limit 0 still runs everything (one worker)
        assert_eq!(for_each_limited(&[1, 2], 0, |x| x + 1), [2, 3]);
    }

    #[test]
    fn base_branch_choice() {
        let l = |v: &[(&str, &str)]| v.iter().map(|(r, s)| format!("{r}\0{s}\n")).collect::<String>();
        assert_eq!(pick_base(&l(&[("refs/heads/main", ""), ("refs/remotes/origin/HEAD", "refs/remotes/origin/develop")])).as_deref(), Some("origin/develop"));
        assert_eq!(pick_base(&l(&[("refs/remotes/up/HEAD", "refs/remotes/up/trunk"), ("refs/remotes/origin/main", "")])).as_deref(), Some("up/trunk"));
        assert_eq!(pick_base(&l(&[("refs/heads/main", ""), ("refs/remotes/origin/master", "")])).as_deref(), Some("origin/master"));
        assert_eq!(pick_base(&l(&[("refs/heads/master", ""), ("refs/remotes/fork/main", "")])).as_deref(), Some("fork/main"));
        assert_eq!(pick_base(&l(&[("refs/heads/master", "")])).as_deref(), Some("master"));
        assert_eq!(pick_base(""), None);
    }

    #[test]
    fn small_helpers() {
        let rs = ["origin".to_string(), "my".to_string(), "my/fork".to_string()];
        assert_eq!(split_remote(&rs, "origin/feature/x"), Some(("origin", "feature/x")));
        assert_eq!(split_remote(&rs, "my/fork/main"), Some(("my/fork", "main")));
        assert_eq!(split_remote(&rs, "my/main"), Some(("my", "main")));
        assert_eq!(split_remote(&rs, "origin/"), None);
        assert_eq!(split_remote(&rs, "originx/main"), None);
        assert_eq!(split_remote(&rs, "main"), None);
        assert_eq!((plural(0, "file"), plural(1, "file"), plural(2, "commit")), ("0 files".into(), "1 file".into(), "2 commits".into()));
        assert_eq!((short("0123456789abcdef"), short("abc"), short("")), ("01234567", "abc", ""));
    }

    #[test]
    fn workspace_fetch_and_pull_all() {
        let root = std::env::temp_dir().join(format!("stashwick-test-bulk-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let bare = root.join("remote.git");
        fs::create_dir_all(&bare).unwrap();
        sh(&bare, &["init", "-q", "--bare", "-b", "main"]);
        let url = bare.to_string_lossy().into_owned();
        let clone = |name: &str| {
            // core.autocrlf set at clone time, before the checkout (Windows runners default to true)
            sh(&root, &["clone", "-q", "-c", "core.autocrlf=false", &url, name]);
            let d = root.join(name);
            for (k, v) in [("user.name", "T"), ("user.email", "t@example.com"), ("commit.gpgsign", "false")] {
                sh(&d, &["config", k, v]);
            }
            d
        };
        let commit_file = |d: &Path, f: &str, text: &str| {
            fs::write(d.join(f), text).unwrap();
            sh(d, &["add", "--", f]);
            sh(d, &["commit", "-q", "-m", text]);
        };
        let head = |d: &Path| run_s(d, &["rev-parse", "HEAD"]).unwrap().trim().to_string();

        // the upstream history: main and a feature branch
        let seed = tmp_repo("bulk-seed");
        commit_file(&seed, "a.txt", "one\n");
        sh(&seed, &["remote", "add", "origin", &url]);
        sh(&seed, &["push", "-q", "origin", "main", "main:feature"]);

        let ff = clone("ff"); // fast-forwardable, with a linked worktree on `feature`
        let wt = root.join("ff-feature");
        sh(&ff, &["worktree", "add", "-q", "--track", "-b", "feature", &wt.to_string_lossy(), "origin/feature"]);
        let diverged = clone("diverged");
        commit_file(&diverged, "local.txt", "mine\n");
        let detached = clone("detached");
        sh(&detached, &["checkout", "-q", "--detach"]);
        let no_up = clone("noup");
        sh(&no_up, &["checkout", "-q", "-b", "local-only"]);
        let dirty = clone("dirty"); // a local edit to the file the upstream changes
        fs::write(dirty.join("a.txt"), "edited\n").unwrap();
        let merging = clone("merging");
        sh(&merging, &["checkout", "-q", "-b", "side"]);
        commit_file(&merging, "a.txt", "side\n");
        sh(&merging, &["checkout", "-q", "main"]);
        commit_file(&merging, "a.txt", "main\n");
        assert!(run(&merging, &["merge", "side"]).is_err());
        let no_remote = tmp_repo("bulk-noremote");
        commit_file(&no_remote, "x.txt", "x\n");
        let broken = clone("broken");
        sh(&broken, &["remote", "set-url", "origin", &root.join("missing.git").to_string_lossy()]);

        // new upstream commits on both branches
        commit_file(&seed, "a.txt", "two\n");
        sh(&seed, &["push", "-q", "origin", "main", "main:feature"]);
        let tip = head(&seed);

        let s = |p: &Path| p.to_string_lossy().into_owned();
        let paths: Vec<String> = [&ff, &diverged, &no_remote, &broken].iter().map(|p| s(p)).collect();
        let calls = Mutex::new(Vec::new());
        let res = fetch_all(&paths, |r| calls.lock().unwrap().push(r.path.clone()));
        let outcomes: Vec<&str> = res.iter().map(|r| r.outcome.as_str()).collect();
        assert_eq!(outcomes, ["fetched", "fetched", "skipped", "error"], "{res:?}");
        assert_eq!(res[2].message, "no remotes");
        assert_eq!(calls.lock().unwrap().len(), 4);
        // fetched, not merged
        assert_eq!(run_s(&ff, &["rev-parse", "origin/main"]).unwrap().trim(), tip);
        assert_ne!(head(&ff), tip);

        let group = |p: &Path, wts: &[&Path]| PullGroup { repo: s(p), worktrees: wts.iter().map(|w| s(w)).collect() };
        let groups = [
            group(&ff, &[&wt]),
            group(&diverged, &[]),
            group(&detached, &[]),
            group(&no_up, &[]),
            group(&dirty, &[]),
            group(&merging, &[]),
            group(&broken, &[]),
        ];
        let n = AtomicCount::default();
        let res = pull_all(&groups, |_| n.bump());
        let got: Vec<(&str, &str)> = res.iter().map(|r| (r.path.rsplit(['/', '\\']).next().unwrap(), r.outcome.as_str())).collect();
        assert_eq!(
            got,
            [
                ("ff", "updated"),
                ("ff-feature", "updated"),
                ("diverged", "skipped"),
                ("detached", "skipped"),
                ("noup", "skipped"),
                ("dirty", "error"),
                ("merging", "skipped"),
                ("broken", "error"),
            ],
            "{res:?}"
        );
        assert_eq!(n.get(), res.len());
        assert_eq!(head(&ff), tip);
        assert_eq!(head(&wt), tip);
        assert!(res[2].message.contains("needs merge or rebase"), "{}", res[2].message);
        assert_eq!(res[3].message, "detached HEAD");
        assert_eq!(res[4].message, "local-only: no upstream branch");
        assert!(res[5].message.contains("would be overwritten"), "{}", res[5].message);
        assert_eq!(res[6].message, "merge in progress");
        assert!(res[7].message.starts_with("fetch failed"), "{}", res[7].message);
        // nothing was stashed or reset
        assert_eq!(fs::read_to_string(dirty.join("a.txt")).unwrap(), "edited\n");
        assert!(run_s(&dirty, &["stash", "list"]).unwrap().is_empty());
        assert_ne!(head(&diverged), tip);

        // a second run: up to date (and the diverged one still waits)
        let again = pull_ff(&ff);
        assert_eq!(again.outcome, "up-to-date", "{again:?}");
        commit_file(&ff, "b.txt", "b\n");
        assert!(pull_ff(&ff).message.contains("1 commit to push"));

        // overview details
        let d = repo_details(&ff);
        assert_eq!(d.base.as_deref(), Some("origin/main"));
        assert!(d.last_commit > 0);
        assert_eq!(repo_details(&no_remote).base.as_deref(), Some("main"));
        assert_eq!(summary(&wt).upstream.as_deref(), Some("origin/feature"));

        for d in [&root, &seed, &no_remote] {
            fs::remove_dir_all(d).ok();
        }
    }

    #[derive(Default)]
    struct AtomicCount(std::sync::atomic::AtomicUsize);
    impl AtomicCount {
        fn bump(&self) {
            self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
        fn get(&self) -> usize {
            self.0.load(std::sync::atomic::Ordering::SeqCst)
        }
    }
}
