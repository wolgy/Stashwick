//! Locks that keep Stashwick's own mutating git commands from racing each other.

use super::*;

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
    let locks: Vec<Arc<Mutex<()>>> =
        lock_keys(&paths, shared).into_iter().map(|k| lock(&REPO_LOCKS).entry(k).or_default().clone()).collect();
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::test_util::*;
    use std::fs;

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
}
