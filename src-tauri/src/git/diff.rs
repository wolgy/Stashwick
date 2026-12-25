//! File diffs, and staging, unstaging or discarding single lines.

use super::repo::commit_parents;
use super::*;
use crate::patch::{Base64, ImageDiff, ImageSide};

str_enum!(
    /// apply_lines: stage the selected lines, unstage them, or discard them from the working tree.
    #[derive(Default)]
    LineMode { #[default] Stage = "stage", Unstage = "unstage", Discard = "discard" }
);

/// The diff options of every diff Stashwick parses (patch::parse): no colours, no external diff
/// tool, git's `a/` and `b/` prefixes whatever the user's config says, three lines of context.
const DIFF_BASE_OPTS: [&str; 5] = ["--no-color", "--no-ext-diff", "--src-prefix=a/", "--dst-prefix=b/", "-U3"];

/// Which of a file's local changes file_diff shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalChange {
    /// the working tree file against the index
    Unstaged,
    /// the index against HEAD
    Staged,
    /// a file git doesn't track: all of its content, added
    Untracked,
}

impl LocalChange {
    /// From the commit panel's two flags: an untracked file has nothing staged, whatever `staged` says.
    pub fn from_flags(staged: bool, untracked: bool) -> Self {
        match (untracked, staged) {
            (true, _) => LocalChange::Untracked,
            (_, true) => LocalChange::Staged,
            _ => LocalChange::Unstaged,
        }
    }
}

/// `git diff` arguments for one file in the working tree or (`staged`) the index.
fn worktree_diff_args(path: &str, orig: Option<&str>, staged: bool) -> Vec<String> {
    let mut args: Vec<String> = vec!["diff".into()];
    args.extend(DIFF_BASE_OPTS.map(String::from));
    if staged {
        // a rename staged with `git mv` shows as one, from `orig`
        args.extend(["-M".into(), "--cached".into()]);
    } else {
        args.push("--no-renames".into());
    }
    args.push("--".into());
    args.extend(lits(orig.filter(|_| staged).into_iter().chain([path])));
    args
}

/// The diff of one file in the working tree or the index (git's output, for patch::parse); None
/// when it is over MAX_DIFF_BYTES.
fn worktree_raw_diff(repo: &Path, path: &str, orig: Option<&str>, staged: bool) -> R<Option<Vec<u8>>> {
    let args = worktree_diff_args(path, orig, staged);
    run_capped(repo, &args.iter().map(String::as_str).collect::<Vec<_>>(), MAX_DIFF_BYTES)
}

/// Context wide enough to hold any file under MAX_DIFF_BYTES, and small enough that git's
/// 2 * context does not overflow an int.
const FULL_CONTEXT: &str = "-U100000000";

/// The view of the diff `bytes` that the diff command `args` (with its `--` and paths) printed,
/// with the unchanged lines around its hunks read from the same diff over the whole file.
fn view_with_gaps(repo: &Path, args: &[&str], bytes: &[u8], ignore_space: bool) -> FileDiff {
    let raw = patch::parse(bytes);
    let mut view = raw.to_view();
    if raw.hunks.is_empty() || raw.binary || raw.combined {
        return view;
    }
    if let Ok(Some(b)) = run_capped(repo, &with_option(args, FULL_CONTEXT), MAX_DIFF_BYTES) {
        view.gaps = raw.gaps(&patch::parse(&b));
        if ignore_space {
            // an unchanged line's whitespace may change: the hunks alone don't tell
            view.fingerprint = patch::fingerprint(&b);
        }
    }
    view
}

/// One file's `change` (`orig`: its path in HEAD after a staged rename). `known`: the fingerprint
/// of the diff the caller shows; when it is still that, its images are not read and sent again.
/// `ignore_space`: see run_view.
pub fn file_diff(repo: &Path, path: &str, orig: Option<&str>, change: LocalChange, known: Option<&str>, ignore_space: bool) -> R<FileDiff> {
    let d = text_file_diff(repo, path, orig, change, ignore_space)?;
    if known == Some(d.fingerprint.as_str()) {
        return Ok(d);
    }
    let (old, new) = match change {
        LocalChange::Untracked => (None, Src::Worktree(path)),
        LocalChange::Staged => (Some(Src::at("HEAD", orig.unwrap_or(path))), Src::index(path)),
        LocalChange::Unstaged => (Some(Src::index(path)), Src::Worktree(path)),
    };
    with_images(repo, d, path, old, new)
}

fn text_file_diff(repo: &Path, path: &str, orig: Option<&str>, change: LocalChange, ignore_space: bool) -> R<FileDiff> {
    if change == LocalChange::Untracked {
        let full = in_repo(repo, path)?;
        let meta = std::fs::metadata(&full).map_err(|e| e.to_string())?;
        if meta.is_dir() {
            return Ok(FileDiff { untracked: true, note: Some(msg!("diff.directory")), ..Default::default() });
        }
        if meta.len() as usize > MAX_DIFF_BYTES {
            return Ok(FileDiff { untracked: true, too_large: true, ..Default::default() });
        }
        let content = std::fs::read(&full).map_err(|e| e.to_string())?;
        return Ok(patch::untracked_view(&content));
    }
    let args = worktree_diff_args(path, orig, change == LocalChange::Staged);
    run_view(repo, &args.iter().map(String::as_str).collect::<Vec<_>>(), ignore_space)
}

