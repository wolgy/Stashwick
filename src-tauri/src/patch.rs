//! Unified-diff parsing and partial-patch construction (hunk / line staging).
//!
//! We keep the raw bytes of every diff line so that rebuilt patches apply
//! byte-for-byte (CRLF files, non-UTF-8 content), and only convert to text
//! for display. The parsed diff borrows its lines from git's output rather
//! than copying each one (a diff can be up to MAX_DIFF_BYTES).

use serde::Serialize;
use std::collections::HashSet;

#[derive(Debug, Clone)]
pub struct RawHunk<'a> {
    pub old_start: u32,
    pub old_count: u32,
    pub new_start: u32,
    pub new_count: u32,
    /// Text after the closing `@@` (function context), raw.
    pub context: &'a [u8],
    /// Lines including their 1-byte prefix (' ', '+', '-', '\\'), without '\n'.
    pub lines: Vec<&'a [u8]>,
}

#[derive(Debug, Clone, Default)]
pub struct RawDiff<'a> {
    pub header: Vec<&'a [u8]>,
    pub hunks: Vec<RawHunk<'a>>,
    pub binary: bool,
    pub combined: bool,
    pub fingerprint: String,
}

#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct DiffLine {
    #[cfg_attr(test, ts(type = "' ' | '+' | '-' | '\\\\'"))]
    pub kind: char,
    pub text: String,
    pub old_no: Option<u32>,
    pub new_no: Option<u32>,
}

#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Hunk {
    pub old_start: u32,
    pub old_count: u32,
    pub new_start: u32,
    pub new_count: u32,
    pub lines: Vec<DiffLine>,
}

#[derive(Serialize, Debug, Clone, Default)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct FileDiff {
    pub header: Vec<String>,
    pub hunks: Vec<Hunk>,
    pub binary: bool,
    pub too_large: bool,
    pub untracked: bool,
    pub fingerprint: String,
    pub note: Option<String>,
    /// The unchanged lines around the hunks, hunks.len() + 1 of them (before the first hunk,
    /// between each two, after the last), for folding them in and out of view; None when they
    /// could not be read.
    pub gaps: Option<Vec<Gap>>,
    /// Both sides of a binary diff of a raster image (git::image_kind), to show instead of
    /// "binary file"; None for any other diff.
    pub image: Option<ImageDiff>,
    /// Lines that differ only in spaces and tabs are shown as unchanged (`git diff -w`). Never for a
    /// binary diff, which has no lines.
    pub ignores_space: bool,
}

/// The two versions of a changed image; a side is None when the file is not there (added or
/// deleted).
#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct ImageDiff {
    /// the MIME type of both sides, from the file name
    pub mime: String,
    pub old: Option<ImageSide>,
    pub new: Option<ImageSide>,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct ImageSide {
    /// The file, sent as base64 for a `data:` URL: the CSP already allows `img-src data:`, and it
    /// rides along in the FileDiff, where raw bytes (ipc::Response) would need a command per side,
    /// `blob:` in the CSP and object URLs to revoke. None when it is over MAX_DIFF_BYTES.
    #[cfg_attr(test, ts(type = "string | null"))]
    pub data: Option<Base64>,
    /// its size in bytes
    #[cfg_attr(test, ts(type = "number"))]
    pub size: u64,
}

/// Bytes that serialize as standard base64, with padding.
#[derive(Debug, Clone, PartialEq)]
pub struct Base64(pub Vec<u8>);

impl Serialize for Base64 {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use base64::Engine;
        s.serialize_str(&base64::engine::general_purpose::STANDARD.encode(&self.0))
    }
}

/// A run of unchanged lines between two hunks, numbered from old_start / new_start.
#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Gap {
    pub old_start: u32,
    pub new_start: u32,
    pub lines: Vec<String>,
}

