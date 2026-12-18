//! The Log: commits, their refs and details.

use super::*;
use super::protect::protected_names;
use super::remote::split_remote_ref;
use super::workspace::base_override;

str_enum!(
    /// A ref label on a commit in the Log.
    RefKind { #[default] Head = "head", Local = "local", Remote = "remote", Tag = "tag" }
);

str_enum!(
    /// The order of the Log's commits. Both list every commit above its parents.
    LogOrder {
        /// newest commit date first across all branches, as IntelliJ IDEA and VS Code's Git Graph
        /// do by default (`git log --date-order`)
        #[default]
        Date = "date",
        /// each line of history kept together (`git log --topo-order`): a branch's commits are
        /// listed one after another, however old they are, before the next branch's
        Topo = "topo",
    }
);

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
    /// On a protected branch (a remote's main, master or default branch, see protect.rs): its
    /// history can't be changed. Filled with `in_main`, else false.
    pub protected: bool,
    /// On a local main branch only, not on a protected branch yet (not pushed). False in a
    /// repository without protected branches, where there is nothing to push it to. Filled with
    /// `in_main`, else false.
    pub main_unpushed: bool,
}

#[derive(Deserialize, Debug, Default)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct LogQuery {
    /// the revisions to list: branches, tags, `HEAD`, a commit or a range such as `origin/x..x`.
    /// Empty: every branch, tag and HEAD. The Log's branch filter is the set of branches it shows.
    #[serde(default)]
    #[cfg_attr(test, ts(as = "Option<Vec<String>>", optional))]
    pub branches: Vec<String>,
    #[cfg_attr(test, ts(optional = nullable))]
    pub author: Option<String>,
    #[cfg_attr(test, ts(optional = nullable))]
    pub text: Option<String>,
    #[cfg_attr(test, ts(optional = nullable))]
    pub path: Option<String>,
    pub skip: usize,
    /// at most this many commits; 0 = all of them
    pub limit: usize,
    /// fill `Commit::in_main`, `Commit::protected` and `Commit::main_unpushed` (costs a cheap git call, and a walk of all the
    /// branches when a ref moved since the last query; only the Log asks for it)
    #[serde(default)]
    #[cfg_attr(test, ts(as = "Option<bool>", optional))]
    pub in_main: bool,
    /// default: by date
    #[serde(default)]
    #[cfg_attr(test, ts(as = "Option<LogOrder>", optional))]
    pub order: LogOrder,
    /// follow only the first parent of merge commits (`--first-parent`): a branch's own line of
    /// history, each merge one row, without the commits it brought in
    #[serde(default)]
    #[cfg_attr(test, ts(as = "Option<bool>", optional))]
    pub first_parent: bool,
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

/// The `git log` of the Log for a query (see log_args).
struct LogArgs {
    /// `git log` with the query's order, filters, revisions and path; no skip or limit
    args: Vec<String>,
    /// the revisions it lists: the branch filter's, or every branch, tag and HEAD
    revs: Vec<String>,
    /// `git show-ref --head`
    refs: String,
}