/// `args` (a diff command with its `--` and paths) with one more option.
fn with_option<'a>(args: &[&'a str], option: &'a str) -> Vec<&'a str> {
    let mut a = args.to_vec();
    a.insert(args.iter().position(|a| *a == "--").unwrap_or(args.len()), option);
    a
}

/// The view of the diff command `args` (with its `--` and paths); too_large over MAX_DIFF_BYTES.
/// `ignore_space`: lines that differ only in spaces and tabs count as unchanged (`git diff -w`).
/// Such a view is for reading: its lines can't be staged (apply_lines works on the plain diff, and
/// refuses this one by its fingerprint).
fn run_view(repo: &Path, args: &[&str], ignore_space: bool) -> R<FileDiff> {
    let args = &if ignore_space { with_option(args, "-w") } else { args.to_vec() };
    match run_capped(repo, args, MAX_DIFF_BYTES)? {
        Some(bytes) => {
            let mut view = view_with_gaps(repo, args, &bytes, ignore_space);
            view.ignores_space = ignore_space && !view.binary;
            Ok(view)
        }
        None => Ok(FileDiff { too_large: true, ..Default::default() }),
    }
}

/// The MIME type of a raster image the diff viewer shows, by file extension (any case). Never SVG:
/// it is a document that can carry script and external references, and stays a text diff.
pub fn image_kind(path: &str) -> Option<&'static str> {
    let ext = Path::new(path).extension()?.to_str()?.to_ascii_lowercase();
    Some(match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "ico" => "image/x-icon",
        "avif" => "image/avif",
        _ => return None,
    })
}

/// Where one side of a file's diff is read from.
pub(super) enum Src<'a> {
    /// a blob, as `git cat-file` names it (`rev:path`, index_blob)
    Blob(String),
    /// the working tree file at this repository-relative path
    Worktree(&'a str),
}

impl Src<'_> {
    /// The blob of `path` at revision `rev`.
    pub(super) fn at(rev: &str, path: &str) -> Self {
        Src::Blob(format!("{rev}:{path}"))
    }

    /// The blob of `path` in the index.
    pub(super) fn index(path: &str) -> Self {
        Src::Blob(index_blob(path))
    }
}

/// `d` with the images on both sides (None: no such side) when it is a binary diff of a raster
/// image. Only binary diffs: an image that git diffs as text (an attribute, a textconv driver)
/// keeps that diff, and git sees every raster format as binary anyway. `too_large` counts as
/// binary here: an untracked file's view says it without reading the file, and git's diff of a
/// binary file is a single line, never over the cap.
pub(super) fn with_images(repo: &Path, mut d: FileDiff, path: &str, old: Option<Src>, new: Src) -> R<FileDiff> {
    let Some(mime) = image_kind(path) else { return Ok(d) };
    if d.note.is_some() || !(d.binary || d.too_large) {
        return Ok(d);
    }
    let side = |s: Src| match s {
        Src::Blob(spec) => blob_image(repo, &spec),
        Src::Worktree(p) => worktree_image(repo, p),
    };
    let old = match old {
        Some(s) => side(s)?,
        None => None,
    };
    let new = side(new)?;
    d.image = Some(ImageDiff { mime: mime.into(), old, new });
    Ok(d)
}

/// The blob `spec` (`rev:path`) as an image side, None when the path is not in that revision (the
/// file was added or deleted): the diff just read the same revisions, so that is what a failure
/// means here, and asking `cat-file -e` first would cost a process per side.
fn blob_image(repo: &Path, spec: &str) -> R<Option<ImageSide>> {
    match run_capped(repo, &["cat-file", "blob", spec], MAX_DIFF_BYTES) {
        Ok(Some(b)) => Ok(Some(ImageSide { size: b.len() as u64, data: Some(Base64(b)) })),
        Ok(None) => {
            let size = run_s(repo, &["cat-file", "-s", spec])?.trim().parse().unwrap_or(0);
            Ok(Some(ImageSide { data: None, size }))
        }
        Err(_) => Ok(None),
    }
}

/// The working tree file `path` as an image side, None when there is no such file, or when it leads
/// out of the repository (`..`, or a symbolic link to a file elsewhere): the diff of an untracked
/// link shows its target's content, which must not be just any file on the computer. The diff
/// itself is still shown, as a binary file.
fn worktree_image(repo: &Path, path: &str) -> R<Option<ImageSide>> {
    use std::io::Read;
    let Ok(real) = std::fs::canonicalize(in_repo(repo, path)?) else { return Ok(None) };
    if !real.starts_with(canonical(repo)) {
        return Ok(None);
    }
    let meta = std::fs::metadata(&real).map_err(|e| e.to_string())?;
    if !meta.is_file() {
        return Ok(None);
    }
    let too_large = |size| Ok(Some(ImageSide { data: None, size }));
    if meta.len() > MAX_DIFF_BYTES as u64 {
        return too_large(meta.len());
    }
    // no more than the cap, should the file grow meanwhile
    let mut data = Vec::new();
    std::fs::File::open(&real).and_then(|f| f.take(MAX_DIFF_BYTES as u64 + 1).read_to_end(&mut data)).map_err(|e| e.to_string())?;
    if data.len() > MAX_DIFF_BYTES {
        return too_large(data.len() as u64);
    }
    Ok(Some(ImageSide { size: data.len() as u64, data: Some(Base64(data)) }))
}

