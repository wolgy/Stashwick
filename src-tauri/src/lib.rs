/// A fixed set of values that crosses the IPC boundary as strings: (de)serialized as the given
/// names, so the frontend's unions and Rust's matches can't drift apart, and an unknown value is
/// refused when a command's arguments are read. Compares equal to its name (`kind == "merging"`).
/// Defined before the modules so they all can use it.
macro_rules! str_enum {
    ($(#[$m:meta])* $name:ident { $($(#[$vm:meta])* $v:ident = $s:literal),+ $(,)? }) => {
        $(#[$m])*
        #[derive(serde::Serialize, serde::Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
        #[cfg_attr(test, derive(ts_rs::TS), ts(export))]
        pub enum $name {
            $($(#[$vm])* #[serde(rename = $s)] $v),+
        }
        impl $name {
            pub fn as_str(self) -> &'static str {
                match self {
                    $(Self::$v => $s),+
                }
            }
        }
        impl PartialEq<&str> for $name {
            fn eq(&self, other: &&str) -> bool {
                self.as_str() == *other
            }
        }
        impl std::str::FromStr for $name {
            type Err = String;
            fn from_str(v: &str) -> Result<Self, String> {
                match v {
                    $($s => Ok(Self::$v),)+
                    _ => Err(format!("unknown {}: \"{v}\"", stringify!($name))),
                }
            }
        }
        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(self.as_str())
            }
        }
    };
}

/// `msg!`: declared first so every module can use it.
#[macro_use]
mod i18n;
mod askpass;
mod cli;
mod editors;
mod env;
mod git;
mod patch;
mod terminals;
mod watch;

use git::{FileStatus, LineSel, LogQuery, R};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use tauri::{Emitter, Manager};

async fn bg<T: Send + 'static>(f: impl FnOnce() -> R<T> + Send + 'static) -> Ipc<T> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())?.map_err(IpcError::from)
}

/// An error as the frontend gets it: the message, and a code for the cases the UI offers something
/// for (force-delete an unmerged branch, force-remove a worktree with changes…), so it doesn't
/// have to match git's wording itself. See `error_code`.
#[derive(serde::Serialize, Debug, PartialEq)]
struct IpcError {
    code: Option<ErrorCode>,
    message: String,
}

str_enum!(
    /// The errors the UI offers something for (error_code).
    ErrorCode {
        #[default] BranchNotMerged = "branch-not-merged", WorktreeDirty = "worktree-dirty", InsideRepository = "inside-repository",
        /// a push rejected because the remote branch has commits the local one lacks
        PushDiverged = "push-diverged",
        /// a `--force-with-lease` push refused because the remote branch moved since the last fetch
        PushStaleLease = "push-stale-lease",
        /// a push the server refused (a hook, a protection rule)
        PushRemoteRejected = "push-remote-rejected",
        /// the user stopped a fetch or push (cancel_op)
        Cancelled = "cancelled",
        /// a checkout refused because uncommitted changes would be overwritten (see checkout_carry)
        LocalChanges = "local-changes",
    }
);

type Ipc<T> = Result<T, IpcError>;

impl From<String> for IpcError {
    fn from(message: String) -> Self {
        IpcError { code: error_code(&message), message }
    }
}

/// The code for an error message from git (LC_MESSAGES=C keeps it in English) or from the git module
/// (by its message key, see i18n.rs). One place for the wordings the UI depends on; the tests run
/// the real commands.
fn error_code(message: &str) -> Option<ErrorCode> {
    let ours = [
        // git::init_repo without `nested`
        ("clone.insideRepo", ErrorCode::InsideRepository),
        // the user stopped a fetch or push (cancel_op)
        ("git.cancelled", ErrorCode::Cancelled),
        // git::push, from git's porcelain output (remote.rs rejection)
        ("remote.pushDiverged", ErrorCode::PushDiverged),
        ("remote.pushStaleLease", ErrorCode::PushStaleLease),
        ("remote.pushRemoteRejected", ErrorCode::PushRemoteRejected),
    ];
    if let Some((_, code)) = ours.into_iter().find(|(key, _)| i18n::has_msg(message, key)) {
        return Some(code);
    }
    [
        // git branch -d
        ("is not fully merged", ErrorCode::BranchNotMerged),
        // git worktree remove
        ("contains modified or untracked files", ErrorCode::WorktreeDirty),
        // git checkout: "Your local changes to the following files would be overwritten by checkout",
        // "The following untracked working tree files would be overwritten by checkout"
        ("would be overwritten by checkout", ErrorCode::LocalChanges),
    ]
    .into_iter()
    .find(|(text, _)| message.contains(text))
    .map(|(_, code)| code)
}