/// The `git log` of the Log for `q`, printing `format` per commit; None when the repository has no
/// commit yet. The pages (log) and a commit's row (log_row) use the same one, so they agree.
fn log_args(repo: &Path, q: &LogQuery, format: &str) -> R<Option<LogArgs>> {
    let mut a: Vec<String> = vec![
        "log".into(),
        match q.order {
            LogOrder::Date => "--date-order",
            LogOrder::Topo => "--topo-order",
        }
        .into(),
        "--decorate=full".into(),
        // names and emails as `.mailmap` maps them: the Log shows `%aN`, and --author has to match
        // what it shows, also for someone who set log.mailmap=false
        "--use-mailmap".into(),
        format!("--format={format}"),
    ];
    if q.first_parent {
        a.push("--first-parent".into());
    }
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
    let chosen: Vec<&str> = q.branches.iter().map(String::as_str).filter(|s| !s.is_empty()).collect();
    let revs: Vec<String> = if !chosen.is_empty() {
        // a ref name from the repository (`--output=…` is a valid tag name) must not become an option
        chosen.into_iter().map(|b| not_option("revision", b).map(String::from)).collect::<R<_>>()?
    } else {
        let head = refs.lines().any(|l| l.ends_with(" HEAD"));
        if !head && !refs.lines().any(|l| l.contains(" refs/heads/") || l.contains(" refs/remotes/")) {
            return Ok(None);
        }
        let mut v: Vec<String> = ["--branches", "--remotes", "--tags"].map(String::from).into();
        if head {
            v.push("HEAD".into());
        }
        v
    };
    a.extend(revs.iter().cloned());
    a.push("--".into());
    if let Some(p) = q.path.as_ref().filter(|s| !s.trim().is_empty()) {
        a.push(p.trim().into());
    }
    Ok(Some(LogArgs { args: a, revs, refs }))
}

pub fn log(repo: &Path, q: &LogQuery) -> R<Vec<Commit>> {
    let Some(LogArgs { args: a, revs, refs }) = log_args(repo, q, "%H%x1f%P%x1f%aN%x1f%at%x1f%D%x1f%s%x1e")? else {
        return Ok(vec![]);
    };
    // the in-main check runs alongside the log
    let (raw, marks) = std::thread::scope(|s| -> R<_> {
        let check = q.in_main.then(|| s.spawn(|| main_marks(repo, &revs, &refs)));
        let raw = log_page(repo, &a, &refs, q.skip, q.limit)?;
        let marks = match check {
            Some(t) => t.join().map_err(|_| msg!("log.inMainFailed"))??,
            None => Arc::default(),
        };
        Ok((raw, marks))
    })?;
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
            in_main: marks.in_main(f[0]),
            protected: marks.protected(f[0]),
            main_unpushed: marks.main_unpushed(f[0]),
        });
    }
    Ok(out)
}

/// The row of commit `hash` in the Log for `q` (its skip and limit aside), counted from 0; None
/// when the query doesn't list it (another branch, or the author / text / path filters hide it).
/// The Log jumps to a branch's head with it, loading the pages up to that row first. Reads the
/// hashes only, and stops at the match.
pub fn log_row(repo: &Path, q: &LogQuery, hash: &str) -> R<Option<usize>> {
    use std::io::BufRead;
    let Some(l) = log_args(repo, q, "%H")? else { return Ok(None) };
    let a: Vec<&str> = l.args.iter().map(String::as_str).collect();
    let mut child = git_command(repo, &a, false, &[]).spawn().map_err(spawn_error)?;
    let out = std::io::BufReader::new(child.stdout.take().unwrap());
    let found = out.split(b'\n').map_while(Result::ok).filter(|l| !l.is_empty()).position(|l| l == hash.as_bytes());
    if found.is_some() {
        let _ = child.kill();
        let _ = child.wait();
        return Ok(found);
    }
    log_ended(&mut child)?;
    Ok(None)
}

/// Wait for a `git log` whose output was read to the end: its error message when it failed.
fn log_ended(child: &mut std::process::Child) -> R<()> {
    use std::io::Read;
    if child.wait().map_err(|e| e.to_string())?.success() {
        return Ok(());
    }
    let mut err = String::new();
    if let Some(mut e) = child.stderr.take() {
        let _ = e.read_to_string(&mut err);
    }
    Err(if err.trim().is_empty() { msg!("log.failed") } else { err.trim().to_string() })
}

/// A `git log` kept running between pages of the Log: the next page reads on where the previous
/// one stopped. With `--skip` instead, every page walked all the commits before it again, and
/// without a commit-graph file `--date-order` and `--topo-order` walk the whole history before
/// printing anything.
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
    use std::io::BufRead;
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
        log_ended(&mut c.child)?;
    } else {
        let mut kept = lock(&LOG_CURSORS);
        if kept.len() >= LOG_CURSORS_KEPT {
            kept.remove(0);
        }
        kept.push(c);
    }
    Ok(lossy(&raw))
}