pub fn fingerprint(bytes: &[u8]) -> String {
    // FNV-1a 64
    let mut h: u64 = 0xcbf29ce484222325;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

fn parse_range(s: &str) -> Option<(u32, u32)> {
    let mut it = s.splitn(2, ',');
    let start = it.next()?.parse().ok()?;
    let count = match it.next() {
        Some(c) => c.parse().ok()?,
        None => 1,
    };
    Some((start, count))
}

/// Parse `@@ -a,b +c,d @@ ctx`
fn parse_hunk_header(line: &[u8]) -> Option<(u32, u32, u32, u32, &[u8])> {
    if !line.starts_with(b"@@ ") {
        return None;
    }
    let rest = &line[3..];
    let end = find(rest, b" @@")?;
    let ranges = std::str::from_utf8(&rest[..end]).ok()?;
    let ctx = &rest[end + 3..];
    let mut parts = ranges.split(' ');
    let old = parts.next()?.strip_prefix('-')?;
    let new = parts.next()?.strip_prefix('+')?;
    let (os, oc) = parse_range(old)?;
    let (ns, nc) = parse_range(new)?;
    Some((os, oc, ns, nc, ctx))
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

pub fn parse(bytes: &[u8]) -> RawDiff<'_> {
    let mut d = RawDiff { fingerprint: fingerprint(bytes), ..Default::default() };
    let mut lines: Vec<&[u8]> = bytes.split(|b| *b == b'\n').collect();
    if lines.last().map(|l| l.is_empty()).unwrap_or(false) {
        lines.pop();
    }
    let mut seen_diff_header = false;
    for line in lines {
        if line.starts_with(b"diff --cc ") || line.starts_with(b"diff --combined ") {
            d.combined = true;
            return d;
        }
        if line.starts_with(b"diff --git ") {
            if seen_diff_header {
                break; // only the first file pair
            }
            seen_diff_header = true;
        }
        if let Some((os, oc, ns, nc, ctx)) = parse_hunk_header(line) {
            d.hunks.push(RawHunk { old_start: os, old_count: oc, new_start: ns, new_count: nc, context: ctx, lines: vec![] });
            continue;
        }
        match d.hunks.last_mut() {
            None => {
                if line.starts_with(b"Binary files ") || line.starts_with(b"GIT binary patch") {
                    d.binary = true;
                }
                d.header.push(line);
            }
            Some(h) => {
                // an empty context line (some tools strip the trailing space)
                h.lines.push(if line.is_empty() { b" " } else { line });
            }
        }
    }
    d
}

fn display(bytes: &[u8]) -> String {
    let b = bytes.strip_suffix(b"\r").unwrap_or(bytes);
    String::from_utf8_lossy(b).into_owned()
}

impl RawDiff<'_> {
    pub fn to_view(&self) -> FileDiff {
        let hunks = self
            .hunks
            .iter()
            .map(|h| {
                let mut o = h.old_start;
                let mut n = h.new_start;
                let lines = h
                    .lines
                    .iter()
                    .map(|l| {
                        let kind = l[0] as char;
                        let text = display(&l[1..]);
                        let (old_no, new_no) = match kind {
                            ' ' => {
                                o += 1;
                                n += 1;
                                (Some(o - 1), Some(n - 1))
                            }
                            '-' => {
                                o += 1;
                                (Some(o - 1), None)
                            }
                            '+' => {
                                n += 1;
                                (None, Some(n - 1))
                            }
                            _ => (None, None),
                        };
                        DiffLine { kind, text, old_no, new_no }
                    })
                    .collect();
                Hunk { old_start: h.old_start, old_count: h.old_count, new_start: h.new_start, new_count: h.new_count, lines }
            })
            .collect();
        FileDiff {
            header: self.header.iter().map(|l| display(l)).collect(),
            hunks,
            binary: self.binary,
            fingerprint: self.fingerprint.clone(),
            note: if self.combined { Some(msg!("diff.conflicts")) } else { None },
            ..Default::default()
        }
    }

    /// The unchanged lines around this diff's hunks, read from `full`: the same diff with the
    /// whole file as context. None when the two diffs do not line up (the file changed between
    /// them).
    pub fn gaps(&self, full: &RawDiff) -> Option<Vec<Gap>> {
        // a side's first line and the line after it in a hunk (a 0-count range starts *after* start)
        let span = |start: u32, count: u32| {
            let first = if count == 0 { start + 1 } else { start };
            (first, first + count)
        };
        let [h] = full.hunks.as_slice() else { return None };
        let (old_total, new_total) = (span(h.old_start, h.old_count).1 - 1, span(h.new_start, h.new_count).1 - 1);
        // unchanged lines by old line number (index 0 unused)
        let mut same: Vec<Option<&[u8]>> = vec![None; old_total as usize + 1];
        let mut o = span(h.old_start, h.old_count).0;
        for l in &h.lines {
            match l[0] {
                b' ' => {
                    *same.get_mut(o as usize)? = Some(&l[1..]);
                    o += 1;
                }
                b'-' => o += 1,
                _ => {}
            }
        }
        let mut gaps = Vec::with_capacity(self.hunks.len() + 1);
        let (mut o, mut n) = (1u32, 1u32);
        let ends = self
            .hunks
            .iter()
            .map(|h| (span(h.old_start, h.old_count), span(h.new_start, h.new_count)))
            .chain([((old_total + 1, old_total + 1), (new_total + 1, new_total + 1))]);
        for ((o_first, o_end), (n_first, n_end)) in ends {
            if o_first < o || o_first - o != n_first.checked_sub(n)? {
                return None;
            }
            let lines = (o..o_first).map(|k| same.get(k as usize).copied().flatten().map(display)).collect::<Option<_>>()?;
            gaps.push(Gap { old_start: o, new_start: n, lines });
            (o, n) = (o_end, n_end);
        }
        Some(gaps)
    }

    fn change_count(&self) -> usize {
        self.hunks.iter().flat_map(|h| h.lines.iter()).filter(|l| is_change(l)).count()
    }

    /// Header to use when only part of the changes is applied: creation /
    /// deletion headers would make `git apply` insist on the whole file, and a
    /// rename header would make a partial (reverse) apply undo the rename. We
    /// emit a plain modification of a single path instead (the new path for
    /// renames/copies, the old path for deletions).
    fn partial_header(&self) -> Vec<Vec<u8>> {
        let owned = || self.header.iter().map(|l| l.to_vec()).collect();
        let special = self.header.iter().any(|l| {
            l.starts_with(b"new file mode")
                || l.starts_with(b"deleted file mode")
                || l.starts_with(b"rename from")
                || l.starts_with(b"copy from")
        });
        if !special {
            return owned();
        }
        let minus = self.header.iter().find(|l| l.starts_with(b"--- "));
        let plus = self.header.iter().find(|l| l.starts_with(b"+++ "));
        let (Some(minus), Some(plus)) = (minus, plus) else {
            return owned();
        };
        let (old, new) = (&minus[4..], &plus[4..]);
        let side = if new != b"/dev/null" { new } else { old };
        // `a/path` or C-quoted `"a/path"`; keep the quoting, swap the prefix.
        let (quoted, path) = match side.first() {
            Some(b'"') => (true, side.get(3..).unwrap_or_default()),
            _ => (false, side.get(2..).unwrap_or_default()),
        };
        let name = |prefix: &[u8]| {
            let mut v = Vec::new();
            if quoted {
                v.push(b'"');
            }
            v.extend_from_slice(prefix);
            v.extend_from_slice(path);
            v
        };
        let line = |parts: &[&[u8]]| parts.concat();
        vec![line(&[b"diff --git ", &name(b"a/"), b" ", &name(b"b/")]), line(&[b"--- ", &name(b"a/")]), line(&[b"+++ ", &name(b"b/")])]
    }

    /// Build a patch containing only the selected `(hunk, line)` changes.
    ///
    /// `reverse == false`: patch is applied forward (staging from the
    /// worktree diff). `reverse == true`: patch will be applied with `-R`
    /// (unstaging from the cached diff, or discarding worktree lines).
    pub fn build_partial(&self, sel: &HashSet<(usize, usize)>, reverse: bool) -> Option<Vec<u8>> {
        let selected_changes = self
            .hunks
            .iter()
            .enumerate()
            .flat_map(|(hi, h)| h.lines.iter().enumerate().filter(move |(li, l)| is_change(l) && sel.contains(&(hi, *li))))
            .count();
        if selected_changes == 0 {
            return None;
        }
        let complete = selected_changes == self.change_count();
        let header = if complete { self.header.iter().map(|l| l.to_vec()).collect() } else { self.partial_header() };

        let mut out: Vec<u8> = Vec::new();
        for l in &header {
            out.extend_from_slice(l);
            out.push(b'\n');
        }
        let mut delta: i64 = 0;
        for (hi, h) in self.hunks.iter().enumerate() {
            if !hunk_has_selection(h, hi, sel) {
                continue;
            }
            // (line incl. prefix, "\ No newline" marker that followed it)
            let mut body: Vec<(Vec<u8>, Option<Vec<u8>>)> = Vec::new();
            let mut last_kept = false;
            for (li, l) in h.lines.iter().enumerate() {
                let selected = sel.contains(&(hi, li));
                let kept: Option<Vec<u8>> = match l[0] {
                    b' ' => Some(l.to_vec()),
                    b'+' | b'-' if selected => Some(l.to_vec()),
                    b'+' | b'-' => {
                        // unselected: a line the patch's base (the old side, or the new side for
                        // `apply -R`) already has stays as context; one it lacks is left out
                        let on_base_side = if reverse { l[0] == b'+' } else { l[0] == b'-' };
                        on_base_side.then(|| {
                            let mut c = l.to_vec();
                            c[0] = b' ';
                            c
                        })
                    }
                    b'\\' => {
                        if last_kept && let Some(last) = body.last_mut() {
                            last.1 = Some(l.to_vec());
                        }
                        continue;
                    }
                    _ => Some(l.to_vec()),
                };
                last_kept = kept.is_some();
                if let Some(k) = kept {
                    body.push((k, None));
                }
            }
            let body = fix_eof_markers(body);
            let (mut oc, mut nc) = (0u32, 0u32);
            for l in &body {
                match l[0] {
                    b' ' => {
                        oc += 1;
                        nc += 1
                    }
                    b'-' => oc += 1,
                    b'+' => nc += 1,
                    _ => {}
                }
            }
            // The base side keeps the hunk's start from the full diff; the other side moves by what
            // this patch's earlier hunks added or removed (`delta`), not by the full diff's changes.
            let (os, ns) = if reverse {
                let ns = h.new_start as i64;
                ((ns - delta).max(0) as u32, ns as u32)
            } else {
                let os = h.old_start as i64;
                (os as u32, (os + delta).max(0) as u32)
            };
            delta += nc as i64 - oc as i64;
            out.extend_from_slice(format!("@@ -{os},{oc} +{ns},{nc} @@").as_bytes());
            out.extend_from_slice(h.context);
            out.push(b'\n');
            for l in body {
                out.extend_from_slice(&l);
                out.push(b'\n');
            }
        }
        Some(out)
    }
}

