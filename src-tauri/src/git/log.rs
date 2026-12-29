//! The Log: commits, their refs and details.

use super::base::{MAIN_BRANCH_NAMES, base_override, default_branches};
use super::cache::{Recent, hash_key};
use super::protect::protected_names;
use super::repo::commit_parents;
use super::*;

str_enum!(
    /// A ref label on a commit in the Log.
    #[derive(Default)]
    RefKind { #[default] Head = "head", Local = "local", Remote = "remote", Tag = "tag" }
);

str_enum!(
    /// The order of the Log's commits. Both list every commit above its parents.
    #[derive(Default)]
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

#[derive(Deserialize, Debug, Clone, Default)]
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

/// The `git log` of the Log for `q`, printing `format` per commit; None when the repository, or the
/// current branch when only that is asked for, has no commit yet. The pages (log) and a commit's row
/// (log_row) use the same one, so they agree.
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
    let head = refs.lines().any(|l| l.ends_with(" HEAD"));
    let revs: Vec<String> = if !chosen.is_empty() {
        // the current branch has no commit yet (a new repository, an orphan branch): git fails on HEAD
        let chosen: Vec<&str> = chosen.into_iter().filter(|b| head || *b != "HEAD").collect();
        if chosen.is_empty() {
            return Ok(None);
        }
        // a ref name from the repository (`--output=…` is a valid tag name) must not become an option
        chosen.into_iter().map(|b| not_option("revision", b).map(String::from)).collect::<R<_>>()?
    } else {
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

/// The commit the text filter names by its hash: 7 or more hex digits (git's own short hashes) that
/// are the start of exactly one commit's hash. The Log lists it first, whatever its message says and
/// the other filters hide, then the commits whose message has the text (`This reverts commit …`).
fn commit_by_hash(repo: &Path, q: &LogQuery) -> Option<String> {
    let t = q.text.as_deref()?.trim();
    if !(7..=64).contains(&t.len()) || !t.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    // in a partial clone git would ask the remote for a commit it doesn't have
    let args = ["rev-parse", "--verify", "--quiet", &format!("{t}^{{commit}}")];
    let hash = run_op_env(repo, &args, None, &[("GIT_NO_LAZY_FETCH", "1")]).ok()?.lines().next()?.to_string();
    // a branch of that name, or a tag object's hash, leads to a commit with another one
    hash.starts_with(&t.to_ascii_lowercase()).then_some(hash)
}

pub fn log(repo: &Path, q: &LogQuery) -> R<Vec<Commit>> {
    let Some(hash) = commit_by_hash(repo, q) else { return log_matching(repo, q) };
    // it takes the first row: the others' rows are one further down
    let mut out = Vec::new();
    if q.skip == 0 {
        // `^!`: without its parents, else git walks all the history before it first (see LogCursor)
        let only = LogQuery { branches: vec![format!("{hash}^!")], in_main: q.in_main, ..Default::default() };
        out = log_matching(repo, &only)?;
    }
    if q.skip > 0 || q.limit != 1 {
        let rest =
            LogQuery { skip: q.skip.saturating_sub(1), limit: if q.skip == 0 { q.limit.saturating_sub(1) } else { q.limit }, ..q.clone() };
        out.extend(log_matching(repo, &rest)?);
    }
    Ok(out)
}

/// The commits of `q` that all its filters let through.
fn log_matching(repo: &Path, q: &LogQuery) -> R<Vec<Commit>> {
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
    for rec in raw.split(RECORD_SEP) {
        let Some([hash, parents, author, time, refs, subject]) = fields(rec.trim_start_matches('\n')) else { continue };
        out.push(Commit {
            hash: hash.into(),
            parents: parents.split(' ').filter(|s| !s.is_empty()).map(String::from).collect(),
            author: author.into(),
            time: time.parse().unwrap_or(0),
            refs: parse_refs(refs),
            subject: subject.into(),
            in_main: marks.in_main(hash),
            protected: marks.protected(hash),
            main_unpushed: marks.main_unpushed(hash),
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
    let named = commit_by_hash(repo, q);
    if named.as_deref() == Some(hash) {
        return Ok(Some(0));
    }
    let Some(l) = log_args(repo, q, "%H")? else { return Ok(None) };
    let a: Vec<&str> = l.args.iter().map(String::as_str).collect();
    let mut git = start(git_command(repo, &a, false, &[]), None)?;
    let found = (&mut git).split(b'\n').map_while(Result::ok).filter(|l| !l.is_empty()).position(|l| l == hash.as_bytes());
    if found.is_some() {
        return Ok(found.map(|row| row + named.is_some() as usize)); // dropping `git` stops it
    }
    log_ended(&mut git)?;
    Ok(None)
}

/// Wait for a `git log` whose output was read to the end: its error message when it failed.
fn log_ended(git: &mut Running) -> R<()> {
    let (ok, err) = git.end(None)?;
    if ok {
        return Ok(());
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
    /// stopped when the cursor is dropped
    git: Running,
}

/// The kept cursors by their key and `next`: a page that starts there continues one.
static LOG_CURSORS: LazyLock<Mutex<Recent<(u64, usize), LogCursor>>> = LazyLock::new(|| {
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
    Mutex::new(Recent::new(LOG_CURSORS_KEPT))
});
const LOG_CURSORS_KEPT: usize = 2;
const LOG_CURSOR_IDLE: std::time::Duration = std::time::Duration::from_secs(30);

/// Up to `limit` records (0 = all) of `git <args>` after the first `skip`, raw. Continues a kept
/// `git log` when the previous page of the same query and refs ended at `skip`.
fn log_page(repo: &Path, args: &[String], refs: &str, skip: usize, limit: usize) -> R<String> {
    use std::io::BufRead;
    let key = hash_key((repo, args, refs));
    let found = lock(&LOG_CURSORS).take(&(key, skip));
    let mut c = match found {
        Some(c) => c,
        None => {
            let mut a: Vec<&str> = vec![args[0].as_str()];
            let skip_arg = format!("--skip={skip}");
            a.push(&skip_arg);
            a.extend(args[1..].iter().map(String::as_str));
            let git = start(git_command(repo, &a, false, &[]), None)?;
            LogCursor { key, next: skip, used: std::time::Instant::now(), git }
        }
    };
    let mut raw = Vec::new();
    let mut n = 0;
    let mut ended = false;
    while limit == 0 || n < limit {
        let before = raw.len();
        if c.git.read_until(RECORD_SEP as u8, &mut raw).map_err(|e| e.to_string())? == 0 {
            ended = true;
            break;
        }
        if raw[before..].iter().any(|b| !b.is_ascii_whitespace() && *b != RECORD_SEP as u8) {
            n += 1;
        }
    }
    c.next += n;
    c.used = std::time::Instant::now();
    if ended {
        log_ended(&mut c.git)?;
    } else {
        lock(&LOG_CURSORS).put((c.key, c.next), c);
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
static MAIN_MARKS: Mutex<Recent<u64, Arc<MainMarks>>> = Mutex::new(Recent::new(4));

/// Which commits of `revs` are not on a main branch (a protected one, see protect.rs, or a local
/// main, master or branch of a remote's default branch's or the base branch's name) and which are
/// not on a protected one. Reused until HEAD or a ref moves or the base branch changes.
/// `refs`: `git show-ref --head`, the cache key and where the main branches are found.
fn main_marks(repo: &Path, revs: &[String], refs: &str) -> R<Arc<MainMarks>> {
    // a new base branch changes the main branches without moving a ref
    let key = hash_key((repo, revs, refs, base_override(repo)));
    if let Some(hit) = lock(&MAIN_MARKS).get(&key) {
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
    lock(&MAIN_MARKS).put(key, marks.clone());
    Ok(marks)
}

/// refs/heads/main or master (a remote's: see protect.rs)
fn is_main_ref(r: &str) -> bool {
    r.strip_prefix("refs/heads/").is_some_and(|b| MAIN_BRANCH_NAMES.contains(&b))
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
/// line counts (none past MAX_COUNTED_FILES). Both must be hashes or checked revisions. Two runs on
/// purpose: listing the files is cheap, counting lines means diffing each one, so the count is only
/// asked for once the list is known to be short enough.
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
    let [full_hash, parents, author, email, author_time, committer, committer_email, commit_time, message] =
        fields(&raw).ok_or_else(|| msg!("log.readFailed"))?;
    let parents: Vec<String> = parents.split(' ').filter(|s| !s.is_empty()).map(String::from).collect();
    let files = diff_files(repo, parents.first().map(String::as_str), hash)?;
    Ok(CommitDetail {
        hash: full_hash.into(),
        parents,
        author: author.into(),
        email: email.into(),
        author_time: author_time.parse().unwrap_or(0),
        committer: committer.into(),
        committer_email: committer_email.into(),
        commit_time: commit_time.parse().unwrap_or(0),
        message: message.trim_end().into(),
        files,
    })
}

/// The subjects of the commits `to` has and `from` doesn't, oldest first (`git log from..to`):
/// what merging `to` into `from` brings in, and a squash's default message.
pub fn incoming_subjects(repo: &Path, from: &str, to: &str) -> R<Vec<String>> {
    let range = format!("{}..{}", not_option("revision", from)?, not_option("revision", to)?);
    Ok(run_s(repo, &["log", "--reverse", "--format=%s", &range, "--"])?.lines().map(String::from).collect())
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

    /// An empty repository has no log; then the first commit, with its branch and its details.
    #[test]
    fn log_and_details_of_a_first_commit() {
        let r = TempDir::repo("first-commit");
        let head = LogQuery { branches: vec!["HEAD".into()], ..Default::default() };
        assert!(log(&r, &LogQuery::default()).unwrap().is_empty());
        assert!(log(&r, &head).unwrap().is_empty(), "the current branch has no commit yet: no error");
        fs::write(r.join("a.txt"), "a\n").unwrap();
        fs::write(r.join("new file.txt"), "x\n").unwrap();
        let st = status(&r).unwrap();
        assert!(st.files.len() == 2 && st.files.iter().all(|f| f.untracked), "{:?}", st.files);
        stage(&r, &["a.txt".into(), "new file.txt".into()]).unwrap();
        commit(&r, "first\n\nbody", CommitOptions::default()).unwrap();
        let commits = log(&r, &LogQuery::default()).unwrap();
        assert_eq!(commits.len(), 1);
        assert!(commits[0].parents.is_empty());
        assert_eq!((commits[0].refs[0].name.as_str(), commits[0].refs[0].current), ("main", true));
        let det = commit_detail(&r, &commits[0].hash).unwrap();
        assert_eq!(det.files.len(), 2);
        assert_eq!(det.message, "first\n\nbody");
    }

    #[test]
    fn log_refuses_a_ref_name_that_looks_like_an_option() {
        let d = TempDir::repo("log-option-ref");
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
    }

    #[test]
    fn log_author_filter_is_plain_text() {
        let d = TempDir::repo("log-author");
        sh(&d, &["-c", "user.name=dependabot[bot]", "commit", "-q", "--allow-empty", "-m", "bump"]);
        sh(&d, &["commit", "-q", "--allow-empty", "-m", "other"]);
        let by = |author: &str, text: Option<&str>| {
            log(&d, &LogQuery { author: Some(author.into()), text: text.map(String::from), ..Default::default() }).map(|cs| cs.len())
        };
        assert_eq!(by("dependabot[bot]", None), Ok(1));
        assert_eq!(by("DEPENDABOT[bot]", Some("bump")), Ok(1));
        assert_eq!(by("foo[", None), Ok(0), "an unbalanced bracket is no regex error");
    }

    #[test]
    fn log_shows_and_filters_names_as_mailmap_maps_them() {
        // before: the Log showed the recorded name, but --author matched the mapped one (git's
        // log.mailmap default), so filtering by the name shown found nothing
        let d = TempDir::repo("log-mailmap");
        fs::write(d.join(".mailmap"), "New Name <old@example.com>\n").unwrap();
        sh(&d, &["add", ".mailmap"]);
        sh(&d, &["-c", "user.name=old", "-c", "user.email=old@example.com", "commit", "-q", "-m", "mapped"]);
        let h = rev(&d, "HEAD");
        let shown = log(&d, &LogQuery::default()).unwrap()[0].author.clone();
        assert_eq!(shown, "New Name");
        let by = |au: &str| log(&d, &LogQuery { author: Some(au.into()), ..Default::default() }).map(|cs| cs.len());
        assert_eq!(by(&shown), Ok(1));
        sh(&d, &["config", "log.mailmap", "false"]);
        assert_eq!(by(&shown), Ok(1), "also when the user turned git's default off");
        let detail = commit_detail(&d, &h).unwrap();
        assert_eq!((detail.author.as_str(), detail.committer.as_str()), ("New Name", "New Name"));
    }

    #[test]
    fn commit_details_count_the_lines_of_each_file() {
        let d = TempDir::repo("numstat");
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
    }

    #[test]
    fn containing_branches_lists_where_a_commit_has_got_to() {
        let d = TempDir::repo("containing");
        sh(&d, &["commit", "-q", "--allow-empty", "-m", "base"]);
        sh(&d, &["checkout", "-q", "-b", "fix"]);
        sh(&d, &["commit", "-q", "--allow-empty", "-m", "the fix"]);
        let fix = rev(&d, "HEAD");
        sh(&d, &["branch", "test"]);
        sh(&d, &["branch", "pre", "main"]);
        // a remote branch that has it, and a remote HEAD, which is left out
        sh(&d, &["update-ref", "refs/remotes/origin/test", &fix]);
        sh(&d, &["symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/test"]);
        let c = containing_branches(&d, &fix).unwrap();
        assert_eq!(c.local, ["fix", "test"]);
        assert_eq!(c.remote, ["origin/test"]);
        assert!(containing_branches(&d, "--all").is_err());
    }

    #[test]
    fn log_pages_continue_where_the_previous_one_stopped() {
        let d = TempDir::repo("log-pages");
        for i in 0..25 {
            sh(&d, &["commit", "-q", "--allow-empty", "-m", &format!("c{i}")]);
        }
        let page = |skip: usize, limit: usize| {
            log(&d, &LogQuery { skip, limit, ..Default::default() }).unwrap().into_iter().map(|c| c.subject).collect::<Vec<_>>()
        };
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
    }

    /// A hash in the text filter finds its commit, outside the chosen branches too, and the commits
    /// that mention it; pages and rows count both. Hex digits that name no commit are plain text.
    #[test]
    fn log_text_filter_finds_a_commit_by_its_hash() {
        let d = TempDir::repo("log-hash");
        sh(&d, &["commit", "-q", "--allow-empty", "-m", "base"]);
        sh(&d, &["checkout", "-q", "-b", "side"]);
        sh(&d, &["commit", "-q", "--allow-empty", "-m", "wanted"]);
        let hash = rev(&d, "side");
        sh(&d, &["checkout", "-q", "main"]);
        for i in 0..3 {
            sh(&d, &["commit", "-q", "--allow-empty", "-m", &format!("revert {i} of {}", &hash[..12])]);
        }
        sh(&d, &["commit", "-q", "--allow-empty", "-m", "ticket 1234567"]);
        let q = |text: &str, skip, limit| LogQuery {
            text: Some(text.into()),
            branches: vec!["main".into()],
            skip,
            limit,
            ..Default::default()
        };
        let subjects = |q: LogQuery| log(&d, &q).unwrap().into_iter().map(|c| c.subject).collect::<Vec<_>>();
        let short = hash[..8].to_uppercase();
        let wanted = ["wanted", "revert 2 of", "revert 1 of", "revert 0 of"];
        let all = subjects(q(&short, 0, 0));
        assert!(all.len() == 4 && all.iter().zip(wanted).all(|(s, w)| s.starts_with(w)), "{all:?}");
        let paged: Vec<String> = [(0, 1), (1, 2), (3, 2)].into_iter().flat_map(|(s, l)| subjects(q(&short, s, l))).collect();
        assert_eq!(paged, all);
        assert_eq!(log_row(&d, &q(&short, 0, 0), &hash), Ok(Some(0)));
        assert_eq!(log_row(&d, &q(&short, 0, 0), &rev(&d, "main~1")), Ok(Some(1)));
        assert_eq!(subjects(q("1234567", 0, 0)), ["ticket 1234567"]);
        assert!(subjects(q(&hash[..6], 0, 0)).iter().all(|s| s.starts_with("revert")), "too short for a hash");
    }

    #[test]
    fn log_row_finds_a_commit_where_the_pages_list_it() {
        let d = TempDir::repo("log-row");
        sh(&d, &["commit", "-q", "--allow-empty", "-m", "base"]);
        sh(&d, &["checkout", "-q", "-b", "side"]);
        sh(&d, &["commit", "-q", "--allow-empty", "-m", "side tip"]);
        sh(&d, &["checkout", "-q", "-"]);
        for i in 0..5 {
            sh(&d, &["commit", "-q", "--allow-empty", "-m", &format!("main {i}")]);
        }
        let tip = rev(&d, "side");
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
    }

    #[test]
    fn log_order_by_date_mixes_branches_topo_keeps_them_together() {
        let d = TempDir::repo("log-order");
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
    }

    #[test]
    fn log_marks_commits_in_main() {
        let r = TempDir::repo("inmain");
        let c = |r: &Path, msg: &str| {
            fs::write(r.join("f.txt"), msg).unwrap();
            stage(r, &["f.txt".into()]).unwrap();
            commit(r, msg, CommitOptions::default()).unwrap();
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
            log(r, &LogQuery { in_main: true, ..Default::default() })
                .unwrap()
                .iter()
                .map(|c| (c.subject.clone(), mark(c)))
                .collect::<Vec<_>>()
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
        let t = TempDir::repo("inmain-trunk");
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
        let m = TempDir::repo("inmain-master");
        sh(&m, &["checkout", "-q", "-b", "master"]);
        c(&m, "m1");
        sh(&m, &["remote", "add", "origin", "https://example.invalid/repo.git"]);
        sh(&m, &["update-ref", "refs/remotes/origin/master", "HEAD"]);
        c(&m, "m2");
        assert_eq!(in_main(&m), pairs(&[("m2", true), ("m1", true)]));
        assert_eq!(protected(&m), pairs(&[("m2", false), ("m1", true)]));
        assert_eq!(unpushed(&m), pairs(&[("m2", true), ("m1", false)]));
    }

    #[test]
    fn commit_patches() {
        let r = TempDir::repo("patch");
        let c1 = commit_with(&r, &[("a.txt", "a\n")], "first");
        let p = commit_patch(&r, &c1).unwrap();
        assert!(p.contains("Subject: [PATCH] first") && p.contains("+a"), "{p}");
        create_branch(&r, "side", "HEAD", true).unwrap();
        commit_with(&r, &[("s.txt", "s\n")], "side");
        checkout(&r, "main", CheckoutKind::Local).unwrap();
        commit_with(&r, &[("b.txt", "b\n")], "second");
        sh(&r, &["merge", "-q", "--no-edit", "side"]);
        assert!(commit_patch(&r, "HEAD").unwrap_err() == msg!("log.mergePatch"));
    }
}