/// Lock a mutex even if a thread panicked while holding it (the data here stays usable).
fn lock<T>(m: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Declares an async Tauri command that runs a blocking git function off the main thread.
/// `cmd!` is for read-only commands, `cmd_mut!` for ones that change the repository.
macro_rules! cmd {
    ($name:ident ( $($arg:ident : $ty:ty),* ) -> $ret:ty => $body:expr) => {
        #[tauri::command]
        async fn $name(repo: String, $($arg: $ty),*) -> Ipc<$ret> {
            bg(move || { let repo = PathBuf::from(repo); let repo: &Path = &repo; let f = $body; f(repo) }).await
        }
    };
}
macro_rules! cmd_mut {
    ($name:ident ( $($arg:ident : $ty:ty),* ) -> $ret:ty => $body:expr) => {
        cmd_mut!(@ with_repo_locks $name ( $($arg : $ty),* ) -> $ret => $body);
    };
    (@ $locks:ident $name:ident ( $($arg:ident : $ty:ty),* ) -> $ret:ty => $body:expr) => {
        #[tauri::command]
        async fn $name(repo: String, $($arg: $ty),*) -> Ipc<$ret> {
            bg(move || {
                git::$locks(&[&repo], || {
                    let repo = PathBuf::from(&repo);
                    let repo: &Path = &repo;
                    let f = $body;
                    f(repo)
                })
            })
            .await
        }
    };
}
/// `cmd_mut!` for a fetch or push the user can cancel while it runs: one more argument, `cancel`,
/// the id for cancel_op (none: not cancellable). See git::Cancellable.
macro_rules! cmd_cancellable {
    ($name:ident ( $($arg:ident : $ty:ty),* ) -> $ret:ty => $body:expr) => {
        #[tauri::command]
        async fn $name(repo: String, $($arg: $ty,)* cancel: Option<u32>) -> Ipc<$ret> {
            // registered before it waits for the locks: a Cancel reaches it while it waits too
            let op = cancel.map(git::Cancellable::new);
            bg(move || {
                git::with_repo_locks(&[&repo], || {
                    let repo = PathBuf::from(&repo);
                    let repo: &Path = &repo;
                    let f = $body;
                    match &op {
                        Some(op) => op.run(move || f(repo)),
                        None => f(repo),
                    }
                })
            })
            .await
        }
    };
}
/// `cmd_mut!` for commands that change only the checkout's index and files, not refs, the stash or
/// config (see git::with_checkout_locks).
macro_rules! cmd_index {
    ($name:ident ( $($arg:ident : $ty:ty),* ) -> $ret:ty => $body:expr) => {
        cmd_mut!(@ with_checkout_locks $name ( $($arg : $ty),* ) -> $ret => $body);
    };
}

cmd!(status() -> git::RepoStatus => |r| git::status(r));
cmd!(file_diff(path: String, orig_path: Option<String>, staged: bool, untracked: bool, known: Option<String>) -> patch::FileDiff
    => |r| git::file_diff(r, &path, orig_path.as_deref(), staged, untracked, known.as_deref()));
cmd_index!(apply_lines(path: String, orig_path: Option<String>, mode: git::LineMode, fingerprint: String, sel: Vec<LineSel>) -> String
    => |r| git::apply_lines(r, &path, orig_path.as_deref(), mode, &fingerprint, sel));
cmd_index!(stage(paths: Vec<String>) -> String => |r| git::stage(r, &paths));
cmd_index!(unstage(paths: Vec<String>) -> String => |r| git::unstage(r, &paths));
cmd_index!(rollback(files: Vec<FileStatus>) -> String => |r| git::rollback(r, &files));
cmd_mut!(commit(message: String, amend: bool, signoff: bool) -> String => |r| git::commit(r, &message, amend, signoff));
cmd!(last_message() -> String => |r| git::last_message(r));
cmd!(protected_branch_of(rev: String) -> Option<String> => |r| git::protected_branch_of(r, &rev));
cmd_mut!(add_to_ignore(patterns: Vec<String>, local: bool) -> String => |r| git::add_to_ignore(r, &patterns, local));
cmd!(log(query: LogQuery) -> Vec<git::Commit> => |r| git::log(r, &query));
cmd!(log_row(query: LogQuery, hash: String) -> Option<usize> => |r| git::log_row(r, &query, &hash));
cmd!(commit_detail(hash: String) -> git::CommitDetail => |r| git::commit_detail(r, &hash));
cmd!(containing_branches(hash: String) -> git::ContainingBranches => |r| git::containing_branches(r, &hash));
cmd!(commit_file_diff(hash: String, parents: Option<Vec<String>>, path: String, orig_path: Option<String>) -> patch::FileDiff
    => |r| git::commit_file_diff(r, &hash, parents, &path, orig_path.as_deref()));
cmd!(line_history(path: String, rev: Option<String>, start: u32, end: u32) -> git::LineHistory
    => |r| git::line_history(r, &path, rev.as_deref(), start, end));
cmd!(blame(path: String, rev: Option<String>, slot: Option<String>) -> git::Blame
    => |r| git::blame(r, &path, rev.as_deref(), slot.as_deref().unwrap_or_default()));
// Compare A with B (None = working tree); see git/compare.rs.
cmd!(compare_commits(a: String, b: Option<String>) -> git::CompareCommits => |r| git::compare_commits(r, &a, b.as_deref()));
cmd!(compare_files(a: String, b: Option<String>, mode: git::CompareMode) -> git::CompareFiles
    => |r| git::compare_files(r, &a, b.as_deref(), mode));
cmd!(compare_file_diff(base: String, b: Option<String>, path: String, orig_path: Option<String>) -> patch::FileDiff
    => |r| git::compare_file_diff(r, &base, b.as_deref(), &path, orig_path.as_deref()));
cmd!(branches() -> Vec<git::BranchInfo> => |r| git::branches(r));
cmd!(remote_names() -> Vec<String> => |r| git::remote_names(r));
cmd!(remote_list() -> Vec<git::Remote> => |r| git::remote_list(r));
cmd_mut!(remote_add(name: String, url: String) -> String => |r| git::remote_add(r, &name, &url));
cmd_mut!(remote_rename(old: String, new: String) -> String => |r| git::remote_rename(r, &old, &new));
cmd_mut!(remote_remove(name: String) -> String => |r| git::remote_remove(r, &name));
cmd_mut!(remote_set_url(name: String, url: String, push: bool) -> String => |r| git::remote_set_url(r, &name, &url, push));
cmd_mut!(checkout(name: String, kind: git::CheckoutKind) -> String => |r| git::checkout(r, &name, kind));
cmd_mut!(checkout_carry(name: String, kind: git::CheckoutKind, carry: bool) -> git::CarryOutcome => |r| git::checkout_carry(r, &name, kind, carry));
cmd_mut!(create_branch(name: String, start: String, checkout: bool) -> String => |r| git::create_branch(r, &name, &start, checkout));
cmd_mut!(delete_branch(name: String, kind: git::BranchScope, force: bool) -> String => |r| git::delete_branch(r, &name, kind, force));
cmd_mut!(delete_tag(name: String) -> String => |r| git::delete_tag(r, &name));
cmd_mut!(rename_branch(old: String, new: String) -> String => |r| git::rename_branch(r, &old, &new));
cmd_mut!(merge(rev: String, method: Option<git::MergeMethod>, message: Option<String>) -> String
    => |r| git::merge(r, &rev, method.unwrap_or_default(), message.as_deref().unwrap_or("")));
cmd_mut!(rebase(onto: String) -> String => |r| git::rebase(r, &onto));
cmd_mut!(sequencer(op: git::SequencerOp, action: git::SequencerAction) -> String => |r| git::sequencer(r, op, action));
cmd_mut!(cherry_pick(hash: String, options: Option<git::PickOptions>) -> String => |r| git::cherry_pick(r, &hash, &options.unwrap_or_default()));
cmd_mut!(revert(hash: String, options: Option<git::PickOptions>) -> String => |r| git::revert(r, &hash, &options.unwrap_or_default()));
cmd_mut!(reset(hash: String, mode: git::ResetMode) -> String => |r| git::reset(r, &hash, mode));
cmd_mut!(squash(hashes: Vec<String>, message: String) -> String => |r| git::squash(r, &hashes, &message));
cmd_mut!(reword(hash: String, message: String) -> String => |r| git::reword(r, &hash, &message));
cmd_mut!(undo_commit(hash: String) -> String => |r| git::undo_commit(r, &hash));
cmd_mut!(fixup_commit(hash: String) -> String => |r| git::fixup_commit(r, &hash));
cmd!(commit_patch(hash: String) -> String => |r| git::commit_patch(r, &hash));
// the commit's page on the remote's hosting service, in the browser
cmd!(open_commit_on_remote(hash: String) -> () => |r| git::commit_web_url(r, &hash).and_then(|url| launch_url(&url)));
cmd!(pull_request_link(branch: String) -> git::PullRequestLink => |r| git::pull_request_link(r, &branch));
cmd!(issue_links() -> git::IssueLinks => |r| git::issue_links(r));

/// Open a web page (a link in a commit message, Create Pull Request): http(s) only, so a link
/// can't open a local file or another app.
#[tauri::command]
async fn open_url(url: String) -> Ipc<()> {
    bg(move || {
        let lower = url.to_ascii_lowercase();
        let web = lower.starts_with("https://") || lower.starts_with("http://");
        if !web || url.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return Err(msg!("app.notWebAddress", url = url));
        }
        launch_url(&url)
    })
    .await
}
cmd!(rebase_plan(from: String) -> Vec<git::RebaseCommit> => |r| git::rebase_plan(r, &from));
cmd_mut!(interactive_rebase(from: String, steps: Vec<git::RebaseStep>) -> String => |r| git::interactive_rebase(r, &from, &steps));
cmd_mut!(create_tag(name: String, rev: String, message: String) -> String => |r| git::create_tag(r, &name, &rev, &message));
cmd_cancellable!(push_tag(remote: String, name: String) -> String => |r| git::push_tag(r, &remote, &name));
cmd_mut!(delete_remote_tag(remote: String, name: String) -> String => |r| git::delete_remote_tag(r, &remote, &name));
cmd_cancellable!(fetch() -> String => |r| git::fetch(r));
cmd_mut!(pull(rebase: bool) -> String => |r| git::pull(r, rebase));
cmd_mut!(pull_branch(name: String, kind: git::BranchScope, rebase: bool) -> String => |r| git::pull_branch(r, &name, kind, rebase));
cmd_cancellable!(push(branch: Option<String>, force: bool, tags: bool, expected: Option<String>) -> String
    => |r| git::push(r, branch.as_deref(), force, tags, expected.as_deref()));