/// The Log's marks on the commits of its revisions. A commit is on a main branch when it is on a
/// protected one or on a local main branch, i.e. among `unpushed` (or when it isn't in `not_main`, for a
/// repository without protected branches).
#[derive(Default)]
struct MainMarks {
    /// commits not on a protected branch (None: there is none)
    not_protected: Option<HashSet<String>>,
    /// the local main branches' commits that aren't on a protected branch (not pushed yet)
    unpushed: HashSet<String>,
    /// without protected branches: the commits not on a local main branch (None: there is none)
    not_main: Option<HashSet<String>>,
}

impl MainMarks {
    fn in_main(&self, h: &str) -> bool {
        match (&self.not_protected, &self.not_main) {
            (Some(np), _) => !np.contains(h) || self.unpushed.contains(h),
            (None, Some(nm)) => !nm.contains(h),
            (None, None) => false,
        }
    }
    fn protected(&self, h: &str) -> bool {
        self.not_protected.as_ref().is_some_and(|np| !np.contains(h))
    }
    /// `unpushed` is only filled when there are protected branches
    fn main_unpushed(&self, h: &str) -> bool {
        self.unpushed.contains(h)
    }
}

/// Recent main_marks results by repository, revisions and ref tips (most recent last): the Log asks
/// for every page and after every filter change, and the rev-list walks all the branches.
type MarksCache = Vec<(u64, Arc<MainMarks>)>;
static MAIN_MARKS: LazyLock<Mutex<MarksCache>> = LazyLock::new(Default::default);
const MAIN_MARKS_KEPT: usize = 4;

/// Which commits of `revs` are not on a main branch (a protected one, see protect.rs, or a local
/// main, master or branch of a remote's default branch's or the base branch's name) and which are
/// not on a protected one. Reused until HEAD or a ref moves or the base branch changes.
/// `refs`: `git show-ref --head`, the cache key and where the main branches are found.
fn main_marks(repo: &Path, revs: &[String], refs: &str) -> R<Arc<MainMarks>> {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    // a new base branch changes the main branches without moving a ref
    (repo, revs, refs, base_override(repo)).hash(&mut h);
    let key = h.finish();
    if let Some((_, hit)) = lock(&MAIN_MARKS).iter().find(|(k, _)| *k == key) {
        return Ok(hit.clone());
    }
    let defaults = default_branches(repo);
    let protected = protected_names(&defaults, &remote_names(repo)?);
    let (mut remote, mut local) = (Vec::new(), Vec::new());
    for r in refs.lines().filter_map(|l| l.split_once(' ')).map(|(_, r)| r) {
        if protected.contains(r) {
            remote.push(r);
        } else if is_main_ref(r) || defaults.iter().any(|d| d == r) {
            local.push(r);
        }
    }
    // the commits of `from` not reachable from `not`
    let rev_list = |from: &[&str], not: &[&str]| -> R<HashSet<String>> {
        let mut a: Vec<&str> = vec!["rev-list"];
        a.extend(from);
        a.push("--not");
        a.extend(not);
        a.push("--");
        Ok(run_s(repo, &a)?.lines().map(String::from).collect())
    };
    let revs: Vec<&str> = revs.iter().map(String::as_str).collect();
    let marks = if revs.is_empty() {
        MainMarks::default()
    } else if !remote.is_empty() {
        // usually few: a short walk
        let unpushed = if local.is_empty() { HashSet::new() } else { rev_list(&local, &remote)? };
        MainMarks { not_protected: Some(rev_list(&revs, &remote)?), unpushed, not_main: None }
    } else if !local.is_empty() {
        MainMarks { not_main: Some(rev_list(&revs, &local)?), ..Default::default() }
    } else {
        MainMarks::default()
    };
    let marks = Arc::new(marks);
    let mut kept = lock(&MAIN_MARKS);
    if kept.len() >= MAIN_MARKS_KEPT {
        kept.remove(0);
    }
    kept.push((key, marks.clone()));
    Ok(marks)
}

