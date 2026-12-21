//! Compare two revisions, or one with the working tree.

use super::diff::{Src, diff_view, tree_diff, with_images};
use super::*;
use std::time::SystemTime;

str_enum!(
    /// Compare A with B: "merge-base" diffs merge-base(A, B) → B, "direct" diffs A → B.
    CompareMode { #[default] MergeBase = "merge-base", Direct = "direct" }
);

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
pub(super) fn resolve_commit(repo: &Path, rev: &str) -> R<String> {
    let rev = rev.trim();
    if rev.is_empty() {
        return Err(msg!("compare.noRevision"));
    }
    not_option("revision", rev)?;
    match run_s(repo, &["rev-parse", "--verify", "--quiet", &format!("{rev}^{{commit}}")]) {
        Ok(h) if !h.trim().is_empty() => Ok(h.trim().to_string()),
        _ => Err(msg!("compare.unknownRevision", rev = rev)),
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
        None => resolve_commit(repo, "HEAD").map_err(|_| msg!("compare.noCommits")),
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
    let q = LogQuery { branches: vec![format!("{from}..{to}")], limit: MAX_COMPARE_COMMITS + 1, ..Default::default() };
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
    let side = |base: String, merge_base: Option<String>, mode: CompareMode, note: Option<String>| CompareFiles {
        a: a.clone(),
        b: b.clone(),
        base,
        merge_base,
        mode,
        note,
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
            Err(_) => return Ok(side(a.clone(), None, CompareMode::Direct, Some(msg!("compare.noCommitsDirect")))),
        },
    };
    Ok(match merge_base(repo, &a, &tip)? {
        Some(mb) => side(mb.clone(), Some(mb), CompareMode::MergeBase, None),
        None => side(a.clone(), None, CompareMode::Direct, Some(msg!("compare.unrelatedDirect"))),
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
            file: ChangedFile { status: "?".into(), path, orig_path: None, ..Default::default() },
            src: "untracked".into(),
            dst: None,
            dst_mode: String::new(),
        }));
        changes.sort_by(|x, y| x.file.path.cmp(&y.file.path));
        // the new side is the working tree: hash what git didn't (modified or untracked files)
        let todo: Vec<String> = changes.iter().filter(|c| c.dst.is_none() && c.file.status != "D").map(|c| c.file.path.clone()).collect();
        let untracked: HashSet<&str> = changes.iter().filter(|c| c.file.status == "?").map(|c| c.file.path.as_str()).collect();
        let hashed = hash_worktree_files(repo, &todo, &untracked);
        // only the file's stat data changed (touched, or rewritten with the same content): with
        // diff.autoRefreshIndex off (see run_full_env) git lists it, the content is the same
        changes.retain(|c| {
            let same = |b: &WorktreeBlob| c.src == format!("{}:{}", c.dst_mode, short_id(&b.id));
            !(c.dst.is_none() && c.file.status == "M" && hashed.get(&c.file.path).is_some_and(same))
        });
        for c in changes.iter_mut().filter(|c| c.dst.is_none()) {
            c.dst = Some(match hashed.get(&c.file.path) {
                _ if c.file.status == "D" => "deleted".into(),
                // tracked: the mode git reported for the working tree file
                Some(b) => format!("{}:{}", if c.dst_mode.is_empty() { &b.mode } else { &c.dst_mode }, b.id),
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
    let side = |mode: &str, blob: &str| format!("{mode}:{}", short_id(blob));
    let mut out = Vec::new();
    let mut i = 0;
    while i < recs.len() {
        let rec = &recs[i];
        i += 1;
        let Some(meta) = rec.strip_prefix(':') else { continue };
        let Some([src_mode, dst_mode, src_blob, dst_blob, status]) = fields_by(meta, ' ') else { continue };
        let code = status.chars().next().unwrap_or('M');
        let (orig, path) = if code == 'R' || code == 'C' {
            i += 2;
            (recs.get(i - 2).cloned(), recs.get(i - 1).cloned().unwrap_or_default())
        } else {
            i += 1;
            (None, recs.get(i - 1).cloned().unwrap_or_default())
        };
        // all zeros on the new side: a deleted file, or a working tree file that differs from the index
        let dst = (!dst_blob.bytes().all(|c| c == b'0')).then(|| side(dst_mode, dst_blob));
        out.push(RawChange {
            file: ChangedFile { status: code.to_string(), path, orig_path: orig, ..Default::default() },
            src: side(src_mode, src_blob),
            dst,
            dst_mode: dst_mode.to_string(),
        });
    }
    out
}

/// How many hex digits of a blob id compare's fingerprints keep, for git's ids (parse_raw) and the
/// working tree's (hash_worktree_files) alike, so that the two compare equal: 64 bits tell the
/// versions of a file apart as well as the whole id, in a fingerprint a quarter of the length.
const FINGERPRINT_ID_LEN: usize = 16;

/// `id` cut to FINGERPRINT_ID_LEN.
fn short_id(id: &str) -> &str {
    &id[..id.len().min(FINGERPRINT_ID_LEN)]
}

/// A working tree file as compare's fingerprints see it: its mode and an id of its content.
#[derive(Debug, Clone, PartialEq)]
struct WorktreeBlob {
    mode: String,
    /// the blob id as `git add` would store it (short_id), or for what isn't hashed so: `link-…`,
    /// `stat-…`, `bytes-…` or `dir` (see hash_worktree_files)
    id: String,
}

/// The WorktreeBlob of working tree files, the blob as `git add` would store it (clean filters and
/// line endings applied, so a file reads the same whether or not its index entry is fresh).
/// Symlinks hash their target, folders (nested repositories) get a constant; files that vanished
/// are left out. Untracked files over MAX_DIFF_BYTES (archives, datasets, build output git doesn't
/// ignore) aren't read: their size and modification time stand in for the hash. Only a tracked
/// file's hash is compared with git's (to drop files only touched), and a diff isn't shown past that
/// size anyway.
fn hash_worktree_files(repo: &Path, paths: &[String], untracked: &HashSet<&str>) -> HashMap<String, WorktreeBlob> {
    let mut out = HashMap::new();
    let mut to_hash = Vec::new();
    // the files hashed now, with the size and time to keep their hash under (WORKTREE_HASHES)
    let mut stats = HashMap::new();
    for p in paths {
        match blob_without_hashing(repo, p, untracked.contains(p.as_str())) {
            Unhashed::Known(b) => {
                out.insert(p.clone(), b);
            }
            Unhashed::Hash { mode, stat } => {
                stats.extend(stat.map(|s| (p.clone(), s)));
                to_hash.push((p.clone(), mode));
            }
            Unhashed::Missing => {}
        }
    }
    out.extend(hash_contents(repo, to_hash));
    remember_hashes(repo, paths, stats, &out);
    out
}

/// What blob_without_hashing found out about a working tree file.
enum Unhashed {
    Known(WorktreeBlob),
    /// its content must be hashed; `stat`: its size and modification time, when known
    Hash {
        mode: String,
        stat: Option<(u64, SystemTime)>,
    },
    /// no such file (or a path outside the checkout)
    Missing,
}

/// A working tree file's WorktreeBlob where that needs no hashing: a symlink, a large untracked
/// file, a folder, or a file whose hash is kept from before (WORKTREE_HASHES).
fn blob_without_hashing(repo: &Path, p: &str, untracked: bool) -> Unhashed {
    let Ok(full) = in_repo(repo, p) else { return Unhashed::Missing };
    let known = |mode: &str, id: String| Unhashed::Known(WorktreeBlob { mode: mode.into(), id });
    match std::fs::symlink_metadata(&full) {
        Ok(m) if m.file_type().is_symlink() => {
            let target = std::fs::read_link(&full).map(|t| t.to_string_lossy().into_owned()).unwrap_or_default();
            known("120000", format!("link-{}", patch::fingerprint(target.as_bytes())))
        }
        Ok(m) if m.is_file() && m.len() > MAX_DIFF_BYTES as u64 && untracked => {
            let at = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
            known(&file_mode(&m), format!("stat-{}-{at}", m.len()))
        }
        Ok(m) if m.is_file() => {
            let mode = file_mode(&m);
            let Ok(modified) = m.modified() else { return Unhashed::Hash { mode, stat: None } };
            match lock(&WORKTREE_HASHES).get(&(repo.to_path_buf(), p.to_string())) {
                Some(k) if k.len == m.len() && k.modified == modified && k.blob.mode == mode => Unhashed::Known(k.blob.clone()),
                _ => Unhashed::Hash { mode, stat: Some((m.len(), modified)) },
            }
        }
        Ok(_) => known("160000", "dir".into()),
        Err(_) => Unhashed::Missing,
    }
}

/// The WorktreeBlob of each of `files` (path, mode), from one `git hash-object` for all; files it
/// can't take, or all of them should it fail, are hashed here instead.
fn hash_contents(repo: &Path, files: Vec<(String, String)>) -> HashMap<String, WorktreeBlob> {
    let mut out = HashMap::new();
    // hash-object reads a path per line, so odd names are hashed here
    let (batch, mut rest): (Vec<_>, Vec<_>) = files.into_iter().partition(|(p, _)| !p.contains('\n') && !p.starts_with('"'));
    if !batch.is_empty() {
        let input = batch.iter().map(|(p, _)| format!("{p}\n")).collect::<String>().into_bytes();
        match run_full(repo, &["hash-object", "--stdin-paths"], Some(input)) {
            Ok(o) if o.ok && String::from_utf8_lossy(&o.stdout).lines().count() == batch.len() => {
                for ((p, mode), id) in batch.into_iter().zip(String::from_utf8_lossy(&o.stdout).lines()) {
                    out.insert(p, WorktreeBlob { mode, id: short_id(id).to_string() });
                }
            }
            // e.g. a file vanished meanwhile
            _ => rest.extend(batch),
        }
    }
    for (p, mode) in rest {
        if let Some(c) = in_repo(repo, &p).ok().and_then(|f| std::fs::read(f).ok()) {
            out.insert(p, WorktreeBlob { mode, id: format!("bytes-{}", patch::fingerprint(&c)) });
        }
    }
    out
}

/// Keep the hashes of the files hashed now (`stats`: their size and time), except files written in
/// the last 2 s: another write within the same mtime tick and with the same size would go unnoticed
/// (git's "racy" files). `paths`: all the files this compare asked for.
fn remember_hashes(repo: &Path, paths: &[String], stats: HashMap<String, (u64, SystemTime)>, hashed: &HashMap<String, WorktreeBlob>) {
    let now = SystemTime::now();
    let mut kept = lock(&WORKTREE_HASHES);
    if kept.len() > WORKTREE_HASHES_KEPT {
        // what this compare still needs stays (also past the limit): clearing everything would have
        // a working tree with more changed files than that read all of them on every reload
        let wanted: HashSet<&String> = paths.iter().collect();
        kept.retain(|(r, p), _| r == repo && wanted.contains(p));
    }
    for (p, (len, modified)) in stats {
        let settled = now.duration_since(modified).is_ok_and(|d| d.as_secs() >= 2);
        if let (true, Some(blob)) = (settled, hashed.get(&p)) {
            kept.insert((repo.to_path_buf(), p), KeptBlob { len, modified, blob: blob.clone() });
        }
    }
}

/// A WorktreeBlob with the size and modification time of the file it was hashed from.
struct KeptBlob {
    len: u64,
    modified: SystemTime,
    blob: WorktreeBlob,
}

/// Hashes of working tree files by repository and path: Compare against the working tree reloads
/// up to once a second, and reading and hashing every modified and untracked file each time costs
/// most of it.
static WORKTREE_HASHES: LazyLock<Mutex<HashMap<(PathBuf, String), KeptBlob>>> = LazyLock::new(Default::default);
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
        return file_diff(repo, path, None, LocalChange::Untracked, None);
    }
    let new = b.map_or(Src::Worktree(path), |b| Src::at(b, path));
    with_images(repo, d, path, Some(Src::at(base, orig.unwrap_or(path))), new)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::test_util::*;
    use std::fs;

    #[test]
    fn big_untracked_files_are_not_read() {
        let d = tmp_repo("compare-big");
        fs::write(d.join("big.bin"), vec![1u8; MAX_DIFF_BYTES + 1]).unwrap();
        let paths = ["big.bin".to_string()];
        let untracked: HashSet<&str> = ["big.bin"].into();
        let id = &hash_worktree_files(&d, &paths, &untracked)["big.bin"].id;
        assert!(id.starts_with(&format!("stat-{}-", MAX_DIFF_BYTES + 1)), "{id}");
        // a tracked file is hashed as before
        assert!(!hash_worktree_files(&d, &paths, &HashSet::new())["big.bin"].id.starts_with("stat-"));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn worktree_hashes_are_kept_until_the_file_changes() {
        let d = tmp_repo("wt-hashes");
        let f = d.join("a.txt");
        let set_time = |t: std::time::SystemTime| fs::File::options().write(true).open(&f).unwrap().set_modified(t).unwrap();
        let hour_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
        let hash = || hash_worktree_files(&d, &["a.txt".to_string()], &HashSet::new())["a.txt"].id.clone();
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
    fn compare_refs() {
        let r = tmp_repo("compare");
        let commit_files = |r: &Path, files: &[(&str, &[u8])], msg: &str| {
            for (p, c) in files {
                fs::write(r.join(p), c).unwrap();
            }
            stage(r, &files.iter().map(|(p, _)| p.to_string()).collect::<Vec<_>>()).unwrap();
            commit(r, msg, CommitOptions::default()).unwrap();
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
        assert_eq!(
            (subjects(&swapped.only_b), subjects(&swapped.only_a)),
            (vec!["m1".to_string()], vec!["f2".to_string(), "f1".to_string()])
        );

        // merge-base mode shows only what feat added; direct mode also shows main's b.txt change (reversed)
        let list = |f: &CompareFiles| {
            f.files
                .iter()
                .map(|x| format!("{} {}{}", x.status, x.orig_path.as_deref().map(|o| format!("{o} → ")).unwrap_or_default(), x.path))
                .collect::<Vec<_>>()
        };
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
        assert_eq!(e, msg!("compare.unknownRevision", rev = "no-such-branch"));
        fs::remove_dir_all(&r).ok();
    }

    #[test]
    fn compare_fingerprints_follow_file_changes() {
        let r = tmp_repo("fingerprint");
        for (p, c) in [("a.txt", "a\n"), ("b.txt", "b\n"), ("gone.txt", "g\n")] {
            fs::write(r.join(p), c).unwrap();
        }
        sh(&r, &["add", "."]);
        commit(&r, "base", CommitOptions::default()).unwrap();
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
            f.files
                .into_iter()
                .map(|f| (format!("{} {}", f.status, f.path), f.fingerprint.expect("compare files have a fingerprint")))
                .collect()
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
        assert_eq!(
            (&second["M a.txt"], &second["M b.txt"], &second["D gone.txt"]),
            (&first["M a.txt"], &first["M b.txt"], &first["D gone.txt"])
        );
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
        let committed = |r: &Path| {
            compare_files(r, "main", Some("agent"), CompareMode::MergeBase)
                .unwrap()
                .files
                .into_iter()
                .map(|f| (f.path, f.fingerprint.unwrap()))
                .collect::<HashMap<_, _>>()
        };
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
}
