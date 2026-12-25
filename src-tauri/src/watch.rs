//! File watching: tells the frontend when a repository or worktree changed on disk, so edits from an
//! editor, a terminal or a coding agent show up without polling.
//!
//! Each watched checkout (a `Target`) covers its working tree, its git dir and, for a linked
//! worktree, the shared refs in the common dir. Raw events go through `classify` (pure, tested):
//! ignored, a working-tree change (status) or a ref change (HEAD, branches, tags: the log too).
//! They are coalesced per checkout, DEBOUNCE after the last event and at most MAX_DELAY after the
//! first, and handed to the `emit` callback (lib.rs turns it into a `repo-changed` event).
//!
//! Noise that never reaches the frontend:
//! - `.git/objects`, `.git/logs`, `*.lock` in the git dir, FETCH_HEAD, ORIG_HEAD and the like;
//! - top-level entries of the working tree that git ignores (one `git check-ignore` per checkout
//!   when it starts being watched or a folder appears at its top level), and folders like
//!   `node_modules` at any depth;
//! - changes only to ignored files deeper down (build output like `src-tauri/target`): before a
//!   working-tree-only notice goes out, one `git check-ignore` on its paths (`filter_ignored`); if
//!   git ignores them all it is dropped, and the ignored folders are remembered so later changes in
//!   them are dropped without asking git (until `.gitignore`, `info/exclude` or the index changes);
//! - other watched checkouts nested in the working tree (they report their own changes), and the
//!   repository's linked worktrees inside it, watched or not (`linked_inside`);
//! - changes made by Stashwick's own git operations (`own_op`): the frontend refreshes after them
//!   anyway. Read-only git calls don't write at all (GIT_OPTIONAL_LOCKS=0 in git/mod.rs), otherwise a
//!   status refresh could rewrite the index and trigger itself again.
//!
//! macOS (FSEvents) and Windows watch each tree recursively with one OS handle. Linux (inotify)
//! needs one watch per directory, so there each folder of the working tree is watched without
//! recursion, leaving out what git ignores at any depth (one `git ls-files --directory` per probe),
//! noise folders, symlinks and other watched checkouts (`tree_dirs`); a new folder that isn't
//! ignored has the checkout probed again. When a watch can't be added (inotify's limit), that
//! checkout is reported as failed and the frontend polls it instead.

use crate::git;
use crate::lock;
use notify::event::{AccessKind, AccessMode, MetadataKind, ModifyKind};
use notify::{EventKind, RecursiveMode, Watcher};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, LazyLock, Mutex, mpsc};
use std::time::{Duration, Instant};

/// Quiet time after the last event of a checkout before it is reported.
const DEBOUNCE: Duration = Duration::from_millis(400);
/// A checkout that keeps changing (a build, a long agent run) is still reported this often.
const MAX_DELAY: Duration = Duration::from_secs(2);
/// Events this soon after one of Stashwick's own operations ended are still its own.
const GRACE: Duration = Duration::from_millis(300);

/// Folder (or file) names skipped at any depth of a working tree: practically never tracked, and
/// busy during installs and test runs. (`target`, `dist`, `build` are tracked in some projects:
/// those are left to git's ignore rules, see `filter_ignored`.)
const NOISE: [&str; 7] = [".git", "node_modules", "__pycache__", ".pytest_cache", ".mypy_cache", ".ruff_cache", ".DS_Store"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Ignore,
    /// files or the index: the status (and summary) need a refresh
    WorkTree,
    /// HEAD or refs moved: also branches and the log
    Refs,
}

/// Where a checkout lives. Paths use `/` separators and have no trailing one (see `norm`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Layout {
    pub root: String,
    /// its own git dir (`.git`, or `<common>/worktrees/<name>` for a linked worktree)
    pub git_dir: String,
    /// the shared git dir (refs, packed-refs, config); equal to `git_dir` for a main checkout
    pub common_dir: String,
    /// top-level entries of the working tree that git ignores
    pub ignored: Vec<String>,
    /// folders at any depth found ignored by git since (see `filter_ignored`), at most IGNORED_DIRS_KEPT
    pub ignored_dirs: Vec<String>,
    /// other watched checkouts inside this working tree, relative to it
    pub nested: Vec<String>,
    /// the repository's linked worktrees inside this working tree, relative to it: left out like
    /// `nested`, also when they aren't watched (only the active checkout is, see store.svelte.ts)
    pub linked: Vec<String>,
}

/// Path with `/` separators and without a trailing one, so Windows paths compare like the others.
pub fn norm(p: &str) -> String {
    let s = p.replace('\\', "/");
    let t = s.trim_end_matches('/');
    if t.is_empty() { s } else { t.to_string() }
}

/// `path` relative to `base` ("" for `base` itself), or None when it is outside.
fn under<'a>(path: &'a str, base: &str) -> Option<&'a str> {
    let rest = path.strip_prefix(base)?;
    if rest.is_empty() { Some("") } else { rest.strip_prefix('/') }
}

/// What a change at `path` means for the checkout `l` (the watcher normalizes once, see classify_norm).
#[cfg(test)]
fn classify(l: &Layout, path: &str) -> Kind {
    classify_norm(l, &norm(path))
}

/// `classify` of a path already normalized (`norm`): the watcher asks for every checkout per event.
fn classify_norm(l: &Layout, p: &str) -> Kind {
    let main = l.git_dir == l.common_dir;
    if let Some(rel) = under(p, &l.git_dir) {
        return git_kind(rel, if main { Area::Main } else { Area::Own });
    }
    if !main && let Some(rel) = under(p, &l.common_dir) {
        return git_kind(rel, Area::Common);
    }
    match under(p, &l.root) {
        Some(rel) => tree_kind(rel, l),
        None => Kind::Ignore,
    }
}

#[derive(Clone, Copy)]
enum Area {
    /// the git dir of a main checkout
    Main,
    /// the per-worktree git dir of a linked worktree
    Own,
    /// the main checkout's git dir seen from a linked worktree: only the shared parts count
    Common,
}

fn git_kind(rel: &str, area: Area) -> Kind {
    use Kind::*;
    // git writes `<file>.lock` and renames it over the file: the rename is the change
    if rel.split('/').any(|c| c.ends_with(".lock")) {
        return Ignore;
    }
    let mut parts = rel.split('/');
    let first = parts.next().unwrap_or("");
    if matches!(area, Area::Common) && !matches!(first, "refs" | "packed-refs" | "config" | "info") {
        return Ignore;
    }
    match first {
        // the git dir itself appeared or went away
        "" => Refs,
        // config: upstreams and remotes
        "HEAD" | "refs" | "packed-refs" | "config" => Refs,
        // staged changes, info/exclude, and the merge / rebase / cherry-pick state for the banner
        "index" | "info" | "MERGE_HEAD" | "CHERRY_PICK_HEAD" | "REVERT_HEAD" | "rebase-merge" | "rebase-apply" | "sequencer" => WorkTree,
        f if f == git::SQUASH_MARKER => WorkTree,
        // a main checkout lists its linked worktrees: added, removed, locked or moved
        "worktrees" if matches!(area, Area::Main) => match parts.collect::<Vec<_>>().as_slice() {
            [] | [_] | [_, "gitdir" | "locked"] => Refs,
            _ => Ignore,
        },
        // objects, logs, FETCH_HEAD, ORIG_HEAD, COMMIT_EDITMSG, hooks…
        _ => Ignore,
    }
}