// fetches the branch a push goes to: changes its remote-tracking branch
cmd_cancellable!(push_diagnosis(branch: Option<String>) -> git::PushDiagnosis => |r| git::push_diagnosis(r, branch.as_deref()));
cmd!(stash_list() -> Vec<git::StashEntry> => |r| git::stash_list(r));
cmd!(stash_content(hash: String) -> git::StashContent => |r| git::stash_content(r, &hash));
cmd!(stash_file_diff(hash: String, path: String, orig_path: Option<String>) -> patch::FileDiff
    => |r| git::stash_file_diff(r, &hash, &path, orig_path.as_deref()));
cmd_mut!(stash_push(message: String, untracked: bool) -> String => |r| git::stash_push(r, &message, untracked));
cmd_mut!(stash_action(action: git::StashAction, hash: String) -> String => |r| git::stash_action(r, action, &hash));
cmd_mut!(stash_branch(hash: String, name: String) -> String => |r| git::stash_branch(r, &hash, &name));
cmd!(conflict_versions(path: String) -> git::ConflictVersions => |r| git::conflict_versions(r, &path));
cmd_index!(resolve_conflict(path: String, content: String) -> String => |r| git::resolve_conflict(r, &path, &content));
cmd!(worktree_list() -> Vec<git::Worktree> => |r| git::worktree_list(r));
cmd_mut!(worktree_add(path: String, mode: git::WorktreeMode, branch: String, start: String) -> String
    => |r| git::worktree_add(r, &path, mode, &branch, &start));