/// refs/heads/main or master (a remote's: see protect.rs)
fn is_main_ref(r: &str) -> bool {
    r == "refs/heads/main" || r == "refs/heads/master"
}

/// The remotes' default branches (`origin/HEAD` → `refs/remotes/origin/develop`) and the base
/// branch chosen with "Use as Base Branch…" (base_override), each with the local branch of the same
/// name (`refs/heads/develop`): a repository whose main line is `develop` or `trunk` has it as base
/// branch in Compare and Finish (base_branch), so the Log greys it too and protect.rs protects it.
pub(super) fn default_branches(repo: &Path) -> Vec<String> {
    let mut out = remote_default_branches(repo);
    if let Some(base) = base_override(repo) {
        // its remote may have been removed since: then it has no local branch to add
        if let Ok((_, local)) = split_remote_ref(repo, &base) {
            out.push(format!("refs/heads/{local}"));
        }
        out.push(format!("refs/remotes/{base}"));
    }
    out
}

/// default_branches without the chosen base branch: what the remotes' `HEAD`s point to.
fn remote_default_branches(repo: &Path) -> Vec<String> {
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

pub(super) fn commit_parents(repo: &Path, hash: &str) -> R<Vec<String>> {
    let s = run_s(repo, &["rev-list", "--parents", "-n", "1", hash])?;
    Ok(s.split_whitespace().skip(1).map(String::from).collect())
}

#[derive(Serialize, Debug, Clone, Default)]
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
    /// Log only: lines added and deleted; none for a binary file, or when the commit changes too
    /// many files to count them
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub lines: Option<LineCounts>,
}

#[derive(Serialize, Debug, Clone, Copy, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct LineCounts {
    pub added: u32,
    pub deleted: u32,
}

/// Commits with more changed files than this don't get line counts: `--numstat` diffs every file.
const MAX_COUNTED_FILES: usize = 3000;

/// The line counts of `git diff --numstat -z`, by (new) path; binary files (`-`) are left out.
fn parse_numstat(raw: &[u8]) -> HashMap<String, LineCounts> {
    let recs: Vec<String> = raw.split(|b| *b == 0).map(lossy).collect();
    let mut out = HashMap::new();
    let mut i = 0;
    while i < recs.len() {
        let rec = &recs[i];
        i += 1;
        let mut f = rec.splitn(3, '\t');
        let (Some(a), Some(d), Some(p)) = (f.next(), f.next(), f.next()) else { continue };
        // a rename or copy: an empty path, then the old and the new path as records of their own
        let path = if p.is_empty() {
            i += 2;
            recs.get(i - 1).cloned().unwrap_or_default()
        } else {
            p.to_string()
        };
        if let (Ok(added), Ok(deleted)) = (a.parse(), d.parse()) {
            out.insert(path, LineCounts { added, deleted });
        }
    }
    out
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
            out.push(ChangedFile { status: code.to_string(), path: n, orig_path: Some(o), ..Default::default() });
        } else {
            let p = recs.get(i).cloned().unwrap_or_default();
            i += 1;
            out.push(ChangedFile { status: code.to_string(), path: p, orig_path: None, ..Default::default() });
        }
    }
    out
}

/// The files changed from commit `from` to commit `to` (None: `to` is a root commit), with their
/// line counts (none past MAX_COUNTED_FILES). Both must be hashes or checked revisions.
pub(super) fn diff_files(repo: &Path, from: Option<&str>, to: &str) -> R<Vec<ChangedFile>> {
    let diff = |what: &str| match from {
        Some(p) => run(repo, &["diff", "--no-ext-diff", "--no-textconv", "-z", what, "-M", p, to]),
        None => run(repo, &["diff-tree", "--root", "--no-commit-id", "-r", "-z", what, "-M", to]),
    };
    let mut files = parse_name_status(&diff("--name-status")?);
    if files.len() <= MAX_COUNTED_FILES
        && let Ok(raw) = diff("--numstat")
    {
        let mut counts = parse_numstat(&raw);
        for f in &mut files {
            f.lines = counts.remove(&f.path);
        }
    }
    Ok(files)
}