fn tree_kind(rel: &str, l: &Layout) -> Kind {
    if rel.is_empty() {
        return Kind::WorkTree;
    }
    let first = rel.split('/').next().unwrap_or("");
    if l.ignored.iter().any(|i| i == first)
        || l.ignored_dirs.iter().any(|d| under(rel, d).is_some())
        || l.nested.iter().any(|n| under(rel, n).is_some())
        || rel.split('/').any(|c| NOISE.contains(&c))
    {
        return Kind::Ignore;
    }
    Kind::WorkTree
}

/// Event kinds that can change what git reports. Opening and reading files (inotify reports
/// those) must not count: every status refresh reads the index and the files.
pub fn relevant(kind: &EventKind) -> bool {
    match kind {
        EventKind::Access(AccessKind::Close(AccessMode::Write)) => true,
        EventKind::Access(_) | EventKind::Other => false,
        EventKind::Modify(ModifyKind::Metadata(MetadataKind::AccessTime)) => false,
        _ => true,
    }
}

/// A path to watch, with or without the folders below it.
#[derive(Debug, Clone, PartialEq)]
struct WatchPath {
    path: String,
    recursive: bool,
}

impl WatchPath {
    fn new(path: impl Into<String>, recursive: bool) -> Self {
        WatchPath { path: path.into(), recursive }
    }
}

/// Paths to watch for a checkout. `dirs`: on Linux every folder of the working tree to watch
/// (relative, see `tree_dirs`), each without recursion; unused elsewhere.
fn specs(l: &Layout, dirs: &[String], linux: bool) -> Vec<WatchPath> {
    let main = l.git_dir == l.common_dir;
    let mut v = Vec::new();
    if !linux {
        v.push(WatchPath::new(&l.root, true));
        for d in [&l.git_dir, &l.common_dir] {
            if under(d, &l.root).is_none() {
                v.push(WatchPath::new(d, true));
            }
        }
        return v;
    }
    v.push(WatchPath::new(&l.root, false));
    for d in dirs {
        // another watched checkout (and what is inside it) watches itself
        if !l.nested.iter().any(|n| under(d, n).is_some()) {
            v.push(WatchPath::new(format!("{}/{d}", l.root), false));
        }
    }
    v.push(WatchPath::new(&l.git_dir, false));
    if !main {
        v.push(WatchPath::new(&l.common_dir, false));
    } else if Path::new(&l.git_dir).join("worktrees").is_dir() {
        v.push(WatchPath::new(format!("{}/worktrees", l.git_dir), false));
    }
    v.push(WatchPath::new(format!("{}/refs", l.common_dir), true));
    v
}

/// Every checkout's watch paths merged into path → recursive: one entry per path (recursive wins),
/// and nothing that a recursive watch already covers.
fn union<'a>(all: impl Iterator<Item = &'a Vec<WatchPath>>) -> HashMap<String, bool> {
    let mut m: HashMap<String, bool> = HashMap::new();
    for w in all.flatten() {
        *m.entry(w.path.clone()).or_insert(w.recursive) |= w.recursive;
    }
    let rec: Vec<String> = m.iter().filter(|(_, r)| **r).map(|(p, _)| p.clone()).collect();
    m.retain(|p, _| !rec.iter().any(|r| r != p && under(p, r).is_some()));
    m
}

/// Canonical form of a path for watching and comparing with event paths (FSEvents reports
/// resolved paths, e.g. /private/var for /var). Windows: without the `\\?\` prefix.
fn canon(p: &str) -> String {
    let c = std::fs::canonicalize(p).map(|c| c.to_string_lossy().into_owned()).unwrap_or_else(|_| p.to_string());
    #[cfg(windows)]
    let c = match c.strip_prefix(r"\\?\") {
        Some(rest) if rest.as_bytes().get(1) == Some(&b':') => rest.to_string(),
        _ => c.clone(),
    };
    norm(&c)
}

/// Linux: the folders of a working tree to watch, relative to `root`: the top-level folders `top`
/// (git doesn't ignore them) and every folder below them except noise (`NOISE`), symlinks and the
/// folders git ignores (`ignored`, relative, from `git ls-files --directory`). Other watched
/// checkouts are left out later, in `specs`.
fn tree_dirs(root: &str, top: &[String], ignored: &HashSet<String>) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack: Vec<String> = top.to_vec();
    while let Some(rel) = stack.pop() {
        if ignored.contains(&rel) {
            continue;
        }
        let Ok(entries) = std::fs::read_dir(format!("{root}/{rel}")) else { continue };
        for e in entries.flatten() {
            // file_type doesn't follow symlinks: a link to a folder isn't walked (it may lead
            // anywhere, a package store or back up the tree)
            if !e.file_type().is_ok_and(|t| t.is_dir()) {
                continue;
            }
            let name = e.file_name().to_string_lossy().into_owned();
            if !NOISE.contains(&name.as_str()) {
                stack.push(format!("{rel}/{name}"));
            }
        }
        out.push(rel);
    }
    out.sort();
    out
}

/// The folders git ignores in the working tree at `root`, at any depth (relative, no trailing `/`):
/// `ls-files --directory` names an ignored folder once instead of its files, and a folder holding
/// tracked files isn't one.
fn ignored_folders(root: &str) -> git::R<HashSet<String>> {
    let raw = git::run(Path::new(root), &["ls-files", "-z", "--others", "--ignored", "--exclude-standard", "--directory"])?;
    Ok(raw.split(|b| *b == 0).filter_map(|s| String::from_utf8_lossy(s).strip_suffix('/').map(str::to_string)).collect())
}

/// The linked worktrees of `l`'s repository inside its working tree (relative), read from
/// `<common>/worktrees/*/gitdir` (the path of the worktree's `.git` file, absolute or relative to
/// that folder) without running git.
fn linked_inside(l: &Layout) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(Path::new(&l.common_dir).join("worktrees")) else {
        return Vec::new();
    };
    let mut out: Vec<String> = entries
        .flatten()
        .filter_map(|e| {
            let gitdir = std::fs::read_to_string(e.path().join("gitdir")).ok()?;
            let dot_git = e.path().join(gitdir.trim());
            let root = canon(&dot_git.parent()?.to_string_lossy());
            under(&root, &l.root).filter(|rel| !rel.is_empty()).map(str::to_string)
        })
        .collect();
    out.sort();
    out
}

