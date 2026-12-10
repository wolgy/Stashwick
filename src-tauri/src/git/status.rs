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
    fn status_survives_a_short_xy_field() {
        let st = parse_status(b"1 M N... 100644 100644 100644 0000 0000 a.txt\0u U N... 1 2 3 4 0 0 0 b.txt\0");
        assert_eq!(st.files.iter().map(|f| (f.index, f.worktree)).collect::<Vec<_>>(), [('M', ' '), ('U', ' ')]);
    }
}