cmd!(copy_ignored(dest: String, patterns: Vec<String>) -> u32 => |r| git::copy_ignored(r, &dest, &patterns));
cmd_mut!(worktree_action(action: git::WorktreeAction, path: String, arg: String) -> String => |r| {
    if matches!(action, git::WorktreeAction::Remove | git::WorktreeAction::ForceRemove | git::WorktreeAction::Move) {
        // Windows can't delete or rename a folder that is being watched
        unwatch(&path);
    }
    git::worktree_action(r, action, &path, &arg)
});
cmd_index!(accept_side(path: String, side: git::ConflictSide) -> String => |r| git::accept_side(r, &path, side));
// Finish Worktree (see git/finish.rs); `repo` is the linked worktree.
cmd!(finish_plan(target: Option<String>) -> git::FinishPlan => |r| git::finish_plan(r, target.as_deref()));
cmd_mut!(finish_delete_branch(branch: String, target: String, squashed: bool) -> String
    => |r| git::finish_delete_branch(r, &branch, &target, squashed));

/// Integrate a worktree's branch into `target`. It may change the worktree, the target's checkout
/// and the main worktree, so all three are locked.
#[tauri::command]
async fn finish_worktree(repo: String, target: String, method: git::FinishMethod, no_ff: bool, message: String) -> Ipc<git::FinishResult> {
    bg(move || {
        let wt = PathBuf::from(&repo);
        let paths = git::finish_paths(&wt, &target);
        git::with_repo_locks(&paths, || git::finish_worktree(&wt, &target, method, no_ff, &message))
    })
    .await
}

#[tauri::command]
async fn open_repo(path: String) -> Ipc<String> {
    bg(move || git::toplevel(Path::new(&path))).await
}

/// See git::save_index; the frontend calls it for the active repository once things are quiet.
#[tauri::command]
async fn save_index(path: String) -> Ipc<()> {
    bg(move || git::save_index(Path::new(&path))).await
}

#[tauri::command]
async fn summaries(paths: Vec<String>) -> Ipc<Vec<git::RepoSummary>> {
    // A few workers rather than a thread per repo: each summary spawns several
    // git processes, and big workspaces would otherwise hit the disk all at once.
    bg(move || Ok(git::summaries(&paths))).await
}

/// Workspace overview columns (last commit time, base branch); only loaded while it is open.
#[tauri::command]
async fn repo_details(paths: Vec<String>) -> Ipc<Vec<git::RepoDetails>> {
    bg(move || Ok(git::for_each_limited(&paths, git::BULK_LIMIT, |p| git::repo_details(Path::new(p))))).await
}

/// Sent as each repository of a Fetch All / Pull All finishes; `run` tells runs apart.
#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
struct BulkProgress {
    run: u32,
    done: usize,
    total: usize,
    path: String,
}

fn bulk_progress(app: &tauri::AppHandle, run: u32, done: &AtomicUsize, total: usize) -> impl Fn(&git::BulkResult) + Sync {
    move |r| {
        let done = done.fetch_add(1, Ordering::Relaxed) + 1;
        let _ = app.emit("bulk-progress", BulkProgress { run, done, total, path: r.path.clone() });
    }
}

/// Fetch All for a workspace: the whole run happens here on a few threads (see git::fetch_all),
/// with a `bulk-progress` event per repository. `run` is also its id for cancel_op.
#[tauri::command]
async fn fetch_repos(app: tauri::AppHandle, run: u32, paths: Vec<String>) -> Ipc<Vec<git::BulkResult>> {
    let op = git::Cancellable::new(run);
    bg(move || {
        let done = AtomicUsize::new(0);
        Ok(op.run(|| git::fetch_all(&paths, bulk_progress(&app, run, &done, paths.len()))))
    })
    .await
}

/// Pull All (fast-forward only) for a workspace; see git::pull_all. `run` is also its id for cancel_op.
#[tauri::command]
async fn pull_repos(app: tauri::AppHandle, run: u32, groups: Vec<git::PullGroup>) -> Ipc<Vec<git::BulkResult>> {
    let op = git::Cancellable::new(run);
    bg(move || {
        let done = AtomicUsize::new(0);
        let total = groups.iter().map(|g| 1 + g.worktrees.len()).sum();
        Ok(op.run(|| git::pull_all(&groups, bulk_progress(&app, run, &done, total))))
    })
    .await
}

/// Stop the running fetch, push, Fetch All or Pull All `id` (see git::Cancellable); false when it
/// already ended. Waits for no repository lock: the operation holds them.
#[tauri::command]
fn cancel_op(id: u32) -> bool {
    git::cancel_op(id)
}

// ───────── file watching (see watch.rs) ─────────

/// The watcher, created on the first watch_repos and dropped when nothing is watched.
static WATCH: std::sync::Mutex<Option<watch::Watch>> = std::sync::Mutex::new(None);

/// `repo-changed`: a watched repository or worktree changed on disk.
#[derive(Clone, serde::Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
struct RepoChanged {
    path: String,
    /// HEAD or refs moved (not only files): branches and the log need a reload too
    refs: bool,
    /// the working tree files that changed (relative), null when unknown or something else changed
    files: Option<Vec<String>>,
}

/// Watch exactly these repositories and worktrees (empty = stop watching). Returns the ones that
/// can't be watched; the frontend polls those. Later failures arrive as `watch-failed` events.
#[tauri::command]
async fn watch_repos(app: tauri::AppHandle, paths: Vec<String>) -> Ipc<Vec<watch::Failed>> {
    bg(move || {
        let mut w = lock(&WATCH);
        if paths.is_empty() {
            *w = None;
            return Ok(Vec::new());
        }
        let w = w.get_or_insert_with(|| {
            watch::Watch::new(move |n| {
                let _ = match n {
                    watch::Notice::Changed { path, refs, files } => app.emit("repo-changed", RepoChanged { path, refs, files }),
                    watch::Notice::Failed(f) => app.emit("watch-failed", f),
                };
            })
        });
        Ok(w.sync(&paths))
    })
    .await
}

