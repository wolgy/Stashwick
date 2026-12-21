//! Add paths to .gitignore or .git/info/exclude.

use super::*;

/// A file name as a gitignore pattern that matches it literally.
fn ignore_escape(s: &str) -> String {
    let mut out = escape_glob(s);
    // trailing spaces are dropped by git unless escaped
    let kept = out.trim_end_matches(' ').len();
    let spaces = out.len() - kept;
    out.truncate(kept);
    out.push_str(&"\\ ".repeat(spaces));
    out
}

str_enum!(
    /// What an Ignore pattern for a path matches.
    IgnoreKind {
        /// that file only: `/dir/name` (anchored to the repository root)
        #[default]
        File = "file",
        /// that folder: `/dir/sub/`
        Dir = "dir",
        /// every file with its extension, anywhere: `*.ext`
        Ext = "ext",
    }
);

/// The `.gitignore` line of `kind` for a repo-relative path (as git status prints it); None for
/// `Ext` when the file name has no extension (`Makefile`, `.env`).
pub fn ignore_pattern(path: &str, kind: IgnoreKind) -> Option<String> {
    let p = if cfg!(windows) { path.replace('\\', "/") } else { path.to_string() };
    let p = p.trim_start_matches("./").trim_matches('/');
    if p.is_empty() || p.split('/').any(|s| s == ".." || s.contains(['\n', '\r'])) {
        return None;
    }
    match kind {
        IgnoreKind::File => Some(format!("/{}", p.split('/').map(ignore_escape).collect::<Vec<_>>().join("/"))),
        IgnoreKind::Dir => Some(format!("/{}/", p.split('/').map(ignore_escape).collect::<Vec<_>>().join("/"))),
        IgnoreKind::Ext => {
            let name = p.rsplit('/').next().unwrap_or(p);
            match name.rsplit_once('.') {
                Some((stem, ext)) if !stem.is_empty() && !ext.is_empty() => Some(format!("*.{}", ignore_escape(ext))),
                _ => None,
            }
        }
    }
}

/// Distinct patterns for `paths` (paths without one for `kind` are skipped), in their order.
/// A set for the check: this runs on the main thread, for every file selected (thousands of
/// untracked files after a build).
pub fn ignore_patterns(paths: &[String], kind: IgnoreKind) -> Vec<String> {
    let mut seen = HashSet::new();
    paths.iter().filter_map(|p| ignore_pattern(p, kind)).filter(|p| seen.insert(p.clone())).collect()
}

/// Append the lines that are not in `file` yet (creating it and its folder if needed).
/// Keeps the file's line ending style; adds a newline first if the last line lacks one.
/// Returns how many lines were added.
pub fn append_ignore_lines(file: &Path, patterns: &[String]) -> R<usize> {
    let old = match std::fs::read(file) {
        Ok(b) => lossy(&b),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("{}: {e}", file.display())),
    };
    let have: HashSet<&str> = old.lines().map(str::trim_end).collect();
    let mut add: Vec<&str> = Vec::new();
    for p in patterns {
        let p = p.trim_end();
        if p.is_empty() || p.contains(['\n', '\r']) {
            return Err(msg!("ignore.badPattern", pattern = format!("{p:?}")));
        }
        if !have.contains(p) && !add.contains(&p) {
            add.push(p);
        }
    }
    if add.is_empty() {
        return Ok(0);
    }
    let eol = if old.contains("\r\n") { "\r\n" } else { "\n" };
    let mut text = String::new();
    if !old.is_empty() && !old.ends_with('\n') {
        text.push_str(eol);
    }
    for p in &add {
        text.push_str(p);
        text.push_str(eol);
    }
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(file).map_err(|e| format!("{}: {e}", file.display()))?;
    f.write_all(text.as_bytes()).map_err(|e| format!("{}: {e}", file.display()))?;
    Ok(add.len())
}