/// A checkout's layout and the folders to watch on Linux (its top-level folders that git doesn't
/// ignore elsewhere).
fn probe(key: &str) -> git::R<(Layout, Vec<String>)> {
    let repo = Path::new(key);
    // not `--path-format=absolute`, which needs git 2.31: the common dir may be relative to `repo`
    let out = git::run_s(repo, &["rev-parse", "--show-toplevel", "--absolute-git-dir", "--git-common-dir"])?;
    let mut lines = out.lines();
    let (Some(top), Some(gd), Some(common)) = (lines.next(), lines.next(), lines.next()) else {
        return Err(msg!("watch.notWorkingTree", path = key));
    };
    let common = repo.join(common).to_string_lossy().into_owned();
    let mut l = Layout { root: canon(top), git_dir: canon(gd), common_dir: canon(&common), ..Default::default() };
    // top-level entries, folders with a trailing `/` so patterns like `dist/` match
    let mut names: Vec<(String, bool)> = Vec::new();
    for e in std::fs::read_dir(&l.root).map_err(|e| format!("{}: {e}", l.root))?.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name != ".git" {
            names.push((name, e.file_type().is_ok_and(|t| t.is_dir())));
        }
    }
    let queries: Vec<String> = names.iter().map(|(n, d)| format!("{n}{}", if *d { "/" } else { "" })).collect();
    let ignored: HashSet<String> = git::check_ignore(repo, &queries)?.into_iter().map(|s| s.trim_end_matches('/').to_string()).collect();
    let mut dirs: Vec<String> = names.iter().filter(|(n, d)| *d && !ignored.contains(n)).map(|(n, _)| n.clone()).collect();
    l.linked = linked_inside(&l);
    if cfg!(target_os = "linux") {
        let mut skip = ignored_folders(&l.root)?;
        skip.extend(l.linked.iter().cloned());
        dirs = tree_dirs(&l.root, &dirs, &skip);
    }
    l.ignored = ignored.into_iter().collect();
    l.ignored.sort();
    Ok((l, dirs))
}

// ───────── Stashwick's own operations ─────────

/// Stashwick's own operations on one checkout.
struct OwnState {
    /// how many are running
    running: usize,
    /// when the last one ended
    last_ended: Instant,
}

static OWN: LazyLock<Mutex<HashMap<String, OwnState>>> = LazyLock::new(Default::default);

/// Marks a git operation of Stashwick's own on `repo` while it is alive: changes it makes are not
/// reported (the frontend refreshes after every operation).
pub struct OwnOp(String);

pub fn own_op(repo: &str) -> OwnOp {
    let k = norm(repo);
    lock(&OWN).entry(k.clone()).or_insert(OwnState { running: 0, last_ended: Instant::now() }).running += 1;
    OwnOp(k)
}

impl Drop for OwnOp {
    fn drop(&mut self) {
        if let Some(s) = lock(&OWN).get_mut(&self.0) {
            s.running -= 1;
            s.last_ended = Instant::now();
        }
    }
}

/// The checkouts (normalized keys) an operation of Stashwick's own was running on when an event
/// arrived at `at`: one look at OWN per event, usually finding none.
fn own_busy_at(at: Instant) -> HashSet<String> {
    lock(&OWN).iter().filter(|(_, s)| s.running > 0 || at < s.last_ended + GRACE).map(|(k, _)| k.clone()).collect()
}

// ───────── the watcher ─────────

/// What the watcher reports.
#[derive(Debug, Clone, PartialEq)]
pub enum Notice {
    /// `path` (as passed to `sync`) changed; `refs`: HEAD or refs moved, not only files; `files`:
    /// the working tree files that changed (relative), None when something else changed too (the
    /// index, HEAD…) or more than PATHS_KEPT, so views showing other files can skip a reload
    Changed { path: String, refs: bool, files: Option<Vec<String>> },
    /// `path` can't be watched (any more); the frontend polls it instead
    Failed(Failed),
}

#[derive(Serialize, Debug, Clone, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, rename = "WatchFailure"))]
pub struct Failed {
    pub path: String,
    pub error: String,
}

struct Target {
    /// the path as the frontend knows it
    key: String,
    layout: Layout,
    dirs: Vec<String>,
    specs: Vec<WatchPath>,
}

struct Inner {
    watcher: Option<notify::RecommendedWatcher>,
    /// why the OS watcher could not be created
    error: Option<String>,
    targets: Vec<Target>,
    /// what is being watched now: path → recursive
    watched: HashMap<String, bool>,
}

struct Shared {
    inner: Mutex<Inner>,
    /// one sync or re-probe at a time (they run git outside `inner`)
    sync: Mutex<()>,
    emit: Box<dyn Fn(Notice) + Send + Sync>,
}

enum Msg {
    /// an event and when the OS delivered it
    Fs(notify::Result<notify::Event>, Instant),
    Stop,
}

pub struct Watch {
    shared: Arc<Shared>,
    tx: mpsc::Sender<Msg>,
}

impl Drop for Watch {
    fn drop(&mut self) {
        let _ = self.tx.send(Msg::Stop);
    }
}

impl Watch {
    pub fn new(emit: impl Fn(Notice) + Send + Sync + 'static) -> Watch {
        let (tx, rx) = mpsc::channel();
        let fs_tx = tx.clone();
        let (watcher, error) = match notify::recommended_watcher(move |res| {
            let _ = fs_tx.send(Msg::Fs(res, Instant::now()));
        }) {
            Ok(w) => (Some(w), None),
            Err(e) => (None, Some(e.to_string())),
        };
        let shared = Arc::new(Shared {
            inner: Mutex::new(Inner { watcher, error, targets: Vec::new(), watched: HashMap::new() }),
            sync: Mutex::new(()),
            emit: Box::new(emit),
        });
        let s = shared.clone();
        std::thread::Builder::new().name("watch".into()).spawn(move || worker(s, rx)).expect("watch thread");
        Watch { shared, tx }
    }

    /// Watch exactly these checkouts. New ones are probed (git rev-parse + check-ignore), the
    /// others are kept as they are. Returns the ones that can't be watched; a later sync retries them.
    pub fn sync(&self, keys: &[String]) -> Vec<Failed> {
        let _s = lock(&self.shared.sync);
        let mut want: Vec<String> = Vec::new();
        for k in keys {
            if !want.iter().any(|w| norm(w) == norm(k)) {
                want.push(k.clone());
            }
        }
        let (have, error): (HashSet<String>, Option<String>) = {
            let i = lock(&self.shared.inner);
            (i.targets.iter().map(|t| t.key.clone()).collect(), i.error.clone())
        };
        if let Some(e) = error {
            return want.into_iter().map(|path| Failed { path, error: e.clone() }).collect();
        }
        let fresh: Vec<String> = want.iter().filter(|k| !have.contains(*k)).cloned().collect();
        let probed = git::for_each_limited(&fresh, git::BULK_LIMIT, |k| probe(k));
        let mut failed = Vec::new();
        let mut i = lock(&self.shared.inner);
        i.targets.retain(|t| want.contains(&t.key));
        for (key, r) in fresh.into_iter().zip(probed) {
            match r {
                Ok((layout, dirs)) => i.targets.push(Target { key, layout, dirs, specs: Vec::new() }),
                Err(error) => failed.push(Failed { path: key, error }),
            }
        }
        failed.extend(apply(&mut i));
        failed
    }

    /// Stop watching one checkout right away (before Stashwick removes or moves it: Windows
    /// keeps a handle on watched folders). It is watched again if a later sync still lists it.
    pub fn forget(&self, path: &str) {
        let _s = lock(&self.shared.sync);
        let mut i = lock(&self.shared.inner);
        let root = canon(path);
        i.targets.retain(|t| t.layout.root != root && norm(&t.key) != norm(path));
        let failed = apply(&mut i);
        drop(i);
        report_failed(&self.shared, failed);
    }
}

