//! Annotate: who last changed each line.

use super::repo::has_head;
use super::*;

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
        c.summary = msg!("blame.notCommitted");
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
        summary: msg!("blame.notCommitted"),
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
                return Err(msg!("blame.isDirectory", path = path));
            }
            if meta.len() as usize > MAX_DIFF_BYTES {
                return Ok(None);
            }
            std::fs::read(&full).map(Some).map_err(|e| format!("{path}: {e}"))
        }
        Some(r) => {
            let spec = if r == INDEX { index_blob(path) } else { format!("{r}:{path}") };
            let size: usize = run_s(repo, &["cat-file", "-s", &spec])?.trim().parse().unwrap_or(0);
            if size > MAX_DIFF_BYTES {
                return Ok(None);
            }
            run(repo, &["cat-file", "blob", &spec]).map(Some)
        }
    }
}

/// The `rev` that blames the index (the staged version of the file).
pub const INDEX: &str = ":";

/// The latest blame per repository and slot (the place showing it: the Annotate tab, one side of
/// a diff): a slot shows one file at a time, so a blame still running when another starts in the
/// same slot (clicking through files, *Annotate Previous Revision*) is stopped instead of
/// finishing for nothing. Blames in other slots run on.
static BLAME_GEN: LazyLock<Mutex<HashMap<(PathBuf, String), u64>>> = LazyLock::new(Default::default);

/// `git blame --porcelain` of a file in the working tree (`rev` None, uncommitted lines included),
/// in the index (`rev` INDEX) or at a revision. Binary and very large files get a note instead of
/// lines; files with more than 50,000 lines are annotated up to there.
/// `slot`: see BLAME_GEN.
pub fn blame(repo: &Path, path: &str, rev: Option<&str>, slot: &str) -> R<Blame> {
    blame_capped(repo, path, rev, slot, MAX_BLAME_LINES)
}

fn blame_capped(repo: &Path, path: &str, rev: Option<&str>, slot: &str, cap: usize) -> R<Blame> {
    let rev = rev.map(str::trim).filter(|r| !r.is_empty());
    if let Some(r) = rev.filter(|r| *r != INDEX) {
        not_option("revision", r)?;
    }
    let Some(content) = blame_content(repo, path, rev)? else {
        return Ok(Blame { note: Some(msg!("blame.tooLarge", mb = MAX_DIFF_BYTES >> 20)), ..Default::default() });
    };
    // like git: a NUL in the first 8000 bytes, or a `binary` / `-diff` attribute
    let attr = run_s(repo, &["check-attr", "diff", "--", path]).unwrap_or_default();
    if content.iter().take(8000).any(|&b| b == 0) || attr.trim_end().ends_with(": diff: unset") {
        return Ok(Blame { binary: true, note: Some(msg!("blame.binary")), ..Default::default() });
    }
    let total_lines = content.iter().filter(|&&b| b == b'\n').count() + usize::from(content.last().is_some_and(|&b| b != b'\n'));
    let truncated = total_lines > cap;
    let done =
        |(commits, lines): (Vec<BlameCommit>, Vec<BlameLine>)| Ok(Blame { commits, lines, total_lines, truncated, ..Default::default() });
    if total_lines == 0 {
        return done((vec![], vec![]));
    }
    if rev.is_none_or(|r| r == INDEX) && !has_head(repo) {
        return done(uncommitted_blame(path, &content, cap));
    }
    let range = format!("-L1,{cap}");
    let mut args = vec!["blame", "--porcelain"];
    if truncated {
        args.push(&range);
    }
    // the index has no revision to blame: blame its content (on stdin) as an edit of HEAD's
    let staged = rev == Some(INDEX);
    match rev {
        _ if staged => args.extend(["--contents", "-"]),
        Some(r) => args.push(r),
        None => {}
    }
    args.extend(["--", path]);
    let key = (repo.to_path_buf(), slot.to_string());
    let me = {
        let mut g = lock(&BLAME_GEN);
        let n = g.entry(key.clone()).or_default();
        *n += 1;
        *n
    };
    let input = staged.then(|| content.clone());
    match run_cancellable(repo, &args, input, || lock(&BLAME_GEN).get(&key) != Some(&me)) {
        Ok(raw) => done(parse_blame(&raw)),
        // older git: a file added to the index but never committed
        Err(e) if (rev.is_none() || staged) && e.contains("no such path") => done(uncommitted_blame(path, &content, cap)),
        Err(e) => Err(e),
    }
}

// ───────── line history ─────────

/// Commits listed at most by a line history.
const MAX_LINE_HISTORY: usize = 300;

