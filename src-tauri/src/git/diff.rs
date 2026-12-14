//! File diffs, and staging, unstaging or discarding single lines.

use super::*;
use super::log::commit_parents;

str_enum!(
    /// apply_lines: stage the selected lines, unstage them, or discard them from the working tree.
    LineMode { #[default] Stage = "stage", Unstage = "unstage", Discard = "discard" }
);

const DIFF_OPTS: [&str; 6] = ["--no-color", "--no-ext-diff", "--src-prefix=a/", "--dst-prefix=b/", "-U3", "--no-renames"];

/// `git diff` arguments for one file in the working tree or the index.
fn worktree_diff_args(path: &str, orig: Option<&str>, staged: bool) -> Vec<String> {
    let mut args: Vec<String> = vec!["diff".into()];
    args.extend(DIFF_OPTS.iter().map(|s| s.to_string()));
    if staged {
        args.pop(); // drop --no-renames so staged renames show as renames
        args.extend(["-M".into(), "--cached".into()]);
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
fn view_with_gaps(repo: &Path, args: &[&str], bytes: &[u8]) -> FileDiff {
    let raw = patch::parse(bytes);
    let mut view = raw.to_view();
    if raw.hunks.is_empty() || raw.binary || raw.combined {
        return view;
    }
    let mut full = args.to_vec();
    full.insert(args.iter().position(|a| *a == "--").unwrap_or(args.len()), FULL_CONTEXT);
    if let Ok(Some(b)) = run_capped(repo, &full, MAX_DIFF_BYTES) {
        view.gaps = raw.gaps(&patch::parse(&b));
    }
    view
}

pub fn file_diff(repo: &Path, path: &str, orig: Option<&str>, staged: bool, untracked: bool) -> R<FileDiff> {
    if untracked {
        let full = in_repo(repo, path)?;
        let meta = std::fs::metadata(&full).map_err(|e| e.to_string())?;
        if meta.is_dir() {
            return Ok(FileDiff { untracked: true, note: Some("Directory (nested repository or submodule)".into()), ..Default::default() });
        }
        if meta.len() as usize > MAX_DIFF_BYTES {
            return Ok(FileDiff { untracked: true, too_large: true, ..Default::default() });
        }
        let content = std::fs::read(&full).map_err(|e| e.to_string())?;
        return Ok(patch::untracked_view(&content));
    }
    let args = worktree_diff_args(path, orig, staged);
    run_view(repo, &args.iter().map(String::as_str).collect::<Vec<_>>())
}

/// The view of the diff command `args` (with its `--` and paths); too_large over MAX_DIFF_BYTES.
fn run_view(repo: &Path, args: &[&str]) -> R<FileDiff> {
    match run_capped(repo, args, MAX_DIFF_BYTES)? {
        Some(bytes) => Ok(view_with_gaps(repo, args, &bytes)),
        None => Ok(FileDiff { too_large: true, ..Default::default() }),
    }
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
    let staged = mode == LineMode::Unstage;
    let bytes = worktree_raw_diff(repo, path, orig, staged)?.ok_or("The diff is too large to stage or roll back lines.")?;
    let raw = patch::parse(&bytes);
    if raw.fingerprint != fingerprint {
        return Err("The file changed since the diff was shown. Refreshed — please select again.".into());
    }
    let set: HashSet<(usize, usize)> = sel.into_iter().map(|s| (s.hunk, s.line)).collect();
    let reverse = mode != LineMode::Stage;
    let p = raw.build_partial(&set, reverse).ok_or("Nothing selected")?;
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
    a.extend_from_slice(&DIFF_OPTS[..5]);
    a.extend(["-M", old]);
    a.extend(new);
    a
}

/// One file's diff (`orig`: its path on the old side after a rename) from the diff command `args`.
pub(super) fn diff_view(repo: &Path, args: &[&str], path: &str, orig: Option<&str>) -> R<FileDiff> {
    let mut a = args.to_vec();
    a.push("--");
    let specs = lits(orig.filter(|o| *o != path).into_iter().chain([path]));
    a.extend(specs.iter().map(String::as_str));
    run_view(repo, &a)
}

/// One file's change in commit `hash`, against its first parent. `parents`: the commit's parents
/// when the caller knows them (empty for a root commit), else they are looked up.
pub fn commit_file_diff(repo: &Path, hash: &str, parents: Option<Vec<String>>, path: &str, orig: Option<&str>) -> R<FileDiff> {
    not_option("commit", hash)?;
    let parents = match parents {
        Some(p) => p,
        None => commit_parents(repo, hash)?,
    };
    match parents.first() {
        Some(p) => diff_view(repo, &tree_diff(not_option("commit", p)?, Some(hash)), path, orig),
        None => {
            let root = ["diff-tree", "--root", "-p", "--no-commit-id", "-M", "--no-color", "--no-ext-diff", "--src-prefix=a/", "--dst-prefix=b/", hash];
            diff_view(repo, &root, path, orig)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::test_util::*;
    use std::fs;

    #[test]
    fn status_log_and_line_staging() {
        let r = tmp_repo("stage");
        // empty repo log
        assert!(log(&r, &LogQuery::default()).unwrap().is_empty());
        fs::write(r.join("a.txt"), "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n").unwrap();
        fs::write(r.join("new file.txt"), "x\n").unwrap();
        let st = status(&r).unwrap();
        assert_eq!(st.files.len(), 2);
        assert!(st.files.iter().all(|f| f.untracked));
        stage(&r, &["a.txt".into(), "new file.txt".into()]).unwrap();
        commit(&r, "first\n\nbody", false, false).unwrap();

        fs::write(r.join("a.txt"), "1\nTWO\n3\n4\n5\n6\n7\n8\n9\n10\nELEVEN\n12\n").unwrap();
        let d = file_diff(&r, "a.txt", None, false, false).unwrap();
        assert_eq!(d.hunks.len(), 2);
        // stage only the second hunk's changes
        let sel: Vec<LineSel> = d.hunks[1]
            .lines
            .iter()
            .enumerate()
            .filter(|(_, l)| l.kind != ' ')
            .map(|(i, _)| LineSel { hunk: 1, line: i })
            .collect();
        apply_lines(&r, "a.txt", None, LineMode::Stage, &d.fingerprint, sel).unwrap();
        let staged = file_diff(&r, "a.txt", None, true, false).unwrap();
        assert_eq!(staged.hunks.len(), 1);
        assert!(staged.hunks[0].lines.iter().any(|l| l.text == "ELEVEN"));
        let unstaged = file_diff(&r, "a.txt", None, false, false).unwrap();
        assert_eq!(unstaged.hunks.len(), 1);
        assert!(unstaged.hunks[0].lines.iter().any(|l| l.text == "TWO"));

        // unstage single '+' line (and its '-') back
        let sel: Vec<LineSel> = staged.hunks[0]
            .lines
            .iter()
            .enumerate()
            .filter(|(_, l)| l.kind != ' ')
            .map(|(i, _)| LineSel { hunk: 0, line: i })
            .collect();
        apply_lines(&r, "a.txt", None, LineMode::Unstage, &staged.fingerprint, sel).unwrap();
        assert!(file_diff(&r, "a.txt", None, true, false).unwrap().hunks.is_empty());

        // discard just the "TWO" change
        let d = file_diff(&r, "a.txt", None, false, false).unwrap();
        let sel: Vec<LineSel> = d.hunks[0].lines.iter().enumerate().filter(|(_, l)| l.kind != ' ').map(|(i, _)| LineSel { hunk: 0, line: i }).collect();
        apply_lines(&r, "a.txt", None, LineMode::Discard, &d.fingerprint, sel).unwrap();
        assert!(fs::read_to_string(r.join("a.txt")).unwrap().contains("\n2\n"));
        assert!(fs::read_to_string(r.join("a.txt")).unwrap().contains("ELEVEN"));

        let commits = log(&r, &LogQuery::default()).unwrap();
        assert_eq!(commits.len(), 1);
        assert_eq!(commits[0].refs[0].name, "main");
        assert!(commits[0].refs[0].current);
        let det = commit_detail(&r, &commits[0].hash).unwrap();
        assert_eq!(det.files.len(), 2);
        assert_eq!(det.message, "first\n\nbody");
        let fd = commit_file_diff(&r, &commits[0].hash, None, "a.txt", None).unwrap();
        assert_eq!(commit_file_diff(&r, &commits[0].hash, Some(commits[0].parents.clone()), "a.txt", None).unwrap().hunks.len(), fd.hunks.len());
        assert_eq!(fd.hunks[0].lines.len(), 12);
        fs::remove_dir_all(&r).ok();
    }

    #[test]
    fn gaps_hold_the_unchanged_lines_around_hunks() {
        let r = tmp_repo("gaps");
        let old: Vec<String> = (1..=30).map(|i| format!("l{i}")).collect();
        fs::write(r.join("a.txt"), old.join("\n") + "\n").unwrap();
        stage(&r, &["a.txt".into()]).unwrap();
        commit(&r, "init", false, false).unwrap();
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
        check(&file_diff(&r, "a.txt", None, false, false).unwrap());
        stage(&r, &["a.txt".into()]).unwrap();
        check(&file_diff(&r, "a.txt", None, true, false).unwrap());
        commit(&r, "change", false, false).unwrap();
        let head = log(&r, &LogQuery::default()).unwrap()[0].hash.clone();
        check(&commit_file_diff(&r, &head, None, "a.txt", None).unwrap());
        // a root commit (diff-tree) has one gap-free hunk
        let root = log(&r, &LogQuery::default()).unwrap()[1].hash.clone();
        let d = commit_file_diff(&r, &root, None, "a.txt", None).unwrap();
        assert_eq!(d.gaps.unwrap().iter().map(|g| g.lines.len()).sum::<usize>(), 0);
        fs::remove_dir_all(&r).ok();
    }

    #[test]
    fn edge_cases_crlf_no_eol_new_file() {
        let r = tmp_repo("edge");
        sh(&r, &["config", "core.autocrlf", "false"]);
        fs::write(r.join("w.txt"), "one\r\ntwo\r\nthree\r\n").unwrap();
        fs::write(r.join("n.txt"), "x\ny").unwrap(); // no trailing newline
        stage(&r, &["w.txt".into(), "n.txt".into()]).unwrap();
        commit(&r, "init", false, false).unwrap();
        // CRLF: change two lines in separate hunks? one hunk; stage only first change
        fs::write(r.join("w.txt"), "ONE\r\ntwo\r\nTHREE\r\n").unwrap();
        let d = file_diff(&r, "w.txt", None, false, false).unwrap();
        let idx: Vec<usize> = d.hunks[0].lines.iter().enumerate().filter(|(_, l)| l.text == "one" || l.text == "ONE").map(|(i, _)| i).collect();
        apply_lines(&r, "w.txt", None, LineMode::Stage, &d.fingerprint, idx.into_iter().map(|line| LineSel { hunk: 0, line }).collect()).unwrap();
        let idx_content = run_s(&r, &["show", ":w.txt"]).unwrap();
        assert_eq!(idx_content, "ONE\r\ntwo\r\nthree\r\n");
        // no-EOL: modify last line, stage it
        fs::write(r.join("n.txt"), "x\nY").unwrap();
        let d = file_diff(&r, "n.txt", None, false, false).unwrap();
        let idx: Vec<LineSel> = d.hunks[0].lines.iter().enumerate().filter(|(_, l)| l.kind == '+' || l.kind == '-').map(|(i, _)| LineSel { hunk: 0, line: i }).collect();
        apply_lines(&r, "n.txt", None, LineMode::Stage, &d.fingerprint, idx).unwrap();
        assert_eq!(run_s(&r, &["show", ":n.txt"]).unwrap(), "x\nY");
        // staged new file: unstage only one of its lines
        fs::write(r.join("z.txt"), "l1\nl2\nl3\n").unwrap();
        stage(&r, &["z.txt".into()]).unwrap();
        let d = file_diff(&r, "z.txt", None, true, false).unwrap();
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
        fs::remove_dir_all(&r).ok();
    }

    fn sel_where(d: &FileDiff, pred: impl Fn(&patch::DiffLine) -> bool) -> Vec<LineSel> {
        d.hunks.iter().enumerate().flat_map(|(hi, h)| h.lines.iter().enumerate().filter(|(_, l)| pred(l)).map(move |(li, _)| LineSel { hunk: hi, line: li })).collect()
    }

    #[test]
    fn commit_keeps_hash_lines() {
        let r = tmp_repo("hash");
        fs::write(r.join("a"), "a\n").unwrap();
        stage(&r, &["a".into()]).unwrap();
        commit(&r, "#123 Fix crash\n\nbody", false, false).unwrap();
        assert_eq!(last_message(&r).unwrap().trim(), "#123 Fix crash\n\nbody");
        fs::remove_dir_all(&r).ok();
    }

    #[test]
    fn partial_next_to_missing_eol() {
        let r = tmp_repo("noeol");
        fs::write(r.join("n.txt"), "x\ny").unwrap();
        stage(&r, &["n.txt".into()]).unwrap();
        commit(&r, "init", false, false).unwrap();
        fs::write(r.join("n.txt"), "x\nY").unwrap();
        // stage only the addition: index gets both lines
        let d = file_diff(&r, "n.txt", None, false, false).unwrap();
        apply_lines(&r, "n.txt", None, LineMode::Stage, &d.fingerprint, sel_where(&d, |l| l.kind == '+')).unwrap();
        assert_eq!(run_s(&r, &["show", ":n.txt"]).unwrap(), "x\ny\nY");
        // unstage only the addition again: back to HEAD
        let d = file_diff(&r, "n.txt", None, true, false).unwrap();
        let plus = sel_where(&d, |l| l.kind == '+' && l.text == "Y");
        apply_lines(&r, "n.txt", None, LineMode::Unstage, &d.fingerprint, plus).unwrap();
        // only "Y" goes; the separate "-y / +y" change (adding y's newline) stays staged
        assert_eq!(run_s(&r, &["show", ":n.txt"]).unwrap(), "x\ny\n");
        // discard only the deletion: worktree gets the old line back, keeps the new one
        let d = file_diff(&r, "n.txt", None, false, false).unwrap();
        apply_lines(&r, "n.txt", None, LineMode::Discard, &d.fingerprint, sel_where(&d, |l| l.kind == '-')).unwrap();
        assert_eq!(fs::read_to_string(r.join("n.txt")).unwrap(), "x\ny\nY");
        fs::remove_dir_all(&r).ok();
    }

    #[test]
    fn partial_unstage_keeps_rename() {
        let r = tmp_repo("rename");
        let body: String = (1..=20).map(|i| format!("line {i}\n")).collect();
        fs::write(r.join("f.txt"), &body).unwrap();
        stage(&r, &["f.txt".into()]).unwrap();
        commit(&r, "init", false, false).unwrap();
        sh(&r, &["mv", "f.txt", "g.txt"]);
        fs::write(r.join("g.txt"), body.replace("line 2\n", "LINE 2\n").replace("line 19\n", "LINE 19\n")).unwrap();
        stage(&r, &["g.txt".into()]).unwrap();
        let st = status(&r).unwrap();
        let g = st.files.iter().find(|f| f.path == "g.txt").unwrap();
        assert_eq!(g.index, 'R');
        let d = file_diff(&r, "g.txt", Some("f.txt"), true, false).unwrap();
        assert_eq!(d.hunks.len(), 2);
        let first: Vec<LineSel> = sel_where(&d, |l| l.kind != ' ').into_iter().filter(|s| s.hunk == 0).collect();
        apply_lines(&r, "g.txt", Some("f.txt"), LineMode::Unstage, &d.fingerprint, first).unwrap();
        let st = status(&r).unwrap();
        let g = st.files.iter().find(|f| f.path == "g.txt").unwrap();
        assert_eq!(g.index, 'R', "{:?}", st.files);
        assert!(run_s(&r, &["show", ":g.txt"]).unwrap().contains("line 2\n"));
        assert!(run_s(&r, &["show", ":g.txt"]).unwrap().contains("LINE 19\n"));
        fs::remove_dir_all(&r).ok();
    }
}