pub fn commit_detail(repo: &Path, hash: &str) -> R<CommitDetail> {
    not_option("commit", hash)?;
    let raw = run_s(repo, &["show", "-s", "--format=%H%x1f%P%x1f%aN%x1f%aE%x1f%at%x1f%cN%x1f%cE%x1f%ct%x1f%B", hash])?;
    let f: Vec<&str> = raw.splitn(9, '\x1f').collect();
    if f.len() < 9 {
        return Err(msg!("log.readFailed"));
    }
    let parents: Vec<String> = f[1].split(' ').filter(|s| !s.is_empty()).map(String::from).collect();
    let files = diff_files(repo, parents.first().map(String::as_str), hash)?;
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
        files,
    })
}

/// The branches whose history includes a commit: where it has got to (`test`, `origin/pre`…).
#[derive(Serialize, Debug, Clone, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct ContainingBranches {
    /// local branch names, sorted
    pub local: Vec<String>,
    /// remote branches as `origin/x`, sorted; without a remote's `HEAD`
    pub remote: Vec<String>,
}

/// The local and remote branches that contain `hash` (`git for-each-ref --contains`). With a
/// commit-graph file this is quick; without one git walks the history of every branch, so the Log
/// asks for it apart from the commit's details.
pub fn containing_branches(repo: &Path, hash: &str) -> R<ContainingBranches> {
    not_option("commit", hash)?;
    let raw = run_s(repo, &["for-each-ref", "--format=%(refname)", "--contains", hash, "refs/heads", "refs/remotes"])?;
    let mut out = ContainingBranches::default();
    for l in raw.lines() {
        if let Some(n) = l.strip_prefix("refs/heads/") {
            out.local.push(n.into());
        } else if let Some(n) = l.strip_prefix("refs/remotes/")
            && !n.ends_with("/HEAD")
        {
            out.remote.push(n.into());
        }
    }
    out.local.sort();
    out.remote.sort();
    Ok(out)
}

