//! The Log: commits, their refs and details.

use super::*;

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
    /// default: by date
    #[serde(default)]
    #[cfg_attr(test, ts(as = "Option<LogOrder>", optional))]
    pub order: LogOrder,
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
        match q.order {
            LogOrder::Date => "--date-order",
            LogOrder::Topo => "--topo-order",
        }
        .into(),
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
            Some(t) => t.join().map_err(|_| msg!("log.inMainFailed"))??,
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
            return Err(if err.trim().is_empty() { msg!("log.failed") } else { err.trim().to_string() });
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

pub(super) fn commit_parents(repo: &Path, hash: &str) -> R<Vec<String>> {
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
        return Err(msg!("log.readFailed"));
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
        assert!(log(&d, &LogQuery { branch: Some(tag), ..Default::default() }).is_err());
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