fn unwatch(path: &str) {
    if let Some(w) = lock(&WATCH).as_ref() {
        w.forget(path);
    }
}

#[tauri::command]
async fn scan_repos(dir: String, depth: usize) -> Ipc<Vec<String>> {
    bg(move || Ok(git::scan_repos(Path::new(&dir), depth))).await
}

#[tauri::command]
fn ignore_patterns(paths: Vec<String>, kind: String) -> Vec<String> {
    git::ignore_patterns(&paths, &kind)
}

/// Which of `paths` are existing folders (review state of deleted worktrees is forgotten).
#[tauri::command]
async fn existing_dirs(paths: Vec<String>) -> Ipc<Vec<String>> {
    bg(move || Ok(paths.into_iter().filter(|p| Path::new(p).is_dir()).collect())).await
}

/// Whether `path` (relative to the repository `root`) is in the working tree: Open in Editor for a
/// file of a past commit or a compared revision opens the working-tree file, if there is one.
#[tauri::command]
async fn path_exists(root: String, path: String) -> Ipc<bool> {
    bg(move || Ok(git::in_repo(Path::new(&root), &path).is_ok_and(|p| p.exists()))).await
}

/// Each file's content root, as IntelliJ IDEA's Copy Path From Content Root uses it: the closest
/// folder above the file (at most the repository `root`) that has a module's build file or an
/// IDEA or .NET project file (`*.iml`, `*.csproj`), or that holds the file's `src/<set>/<dir>`
/// source root (a module without a build file of its own: a Gradle subproject set up from the root
/// project), relative to `root` with `/` ('' = the root itself). A `src` folder and the folders in it
/// don't count: a `package.json` in
/// `src/main/resources/static` is a module's resources, not a module. Read from the working tree.
/// `paths` are relative to `root`; a file that no longer exists is fine (its folders are looked at).
#[tauri::command]
async fn content_roots(root: String, paths: Vec<String>) -> Ipc<Vec<String>> {
    bg(move || {
        let mut modules = std::collections::HashMap::new();
        Ok(paths.iter().map(|p| content_root(Path::new(&root), p, &mut modules)).collect())
    })
    .await
}

/// Files that make their folder a module (Maven, Gradle, sbt, Ant, npm, Cargo, Go, Python, PHP, Ruby, Elixir, Dart, .NET, Swift).
const MODULE_FILES: &[&str] = &[
    "pom.xml",
    "build.gradle",
    "build.gradle.kts",
    "settings.gradle",
    "settings.gradle.kts",
    "build.sbt",
    "build.xml",
    "package.json",
    "Cargo.toml",
    "go.mod",
    "pyproject.toml",
    "setup.py",
    "composer.json",
    "Gemfile",
    "mix.exs",
    "pubspec.yaml",
    "Package.swift",
];

/// Folders in `src/<set>/` that IDEA marks as source or resource roots (as `CODE_DIRS` and
/// `RESOURCE_DIRS` in ui.ts).
const SOURCE_DIRS: &[&str] = &["java", "kotlin", "scala", "groovy", "resources", "res", "assets", "proto", "antlr"];

/// `modules` remembers which folders are modules, as many files share their folders.
fn content_root(root: &Path, path: &str, modules: &mut std::collections::HashMap<String, bool>) -> String {
    // one listing per folder: a module file, or an IDEA / .NET project file
    let is_module = |dir: &str| {
        std::fs::read_dir(root.join(dir)).is_ok_and(|es| {
            es.flatten().any(|e| {
                let n = e.file_name();
                let n = n.to_string_lossy();
                MODULE_FILES.contains(&n.as_ref()) || n.ends_with(".iml") || n.ends_with(".csproj")
            })
        })
    };
    let parts: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    // the file is below `src/<set>/<dir>/` of folder `parts[..n]`
    let has_layout = |n: usize| n + 3 < parts.len() && parts[n] == "src" && SOURCE_DIRS.contains(&parts[n + 2]);
    // a folder (a nested repository, an untracked folder) can be a module itself
    let end = if root.join(path).is_dir() { parts.len() } else { parts.len().saturating_sub(1) };
    // the folders above the file, closest first; the root itself ('') is the fallback
    (1..=end)
        .rev()
        .filter(|&n| !parts[..n].contains(&"src"))
        .find(|&n| has_layout(n) || *modules.entry(parts[..n].join("/")).or_insert_with_key(|d| is_module(d)))
        .map(|n| parts[..n].join("/"))
        .unwrap_or_default()
}

#[tauri::command]
fn clone_dir_name(url: String) -> String {
    git::clone_dir_name(&url)
}

#[tauri::command]
async fn clone_repo(parent: String, url: String, name: String) -> Ipc<String> {
    bg(move || git::clone_repo(Path::new(&parent), &url, &name)).await
}

#[tauri::command]
async fn init_repo(path: String, nested: bool) -> Ipc<String> {
    bg(move || git::init_repo(Path::new(&path), nested)).await
}

#[tauri::command]
fn set_git_path(path: String) {
    git::set_git_exe(&path);
}

/// The base branch chosen per repository (config `baseBranches`: main checkout path → remote
/// branch) has changed. Kept in memory, so every command that needs the base branch (Review,
/// Compare, Finish, protection, the Log) reads it without each one taking it as an argument;
/// load_config fills it at startup.
#[tauri::command]
fn set_base_branches(bases: std::collections::HashMap<String, String>) {
    git::set_base_branches(bases);
}