#[derive(Deserialize, Debug)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct LineSel {
    pub hunk: usize,
    pub line: usize,
}

/// mode: "stage" (worktree diff → index), "unstage" (cached diff, reversed),
/// "discard" (worktree diff, reversed into worktree)
pub fn apply_lines(repo: &Path, path: &str, orig: Option<&str>, mode: LineMode, fingerprint: &str, sel: Vec<LineSel>) -> R<String> {
    let set: HashSet<(usize, usize)> = sel.into_iter().map(|s| (s.hunk, s.line)).collect();
    // an untracked file's diff is made from its content (patch::untracked_view), not by git
    if mode != LineMode::Unstage && !in_index(repo, path)? {
        return apply_untracked_lines(repo, path, mode, fingerprint, &set);
    }
    let staged = mode == LineMode::Unstage;
    let bytes = worktree_raw_diff(repo, path, orig, staged)?.ok_or_else(|| msg!("diff.tooLarge"))?;
    let raw = patch::parse(&bytes);
    if raw.fingerprint != fingerprint {
        return Err(msg!("diff.changed"));
    }
    apply_partial(repo, &raw, &set, mode)
}

/// Whether the index has an entry for `path`.
fn in_index(repo: &Path, path: &str) -> R<bool> {
    Ok(!run(repo, &["ls-files", "-z", "--", &lit(path)])?.is_empty())
}

/// Apply the selected lines of an untracked file. Staging marks the file as intent-to-add first
/// (`git add -N`), so that git diffs it like a tracked file, and then stages just those lines: the
/// rest stays an unstaged change, and a file whose lines are never staged stays untracked. A
/// rollback has no index to restore from, so it removes the lines from the file.
fn apply_untracked_lines(repo: &Path, path: &str, mode: LineMode, fingerprint: &str, set: &HashSet<(usize, usize)>) -> R<String> {
    let full = in_repo(repo, path)?;
    // the view of a symbolic link shows its target's content: git would stage the link instead, and
    // a rollback would edit the target, which can be a file outside the repository
    let meta = std::fs::symlink_metadata(&full).map_err(|e| e.to_string())?;
    if !meta.is_file() {
        return Err(msg!("diff.wholeFileOnly"));
    }
    if meta.len() as usize > MAX_DIFF_BYTES {
        return Err(msg!("diff.tooLarge"));
    }
    let read = || std::fs::read(&full).map_err(|e| e.to_string());
    let content = read()?;
    if patch::fingerprint(&content) != fingerprint {
        return Err(msg!("diff.changed"));
    }
    // untracked_view has a single hunk
    let lines: HashSet<usize> = set.iter().filter(|(h, _)| *h == 0).map(|(_, l)| *l).collect();
    let count = patch::untracked_view(&content).hunks.first().map_or(0, |h| h.lines.len());
    if !lines.iter().any(|l| *l < count) {
        return Err(msg!("diff.nothingSelected"));
    }
    if mode == LineMode::Discard {
        std::fs::write(&full, patch::without_lines(&content, &lines)).map_err(|e| e.to_string())?;
        return Ok(String::new());
    }
    let spec = lit(path);
    run_op(repo, &["add", "-N", "--", &spec])?;
    let staged = (|| {
        let bytes = worktree_raw_diff(repo, path, None, false)?.ok_or_else(|| msg!("diff.tooLarge"))?;
        let raw = patch::parse(&bytes);
        // git read the file itself: the lines it saw must be the ones the view showed
        if read()? != content {
            return Err(msg!("diff.changed"));
        }
        // and it must number them as the view did (one hunk, all added): not so when an attribute
        // makes the file binary for git, or a filter changes its lines
        let added = raw.hunks.iter().flat_map(|h| &h.lines).filter(|l| l[0] == b'+').count();
        if raw.hunks.len() != 1 || added != count {
            return Err(msg!("diff.wholeFileOnly"));
        }
        apply_partial(repo, &raw, set, LineMode::Stage)
    })();
    if staged.is_err() {
        // leave the file untracked again, as the user found it
        let _ = run(repo, &["rm", "--cached", "-q", "--", &spec]);
    }
    staged
}

/// Apply the selected lines of `raw` (the file's worktree or cached diff) as `mode` says.
fn apply_partial(repo: &Path, raw: &patch::RawDiff, set: &HashSet<(usize, usize)>, mode: LineMode) -> R<String> {
    let reverse = mode != LineMode::Stage;
    let p = raw.build_partial(set, reverse).ok_or_else(|| msg!("diff.nothingSelected"))?;
    let mut args = vec!["apply", "--whitespace=nowarn", "--recount"];
    if mode != LineMode::Discard {
        args.push("--cached");
    }
    if reverse {
        args.push("-R");
    }
    args.push("-");
    run_op_in(repo, &args, Some(p))
}