/// A commit that changed the lines a line history follows, with its change to them.
#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct LineChange {
    pub hash: String,
    pub author: String,
    pub time: i64,
    pub subject: String,
    /// the change to those lines only (git log -L)
    pub diff: crate::patch::FileDiff,
}

#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct LineHistory {
    /// newest first
    pub changes: Vec<LineChange>,
    /// the lines followed, in the revision it starts from: the one annotated, or HEAD for the
    /// working tree (the selected lines moved by uncommitted changes above them)
    pub start: u32,
    pub end: u32,
    /// more commits changed them than are listed (MAX_LINE_HISTORY)
    pub truncated: bool,
}

/// Lines `start..=end` (1-based) of the working tree's `path` as lines of HEAD's version, from the
/// uncommitted changes (`git diff -U0 HEAD`): lines added above them move them down. An end inside
/// an added block goes to the HEAD lines around it.
fn head_lines(repo: &Path, path: &str, start: u32, end: u32) -> R<(u32, u32)> {
    let raw = run(repo, &["diff", "--no-ext-diff", "--no-textconv", "--no-color", "-U0", "HEAD", "--", &lit(path)])?;
    let d = crate::patch::parse(&raw);
    // a working-tree line's HEAD line: moved by the lines added and deleted above it
    let map = |w: u32, end_side: bool| {
        let mut shift: i64 = 0;
        for h in &d.hunks {
            let (os, oc, ns, nc) = (h.old_start as i64, h.old_count as i64, h.new_start as i64, h.new_count as i64);
            // a 0-count side starts after its start line
            let new_first = if nc == 0 { ns + 1 } else { ns };
            let w = w as i64;
            if w < new_first {
                break;
            }
            if w < new_first + nc {
                // inside changed lines: the HEAD lines they replace; inside added lines (oc 0, added
                // after HEAD line os), the HEAD line after them for a start, before them for an end
                let line = match (oc, end_side) {
                    (0, false) => os + 1,
                    (0, true) => os,
                    (_, false) => os,
                    (_, true) => os + oc - 1,
                };
                return line.max(1) as u32;
            }
            shift += nc - oc;
        }
        (w as i64 - shift).max(1) as u32
    };
    let (a, b) = (map(start, false), map(end, true));
    Ok((a.min(b), a.max(b)))
}