/// The user's answer to sign-in prompt `id` (see askpass.rs); None: cancelled.
#[tauri::command]
fn askpass_reply(id: u32, answer: Option<String>) -> bool {
    askpass::reply(id, answer)
}

/// The OS's preferred languages, most preferred first (BCP 47 tags such as "zh-Hans-CN").
#[tauri::command]
fn system_locales() -> Vec<String> {
    sys_locale::get_locales().collect()
}

#[tauri::command]
async fn git_version() -> Ipc<String> {
    bg(git::version).await
}

/// Open a web address in the default browser.
fn launch_url(url: &str) -> R<()> {
    #[cfg(target_os = "macos")]
    let mut c = std::process::Command::new("open");
    #[cfg(windows)]
    let mut c = {
        // not `cmd /c start`: cmd would treat `&` in the URL as a command separator
        let mut c = std::process::Command::new("rundll32");
        c.arg("url.dll,FileProtocolHandler");
        c
    };
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut c = std::process::Command::new("xdg-open");
    spawn_detached(c.arg(url)).map_err(|e| msg!("app.browserFailed", error = e.to_string()))
}

/// Start a program without a console window (Windows) and reap it when it exits,
/// so it doesn't linger as a zombie process (Unix).
fn spawn_detached(c: &mut std::process::Command) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    let mut child = c.spawn()?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// The editors installed, for the quick picks under Settings → Editor command.
#[tauri::command]
async fn find_editors() -> Ipc<Vec<editors::FoundEditor>> {
    bg(|| Ok(editors::find())).await
}

/// The editor command for a program the user picked with Browse… (an app on macOS).
#[tauri::command]
async fn editor_command_for(path: String) -> Ipc<String> {
    bg(move || Ok(editors::command_for(Path::new(&path)))).await
}

/// Launch an editor command (e.g. `zed`) with the given file/dir arguments.
#[tauri::command]
fn open_in_editor(command: String, args: Vec<String>, cwd: String) -> Ipc<()> {
    launch_editor(&command, &args, &cwd).map_err(IpcError::from)
}

fn launch_editor(command: &str, args: &[String], cwd: &str) -> R<()> {
    let parts = split_command(command);
    let mut parts = parts.iter();
    let prog = parts.next().ok_or_else(|| msg!("app.noEditor"))?;
    let mut c = std::process::Command::new(editors::program(prog));
    // Absolute paths, so a repo file named e.g. `--some-flag` can't become an editor option.
    let base = Path::new(cwd);
    c.args(parts).args(args.iter().map(|a| base.join(a))).current_dir(cwd);
    spawn_detached(&mut c).map_err(|e| msg!("app.editorFailed", prog = prog, error = e.to_string()))
}

/// The terminal setting's choices: the system's terminal and the others installed here (and
/// `chosen`, the setting's value, also when that one is not).
#[tauri::command]
async fn terminal_choices(chosen: String) -> Ipc<terminals::TerminalChoices> {
    bg(move || Ok(terminals::this_computer(&chosen))).await
}

/// Open in Terminal: a terminal in folder `dir`; `terminal` and `command` are the settings (see
/// terminals::command).
#[tauri::command]
async fn open_in_terminal(terminal: String, command: String, dir: String) -> Ipc<()> {
    bg(move || terminals::open(&terminal, &command, &dir)).await
}

/// The editor command's words: split at spaces, except inside "double" or 'single' quotes, so a
/// program in `C:\Program Files\…` or an argument with spaces can be given. No other shell syntax.
pub(crate) fn split_command(command: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word: Option<String> = None;
    let mut quote: Option<char> = None;
    for ch in command.chars() {
        match (quote, ch) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), c) => word.get_or_insert_default().push(c),
            (None, '"' | '\'') => {
                quote = Some(ch);
                word.get_or_insert_default();
            }
            (None, c) if c.is_whitespace() => words.extend(word.take()),
            (None, c) => word.get_or_insert_default().push(c),
        }
    }
    words.extend(word);
    words
}

/// `word` as one word of an editor command, the way `split_command` reads it back: in quotes when
/// it has a space or a quote (in '…' when it has a ", else in "…"). There is no escape, so a word
/// with both kinds of quote can't be given.
pub(crate) fn quote_word(word: &str) -> String {
    if word.contains('"') {
        format!("'{word}'")
    } else if word.contains(|c: char| c.is_whitespace() || c == '\'') {
        format!("\"{word}\"")
    } else {
        word.to_string()
    }
}

fn config_path(app: &tauri::AppHandle) -> R<PathBuf> {
    let dir = app.path().app_config_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join("config.json"))
}

/// Config reads and writes run one at a time (they share the temporary file).
static CONFIG_IO: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[tauri::command]
async fn load_config(app: tauri::AppHandle) -> Ipc<serde_json::Value> {
    bg(move || {
        let _io = lock(&CONFIG_IO);
        let config = read_config(&app)?;
        // here and not by a call of the frontend's after it: the frontend learns its repositories
        // from this config, so no git command can run for one before its base branch is known
        git::set_base_branches(serde_json::from_value(config["baseBranches"].clone()).unwrap_or_default());
        Ok(config)
    })
    .await
}

fn read_config(app: &tauri::AppHandle) -> R<serde_json::Value> {
    let p = config_path(app)?;
    let s = match std::fs::read_to_string(&p) {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(serde_json::Value::Null),
        // not "no config yet": the frontend would save its defaults over the file
        Err(e) => return Err(e.to_string()),
    };
    serde_json::from_str(&s).map_err(|e| {
        // Move the unreadable file aside so the next save (with defaults)
        // doesn't silently destroy the user's workspaces.
        let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let bak = p.with_extension(format!("json.broken-{secs}"));
        match std::fs::rename(&p, &bak) {
            Ok(()) => msg!("app.configMovedAside", error = e.to_string(), path = bak.display().to_string()),
            Err(re) => msg!("app.configBackupFailed", error = e.to_string(), reason = re.to_string()),
        }
    })
}