/// A line that adds or removes (not context, not a "\\ No newline" marker).
fn is_change(line: &[u8]) -> bool {
    matches!(line[0], b'+' | b'-')
}

/// Whether hunk `h` (number `hi`) has a change in the selection.
fn hunk_has_selection(h: &RawHunk, hi: usize, sel: &HashSet<(usize, usize)>) -> bool {
    h.lines.iter().enumerate().any(|(li, l)| is_change(l) && sel.contains(&(hi, li)))
}

/// A "\\ No newline at end of file" marker is only valid on the last line
/// of a side. Dropping unselected lines can leave a marked line that is no
/// longer last on one side (e.g. staging an addition after an unchanged,
/// unterminated last line), which `git apply` would accept and then join the
/// two lines. Rewrite such lines so each side ends where the marker says.
fn fix_eof_markers(body: Vec<(Vec<u8>, Option<Vec<u8>>)>) -> Vec<Vec<u8>> {
    let (mut later_old, mut later_new) = (false, false);
    let mut rev: Vec<Vec<u8>> = Vec::with_capacity(body.len() + 2);
    for (line, marker) in body.into_iter().rev() {
        let kind = line[0];
        let push = |rev: &mut Vec<Vec<u8>>, l: Vec<u8>, m: Option<Vec<u8>>| {
            // building in reverse: marker goes before its line
            if let Some(m) = m {
                rev.push(m);
            }
            rev.push(l);
        };
        match (kind, marker) {
            (b' ', Some(m)) if later_old != later_new => {
                let mut minus = line.clone();
                minus[0] = b'-';
                let mut plus = line;
                plus[0] = b'+';
                if later_new {
                    // old side ends here, new side continues
                    push(&mut rev, plus, None);
                    push(&mut rev, minus, Some(m));
                } else {
                    push(&mut rev, plus, Some(m));
                    push(&mut rev, minus, None);
                }
            }
            (b' ', m) => push(&mut rev, line, if later_old || later_new { None } else { m }),
            (b'-', m) => push(&mut rev, line, if later_old { None } else { m }),
            (b'+', m) => push(&mut rev, line, if later_new { None } else { m }),
            (_, m) => push(&mut rev, line, m),
        }
        match kind {
            b' ' => (later_old, later_new) = (true, true),
            b'-' => later_old = true,
            b'+' => later_new = true,
            _ => {}
        }
    }
    rev.reverse();
    rev
}