/// Add patterns to the repository root `.gitignore`, or with `local` to `.git/info/exclude`
/// (not shared; for a linked worktree that is the main repository's file).
pub fn add_to_ignore(repo: &Path, patterns: &[String], local: bool) -> R<String> {
    let (file, label) = if local {
        let p = run_s(repo, &["rev-parse", "--git-path", "info/exclude"])?;
        (repo.join(p.trim()), ".git/info/exclude")
    } else {
        (repo.join(".gitignore"), ".gitignore")
    };
    Ok(match append_ignore_lines(&file, patterns)? {
        0 => msg!("ignore.already", file = label),
        n => msg!("ignore.added", file = label, count = n),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::test_util::*;
    use std::fs;

    #[test]
    fn ignore_patterns_anchor_and_escape() {
        assert_eq!(ignore_pattern("a.log", IgnoreKind::File).unwrap(), "/a.log");
        assert_eq!(ignore_pattern("src/lib/a.log", IgnoreKind::File).unwrap(), "/src/lib/a.log");
        assert_eq!(ignore_pattern("src/lib", IgnoreKind::Dir).unwrap(), "/src/lib/");
        assert_eq!(ignore_pattern("src/lib/", IgnoreKind::Dir).unwrap(), "/src/lib/");
        assert_eq!(ignore_pattern("src/lib/a.tar.gz", IgnoreKind::Ext).unwrap(), "*.gz");
        assert_eq!(ignore_pattern("#notes", IgnoreKind::File).unwrap(), "/#notes");
        assert_eq!(ignore_pattern("!x", IgnoreKind::File).unwrap(), "/!x");
        assert_eq!(ignore_pattern("a[1]*?.txt", IgnoreKind::File).unwrap(), "/a\\[1]\\*\\?.txt");
        assert_eq!(ignore_pattern("dir/trail  ", IgnoreKind::File).unwrap(), "/dir/trail\\ \\ ");
        assert_eq!(ignore_pattern(".env", IgnoreKind::Ext), None);
        assert_eq!(ignore_pattern("dir/Makefile", IgnoreKind::Ext), None);
        assert_eq!(ignore_pattern("dir.d/x", IgnoreKind::Ext), None);
        assert_eq!(ignore_pattern("", IgnoreKind::File), None);
        assert_eq!(ignore_pattern("../x", IgnoreKind::File), None);
        assert_eq!(ignore_pattern("a\nb", IgnoreKind::File), None);
        assert_eq!(
            ignore_patterns(&["a/x.log".into(), "b/y.log".into(), "c.txt".into(), "Makefile".into()], IgnoreKind::Ext),
            ["*.log", "*.txt"]
        );
    }

    #[test]
    fn add_to_ignore_files() {
        let r = tmp_repo("ignore");
        fs::create_dir_all(r.join("build/out")).unwrap();
        fs::write(r.join("build/out/a.o"), "x").unwrap();
        fs::write(r.join("notes.txt"), "x").unwrap();
        let untracked = |r: &Path| status(r).unwrap().files.into_iter().filter(|f| f.untracked).map(|f| f.path).collect::<Vec<_>>();
        assert_eq!(untracked(&r), ["build/out/a.o", "notes.txt"]);

        // creates the file; the anchored nested path ignores only that file
        let gi = r.join(".gitignore");
        assert_eq!(
            add_to_ignore(&r, &ignore_patterns(&["build/out/a.o".into()], IgnoreKind::File), false).unwrap(),
            msg!("ignore.added", file = ".gitignore", count = 1)
        );
        assert_eq!(fs::read_to_string(&gi).unwrap(), "/build/out/a.o\n");
        assert_eq!(untracked(&r), [".gitignore", "notes.txt"]);
        // no duplicates, also within one call
        assert_eq!(add_to_ignore(&r, &["/build/out/a.o".into()], false).unwrap(), msg!("ignore.already", file = ".gitignore"));
        add_to_ignore(&r, &["*.txt".into(), "*.txt".into(), "/build/out/a.o".into()], false).unwrap();
        assert_eq!(fs::read_to_string(&gi).unwrap(), "/build/out/a.o\n*.txt\n");
        assert_eq!(untracked(&r), [".gitignore"]);

        // a last line without newline gets one first; CRLF files stay CRLF
        fs::write(&gi, "a").unwrap();
        append_ignore_lines(&gi, &["b".into()]).unwrap();
        assert_eq!(fs::read_to_string(&gi).unwrap(), "a\nb\n");
        fs::write(&gi, "a\r\nb").unwrap();
        assert_eq!(append_ignore_lines(&gi, &["b".into(), "c".into()]).unwrap(), 1);
        assert_eq!(fs::read_to_string(&gi).unwrap(), "a\r\nb\r\nc\r\n");
        fs::write(&gi, "a\r\n").unwrap();
        assert_eq!(append_ignore_lines(&gi, &["a".into()]).unwrap(), 0);
        assert!(append_ignore_lines(&gi, &["x\ny".into()]).is_err());
        assert!(append_ignore_lines(&gi, &[" ".into()]).is_err());
        assert_eq!(fs::read_to_string(&gi).unwrap(), "a\r\n");

        // local: .git/info/exclude, also when info/ is missing; .gitignore is untouched
        fs::remove_file(&gi).unwrap();
        fs::remove_dir_all(r.join(".git/info")).ok();
        add_to_ignore(&r, &["/build/".into()], true).unwrap();
        assert_eq!(fs::read_to_string(r.join(".git/info/exclude")).unwrap(), "/build/\n");
        assert!(!gi.exists());
        assert_eq!(untracked(&r), ["notes.txt"]);
        fs::remove_dir_all(&r).ok();
    }
}
