//! Working tree status and the summary rows of the workspace.

use super::*;
use super::repo::repo_state_in;
use super::worktrees::last_activity;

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

/// Let git save what it learned about the working tree: refreshed stat data, the fsmonitor token
/// and the untracked cache. Read-only calls never write the index (a write would trigger the file
/// watcher), so after a build or checkout by another tool every status re-reads the files git
/// thinks may have changed, and fsmonitor and `core.untrackedCache` stop saving anything. One
/// `git status` with optional locks, as Stashwick's own operation (the watcher ignores the write);
/// it skips the write when someone else holds index.lock.
pub fn save_index(repo: &Path) -> R<()> {
    with_checkout_locks(&[repo.to_string_lossy()], || {
        let o = run_full_env(repo, &["status", "--porcelain=v2", "-z", "--untracked-files=all"], None, &[("GIT_OPTIONAL_LOCKS", "1")])?;
        if o.ok { Ok(()) } else { Err(err_of(&o)) }
    })
}

/// A `# branch.*` header of `status --porcelain=v2 --branch` into `st`; false for anything else.
fn branch_header(st: &mut RepoStatus, r: &str) -> bool {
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
    } else {
        return false;
    }
    true
}

/// Changed files a sidebar summary counts at most: past it git is stopped and the count shown as
/// "N+" (a folder of 100k untracked files would otherwise cost that much on every refresh).
pub const SUMMARY_CAP: usize = 10_000;

/// What a sidebar summary needs from `git status`: the branch headers (in `files`: nothing) and the
/// number of changed files and conflicts, read as git writes them without keeping the records, up
/// to `cap` files (then git is stopped; the third value is true).
fn status_counts(repo: &Path, cap: usize) -> R<(RepoStatus, usize, usize, bool)> {
    use std::io::{BufRead, BufReader, Read};
    let args = ["--no-optional-locks", "status", "--porcelain=v2", "-z", "--branch", "--untracked-files=all"];
    let mut child = git_command(repo, &args, false, &[]).spawn().map_err(spawn_error)?;
    // stderr is read alongside: a full pipe would stop git before stdout ends
    let mut stderr = child.stderr.take().unwrap();
    let errs = std::thread::spawn(move || {
        let mut e = Vec::new();
        let _ = stderr.read_to_end(&mut e);
        e
    });
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let (mut st, mut changes, mut conflicts, mut capped) = (RepoStatus::default(), 0, 0, false);
    let mut rec = Vec::new();
    let mut skip_next = false;
    loop {
        rec.clear();
        if out.read_until(0, &mut rec).map_err(|e| e.to_string())? == 0 {
            break;
        }
        if std::mem::take(&mut skip_next) {
            continue; // a rename's original path
        }
        match rec.get(..2) {
            Some(b"# ") => {
                branch_header(&mut st, &lossy(rec.strip_suffix(b"\0").unwrap_or(&rec)));
            }
            Some(b"1 " | b"? ") => changes += 1,
            Some(b"2 ") => {
                changes += 1;
                skip_next = true;
            }
            Some(b"u ") => {
                changes += 1;
                conflicts += 1;
            }
            _ => {}
        }
        if changes >= cap {
            capped = true;
            let _ = child.kill();
            break;
        }
    }
    drop(out);
    let status = child.wait().map_err(|e| e.to_string())?;
    let stderr = lossy(&errs.join().unwrap_or_default());
    if !capped && !status.success() {
        let e = stderr.trim();
        return Err(if e.is_empty() { "git status failed".into() } else { e.to_string() });
    }
    Ok((st, changes, conflicts, capped))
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
        if branch_header(&mut st, r) {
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
    /// `changes` stopped at SUMMARY_CAP: there are more
    pub changes_capped: bool,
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
    match status_counts(repo, SUMMARY_CAP) {
        Ok((st, changes, conflicts, capped)) => {
            s.branch = st.branch.or(st.head.map(|h| format!("({})", short(&h))));
            s.upstream = st.upstream;
            s.ahead = st.ahead;
            s.behind = st.behind;
            s.changes = changes;
            s.changes_capped = capped;
            s.conflicts = conflicts;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_flags_names_that_are_not_utf8() {
        let raw = b"1 .M N... 100644 100644 100644 0000 0000 ok.txt\0? bad\xff.txt\0? \xe2\x9c\x93.txt\0";
        let st = parse_status(raw);
        let flags: Vec<(&str, bool)> = st.files.iter().map(|f| (f.path.as_str(), f.bad_name)).collect();
        assert_eq!(flags, [("ok.txt", false), ("bad\u{FFFD}.txt", true), ("\u{2713}.txt", false)]);
    }

    #[test]
    fn summary_counts_like_the_status_and_stops_at_the_cap() {
        use crate::git::test_util::*;
        let d = tmp_repo("summary-counts");
        commit_with(&d, &[("a.txt", "a\n"), ("b.txt", "b\n")], "init");
        std::fs::write(d.join("a.txt"), "x\n").unwrap();
        run(&d, &["mv", "b.txt", "c.txt"]).unwrap();
        for i in 0..5 {
            std::fs::write(d.join(format!("new{i}.txt")), "n\n").unwrap();
        }
        let (st, changes, conflicts, capped) = status_counts(&d, SUMMARY_CAP).unwrap();
        assert_eq!((st.branch.as_deref(), changes, conflicts, capped), (Some("main"), status(&d).unwrap().files.len(), 0, false));
        assert_eq!(changes, 7);
        let (_, changes, _, capped) = status_counts(&d, 3).unwrap();
        assert_eq!((changes, capped), (3, true));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn status_survives_a_short_xy_field() {
        let st = parse_status(b"1 M N... 100644 100644 100644 0000 0000 a.txt\0u U N... 1 2 3 4 0 0 0 b.txt\0");
        assert_eq!(st.files.iter().map(|f| (f.index, f.worktree)).collect::<Vec<_>>(), [('M', ' '), ('U', ' ')]);
    }
}