/// The commit as an email-style patch (`git format-patch -1 --stdout`), for `git am`;
/// plain text whatever the `format.*` settings say.
pub fn commit_patch(repo: &Path, hash: &str) -> R<String> {
    not_option("commit", hash)?;
    // format-patch skips merges: `-1 <merge>` would give an ancestor instead
    if commit_parents(repo, hash)?.len() > 1 {
        return Err(msg!("log.mergePatch"));
    }
    run_s(repo, &["format-patch", "-1", "--stdout", "--no-color", "--no-attach", "--no-signature", hash])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::test_util::*;
    use std::fs;

    #[test]
    fn log_refuses_a_ref_name_that_looks_like_an_option() {
        let d = tmp_repo("log-option-ref");
        sh(&d, &["commit", "-q", "--allow-empty", "-m", "init"]);
        // relative (git log writes it in the checkout): a Windows path's `C:\` isn't valid in a ref name
        let target = d.join("clobbered");
        let tag = "--output=clobbered".to_string();
        // a valid ref name: `git clone` brings it along
        sh(&d, &["update-ref", &format!("refs/tags/{tag}"), "HEAD"]);
        assert!(log(&d, &LogQuery { branches: vec![tag.clone()], ..Default::default() }).is_err());
        // also when it is one of several
        assert!(log(&d, &LogQuery { branches: vec!["HEAD".into(), tag.clone()], ..Default::default() }).is_err());
        // by its full name, as the Log's branch tree passes it, it is a revision
        assert_eq!(log(&d, &LogQuery { branches: vec![format!("refs/tags/{tag}")], ..Default::default() }).unwrap().len(), 1);
        assert!(!target.exists(), "git log wrote the file named by the ref");
        assert!(commit_detail(&d, "--output=x").is_err());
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
    fn log_shows_and_filters_names_as_mailmap_maps_them() {
        // before: the Log showed the recorded name, but --author matched the mapped one (git's
        // log.mailmap default), so filtering by the name shown found nothing
        let d = tmp_repo("log-mailmap");
        fs::write(d.join(".mailmap"), "New Name <old@example.com>\n").unwrap();
        sh(&d, &["add", ".mailmap"]);
        sh(&d, &["-c", "user.name=old", "-c", "user.email=old@example.com", "commit", "-q", "-m", "mapped"]);
        let h = run_s(&d, &["rev-parse", "HEAD"]).unwrap().trim().to_string();
        let shown = log(&d, &LogQuery::default()).unwrap()[0].author.clone();
        assert_eq!(shown, "New Name");
        let by = |au: &str| log(&d, &LogQuery { author: Some(au.into()), ..Default::default() }).map(|cs| cs.len());
        assert_eq!(by(&shown), Ok(1));
        sh(&d, &["config", "log.mailmap", "false"]);
        assert_eq!(by(&shown), Ok(1), "also when the user turned git's default off");
        let detail = commit_detail(&d, &h).unwrap();
        assert_eq!((detail.author.as_str(), detail.committer.as_str()), ("New Name", "New Name"));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn commit_details_count_the_lines_of_each_file() {
        let d = tmp_repo("numstat");
        commit_with(&d, &[("a.txt", "1\n2\n3\n"), ("old.txt", "x\ny\nz\nw\n")], "base");
        sh(&d, &["mv", "old.txt", "new name.txt"]);
        fs::write(d.join("new name.txt"), "x\ny\nz\nW\n").unwrap();
        fs::write(d.join("bin.dat"), [0u8, 1, 2, 0]).unwrap();
        let h = commit_with(&d, &[("a.txt", "1\nTWO\n3\n4\n"), ("new name.txt", "x\ny\nz\nW\n"), ("bin.dat", "\0\x01")], "change");
        let files = commit_detail(&d, &h).unwrap().files;
        let lines = |p: &str| files.iter().find(|f| f.path == p).unwrap().lines.map(|l| (l.added, l.deleted));
        assert_eq!(lines("a.txt"), Some((2, 1)));
        assert_eq!(lines("new name.txt"), Some((1, 1)), "a renamed file is counted under its new path");
        assert_eq!(lines("bin.dat"), None);
        // the root commit too
        let root = run_s(&d, &["rev-list", "--max-parents=0", "HEAD"]).unwrap().trim().to_string();
        assert_eq!(commit_detail(&d, &root).unwrap().files.iter().find(|f| f.path == "a.txt").unwrap().lines.map(|l| l.added), Some(3));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn containing_branches_lists_where_a_commit_has_got_to() {
        let d = tmp_repo("containing");
        sh(&d, &["commit", "-q", "--allow-empty", "-m", "base"]);
        sh(&d, &["checkout", "-q", "-b", "fix"]);
        sh(&d, &["commit", "-q", "--allow-empty", "-m", "the fix"]);
        let fix = run_s(&d, &["rev-parse", "HEAD"]).unwrap().trim().to_string();
        sh(&d, &["branch", "test"]);
        sh(&d, &["branch", "pre", "main"]);
        // a remote branch that has it, and a remote HEAD, which is left out
        sh(&d, &["update-ref", "refs/remotes/origin/test", &fix]);
        sh(&d, &["symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/test"]);
        let c = containing_branches(&d, &fix).unwrap();
        assert_eq!(c.local, ["fix", "test"]);
        assert_eq!(c.remote, ["origin/test"]);
        assert!(containing_branches(&d, "--all").is_err());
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
        assert!(log(&d, &LogQuery { branches: vec!["nope".into()], limit: 5, ..Default::default() }).is_err());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn log_row_finds_a_commit_where_the_pages_list_it() {
        let d = tmp_repo("log-row");
        sh(&d, &["commit", "-q", "--allow-empty", "-m", "base"]);
        sh(&d, &["checkout", "-q", "-b", "side"]);
        sh(&d, &["commit", "-q", "--allow-empty", "-m", "side tip"]);
        sh(&d, &["checkout", "-q", "-"]);
        for i in 0..5 {
            sh(&d, &["commit", "-q", "--allow-empty", "-m", &format!("main {i}")]);
        }
        let tip = run_s(&d, &["rev-parse", "side"]).unwrap().trim().to_string();
        let all = LogQuery::default();
        let rows: Vec<String> = log(&d, &all).unwrap().into_iter().map(|c| c.hash).collect();
        let at = rows.iter().position(|h| *h == tip);
        assert!(at.is_some());
        assert_eq!(log_row(&d, &all, &tip), Ok(at));
        // a branch filter or a text filter that hides it: not listed
        let head_only = LogQuery { branches: vec!["HEAD".into()], ..Default::default() };
        assert_eq!(log_row(&d, &head_only, &tip), Ok(None));
        // a set of branches that has it: the row in that set's log, as its pages list it
        let set = LogQuery { branches: vec!["HEAD".into(), "side".into()], ..Default::default() };
        let rows: Vec<String> = log(&d, &set).unwrap().into_iter().map(|c| c.hash).collect();
        assert_eq!(rows.len(), 7);
        assert_eq!(log_row(&d, &set, &tip), Ok(rows.iter().position(|h| *h == tip)));
        let by_text = LogQuery { text: Some("main".into()), ..Default::default() };
        assert_eq!(log_row(&d, &by_text, &tip), Ok(None));
        assert_eq!(log_row(&d, &LogQuery { text: Some("side".into()), ..Default::default() }, &tip), Ok(Some(0)));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn log_order_by_date_mixes_branches_topo_keeps_them_together() {
        let d = tmp_repo("log-order");
        let at = |msg: &str, time: u32| {
            let date = format!("{time} +0000");
            let env = [("GIT_AUTHOR_DATE", date.as_str()), ("GIT_COMMITTER_DATE", date.as_str())];
            let o = run_full_env(&d, &["commit", "-q", "--allow-empty", "-m", msg], None, &env).unwrap();
            assert!(o.ok, "{}", err_of(&o));
        };
        at("base", 1_000_000_000);
        sh(&d, &["switch", "-q", "-c", "old"]);
        at("o1", 1_000_002_000);
        at("o2", 1_000_004_000);
        sh(&d, &["switch", "-q", "main"]);
        at("m1", 1_000_003_000);
        at("m2", 1_000_005_000);
        let subjects = |order: LogOrder| {
            log(&d, &LogQuery { order, ..Default::default() }).unwrap().into_iter().map(|c| c.subject).collect::<Vec<_>>()
        };
        assert_eq!(subjects(LogOrder::default()), ["m2", "o2", "m1", "o1", "base"]);
        let topo = subjects(LogOrder::Topo);
        let pos = |s: &str| topo.iter().position(|t| t == s).unwrap();
        assert_eq!(pos("o1"), pos("o2") + 1, "{topo:?}");
        assert_eq!(pos("m1"), pos("m2") + 1, "{topo:?}");
        assert_eq!(topo.last().map(String::as_str), Some("base"));
        let _ = fs::remove_dir_all(&d);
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
        sh(&r, &["remote", "add", "origin", "https://example.invalid/repo.git"]);
        sh(&r, &["update-ref", "refs/remotes/origin/main", "HEAD~1"]);
        // each commit's subject and one of its marks, from the Log's query
        let marks = |r: &Path, mark: fn(&Commit) -> bool| {
            log(r, &LogQuery { in_main: true, ..Default::default() }).unwrap().iter().map(|c| (c.subject.clone(), mark(c))).collect::<Vec<_>>()
        };
        let in_main = |r: &Path| marks(r, |c| c.in_main);
        let protected = |r: &Path| marks(r, |c| c.protected);
        let unpushed = |r: &Path| marks(r, |c| c.main_unpushed);
        let pairs = |v: &[(&str, bool)]| v.iter().map(|(s, b)| (s.to_string(), *b)).collect::<Vec<_>>();
        assert_eq!(in_main(&r), pairs(&[("f2", false), ("f1", true), ("m2", true), ("m1", true)]));
        // protected: on the remote's main (f1 and its ancestors)
        assert_eq!(protected(&r), pairs(&[("f2", false), ("f1", true), ("m2", true), ("m1", true)]));
        // a filtered query still gets the flag
        let q = LogQuery { branches: vec!["feat".into()], skip: 1, limit: 1, in_main: true, ..Default::default() };
        assert!(log(&r, &q).unwrap()[0].in_main);
        // only when asked for
        assert!(log(&r, &LogQuery::default()).unwrap().iter().all(|c| !c.in_main));
        // a ref moved: computed again, not taken from the previous query
        sh(&r, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
        assert_eq!(in_main(&r), pairs(&[("f2", true), ("f1", true), ("m2", true), ("m1", true)]));
        // on a local main branch only (m1, m2), but no protected branch to push them to: not unpushed
        sh(&r, &["update-ref", "-d", "refs/remotes/origin/main"]);
        assert_eq!(in_main(&r), pairs(&[("f2", false), ("f1", false), ("m2", true), ("m1", true)]));
        assert_eq!(unpushed(&r), pairs(&[("f2", false), ("f1", false), ("m2", false), ("m1", false)]));
        sh(&r, &["branch", "-q", "-D", "main"]);
        assert_eq!(in_main(&r), pairs(&[("f2", false), ("f1", false), ("m2", false), ("m1", false)]));
        assert!(is_main_ref("refs/heads/master"));
        assert!(!is_main_ref("refs/heads/feat/main") && !is_main_ref("refs/remotes/origin/main") && !is_main_ref("refs/tags/main"));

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
        // t2 is on the local trunk only (not pushed): on main, but not protected
        assert_eq!(protected(&t), pairs(&[("t3", false), ("t2", false), ("t1", true)]));
        assert_eq!(unpushed(&t), pairs(&[("t3", false), ("t2", true), ("t1", false)]));
        // master counts as main, locally and on the remote: m2 is on the local master only
        let m = tmp_repo("inmain-master");
        sh(&m, &["checkout", "-q", "-b", "master"]);
        c(&m, "m1");
        sh(&m, &["remote", "add", "origin", "https://example.invalid/repo.git"]);
        sh(&m, &["update-ref", "refs/remotes/origin/master", "HEAD"]);
        c(&m, "m2");
        assert_eq!(in_main(&m), pairs(&[("m2", true), ("m1", true)]));
        assert_eq!(protected(&m), pairs(&[("m2", false), ("m1", true)]));
        assert_eq!(unpushed(&m), pairs(&[("m2", true), ("m1", false)]));
        fs::remove_dir_all(&r).ok();
        fs::remove_dir_all(&t).ok();
        fs::remove_dir_all(&m).ok();
    }

    #[test]
    fn commit_patches() {
        let r = tmp_repo("patch");
        let c1 = commit_with(&r, &[("a.txt", "a\n")], "first");
        let p = commit_patch(&r, &c1).unwrap();
        assert!(p.contains("Subject: [PATCH] first") && p.contains("+a"), "{p}");
        create_branch(&r, "side", "HEAD", true).unwrap();
        commit_with(&r, &[("s.txt", "s\n")], "side");
        checkout(&r, "main", CheckoutKind::Local).unwrap();
        commit_with(&r, &[("b.txt", "b\n")], "second");
        sh(&r, &["merge", "-q", "--no-edit", "side"]);
        assert!(commit_patch(&r, "HEAD").unwrap_err() == msg!("log.mergePatch"));
        fs::remove_dir_all(&r).ok();
    }
}