/// Recompute every checkout's watch paths and make the OS watcher match. Checkouts whose paths
/// can't be watched are dropped and returned.
fn apply(i: &mut Inner) -> Vec<Failed> {
    let linux = cfg!(target_os = "linux");
    let mut failed = Vec::new();
    // Dropping a checkout whose paths failed changes the others' `nested` (a checkout inside
    // another is no longer left out of it), so their paths change too: recompute and watch again
    // until every remaining path is watched.
    loop {
        let roots: Vec<String> = i.targets.iter().map(|t| t.layout.root.clone()).collect();
        for t in &mut i.targets {
            let mut nested: Vec<String> =
                roots.iter().filter_map(|r| under(r, &t.layout.root).filter(|rel| !rel.is_empty()).map(str::to_string)).collect();
            nested.extend(t.layout.linked.iter().filter(|w| !nested.contains(w)).cloned().collect::<Vec<_>>());
            t.layout.nested = nested;
            t.specs = specs(&t.layout, &t.dirs, linux);
        }
        let want = union(i.targets.iter().map(|t| &t.specs));
        // nothing to change: leave the OS watcher alone (FSEvents restarts its stream on any change)
        if want == i.watched {
            return failed;
        }
        let Some(w) = i.watcher.as_mut() else { return failed };
        let mut bad: Vec<(String, String)> = Vec::new();
        {
            let mut paths = w.paths_mut();
            for (p, r) in &i.watched {
                if want.get(p) != Some(r) {
                    let _ = paths.remove(Path::new(p));
                }
            }
            let mut now = HashMap::new();
            for (p, r) in &want {
                if i.watched.get(p) == Some(r) {
                    now.insert(p.clone(), *r);
                    continue;
                }
                let mode = if *r { RecursiveMode::Recursive } else { RecursiveMode::NonRecursive };
                match paths.add(Path::new(p), mode) {
                    Ok(()) => {
                        now.insert(p.clone(), *r);
                    }
                    // gone meanwhile (a removed worktree); the next sync drops it
                    Err(e) if matches!(e.kind, notify::ErrorKind::PathNotFound) => {}
                    Err(e) => bad.push((p.clone(), e.to_string())),
                }
            }
            if let Err(e) = paths.commit() {
                // the OS watcher didn't start: nothing is watched
                failed.extend(i.targets.drain(..).map(|t| Failed { path: t.key, error: e.to_string() }));
                i.watched.clear();
                return failed;
            }
            i.watched = now;
        }
        if bad.is_empty() {
            return failed;
        }
        for (p, error) in bad {
            // inotify may have added part of a recursive watch before it failed
            let _ = w.unwatch(Path::new(&p));
            i.targets.retain(|t| {
                let hit = t.specs.iter().any(|s| s.path == p);
                if hit {
                    failed.push(Failed { path: t.key.clone(), error: error.clone() });
                }
                !hit
            });
        }
    }
}

/// Changed working-tree paths kept per pending notice, and remembered ignored folders per checkout.
const PATHS_KEPT: usize = 200;
const IGNORED_DIRS_KEPT: usize = 64;

/// A working-tree file's path relative to the root: not the root itself, nothing in the git dirs.
fn tree_path<'a>(l: &Layout, p: &'a str) -> Option<&'a str> {
    if under(p, &l.git_dir).is_some() || under(p, &l.common_dir).is_some() {
        return None;
    }
    under(p, &l.root).filter(|r| !r.is_empty())
}

struct Pending {
    first: Instant,
    last: Instant,
    refs: bool,
    /// the working-tree files that changed (relative to the root), at most PATHS_KEPT: when git
    /// ignores them all, nothing is reported (see `filter_ignored`)
    paths: HashSet<String>,
    /// something else changed too (the index, the root folder, HEAD…) or more paths than kept
    other: bool,
    /// folders that appeared at the top of the working tree (or `worktrees`, `worktrees/<name>` in
    /// the git dir): the checkout is probed again and they get a watch if needed
    created: Vec<String>,
}

impl Pending {
    fn new(now: Instant) -> Self {
        Pending { first: now, last: now, refs: false, paths: HashSet::new(), other: false, created: Vec::new() }
    }

    /// One more change at `now`: `refs` when HEAD or refs moved; `file` the working-tree file it
    /// concerns, None for anything else.
    fn add(&mut self, now: Instant, refs: bool, file: Option<&str>) {
        self.last = now;
        self.refs |= refs;
        match file {
            Some(f) if self.paths.len() < PATHS_KEPT || self.paths.contains(f) => {
                self.paths.insert(f.to_string());
            }
            _ => self.other = true,
        }
    }
}

fn worker(shared: Arc<Shared>, rx: mpsc::Receiver<Msg>) {
    let mut pending: HashMap<String, Pending> = HashMap::new();
    loop {
        let due = |p: &Pending| (p.last + DEBOUNCE).min(p.first + MAX_DELAY);
        let msg = match pending.values().map(due).min() {
            Some(t) => rx.recv_timeout(t.saturating_duration_since(Instant::now())),
            None => rx.recv().map_err(|_| mpsc::RecvTimeoutError::Disconnected),
        };
        match msg {
            Ok(Msg::Stop) | Err(mpsc::RecvTimeoutError::Disconnected) => return,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Ok(Msg::Fs(Ok(ev), at)) => note(&shared, &ev, at, &mut pending),
            Ok(Msg::Fs(Err(e), _)) => watch_error(&shared, e),
        }
        let now = Instant::now();
        let ready: Vec<String> = pending.iter().filter(|(_, p)| due(p) <= now).map(|(k, _)| k.clone()).collect();
        for key in ready {
            let Some(p) = pending.remove(&key) else { continue };
            if !p.created.is_empty() {
                reprobe(&shared, &key, &p.created);
            }
            // only when the notice could be dropped: git is asked on this thread, which every other
            // checkout's notices wait for. A new folder is among `paths` too: one git ignores
            // (build output appearing) is dropped like its files would be.
            let due_anyway = p.other || p.refs;
            if !due_anyway && !p.paths.is_empty() && filter_ignored(&shared, &key, &p.paths) {
                continue;
            }
            let files = (!p.other && !p.refs).then(|| {
                let mut f: Vec<String> = p.paths.into_iter().collect();
                f.sort();
                f
            });
            (shared.emit)(Notice::Changed { path: key, refs: p.refs, files });
        }
    }
}