/// The commits that changed lines `start..=end` (1-based) of `path`, newest first, each with its
/// change to them (`git log -L`), from `rev` back, or for the working tree (None) from HEAD.
pub fn line_history(repo: &Path, path: &str, rev: Option<&str>, start: u32, end: u32) -> R<LineHistory> {
    in_repo(repo, path)?;
    if start == 0 || end < start {
        return Err(msg!("annotate.badLines"));
    }
    let (from, (start, end)) = match rev {
        Some(r) => (not_option("revision", r)?.to_string(), (start, end)),
        None => {
            if !has_head(repo) || !run_full(repo, &["cat-file", "-e", &format!("HEAD:{path}")], None)?.ok {
                return Err(msg!("annotate.notInHead"));
            }
            ("HEAD".to_string(), head_lines(repo, path, start, end)?)
        }
    };
    let range = format!("-L{start},{end}:{path}");
    let max = format!("--max-count={}", MAX_LINE_HISTORY + 1);
    let args = ["log", "--no-color", "--no-ext-diff", "--no-textconv", &max, "--format=%x1e%H%x1f%aN%x1f%at%x1f%s", &range, &from, "--"];
    let raw = run_capped(repo, &args, MAX_DIFF_BYTES)?.ok_or_else(|| msg!("annotate.historyTooLarge"))?;
    let mut changes = Vec::new();
    for chunk in raw.split(|b| *b == RECORD_SEP as u8).filter(|c| !c.is_empty()) {
        let nl = chunk.iter().position(|b| *b == b'\n').unwrap_or(chunk.len());
        let head = lossy(&chunk[..nl]);
        let Some([hash, author, time, subject]) = fields(&head) else { continue };
        let patch = chunk.get(nl..).unwrap_or_default();
        let patch = &patch[patch.iter().position(|b| !b.is_ascii_whitespace()).unwrap_or(patch.len())..];
        changes.push(LineChange {
            hash: hash.into(),
            author: author.into(),
            time: time.parse().unwrap_or(0),
            subject: subject.into(),
            diff: crate::patch::parse(patch).to_view(),
        });
    }
    let truncated = changes.len() > MAX_LINE_HISTORY;
    changes.truncate(MAX_LINE_HISTORY);
    Ok(LineHistory { changes, start, end, truncated })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::test_util::*;
    use std::fs;

    #[test]
    fn line_history_lists_the_commits_that_changed_those_lines() {
        let d = tmp_repo("line-history");
        let ten: String = (1..=10).map(|i| format!("{i}\n")).collect();
        commit_with(&d, &[("f.txt", &ten)], "base");
        commit_with(&d, &[("f.txt", &ten.replace("5\n", "five\n"))], "line 5");
        commit_with(&d, &[("f.txt", &ten.replace("5\n", "five\n").replace("9\n", "nine\n"))], "line 9");
        let subjects = |h: &LineHistory| h.changes.iter().map(|c| c.subject.clone()).collect::<Vec<_>>();
        let h = line_history(&d, "f.txt", Some("HEAD"), 4, 6).unwrap();
        assert_eq!(subjects(&h), ["line 5", "base"]);
        assert!(h.changes[0].diff.hunks[0].lines.iter().any(|l| l.kind == '+' && l.text == "five"));
        // the working tree: two lines added at the top move line 5 to 7; it is followed in HEAD as 5
        fs::write(d.join("f.txt"), format!("new a\nnew b\n{}", fs::read_to_string(d.join("f.txt")).unwrap())).unwrap();
        let h = line_history(&d, "f.txt", None, 7, 7).unwrap();
        assert_eq!((h.start, h.end), (5, 5));
        assert_eq!(subjects(&h), ["line 5", "base"]);
        // a file not committed yet has no history
        fs::write(d.join("new.txt"), "x\n").unwrap();
        assert!(line_history(&d, "new.txt", None, 1, 1).is_err());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_newer_blame_stops_the_running_one() {
        let r = tmp_repo("blame-cancel");
        commit_with(&r, &[("f.txt", "a\n")], "one");
        // a git that never finishes: a newer request in its slot (bumping the generation) stops
        // it; one in another slot does not
        let key = (r.clone(), String::new());
        let me = {
            let mut g = lock(&BLAME_GEN);
            let n = g.entry(key.clone()).or_default();
            *n += 1;
            *n
        };
        let (k2, other) = (key.clone(), (r.clone(), "other".to_string()));
        let bump = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(100));
            *lock(&BLAME_GEN).entry(other).or_default() += 1;
            std::thread::sleep(std::time::Duration::from_millis(200));
            *lock(&BLAME_GEN).get_mut(&k2).unwrap() += 1;
        });
        let start = std::time::Instant::now();
        let res = run_cancellable(&r, &["-c", "alias.slow=!sleep 30", "slow"], None, || lock(&BLAME_GEN).get(&key) != Some(&me));
        bump.join().unwrap();
        assert_eq!(res, Err(cancelled_error()));
        let took = start.elapsed();
        assert!(took >= std::time::Duration::from_millis(250) && took < std::time::Duration::from_secs(5), "{took:?}");
        // finished ones work as before
        assert_eq!(blame(&r, "f.txt", None, "").unwrap().lines.len(), 1);
        let _ = fs::remove_dir_all(&r);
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
        let b = blame(&r, "f.txt", None, "").unwrap();
        assert_eq!(texts(&b), ["one", "two", "three"]);
        assert!(b.commits.len() == 1 && b.commits[0].uncommitted);
        commit(&r, "first", CommitOptions::default()).unwrap();
        let c1 = head(&r);

        // lines from two commits, grouped into runs; CRLF stripped
        fs::write(r.join("f.txt"), "one\nTWO\nthree\n").unwrap();
        stage(&r, &["f.txt".into()]).unwrap();
        commit(&r, "second", CommitOptions::default()).unwrap();
        let c2 = head(&r);
        let b = blame(&r, "f.txt", None, "").unwrap();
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
        let b = blame(&r, "f.txt", None, "").unwrap();
        assert_eq!(texts(&b), ["one", "TWO", "three", "caf\u{fffd}", "last"]);
        let un = &b.commits[b.lines[3].commit];
        assert!(un.uncommitted && un.hash.bytes().all(|c| c == b'0'));
        assert_eq!(un.summary, msg!("blame.notCommitted"));
        assert_eq!(un.previous.as_deref(), Some(c2.as_str()));
        assert_eq!(b.lines.iter().map(|l| l.first).collect::<Vec<_>>(), [true, true, true, true, false]);

        // the index: staged lines are not committed yet, the working tree's later edits do not show
        fs::write(r.join("f.txt"), "one\nTWO\nstaged\n").unwrap();
        stage(&r, &["f.txt".into()]).unwrap();
        fs::write(r.join("f.txt"), "worktree\n").unwrap();
        let b = blame(&r, "f.txt", Some(INDEX), "").unwrap();
        assert_eq!(texts(&b), ["one", "TWO", "staged"]);
        assert_eq!(&hashes(&b)[..2], [c1.as_str(), &c2]);
        assert!(b.commits[b.lines[2].commit].uncommitted);
        // a file only in the index
        fs::write(r.join("new.txt"), "n\n").unwrap();
        stage(&r, &["new.txt".into()]).unwrap();
        let b = blame(&r, "new.txt", Some(INDEX), "").unwrap();
        assert!(texts(&b) == ["n"] && b.commits[0].uncommitted);
        sh(&r, &["reset", "-q", "--", "new.txt"]);
        sh(&r, &["checkout", "-q", "HEAD", "--", "f.txt"]);

        // at a specific revision (also its parent, as "Annotate Previous Revision" does)
        let b = blame(&r, "f.txt", Some(&c2), "").unwrap();
        assert_eq!(texts(&b), ["one", "TWO", "three"]);
        let b = blame(&r, "f.txt", Some(&format!("{c2}^")), "").unwrap();
        assert_eq!(texts(&b), ["one", "two", "three"]);
        assert_eq!(hashes(&b), [c1.as_str(), &c1, &c1]);
        assert_eq!(b.lines.iter().map(|l| l.first).collect::<Vec<_>>(), [true, false, false]);

        // truncated to the cap
        let b = blame_capped(&r, "f.txt", Some(&c2), "", 2).unwrap();
        assert_eq!((b.lines.len(), b.total_lines, b.truncated), (2, 3, true));

        // follows a rename: old lines keep their commit and old path
        fs::write(r.join("f.txt"), "one\nTWO\nthree\n").unwrap();
        sh(&r, &["mv", "f.txt", "g.txt"]);
        commit(&r, "rename", CommitOptions::default()).unwrap();
        let b = blame(&r, "g.txt", None, "").unwrap();
        assert_eq!(hashes(&b), [c1.as_str(), &c2, &c1]);
        assert_eq!(b.commits[b.lines[0].commit].path, "f.txt");

        // added to the index but never committed
        fs::write(r.join("new.txt"), "n\n").unwrap();
        stage(&r, &["new.txt".into()]).unwrap();
        let b = blame(&r, "new.txt", None, "").unwrap();
        assert_eq!(texts(&b), ["n"]);
        assert!(b.commits[0].uncommitted);

        // binary file: a note, no lines
        fs::write(r.join("bin.dat"), b"a\0b\n").unwrap();
        stage(&r, &["bin.dat".into()]).unwrap();
        commit(&r, "bin", CommitOptions::default()).unwrap();
        let b = blame(&r, "bin.dat", None, "").unwrap();
        assert!(b.binary && b.lines.is_empty() && b.note.is_some());
        assert!(blame(&r, "bin.dat", Some("HEAD"), "").unwrap().binary);

        // empty file
        fs::write(r.join("empty"), "").unwrap();
        let b = blame(&r, "empty", None, "").unwrap();
        assert!(b.lines.is_empty() && b.note.is_none());

        // paths that look like options, odd names, escaping paths, option-like revisions
        fs::write(r.join("-n.txt"), "dash\n").unwrap();
        stage(&r, &["-n.txt".into()]).unwrap();
        commit(&r, "dash name", CommitOptions::default()).unwrap();
        let b = blame(&r, "-n.txt", None, "").unwrap();
        assert_eq!(texts(&b), ["dash"]);
        assert_eq!(blame(&r, "-n.txt", Some("HEAD"), "").unwrap().commits[0].path, "-n.txt");
        #[cfg(not(windows))] // tabs aren't allowed in Windows file names; git quotes them in its output
        {
            fs::write(r.join("tab\there.txt"), "tab\n").unwrap();
            stage(&r, &["tab\there.txt".into()]).unwrap();
            commit(&r, "tab name", CommitOptions::default()).unwrap();
            assert_eq!(blame(&r, "tab\there.txt", None, "").unwrap().commits[0].path, "tab\there.txt");
        }
        assert!(blame(&r, "f.txt", Some("--reverse"), "").is_err());
        assert!(blame(&r, "../x", None, "").is_err());
        assert!(blame(&r, "missing.txt", None, "").is_err());
        assert!(blame(&r, "missing.txt", Some("HEAD"), "").is_err());
        fs::remove_dir_all(&r).ok();
    }

    #[test]
    fn unquote_paths() {
        assert_eq!(unquote_path("plain name"), "plain name");
        assert_eq!(unquote_path("\"a\\tb\\\"c\\\\d\""), "a\tb\"c\\d");
        assert_eq!(unquote_path("\"caf\\303\\251\""), "café");
    }
}