/// Synthesize a view for an untracked file (everything added).
pub fn untracked_view(content: &[u8]) -> FileDiff {
    let mut fd =
        FileDiff { untracked: true, header: vec!["new file (untracked)".into()], fingerprint: fingerprint(content), ..Default::default() };
    if content.contains(&0) {
        fd.binary = true;
        return fd;
    }
    let mut lines: Vec<&[u8]> = content.split(|b| *b == b'\n').collect();
    if lines.last().map(|l| l.is_empty()).unwrap_or(false) {
        lines.pop();
    }
    let n = lines.len() as u32;
    fd.hunks.push(Hunk {
        old_start: 0,
        old_count: 0,
        new_start: 1,
        new_count: n,
        lines: lines
            .iter()
            .enumerate()
            .map(|(i, l)| DiffLine { kind: '+', text: display(l), old_no: None, new_no: Some(i as u32 + 1) })
            .collect(),
    });
    fd
}

/// An untracked file's content without the lines at `drop` (indices as in untracked_view). Each
/// line goes with its own newline, so a kept unterminated last line stays unterminated.
pub fn without_lines(content: &[u8], drop: &HashSet<usize>) -> Vec<u8> {
    content.split_inclusive(|b| *b == b'\n').enumerate().filter(|(i, _)| !drop.contains(i)).flat_map(|(_, l)| l.iter().copied()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_lines_keeps_the_rest() {
        let drop = |c: &str, d: &[usize]| String::from_utf8(without_lines(c.as_bytes(), &d.iter().copied().collect())).unwrap();
        assert_eq!(drop("a\nb\nc\n", &[1]), "a\nc\n");
        assert_eq!(drop("a\r\nb\r\nc", &[2]), "a\r\nb\r\n");
        assert_eq!(drop("a\nb\nc", &[0]), "b\nc");
        assert_eq!(drop("a\nb\n", &[0, 1]), "");
    }

    const D: &str =
        "diff --git a/f.txt b/f.txt\nindex 1..2 100644\n--- a/f.txt\n+++ b/f.txt\n@@ -1,4 +1,4 @@ ctx\n a\n-b\n+B\n c\n-d\n+D\n";

    #[test]
    fn parses() {
        let d = parse(D.as_bytes());
        assert_eq!(d.header.len(), 4);
        assert_eq!(d.hunks.len(), 1);
        assert_eq!(d.hunks[0].lines.len(), 6);
        let v = d.to_view();
        assert_eq!(v.hunks[0].lines[1].old_no, Some(2));
        assert_eq!(v.hunks[0].lines[2].new_no, Some(2));
    }

    #[test]
    fn partial_forward() {
        let d = parse(D.as_bytes());
        let sel: HashSet<_> = [(0, 1), (0, 2)].into_iter().collect();
        let p = String::from_utf8(d.build_partial(&sel, false).unwrap()).unwrap();
        assert!(p.contains("@@ -1,4 +1,4 @@ ctx\n a\n-b\n+B\n c\n d\n"), "{p}");
    }

    #[test]
    fn partial_reverse() {
        let d = parse(D.as_bytes());
        let sel: HashSet<_> = [(0, 4), (0, 5)].into_iter().collect();
        let p = String::from_utf8(d.build_partial(&sel, true).unwrap()).unwrap();
        assert!(p.contains("@@ -1,4 +1,4 @@ ctx\n a\n B\n c\n-d\n+D\n"), "{p}");
    }
}