#[tauri::command]
async fn save_config(app: tauri::AppHandle, config: serde_json::Value) -> Ipc<()> {
    bg(move || {
        let _io = lock(&CONFIG_IO);
        let p = config_path(&app)?;
        let tmp = p.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(&config).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &p).map_err(|e| e.to_string())
    })
    .await
}

/// GUI apps on macOS/Linux don't inherit the shell PATH, so git/zed from
/// Homebrew or ~/.local/bin would not be found. Append the usual locations.
fn extend_path() {
    #[cfg(not(windows))]
    {
        let mut path = std::env::var("PATH").unwrap_or_default();
        let home = std::env::var("HOME").unwrap_or_default();
        for extra in ["/opt/homebrew/bin", "/usr/local/bin", "/opt/local/bin", &format!("{home}/.local/bin"), &format!("{home}/bin")] {
            if !path.split(':').any(|p| p == extra) {
                if !path.is_empty() {
                    path.push(':');
                }
                path.push_str(extra);
            }
        }
        // SAFETY: called once at startup before any threads are spawned.
        unsafe { std::env::set_var("PATH", path) };
    }
}

// ───────── command line: `stashwick [path]` (see cli.rs) ─────────

/// Paths asked for on the command line that the frontend hasn't taken yet (`take_launches`).
static LAUNCHES: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());