/// Classify one raw event for every checkout and add it to the pending changes.
fn note(shared: &Shared, ev: &notify::Event, at: Instant, pending: &mut HashMap<String, Pending>) {
    let rescan = ev.need_rescan();
    // before taking the lock: inotify reports every file git opens
    if !rescan && !relevant(&ev.kind) {
        return;
    }
    let now = Instant::now();
    let mut i = lock(&shared.inner);
    if rescan {
        // the OS dropped events (queue overflow): everything may have changed
        for t in &mut i.targets {
            t.layout.ignored_dirs.clear();
            pending.entry(t.key.clone()).or_insert_with(|| Pending::new(now)).add(now, true, None);
        }
        return;
    }
    // a checkout busy with an operation of Stashwick's own, and the ones sharing its refs
    let own = own_busy_at(at);
    let busy: HashSet<String> = if own.is_empty() {
        HashSet::new()
    } else {
        i.targets.iter().filter(|t| own.contains(&norm(&t.key))).map(|t| t.layout.common_dir.clone()).collect()
    };
    let created_or_renamed = matches!(ev.kind, EventKind::Create(_) | EventKind::Modify(ModifyKind::Name(_)));
    // Windows reports a folder as modified when something inside it changes; that change has its
    // own event, so a folder's own modification says nothing (and would defeat filter_ignored)
    let modified = matches!(ev.kind, EventKind::Modify(k) if !matches!(k, ModifyKind::Name(_)));
    for path in &ev.paths {
        if modified && path.is_dir() {
            continue;
        }
        let p = norm(&path.to_string_lossy());
        for t in &mut i.targets {
            if changes_ignores(&t.layout, &p) {
                t.layout.ignored_dirs.clear();
            }
            let kind = classify_norm(&t.layout, &p);
            if kind == Kind::Ignore || busy.contains(&t.layout.common_dir) {
                continue;
            }
            let is_top_entry = under(&p, &t.layout.root).is_some_and(|r| !r.is_empty() && !r.contains('/'));
            // `worktrees/<name>` too: a new linked worktree may be inside this working tree (`linked`)
            let is_worktree_entry = under(&p, &t.layout.git_dir)
                .is_some_and(|r| r == "worktrees" || r.strip_prefix("worktrees/").is_some_and(|n| !n.contains('/')));
            let file = if kind == Kind::WorkTree { tree_path(&t.layout, &p) } else { None };
            // Linux watches each folder on its own: a new one anywhere needs a watch (when git
            // doesn't ignore it); elsewhere only the top level matters (its ignored entries)
            let probe_again = is_top_entry || is_worktree_entry || (cfg!(target_os = "linux") && file.is_some());
            let new_dir = created_or_renamed && probe_again && path.is_dir();
            let entry = pending.entry(t.key.clone()).or_insert_with(|| Pending::new(now));
            entry.add(now, kind == Kind::Refs, file);
            if new_dir {
                entry.created.push(p.clone());
            }
        }
    }
}

/// Can a change at `p` change what git ignores in the checkout, or which files it tracks
/// (a `git add -f` in a remembered ignored folder)? Then the remembered folders are dropped.
fn changes_ignores(l: &Layout, p: &str) -> bool {
    p.ends_with("/.gitignore") || under(p, &l.common_dir) == Some("info/exclude") || under(p, &l.git_dir) == Some("index")
}

/// Ask git which of a checkout's changed `paths` it ignores; the ignored folders found are
/// remembered (`Layout::ignored_dirs`), so later changes in them are dropped right away.
/// True when git ignores every one of them.
fn filter_ignored(shared: &Shared, key: &str, paths: &HashSet<String>) -> bool {
    let Some(root) = lock(&shared.inner).targets.iter().find(|t| t.key == key).map(|t| t.layout.root.clone()) else {
        return false;
    };
    let Ok(ignored) = git::check_ignore(Path::new(&root), &ignore_queries(paths)) else {
        return false;
    };
    let (all, dirs) = judge_ignored(paths, &ignored);
    if !dirs.is_empty()
        && let Some(t) = lock(&shared.inner).targets.iter_mut().find(|t| t.key == key)
    {
        remember_dirs(&mut t.layout.ignored_dirs, dirs);
    }
    all
}

/// What to ask `git check-ignore` about `paths`: each path and each folder above it (with a
/// trailing `/` so patterns like `target/` match).
fn ignore_queries(paths: &HashSet<String>) -> Vec<String> {
    let mut q: Vec<String> = paths.iter().flat_map(|p| folders(p).map(|d| format!("{d}/")).chain([p.clone()])).collect();
    q.sort();
    q.dedup();
    q
}

/// The folders above `p` (relative), outermost first: `a/b/c` gives `a`, `a/b`.
fn folders(p: &str) -> impl Iterator<Item = &str> {
    p.match_indices('/').map(move |(i, _)| &p[..i])
}

/// From check-ignore's answer (`ignored`, to `ignore_queries`): are all `paths` ignored, and the
/// outermost ignored folder above each. Git doesn't report tracked files, nor folders holding any,
/// so neither is dropped.
fn judge_ignored(paths: &HashSet<String>, ignored: &HashSet<String>) -> (bool, Vec<String>) {
    let all = paths.iter().all(|p| ignored.contains(p));
    let mut dirs: Vec<String> = Vec::new();
    for p in paths {
        if let Some(d) = folders(p).find(|d| ignored.contains(&format!("{d}/")))
            && !dirs.iter().any(|x| x == d)
        {
            dirs.push(d.to_string());
        }
    }
    dirs.sort();
    (all, dirs)
}

/// Add ignored folders to a checkout's remembered ones: no folder inside another, at most IGNORED_DIRS_KEPT.
fn remember_dirs(kept: &mut Vec<String>, dirs: Vec<String>) {
    for d in dirs {
        if kept.iter().any(|k| under(&d, k).is_some()) {
            continue;
        }
        kept.retain(|k| under(k, &d).is_none());
        if kept.len() < IGNORED_DIRS_KEPT {
            kept.push(d);
        }
    }
}

/// Probe a checkout again (its ignored entries and top-level folders changed) and update the watches.
fn reprobe(shared: &Shared, key: &str, created: &[String]) {
    let _s = lock(&shared.sync);
    if !lock(&shared.inner).targets.iter().any(|t| t.key == key) {
        return;
    }
    let r = probe(key);
    let mut i = lock(&shared.inner);
    let failed = match r {
        Ok((layout, dirs)) => {
            if let Some(t) = i.targets.iter_mut().find(|t| t.key == key) {
                t.layout = layout;
                t.dirs = dirs;
            }
            // a folder deleted and created again: its old watch went with it, add it again
            for c in created {
                i.watched.remove(c);
            }
            apply(&mut i)
        }
        // gone (removed worktree): the next sync drops it; keep the old watches meanwhile
        Err(_) => Vec::new(),
    };
    drop(i);
    report_failed(shared, failed);
}

/// An error from the OS watcher, e.g. inotify's limit reached while adding a new folder: the
/// checkouts it concerns are dropped and reported.
fn watch_error(shared: &Shared, e: notify::Error) {
    let _s = lock(&shared.sync);
    let mut i = lock(&shared.inner);
    let paths: Vec<String> = e.paths.iter().map(|p| norm(&p.to_string_lossy())).collect();
    let mut failed = Vec::new();
    i.targets.retain(|t| {
        let l = &t.layout;
        let hit = paths.iter().any(|p| [&l.root, &l.git_dir, &l.common_dir].iter().any(|b| under(p, b).is_some()));
        if hit {
            failed.push(Failed { path: t.key.clone(), error: e.to_string() });
        }
        !hit
    });
    if failed.is_empty() {
        return;
    }
    failed.extend(apply(&mut i));
    drop(i);
    report_failed(shared, failed);
}