/// `git diff` between two commits (`new` None = the working tree), with renames.
pub(super) fn tree_diff<'a>(old: &'a str, new: Option<&'a str>) -> Vec<&'a str> {
    let mut a = vec!["diff"];
    a.extend(DIFF_BASE_OPTS);
    a.extend(["-M", old]);
    a.extend(new);
    a
}

/// One file's diff (`orig`: its path on the old side after a rename) from the diff command `args`.
pub(super) fn diff_view(repo: &Path, args: &[&str], path: &str, orig: Option<&str>, ignore_space: bool) -> R<FileDiff> {
    let mut a = args.to_vec();
    a.push("--");
    let specs = lits(orig.filter(|o| *o != path).into_iter().chain([path]));
    a.extend(specs.iter().map(String::as_str));
    run_view(repo, &a, ignore_space)
}

/// One file's change in commit `hash`, against its first parent. `parents`: the commit's parents
/// when the caller knows them (empty for a root commit), else they are looked up.
pub fn commit_file_diff(
    repo: &Path,
    hash: &str,
    parents: Option<Vec<String>>,
    path: &str,
    orig: Option<&str>,
    ignore_space: bool,
) -> R<FileDiff> {
    not_option("commit", hash)?;
    let parents = match parents {
        Some(p) => p,
        None => commit_parents(repo, hash)?,
    };
    let d = match parents.first() {
        Some(p) => diff_view(repo, &tree_diff(not_option("commit", p)?, Some(hash)), path, orig, ignore_space)?,
        None => {
            let mut root = vec!["diff-tree", "--root", "-p", "--no-commit-id", "-M"];
            root.extend(DIFF_BASE_OPTS);
            root.push(hash);
            diff_view(repo, &root, path, orig, ignore_space)?
        }
    };
    let old = parents.first().map(|p| Src::at(p, orig.unwrap_or(path)));
    with_images(repo, d, path, old, Src::at(hash, path))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::test_util::*;
    use std::fs;

    /// Selected lines of a modified file: staged, then unstaged again, or discarded.
    #[test]
    fn line_staging_stages_unstages_and_discards_single_changes() {
        let r = TempDir::repo("stage");
        commit_with(&r, &[("a.txt", "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n")], "first");
        fs::write(r.join("a.txt"), "1\nTWO\n3\n4\n5\n6\n7\n8\n9\n10\nELEVEN\n12\n").unwrap();
        let changes = |d: &FileDiff, hunk: usize| -> Vec<LineSel> {
            d.hunks[hunk].lines.iter().enumerate().filter(|(_, l)| l.kind != ' ').map(|(line, _)| LineSel { hunk, line }).collect()
        };
        let d = file_diff(&r, "a.txt", None, LocalChange::Unstaged, None, false).unwrap();
        assert_eq!(d.hunks.len(), 2);
        // stage only the second hunk's changes
        apply_lines(&r, "a.txt", None, LineMode::Stage, &d.fingerprint, changes(&d, 1)).unwrap();
        let staged = file_diff(&r, "a.txt", None, LocalChange::Staged, None, false).unwrap();
        assert_eq!(staged.hunks.len(), 1);
        assert!(staged.hunks[0].lines.iter().any(|l| l.text == "ELEVEN"));
        let unstaged = file_diff(&r, "a.txt", None, LocalChange::Unstaged, None, false).unwrap();
        assert_eq!(unstaged.hunks.len(), 1);
        assert!(unstaged.hunks[0].lines.iter().any(|l| l.text == "TWO"));

        // unstage single '+' line (and its '-') back
        apply_lines(&r, "a.txt", None, LineMode::Unstage, &staged.fingerprint, changes(&staged, 0)).unwrap();
        assert!(file_diff(&r, "a.txt", None, LocalChange::Staged, None, false).unwrap().hunks.is_empty());

        // discard just the "TWO" change
        let d = file_diff(&r, "a.txt", None, LocalChange::Unstaged, None, false).unwrap();
        apply_lines(&r, "a.txt", None, LineMode::Discard, &d.fingerprint, changes(&d, 0)).unwrap();
        let now = fs::read_to_string(r.join("a.txt")).unwrap();
        assert!(now.contains("\n2\n") && now.contains("ELEVEN"), "{now}");
    }

    /// Ignoring whitespace: a re-indented line is unchanged, in the working tree, the index and a
    /// commit, and what is left can't be staged by mistake (its lines aren't the real diff's).
    #[test]
    fn ignoring_whitespace_leaves_the_real_changes() {
        let r = TempDir::repo("ignore-space");
        let base = commit_with(&r, &[("a.txt", "if x {\ny\n}\nend\n")], "first");
        fs::write(r.join("a.txt"), "if x {\n    y\n}\nEND\n").unwrap();
        let changed = |d: &FileDiff| -> Vec<String> {
            d.hunks.iter().flat_map(|h| &h.lines).filter(|l| l.kind != ' ').map(|l| format!("{}{}", l.kind, l.text)).collect()
        };
        let all = file_diff(&r, "a.txt", None, LocalChange::Unstaged, None, false).unwrap();
        assert_eq!(changed(&all).len(), 4);
        let d = file_diff(&r, "a.txt", None, LocalChange::Unstaged, None, true).unwrap();
        assert_eq!(changed(&d), ["-end", "+END"]);
        assert!(d.ignores_space && !all.ignores_space);
        // an unchanged line far from the hunk is indented differently: another view
        let lines = |indent: &str| format!("END\n{}{indent}far\n", "l\n".repeat(9));
        commit_with(&r, &[("b.txt", &lines("").replace("END", "end"))], "b");
        let shown = |indent: &str| {
            fs::write(r.join("b.txt"), lines(indent)).unwrap();
            file_diff(&r, "b.txt", None, LocalChange::Unstaged, None, true).unwrap()
        };
        let (a, b) = (shown(" "), shown("  "));
        assert_eq!(changed(&a), changed(&b));
        assert_ne!(a.fingerprint, b.fingerprint);
        fs::write(r.join("b.txt"), lines("").replace("END", "end")).unwrap();

        let sel = sel_where(&d, |l| l.kind == '+');
        assert!(apply_lines(&r, "a.txt", None, LineMode::Stage, &d.fingerprint, sel).is_err());

        sh(&r, &["add", "a.txt"]);
        assert_eq!(changed(&file_diff(&r, "a.txt", None, LocalChange::Staged, None, true).unwrap()), ["-end", "+END"]);
        let spaces = commit_with(&r, &[("a.txt", "if x {\n  y\n}\nend\n")], "only spaces");
        assert!(commit_file_diff(&r, &spaces, None, "a.txt", None, true).unwrap().hunks.is_empty());
        assert!(!commit_file_diff(&r, &spaces, None, "a.txt", None, false).unwrap().hunks.is_empty());
        assert!(compare_file_diff(&r, &base, None, "a.txt", None, true).unwrap().hunks.is_empty());
    }

    /// The untracked file's view gets a fingerprint that stays the same, so polling doesn't re-render.
    #[test]
    fn untracked_fingerprint_is_stable() {
        let r = TempDir::repo("untracked-fingerprint");
        fs::write(r.join("u.txt"), "u\n").unwrap();
        let a = file_diff(&r, "u.txt", None, LocalChange::Untracked, None, false).unwrap();
        assert!(!a.fingerprint.is_empty());
        assert_eq!(a.fingerprint, file_diff(&r, "u.txt", None, LocalChange::Untracked, None, false).unwrap().fingerprint);
    }

    /// A commit's file diff is the same whether its parents are passed or looked up; a root
    /// commit's file is all added.
    #[test]
    fn commit_file_diff_of_a_root_commit() {
        let r = TempDir::repo("commit-file-diff");
        let h = commit_with(&r, &[("a.txt", "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n")], "first");
        let fd = commit_file_diff(&r, &h, None, "a.txt", None, false).unwrap();
        assert_eq!(fd.hunks[0].lines.len(), 12);
        assert_eq!(commit_file_diff(&r, &h, Some(vec![]), "a.txt", None, false).unwrap().hunks.len(), fd.hunks.len());
    }

    #[test]
    fn gaps_hold_the_unchanged_lines_around_hunks() {
        let r = TempDir::repo("gaps");
        let old: Vec<String> = (1..=30).map(|i| format!("l{i}")).collect();
        fs::write(r.join("a.txt"), old.join("\n") + "\n").unwrap();
        stage(&r, &["a.txt".into()]).unwrap();
        commit(&r, "init", CommitOptions::default()).unwrap();
        let mut new = old.clone();
        new[9] = "TEN".into(); // modify line 10
        new.insert(25, "NEW".into()); // add a line after l25
        fs::write(r.join("a.txt"), new.join("\n") + "\n").unwrap();

        let check = |d: &FileDiff| {
            assert_eq!(d.hunks.len(), 2);
            let g = d.gaps.as_ref().expect("gaps");
            let nums = |g: &crate::patch::Gap| (g.old_start, g.new_start, g.lines.len());
            assert_eq!(g.iter().map(nums).collect::<Vec<_>>(), [(1, 1, 6), (14, 14, 9), (29, 30, 2)]);
            assert_eq!(g[0].lines[0], "l1");
            assert_eq!(g[1].lines, (14..=22).map(|i| format!("l{i}")).collect::<Vec<_>>());
            assert_eq!(g[2].lines, ["l29", "l30"]);
        };
        check(&file_diff(&r, "a.txt", None, LocalChange::Unstaged, None, false).unwrap());
        stage(&r, &["a.txt".into()]).unwrap();
        check(&file_diff(&r, "a.txt", None, LocalChange::Staged, None, false).unwrap());
        commit(&r, "change", CommitOptions::default()).unwrap();
        let head = log(&r, &LogQuery::default()).unwrap()[0].hash.clone();
        check(&commit_file_diff(&r, &head, None, "a.txt", None, false).unwrap());
        // a root commit (diff-tree) has one gap-free hunk
        let root = log(&r, &LogQuery::default()).unwrap()[1].hash.clone();
        let d = commit_file_diff(&r, &root, None, "a.txt", None, false).unwrap();
        assert_eq!(d.gaps.unwrap().iter().map(|g| g.lines.len()).sum::<usize>(), 0);
    }

    #[test]
    fn edge_cases_crlf_no_eol_new_file() {
        let r = TempDir::repo("edge");
        sh(&r, &["config", "core.autocrlf", "false"]);
        fs::write(r.join("w.txt"), "one\r\ntwo\r\nthree\r\n").unwrap();
        fs::write(r.join("n.txt"), "x\ny").unwrap(); // no trailing newline
        stage(&r, &["w.txt".into(), "n.txt".into()]).unwrap();
        commit(&r, "init", CommitOptions::default()).unwrap();
        // CRLF: change two lines in separate hunks? one hunk; stage only first change
        fs::write(r.join("w.txt"), "ONE\r\ntwo\r\nTHREE\r\n").unwrap();
        let d = file_diff(&r, "w.txt", None, LocalChange::Unstaged, None, false).unwrap();
        let idx: Vec<usize> =
            d.hunks[0].lines.iter().enumerate().filter(|(_, l)| l.text == "one" || l.text == "ONE").map(|(i, _)| i).collect();
        apply_lines(&r, "w.txt", None, LineMode::Stage, &d.fingerprint, idx.into_iter().map(|line| LineSel { hunk: 0, line }).collect())
            .unwrap();
        let idx_content = run_s(&r, &["show", ":w.txt"]).unwrap();
        assert_eq!(idx_content, "ONE\r\ntwo\r\nthree\r\n");
        // no-EOL: modify last line, stage it
        fs::write(r.join("n.txt"), "x\nY").unwrap();
        let d = file_diff(&r, "n.txt", None, LocalChange::Unstaged, None, false).unwrap();
        let idx: Vec<LineSel> = d.hunks[0]
            .lines
            .iter()
            .enumerate()
            .filter(|(_, l)| l.kind == '+' || l.kind == '-')
            .map(|(i, _)| LineSel { hunk: 0, line: i })
            .collect();
        apply_lines(&r, "n.txt", None, LineMode::Stage, &d.fingerprint, idx).unwrap();
        assert_eq!(run_s(&r, &["show", ":n.txt"]).unwrap(), "x\nY");
        // staged new file: unstage only one of its lines
        fs::write(r.join("z.txt"), "l1\nl2\nl3\n").unwrap();
        stage(&r, &["z.txt".into()]).unwrap();
        let d = file_diff(&r, "z.txt", None, LocalChange::Staged, None, false).unwrap();
        let sel = vec![LineSel { hunk: 0, line: 1 }];
        apply_lines(&r, "z.txt", None, LineMode::Unstage, &d.fingerprint, sel).unwrap();
        assert_eq!(run_s(&r, &["show", ":z.txt"]).unwrap(), "l1\nl3\n");
        // rollback a modified + an untracked file
        fs::write(r.join("u.txt"), "u").unwrap();
        let st = status(&r).unwrap();
        let files: Vec<FileStatus> = st.files.into_iter().filter(|f| f.path == "u.txt" || f.path == "w.txt").collect();
        rollback(&r, &files).unwrap();
        assert!(!r.join("u.txt").exists());
        assert_eq!(fs::read_to_string(r.join("w.txt")).unwrap(), "one\r\ntwo\r\nthree\r\n");
    }

    fn sel_where(d: &FileDiff, pred: impl Fn(&patch::DiffLine) -> bool) -> Vec<LineSel> {
        d.hunks
            .iter()
            .enumerate()
            .flat_map(|(hi, h)| h.lines.iter().enumerate().filter(|(_, l)| pred(l)).map(move |(li, _)| LineSel { hunk: hi, line: li }))
            .collect()
    }

    #[test]
    fn untracked_file_line_staging() {
        let r = TempDir::repo("untracked");
        fs::write(r.join("base"), "b\n").unwrap();
        stage(&r, &["base".into()]).unwrap();
        commit(&r, "init", CommitOptions::default()).unwrap();
        let view = |p: &str| file_diff(&r, p, None, LocalChange::Untracked, None, false).unwrap();
        let lines = |ls: &[usize]| ls.iter().map(|&line| LineSel { hunk: 0, line }).collect::<Vec<_>>();
        let state = |p: &str| status(&r).unwrap().files.into_iter().find(|f| f.path == p).map(|f| (f.untracked, f.index, f.worktree));

        // stage two of four lines (the last one unterminated): only they go to the index
        fs::write(r.join("n.txt"), "l1\nl2\nl3\nl4").unwrap();
        fs::write(r.join("other.txt"), "o\n").unwrap();
        let d = view("n.txt");
        apply_lines(&r, "n.txt", None, LineMode::Stage, &d.fingerprint, lines(&[1, 3])).unwrap();
        assert_eq!(run_s(&r, &["show", ":n.txt"]).unwrap(), "l2\nl4");
        assert_eq!(fs::read_to_string(r.join("n.txt")).unwrap(), "l1\nl2\nl3\nl4");
        assert_eq!(state("n.txt"), Some((false, 'A', 'M')));
        // the rest is an ordinary unstaged change; a file not staged stays untracked
        let rest = file_diff(&r, "n.txt", None, LocalChange::Unstaged, None, false).unwrap();
        assert_eq!(rest.hunks.iter().flat_map(|h| &h.lines).filter(|l| l.kind == '+').count(), 2);
        assert_eq!(state("other.txt").map(|s| s.0), Some(true));

        // a stale view is refused before anything is marked intent-to-add
        let d = view("other.txt");
        fs::write(r.join("other.txt"), "o\np\n").unwrap();
        assert!(apply_lines(&r, "other.txt", None, LineMode::Stage, &d.fingerprint, lines(&[0])).is_err());
        assert_eq!(state("other.txt").map(|s| s.0), Some(true));

        // every line (Stage Hunk): the whole file
        let d = view("other.txt");
        apply_lines(&r, "other.txt", None, LineMode::Stage, &d.fingerprint, lines(&[0, 1])).unwrap();
        assert_eq!(run_s(&r, &["show", ":other.txt"]).unwrap(), "o\np\n");
        assert_eq!(state("other.txt"), Some((false, 'A', ' ')));

        // rollback removes the lines from the file, which stays untracked
        fs::write(r.join("u.txt"), "u1\r\nu2\r\nu3\r\n").unwrap();
        let d = view("u.txt");
        apply_lines(&r, "u.txt", None, LineMode::Discard, &d.fingerprint, lines(&[0, 2])).unwrap();
        assert_eq!(fs::read_to_string(r.join("u.txt")).unwrap(), "u2\r\n");
        assert_eq!(state("u.txt").map(|s| s.0), Some(true));
        assert!(apply_lines(&r, "u.txt", None, LineMode::Discard, &view("u.txt").fingerprint, lines(&[5])).is_err());

        // a file git takes as binary (by attribute) is refused, and left untracked
        fs::create_dir_all(r.join(".git/info")).unwrap();
        fs::write(r.join(".git/info/attributes"), "*.dat -diff\n").unwrap();
        fs::write(r.join("t.dat"), "d1\nd2\n").unwrap();
        let e = apply_lines(&r, "t.dat", None, LineMode::Stage, &view("t.dat").fingerprint, lines(&[0])).unwrap_err();
        assert!(crate::i18n::has_msg(&e, "diff.wholeFileOnly"), "{e}");
        assert_eq!(state("t.dat").map(|s| s.0), Some(true));

        // a symbolic link shows its target's lines: neither staged nor rolled back through the link
        #[cfg(unix)]
        {
            let target = r.join("u.txt");
            std::os::unix::fs::symlink(&target, r.join("link")).unwrap();
            let d = view("link");
            for mode in [LineMode::Stage, LineMode::Discard] {
                let e = apply_lines(&r, "link", None, mode, &d.fingerprint, lines(&[0])).unwrap_err();
                assert!(crate::i18n::has_msg(&e, "diff.wholeFileOnly"), "{e}");
            }
            assert_eq!(fs::read_to_string(&target).unwrap(), "u2\r\n");
            assert_eq!(state("link").map(|s| s.0), Some(true));
        }
    }

    #[test]
    fn commit_keeps_hash_lines() {
        let r = TempDir::repo("hash");
        fs::write(r.join("a"), "a\n").unwrap();
        stage(&r, &["a".into()]).unwrap();
        commit(&r, "#123 Fix crash\n\nbody", CommitOptions::default()).unwrap();
        assert_eq!(last_message(&r).unwrap().trim(), "#123 Fix crash\n\nbody");
    }

    #[test]
    fn partial_next_to_missing_eol() {
        let r = TempDir::repo("noeol");
        fs::write(r.join("n.txt"), "x\ny").unwrap();
        stage(&r, &["n.txt".into()]).unwrap();
        commit(&r, "init", CommitOptions::default()).unwrap();
        fs::write(r.join("n.txt"), "x\nY").unwrap();
        // stage only the addition: index gets both lines
        let d = file_diff(&r, "n.txt", None, LocalChange::Unstaged, None, false).unwrap();
        apply_lines(&r, "n.txt", None, LineMode::Stage, &d.fingerprint, sel_where(&d, |l| l.kind == '+')).unwrap();
        assert_eq!(run_s(&r, &["show", ":n.txt"]).unwrap(), "x\ny\nY");
        // unstage only the addition again: back to HEAD
        let d = file_diff(&r, "n.txt", None, LocalChange::Staged, None, false).unwrap();
        let plus = sel_where(&d, |l| l.kind == '+' && l.text == "Y");
        apply_lines(&r, "n.txt", None, LineMode::Unstage, &d.fingerprint, plus).unwrap();
        // only "Y" goes; the separate "-y / +y" change (adding y's newline) stays staged
        assert_eq!(run_s(&r, &["show", ":n.txt"]).unwrap(), "x\ny\n");
        // discard only the deletion: worktree gets the old line back, keeps the new one
        let d = file_diff(&r, "n.txt", None, LocalChange::Unstaged, None, false).unwrap();
        apply_lines(&r, "n.txt", None, LineMode::Discard, &d.fingerprint, sel_where(&d, |l| l.kind == '-')).unwrap();
        assert_eq!(fs::read_to_string(r.join("n.txt")).unwrap(), "x\ny\nY");
    }

    #[test]
    fn images_of_both_sides() {
        let r = TempDir::repo("images");
        // what git takes as binary: a PNG signature and a NUL
        let png = |n: u8| [b"\x89PNG\r\n\x1a\n\0".as_slice(), &[n]].concat();
        let sides = |d: FileDiff| {
            let i = d.image.expect("image");
            assert_eq!(i.mime, "image/png");
            let bytes = |s: Option<ImageSide>| s.and_then(|s| s.data).map(|b| b.0);
            (bytes(i.old), bytes(i.new))
        };
        commit_bytes(&r, &[("a.PNG", &png(1))], "c");
        let head = commit_bytes(&r, &[("a.PNG", &png(2)), ("b.png", &png(3))], "c");
        // changed between two commits: both sides' bytes; added: no old side
        assert_eq!(sides(commit_file_diff(&r, &head, None, "a.PNG", None, false).unwrap()), (Some(png(1)), Some(png(2))));
        assert_eq!(sides(commit_file_diff(&r, &head, None, "b.png", None, false).unwrap()), (None, Some(png(3))));
        // the index against HEAD, and the working tree in Compare
        fs::write(r.join("a.PNG"), png(4)).unwrap();
        stage(&r, &["a.PNG".into()]).unwrap();
        fs::write(r.join("a.PNG"), png(5)).unwrap();
        assert_eq!(sides(file_diff(&r, "a.PNG", None, LocalChange::Staged, None, false).unwrap()), (Some(png(2)), Some(png(4))));
        assert_eq!(sides(file_diff(&r, "a.PNG", None, LocalChange::Unstaged, None, false).unwrap()), (Some(png(4)), Some(png(5))));
        // the caller already shows this diff: its images are not read again
        let shown = file_diff(&r, "a.PNG", None, LocalChange::Unstaged, None, false).unwrap().fingerprint;
        assert!(file_diff(&r, "a.PNG", None, LocalChange::Unstaged, Some(&shown), false).unwrap().image.is_none());
        assert_eq!(sides(compare_file_diff(&r, &head, None, "a.PNG", None, false).unwrap()), (Some(png(2)), Some(png(5))));
        // SVG stays a text diff
        assert_eq!(image_kind("x.svg"), None);

        // over the cap: "too large" with the size, never cut-off bytes (the blob and the file)
        let big = [png(6), vec![0; MAX_DIFF_BYTES]].concat();
        commit_bytes(&r, &[("big.png", &big)], "c");
        fs::write(r.join("big.png"), [big.as_slice(), b"x"].concat()).unwrap();
        let i = file_diff(&r, "big.png", None, LocalChange::Unstaged, None, false).unwrap().image.unwrap();
        assert_eq!(i.old, Some(ImageSide { data: None, size: big.len() as u64 }));
        assert_eq!(i.new, Some(ImageSide { data: None, size: big.len() as u64 + 1 }));

        // an untracked link to an image outside the repository: its diff, but no picture of the file
        #[cfg(unix)]
        {
            let outside = r.with_file_name(format!("{}-outside.png", r.file_name().unwrap().to_string_lossy()));
            fs::write(&outside, png(7)).unwrap();
            std::os::unix::fs::symlink(&outside, r.join("link.png")).unwrap();
            let d = file_diff(&r, "link.png", None, LocalChange::Untracked, None, false).unwrap();
            assert!(d.note.is_none() && d.image.as_ref().is_none_or(|i| i.new.is_none()), "{d:?}");
            fs::remove_file(&outside).ok();
        }
    }

    #[test]
    fn partial_unstage_keeps_rename() {
        let r = TempDir::repo("rename");
        let body: String = (1..=20).map(|i| format!("line {i}\n")).collect();
        fs::write(r.join("f.txt"), &body).unwrap();
        stage(&r, &["f.txt".into()]).unwrap();
        commit(&r, "init", CommitOptions::default()).unwrap();
        sh(&r, &["mv", "f.txt", "g.txt"]);
        fs::write(r.join("g.txt"), body.replace("line 2\n", "LINE 2\n").replace("line 19\n", "LINE 19\n")).unwrap();
        stage(&r, &["g.txt".into()]).unwrap();
        let st = status(&r).unwrap();
        let g = st.files.iter().find(|f| f.path == "g.txt").unwrap();
        assert_eq!(g.index, 'R');
        let d = file_diff(&r, "g.txt", Some("f.txt"), LocalChange::Staged, None, false).unwrap();
        assert_eq!(d.hunks.len(), 2);
        let first: Vec<LineSel> = sel_where(&d, |l| l.kind != ' ').into_iter().filter(|s| s.hunk == 0).collect();
        apply_lines(&r, "g.txt", Some("f.txt"), LineMode::Unstage, &d.fingerprint, first).unwrap();
        let st = status(&r).unwrap();
        let g = st.files.iter().find(|f| f.path == "g.txt").unwrap();
        assert_eq!(g.index, 'R', "{:?}", st.files);
        assert!(run_s(&r, &["show", ":g.txt"]).unwrap().contains("line 2\n"));
        assert!(run_s(&r, &["show", ":g.txt"]).unwrap().contains("LINE 19\n"));
    }
}