/// A launch with `args` in folder `cwd` (this one, or a second one handed over): queue its path and
/// tell the frontend (`cli-open`). A second launch also brings the window to the front.
fn on_launch(app: &tauri::AppHandle, args: &[String], cwd: &str, raise: bool) {
    if let Some(a) = cli::path_arg(args) {
        lock(&LAUNCHES).push(cli::absolute(&a, Path::new(cwd)));
        let _ = app.emit("cli-open", ());
    }
    if raise && let Some(w) = app.webview_windows().into_values().next() {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

/// The repositories asked for on the command line since the last call, resolved with the git set
/// in Settings (the frontend calls this once it has loaded its config, and on `cli-open`).
#[tauri::command]
async fn take_launches() -> Ipc<Vec<cli::Launch>> {
    let paths = std::mem::take(&mut *lock(&LAUNCHES));
    bg(move || Ok(paths.iter().map(|p| cli::launch(p)).collect())).await
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
struct CliInfo {
    /// "macos", "linux" or "windows"
    os: &'static str,
    /// this app's executable
    exe: String,
    /// the AppImage file when running from one
    appimage: Option<String>,
}

/// For the command line section in Settings.
#[tauri::command]
fn cli_info() -> CliInfo {
    CliInfo {
        os: std::env::consts::OS,
        exe: std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(),
        appimage: std::env::var("APPIMAGE").ok().filter(|s| !s.is_empty()),
    }
}

/// Settings → Install Command Line Tool… (macOS); see cli::install_tool.
#[tauri::command]
async fn install_cli(app: tauri::AppHandle) -> Ipc<cli::Installed> {
    let fallback = app.path().app_config_dir().map_err(|e| e.to_string())?.join("bin");
    bg(move || cli::install_tool(&fallback)).await
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // started by git or ssh for a sign-in prompt: answer it through the running app and exit
    if let Some(code) = askpass::helper() {
        std::process::exit(code);
    }
    // SAFETY: before anything else starts (the askpass helper above exits); no other thread
    // exists yet.
    unsafe { env::clear_inherited_git_vars() };
    extend_path();
    // `stashwick .` from a terminal: check the path, start the app detached, return at once
    if let Some(code) = cli::detach() {
        std::process::exit(code);
    }
    // after `detach`: only the process that becomes the app needs it
    env::load_shell_env();
    tauri::Builder::default()
        // first, so a second launch hands over its arguments and exits before anything else starts
        .plugin(tauri_plugin_single_instance::init(|app, args, cwd| on_launch(app, &args, &cwd, true)))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .setup(|app| {
            let (h, h2) = (app.handle().clone(), app.handle().clone());
            askpass::start(
                move |p| {
                    let _ = h.emit("askpass", p);
                },
                move |id| {
                    let _ = h2.emit("askpass-withdrawn", id);
                },
            );
            let cwd = std::env::current_dir().unwrap_or_default();
            on_launch(app.handle(), &cli::args(), &cwd.to_string_lossy(), false);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            system_locales,
            status,
            file_diff,
            apply_lines,
            stage,
            unstage,
            rollback,
            commit,
            last_message,
            protected_branch_of,
            add_to_ignore,
            ignore_patterns,
            log,
            log_row,
            commit_detail,
            containing_branches,
            commit_file_diff,
            blame,
            line_history,
            compare_commits,
            compare_files,
            compare_file_diff,
            branches,
            remote_names,
            remote_list,
            remote_add,
            remote_rename,
            remote_remove,
            remote_set_url,
            checkout,
            checkout_carry,
            create_branch,
            delete_branch,
            delete_tag,
            rename_branch,
            merge,
            rebase,
            sequencer,
            cherry_pick,
            revert,
            reset,
            squash,
            reword,
            undo_commit,
            fixup_commit,
            commit_patch,
            open_commit_on_remote,
            pull_request_link,
            issue_links,
            open_url,
            rebase_plan,
            interactive_rebase,
            create_tag,
            push_tag,
            delete_remote_tag,
            fetch,
            pull,
            pull_branch,
            push,
            push_diagnosis,
            stash_list,
            stash_content,
            stash_file_diff,
            stash_push,
            stash_action,
            stash_branch,
            conflict_versions,
            resolve_conflict,
            accept_side,
            worktree_list,
            worktree_add,
            copy_ignored,
            worktree_action,
            finish_plan,
            finish_worktree,
            finish_delete_branch,
            open_repo,
            summaries,
            save_index,
            watch_repos,
            repo_details,
            fetch_repos,
            pull_repos,
            cancel_op,
            scan_repos,
            existing_dirs,
            path_exists,
            content_roots,
            clone_dir_name,
            clone_repo,
            init_repo,
            set_git_path,
            set_base_branches,
            askpass_reply,
            git_version,
            find_editors,
            editor_command_for,
            open_in_editor,
            terminal_choices,
            open_in_terminal,
            load_config,
            save_config,
            take_launches,
            cli_info,
            install_cli
        ])
        .run(tauri::generate_context!())
        .expect("error while running Stashwick");
}

#[cfg(test)]
mod tests {
    use super::*;
    use git::{BranchScope, WorktreeAction, WorktreeMode};

    #[test]
    fn system_locales_come_from_the_os() {
        let l = super::system_locales();
        println!("system locales: {l:?}");
        assert!(!l.is_empty() && l.iter().all(|t| !t.is_empty()));
    }

    /// The error codes come from git's own messages: run the commands, so a git that words them
    /// differently fails here rather than in the UI.
    #[test]
    fn error_codes_from_real_failures() {
        let d = std::env::temp_dir().join(format!("stashwick-test-codes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let git = |args: &[&str]| git::run(&d, args).unwrap_or_else(|e| panic!("git {args:?}: {e}"));
        git(&["init", "-q", "-b", "main"]);
        git(&["-c", "user.name=T", "-c", "user.email=t@example.com", "commit", "-q", "--allow-empty", "-m", "one"]);
        git(&["checkout", "-q", "-b", "side"]);
        git(&["-c", "user.name=T", "-c", "user.email=t@example.com", "commit", "-q", "--allow-empty", "-m", "two"]);
        git(&["checkout", "-q", "main"]);
        let code = |r: R<String>| IpcError::from(r.unwrap_err()).code;
        assert_eq!(code(git::delete_branch(&d, "side", BranchScope::Local, false)), Some(ErrorCode::BranchNotMerged));

        let wt = d.with_file_name(format!("{}-wt", d.file_name().unwrap().to_string_lossy()));
        let _ = std::fs::remove_dir_all(&wt);
        let wts = wt.to_string_lossy().into_owned();
        git::worktree_add(&d, &wts, WorktreeMode::New, "wt", "main").unwrap();
        std::fs::write(wt.join("new.txt"), "x").unwrap();
        assert_eq!(code(git::worktree_action(&d, WorktreeAction::Remove, &wts, "")), Some(ErrorCode::WorktreeDirty));

        let sub = d.join("sub");
        std::fs::create_dir_all(&sub).unwrap();
        assert_eq!(code(git::init_repo(&sub, false)), Some(ErrorCode::InsideRepository));
        // a cancelled fetch or push: the UI logs it without an error toast
        assert_eq!(error_code(&git::cancelled_error()), Some(ErrorCode::Cancelled));

        assert_eq!(IpcError::from("anything else".to_string()), IpcError { code: None, message: "anything else".into() });
        let _ = git::worktree_action(&d, WorktreeAction::ForceRemove, &wts, "");
        let _ = std::fs::remove_dir_all(&wt);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn content_root_is_the_closest_module_folder() {
        let d = std::env::temp_dir().join(format!("stashwick-test-roots-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        for (f, body) in [
            ("pom.xml", ""),
            ("svc/pom.xml", ""),
            ("svc/src/main/A.java", ""),
            ("web/app.iml", ""),
            ("web/src/b.ts", ""),
            ("docs/x.md", ""),
            ("svc/src/main/resources/static/package.json", ""),
            ("svc/src/main/resources/static/app.js", ""),
            ("lib/core/src/main/java/C.java", ""),
            ("lib/core/src/build.xml", ""),
        ] {
            let f = d.join(f);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(f, body).unwrap();
        }
        let mut modules = std::collections::HashMap::new();
        let mut r = |p: &str| content_root(&d, p, &mut modules);
        assert_eq!(r("svc/src/main/A.java"), "svc");
        assert_eq!(r("svc/pom.xml"), "svc");
        assert_eq!(r("svc/src/gone/Deleted.java"), "svc");
        assert_eq!(r("web/src/b.ts"), "web");
        assert_eq!(r("docs/x.md"), "");
        assert_eq!(r("svc/src/main/resources/static/app.js"), "svc");
        assert_eq!(r("pom.xml"), "");
        assert_eq!(r("lib/core/src/main/java/C.java"), "lib/core"); // no build file of its own
        assert_eq!(r("lib/src/lib/x.ts"), ""); // not a source root layout
        assert_eq!(r("svc/"), "svc"); // a module folder is its own content root
        assert_eq!(r("docs"), "");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn editor_command_words() {
        let w = |s: &str| split_command(s);
        assert_eq!(w("zed"), ["zed"]);
        assert_eq!(w("  code   --goto "), ["code", "--goto"]);
        assert_eq!(w(r#""C:\Program Files\Sublime Text\subl.exe" -n"#), [r"C:\Program Files\Sublime Text\subl.exe", "-n"]);
        assert_eq!(w("'/Applications/My Editor.app/bin/ed' --wait"), ["/Applications/My Editor.app/bin/ed", "--wait"]);
        assert_eq!(w(r#"ed --title="a b""#), ["ed", "--title=a b"]);
        assert_eq!(w(r#"ed """#), ["ed", ""]);
        assert!(w("   ").is_empty());
    }
}