/// Report checkouts that can no longer be watched. Called without `inner` (`emit` runs the app's
/// code) but still holding `sync`, so no sync can watch a checkout again before its failure is out.
fn report_failed(shared: &Shared, failed: Vec<Failed>) {
    for f in failed {
        (shared.emit)(Notice::Failed(f));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::test_util::{sh, tmp_repo};
    use notify::event::CreateKind;
    use std::fs;

    fn main_layout() -> Layout {
        Layout {
            root: "/r".into(),
            git_dir: "/r/.git".into(),
            common_dir: "/r/.git".into(),
            ignored: vec!["node_modules".into(), "target".into(), ".env".into()],
            ignored_dirs: vec!["src-tauri/target".into(), "packages/x/dist".into()],
            nested: vec![".worktrees/a".into()],
            linked: vec![],
        }
    }

    #[test]
    fn classify_main_checkout() {
        use Kind::*;
        let l = main_layout();
        for (p, want) in [
            ("/r/src/main.rs", WorkTree),
            ("/r/README.md", WorkTree),
            ("/r", WorkTree),
            // lock files in the working tree are ordinary (tracked) files
            ("/r/Cargo.lock", WorkTree),
            ("/r/.git/objects/ab/cdef0123", Ignore),
            ("/r/.git/objects/pack/pack-1.pack", Ignore),
            ("/r/.git/logs/HEAD", Ignore),
            ("/r/.git/logs/refs/heads/main", Ignore),
            ("/r/.git/index.lock", Ignore),
            ("/r/.git/HEAD.lock", Ignore),
            ("/r/.git/refs/heads/main.lock", Ignore),
            ("/r/.git/packed-refs.lock", Ignore),
            ("/r/.git/index", WorkTree),
            ("/r/.git/info/exclude", WorkTree),
            ("/r/.git/MERGE_HEAD", WorkTree),
            ("/r/.git/rebase-merge/msgnum", WorkTree),
            ("/r/.git/stashwick-squash", WorkTree),
            ("/r/.git/HEAD", Refs),
            ("/r/.git/packed-refs", Refs),
            ("/r/.git/config", Refs),
            ("/r/.git/refs/heads/feature/deep/name", Refs),
            ("/r/.git/refs/remotes/origin/main", Refs),
            ("/r/.git/refs/stash", Refs),
            ("/r/.git", Refs),
            ("/r/.git/FETCH_HEAD", Ignore),
            ("/r/.git/ORIG_HEAD", Ignore),
            ("/r/.git/COMMIT_EDITMSG", Ignore),
            ("/r/.git/index.stash.123", Ignore),
            ("/r/.git/hooks/pre-commit", Ignore),
            // linked worktrees: added, removed, locked; their own HEAD/index are theirs
            ("/r/.git/worktrees", Refs),
            ("/r/.git/worktrees/a", Refs),
            ("/r/.git/worktrees/a/locked", Refs),
            ("/r/.git/worktrees/a/HEAD", Ignore),
            ("/r/.git/worktrees/a/index", Ignore),
            ("/r/.git/worktrees/a/logs/HEAD", Ignore),
            // ignored top-level entries, noise at any depth, nested checkouts
            ("/r/node_modules/x/index.js", Ignore),
            ("/r/target/debug/app", Ignore),
            ("/r/target", Ignore),
            ("/r/.env", Ignore),
            ("/r/packages/p/node_modules/x.js", Ignore),
            ("/r/src/__pycache__/a.pyc", Ignore),
            ("/r/vendor/lib/.git/index", Ignore),
            ("/r/.worktrees/a/src/x.rs", Ignore),
            ("/r/.worktrees/a", Ignore),
            ("/r/.worktrees/b.txt", WorkTree),
            ("/r/.worktrees/ab/x", WorkTree),
            ("/r/src/target/x", WorkTree),
            // ignored folders found deeper down
            ("/r/src-tauri/target/debug/build/x.o", Ignore),
            ("/r/src-tauri/target", Ignore),
            ("/r/packages/x/dist/a.js", Ignore),
            ("/r/src-tauri/targets/x", WorkTree),
            ("/r/src-tauri/src/main.rs", WorkTree),
            ("/r/packages/x/src/a.ts", WorkTree),
            // outside, or only sharing a prefix
            ("/other/x", Ignore),
            ("/rr/x", Ignore),
            ("/r.git/HEAD", Ignore),
        ] {
            assert_eq!(classify(&l, p), want, "{p}");
        }
    }

    #[test]
    fn classify_linked_worktree() {
        use Kind::*;
        let l = Layout { root: "/wt/a".into(), git_dir: "/r/.git/worktrees/a".into(), common_dir: "/r/.git".into(), ..Default::default() };
        for (p, want) in [
            ("/r/.git/worktrees/a/HEAD", Refs),
            ("/r/.git/worktrees/a/index", WorkTree),
            ("/r/.git/worktrees/a/index.lock", Ignore),
            ("/r/.git/worktrees/a/MERGE_HEAD", WorkTree),
            ("/r/.git/worktrees/a/rebase-merge/done", WorkTree),
            ("/r/.git/worktrees/a/logs/HEAD", Ignore),
            ("/r/.git/worktrees/a/ORIG_HEAD", Ignore),
            ("/r/.git/worktrees/a/gitdir", Ignore),
            // shared refs count, the main checkout's own files don't
            ("/r/.git/refs/heads/x", Refs),
            ("/r/.git/refs/heads/x.lock", Ignore),
            ("/r/.git/packed-refs", Refs),
            ("/r/.git/config", Refs),
            ("/r/.git/HEAD", Ignore),
            ("/r/.git/index", Ignore),
            ("/r/.git/MERGE_HEAD", Ignore),
            ("/r/.git/objects/ab/cd", Ignore),
            ("/r/.git/logs/refs/heads/x", Ignore),
            ("/r/.git/worktrees/b/HEAD", Ignore),
            ("/r/.git/worktrees/ab/HEAD", Ignore),
            ("/r/.git", Ignore),
            ("/r/src/main.rs", Ignore),
            // its working tree; `.git` there is the gitfile
            ("/wt/a/src/x.rs", WorkTree),
            ("/wt/a/.git", Ignore),
            ("/wt/ab/x", Ignore),
        ] {
            assert_eq!(classify(&l, p), want, "{p}");
        }
    }

    #[test]
    fn classify_windows_paths() {
        use Kind::*;
        let l = Layout {
            root: norm(r"C:\src\repo\"),
            git_dir: norm(r"C:\src\repo\.git"),
            common_dir: norm(r"C:\src\repo\.git"),
            ignored: vec!["dist".into()],
            ..Default::default()
        };
        assert_eq!(l.root, "C:/src/repo");
        for (p, want) in [
            (r"C:\src\repo\src\main.rs", WorkTree),
            (r"C:\src\repo\.git\objects\ab\cdef", Ignore),
            (r"C:\src\repo\.git\index.lock", Ignore),
            (r"C:\src\repo\.git\index", WorkTree),
            (r"C:\src\repo\.git\refs\heads\main", Refs),
            (r"C:\src\repo\dist\app.js", Ignore),
            ("C:/src/repo/.git/HEAD", Refs),
            (r"C:\src\repo2\x", Ignore),
        ] {
            assert_eq!(classify(&l, p), want, "{p}");
        }
    }

    #[test]
    fn filter_ignored_paths() {
        let set = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<HashSet<String>>();
        let paths = set(&["src-tauri/target/debug/a.o", "src-tauri/target/debug/b.o", "web/.next/cache/x", "top.log"]);
        assert_eq!(
            ignore_queries(&paths),
            [
                "src-tauri/",
                "src-tauri/target/",
                "src-tauri/target/debug/",
                "src-tauri/target/debug/a.o",
                "src-tauri/target/debug/b.o",
                "top.log",
                "web/",
                "web/.next/",
                "web/.next/cache/",
                "web/.next/cache/x",
            ]
        );
        assert_eq!(folders("a/b/c").collect::<Vec<_>>(), ["a", "a/b"]);
        assert_eq!(folders("a").count(), 0);

        // git's answer: everything below target/ and .next/, and *.log
        let ignored = set(&[
            "src-tauri/target/",
            "src-tauri/target/debug/",
            "src-tauri/target/debug/a.o",
            "src-tauri/target/debug/b.o",
            "web/.next/",
            "web/.next/cache/",
            "web/.next/cache/x",
            "top.log",
        ]);
        let (all, dirs) = judge_ignored(&paths, &ignored);
        assert!(all);
        // the outermost ignored folder of each; an ignored file at the top gives none
        assert_eq!(dirs, ["src-tauri/target", "web/.next"]);

        // one file git doesn't ignore (or tracks): reported, the ignored folders still remembered
        let mixed = set(&["src-tauri/target/debug/a.o", "src-tauri/src/main.rs"]);
        let (all, dirs) = judge_ignored(&mixed, &ignored);
        assert!(!all);
        assert_eq!(dirs, ["src-tauri/target"]);
        // a folder holding tracked files isn't reported by git: nothing to remember
        assert_eq!(judge_ignored(&set(&["dist/tracked.js"]), &HashSet::new()), (false, vec![]));

        // remembered: outermost only, bounded
        let mut kept = vec!["a/target/debug".to_string(), "b/dist".to_string()];
        remember_dirs(&mut kept, vec!["a/target".into(), "b/dist/x".into(), "c/.next".into()]);
        assert_eq!(kept, ["b/dist", "a/target", "c/.next"]);
        let mut many: Vec<String> = (0..IGNORED_DIRS_KEPT).map(|i| format!("d{i}")).collect();
        remember_dirs(&mut many, vec!["more".into()]);
        assert_eq!(many.len(), IGNORED_DIRS_KEPT);
        assert!(!many.contains(&"more".to_string()));

        // which changes make the remembered folders stale, and which paths count as files
        let l = main_layout();
        assert!(changes_ignores(&l, "/r/.gitignore") && changes_ignores(&l, "/r/web/.gitignore"));
        assert!(changes_ignores(&l, "/r/.git/info/exclude") && changes_ignores(&l, "/r/.git/index"));
        assert!(!changes_ignores(&l, "/r/src/main.rs") && !changes_ignores(&l, "/r/.git/HEAD"));
        assert_eq!(tree_path(&l, "/r/src/main.rs"), Some("src/main.rs"));
        assert_eq!(tree_path(&l, "/r"), None);
        assert_eq!(tree_path(&l, "/r/.git/index"), None);
    }

    #[test]
    fn relevant_event_kinds() {
        use notify::event::{DataChange, RemoveKind, RenameMode};
        assert!(!relevant(&EventKind::Access(AccessKind::Open(AccessMode::Any))));
        assert!(!relevant(&EventKind::Access(AccessKind::Close(AccessMode::Read))));
        assert!(!relevant(&EventKind::Access(AccessKind::Read)));
        assert!(relevant(&EventKind::Access(AccessKind::Close(AccessMode::Write))));
        assert!(relevant(&EventKind::Create(CreateKind::File)));
        assert!(relevant(&EventKind::Modify(ModifyKind::Data(DataChange::Content))));
        assert!(relevant(&EventKind::Modify(ModifyKind::Name(RenameMode::To))));
        assert!(relevant(&EventKind::Modify(ModifyKind::Metadata(MetadataKind::WriteTime))));
        assert!(!relevant(&EventKind::Modify(ModifyKind::Metadata(MetadataKind::AccessTime))));
        assert!(relevant(&EventKind::Remove(RemoveKind::Any)));
        assert!(relevant(&EventKind::Any));
        assert!(!relevant(&EventKind::Other));
    }

    #[test]
    fn watch_paths() {
        let w = WatchPath::new;
        let main = main_layout();
        let linked = Layout {
            root: "/r/.worktrees/a".into(),
            git_dir: "/r/.git/worktrees/a".into(),
            common_dir: "/r/.git".into(),
            ..Default::default()
        };
        let away =
            Layout { root: "/wt/b".into(), git_dir: "/r/.git/worktrees/b".into(), common_dir: "/r/.git".into(), ..Default::default() };
        // recursive OS watching: the working tree, plus git dirs outside it
        let s = |l: &Layout| specs(l, &["src".into(), ".worktrees".into()], false);
        assert_eq!(s(&main), vec![w("/r", true)]);
        assert_eq!(s(&away), vec![w("/wt/b", true), w("/r/.git/worktrees/b", true), w("/r/.git", true)]);
        let u = union([s(&main), s(&linked), s(&away)].iter());
        let mut u: Vec<_> = u.into_iter().collect();
        u.sort();
        assert_eq!(u, vec![("/r".to_string(), true), ("/wt/b".to_string(), true)]);
        // Linux: every folder without recursion, another checkout and its folders left out
        let l = specs(&main, &["src".into(), "src/lib".into(), ".worktrees".into(), ".worktrees/a".into(), ".worktrees/a/x".into()], true);
        assert_eq!(
            l,
            vec![
                w("/r", false),
                w("/r/src", false),
                w("/r/src/lib", false),
                w("/r/.worktrees", false),
                w("/r/.git", false),
                w("/r/.git/refs", true)
            ]
        );
        let l = specs(&away, &["src".into()], true);
        assert_eq!(
            l,
            vec![w("/wt/b", false), w("/wt/b/src", false), w("/r/.git/worktrees/b", false), w("/r/.git", false), w("/r/.git/refs", true)]
        );
        // the same path from two checkouts once; recursive wins
        let u = union([vec![w("/r/.git", false)], vec![w("/r/.git", true)]].iter());
        assert_eq!(u.get("/r/.git"), Some(&true));
        assert_eq!(u.len(), 1);
    }

    #[test]
    fn linux_tree_folders() {
        let d = tmp_repo("treedirs");
        for f in ["src/lib", "src/target/debug", "pkg/a/node_modules/x", "pkg/a/dist/js", "pkg/a/src", "keep/dist"] {
            fs::create_dir_all(d.join(f)).unwrap();
        }
        fs::write(d.join(".gitignore"), "target/\ndist/\n").unwrap();
        // a folder holding a tracked file isn't ignored as a whole
        fs::write(d.join("keep/dist/tracked.js"), "x").unwrap();
        sh(&d, &["add", "-f", ".gitignore", "keep/dist/tracked.js"]);
        #[cfg(unix)]
        std::os::unix::fs::symlink(d.join("pkg"), d.join("src/link")).unwrap();
        let root = norm(&d.to_string_lossy());
        let ignored = ignored_folders(&root).unwrap();
        assert!(ignored.contains("src/target") && ignored.contains("pkg/a/dist"), "{ignored:?}");
        let got = tree_dirs(&root, &["src".into(), "pkg".into(), "keep".into()], &ignored);
        // ignored folders, node_modules and the symlink are left out
        assert_eq!(got, ["keep", "keep/dist", "pkg", "pkg/a", "pkg/a/src", "src", "src/lib"]);
        let _ = fs::remove_dir_all(&d);
    }

    /// Wait for the next notice; None after `ms` without one.
    fn next(rx: &mpsc::Receiver<Notice>, ms: u64) -> Option<Notice> {
        rx.recv_timeout(Duration::from_millis(ms)).ok()
    }

    /// A linked worktree inside the working tree is left out of it (`linked`), also when it isn't
    /// watched itself; one elsewhere isn't listed.
    #[test]
    fn probe_lists_linked_worktrees_inside() {
        let r = tmp_repo("linked");
        sh(&r, &["commit", "-q", "--allow-empty", "-m", "first"]);
        let outside = r.with_file_name(format!("{}-b", r.file_name().unwrap().to_string_lossy()));
        let _ = fs::remove_dir_all(&outside);
        sh(&r, &["worktree", "add", "-q", "-b", "a", ".worktrees/a"]);
        sh(&r, &["worktree", "add", "-q", "-b", "b", &outside.to_string_lossy()]);
        let (l, dirs) = probe(&r.to_string_lossy()).unwrap();
        assert_eq!(l.linked, vec![".worktrees/a".to_string()]);
        assert_eq!(tree_kind(".worktrees/a/x.txt", &Layout { nested: l.linked.clone(), ..l.clone() }), Kind::Ignore);
        if cfg!(target_os = "linux") {
            assert!(!dirs.iter().any(|x| x.starts_with(".worktrees/a")), "{dirs:?}");
        }
        let _ = fs::remove_dir_all(&r);
        let _ = fs::remove_dir_all(&outside);
    }

    /// End to end with the OS watcher (FSEvents, inotify or ReadDirectoryChangesW): a change gives
    /// exactly one debounced notice, Stashwick's own reads and operations none. Timeouts are generous
    /// for slow CI machines; quiet periods are a few times the debounce.
    #[test]
    fn watcher_reports_one_debounced_change() {
        let d = tmp_repo("watch");
        fs::create_dir_all(d.join("src")).unwrap();
        fs::write(d.join(".gitignore"), "build/\n").unwrap();
        fs::write(d.join("src/.gitignore"), "out/\n").unwrap();
        fs::write(d.join("a.txt"), "a\n").unwrap();
        fs::write(d.join("src/b.txt"), "b\n").unwrap();
        fs::create_dir_all(d.join("build")).unwrap();
        sh(&d, &["add", "."]);
        sh(&d, &["commit", "-q", "-m", "first"]);

        let (tx, rx) = mpsc::channel();
        let tx = Mutex::new(tx);
        let w = Watch::new(move |n| {
            let _ = lock(&tx).send(n);
        });
        let key = d.to_string_lossy().into_owned();
        assert_eq!(w.sync(std::slice::from_ref(&key)), vec![]);
        // let the OS watcher settle and drop anything from before
        std::thread::sleep(Duration::from_millis(500));
        while next(&rx, 500).is_some() {}

        // several writes (one unchanged in content, one in a subfolder): one notice
        fs::write(d.join("a.txt"), "a\n").unwrap();
        fs::write(d.join("src/b.txt"), "b2\n").unwrap();
        fs::write(d.join("new.txt"), "n\n").unwrap();
        match next(&rx, 20_000) {
            Some(Notice::Changed { path, refs: false, files }) => {
                assert_eq!(path, key);
                // the files that changed, when nothing else did (some systems report folders too)
                if let Some(f) = files {
                    for want in ["a.txt", "new.txt", "src/b.txt"] {
                        assert!(f.iter().any(|x| x == want), "{want} in {f:?}");
                    }
                }
            }
            other => panic!("expected one change notice, got {other:?}"),
        }
        assert_eq!(next(&rx, 2000), None, "a single debounced notice");

        // ignored folders and git's object store are noise
        fs::write(d.join("build/out.bin"), "x").unwrap();
        sh(&d, &["hash-object", "-w", "a.txt"]);
        assert_eq!(next(&rx, 2000), None, "ignored paths");
        // so is build output deeper down (src/out is ignored by src/.gitignore, committed above)
        fs::create_dir_all(d.join("src/out/deep")).unwrap();
        fs::write(d.join("src/out/deep/x.o"), "x").unwrap();
        assert_eq!(next(&rx, 2000), None, "ignored folder below the top");
        fs::write(d.join("src/out/deep/y.o"), "y").unwrap();
        assert_eq!(next(&rx, 2000), None, "remembered ignored folder");
        if cfg!(target_os = "linux") {
            // not even watched there: the new folder was probed and git ignores it
            let watched = lock(&w.shared.inner).watched.keys().cloned().collect::<Vec<_>>();
            assert!(watched.iter().any(|p| p.ends_with("/src")) && !watched.iter().any(|p| p.contains("/src/out")), "{watched:?}");
        } else {
            assert!(lock(&w.shared.inner).targets[0].layout.ignored_dirs.contains(&"src/out".to_string()));
        }

        // the refresh itself writes nothing (a.txt is stat-dirty: plain `git diff` would rewrite the index)
        git::status(&d).unwrap();
        git::summary(&d);
        git::file_diff(&d, "a.txt", None, git::LocalChange::Unstaged, None, false).unwrap();
        git::file_diff(&d, "src/b.txt", None, git::LocalChange::Unstaged, None, false).unwrap();
        assert_eq!(next(&rx, 2000), None, "Stashwick's reads must not trigger a refresh");

        // a commit from outside moves HEAD's branch
        sh(&d, &["add", "."]);
        sh(&d, &["commit", "-q", "-m", "second"]);
        let deadline = Instant::now() + Duration::from_secs(20);
        let mut refs = false;
        while !refs && Instant::now() < deadline {
            if let Some(Notice::Changed { path, refs: r, .. }) = next(&rx, 1000) {
                assert_eq!(path, key);
                refs = r;
            }
        }
        assert!(refs, "a ref change");
        while next(&rx, 2000).is_some() {}

        // Stashwick's own operation: no notice
        {
            let _own = own_op(&key);
            fs::write(d.join("a.txt"), "own\n").unwrap();
            git::stage(&d, &["a.txt".into()]).unwrap();
            git::commit(&d, "own", git::CommitOptions::default()).unwrap();
        }
        assert_eq!(next(&rx, 2000), None, "own operation");

        // unwatched: nothing
        assert_eq!(w.sync(&[]), vec![]);
        fs::write(d.join("a.txt"), "after\n").unwrap();
        assert_eq!(next(&rx, 1500), None, "not watched any more");
        drop(w);
        let _ = fs::remove_dir_all(&d);
    }
}
