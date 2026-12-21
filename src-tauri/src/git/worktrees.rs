//! Linked worktrees.

use super::*;

str_enum!(
    /// worktree_add: a new branch, an existing local one, a remote one (a tracking branch), or detached.
    WorktreeMode { #[default] New = "new", Existing = "existing", Remote = "remote", Detached = "detached" }
);
str_enum!(
    WorktreeAction { #[default] Remove = "remove", ForceRemove = "force-remove", Lock = "lock", Unlock = "unlock", Move = "move", Prune = "prune" }
);

#[derive(Serialize, Debug, Clone, Default)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Worktree {
    pub path: String,
    pub head: Option<String>,
    /// short branch name; None when detached / bare
    pub branch: Option<String>,
    pub bare: bool,
    pub detached: bool,
    /// the main working tree (first entry of `git worktree list`)
    pub main: bool,
    /// the worktree `repo` itself points at
    pub current: bool,
    pub locked: Option<String>,
    pub prunable: Option<String>,
}

pub(crate) fn is_linked_worktree(repo: &Path) -> bool {
    dirs(repo).is_ok_and(|d| d.linked)
}

/// Newest HEAD reflog write across the repo (`common`: its common git dir) and its linked worktrees
/// (that is when commits, checkouts, resets, rebases and pulls happen); falls back to HEAD's commit time.
pub(super) fn last_activity(repo: &Path, common: Option<&Path>) -> i64 {
    let mtime = |p: PathBuf| {
        std::fs::metadata(p)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64)
    };
    let mut best = None::<i64>;
    if let Some(common) = common {
        best = mtime(common.join("logs/HEAD"));
        if let Ok(rd) = std::fs::read_dir(common.join("worktrees")) {
            for e in rd.flatten() {
                best = best.max(mtime(e.path().join("logs/HEAD")));
            }
        }
    }
    best.or_else(|| run_s(repo, &["log", "-1", "--format=%ct"]).ok().and_then(|s| s.trim().parse().ok())).unwrap_or(0)
}

/// Path of the main working tree of the repository `repo` belongs to (None for a bare repo).
pub fn main_worktree(repo: &Path) -> Option<String> {
    worktree_list(repo).ok()?.into_iter().find(|w| w.main && !w.bare).map(|w| w.path)
}

pub(super) fn same_path(a: &str, b: &str) -> bool {
    canonical(Path::new(a)) == canonical(Path::new(b))
}

pub fn parse_worktrees(raw: &[u8], current: &str) -> Vec<Worktree> {
    let mut out: Vec<Worktree> = Vec::new();
    for rec in raw.split(|&b| b == 0).collect::<Vec<_>>().split(|l| l.is_empty()) {
        let mut w = Worktree::default();
        for line in rec {
            let line = lossy(line);
            let (k, v) = line.split_once(' ').map(|(k, v)| (k, Some(v.to_string()))).unwrap_or((&line, None));
            match k {
                "worktree" => w.path = v.unwrap_or_default(),
                "HEAD" => w.head = v,
                "branch" => w.branch = v.map(|b| b.trim_start_matches("refs/heads/").to_string()),
                "bare" => w.bare = true,
                "detached" => w.detached = true,
                "locked" => w.locked = Some(v.unwrap_or_default()),
                "prunable" => w.prunable = Some(v.unwrap_or_default()),
                _ => {}
            }
        }
        if w.path.is_empty() {
            continue;
        }
        w.main = out.is_empty();
        w.current = same_path(&w.path, current);
        out.push(w);
    }
    out
}

pub fn worktree_list(repo: &Path) -> R<Vec<Worktree>> {
    let raw = run(repo, &["worktree", "list", "--porcelain", "-z"])?;
    Ok(parse_worktrees(&raw, &repo.to_string_lossy()))
}

/// mode: "new" (create `branch` from `start`), "existing" (check out local `branch`),
/// "remote" (create local tracking branch `branch` from remote `start`), "detached" (at `start`).
pub fn worktree_add(repo: &Path, path: &str, mode: WorktreeMode, branch: &str, start: &str) -> R<String> {
    if path.trim().is_empty() {
        return Err(msg!("worktrees.emptyPath"));
    }
    not_option("worktree path", path)?;
    let start = if start.trim().is_empty() { "HEAD" } else { not_option("start point", start.trim())? };
    if mode != WorktreeMode::Detached {
        not_option("branch", branch)?;
    }
    match mode {
        WorktreeMode::New => run_op(repo, &["worktree", "add", "-b", branch, path, start]),
        WorktreeMode::Remote => run_op(repo, &["worktree", "add", "--track", "-b", branch, path, start]),
        WorktreeMode::Existing => run_op(repo, &["worktree", "add", path, branch]),
        WorktreeMode::Detached => run_op(repo, &["worktree", "add", "--detach", path, start]),
    }
}

/// One pattern of copy_ignored: the glob `body`, from the top of the checkout or (`deep`) at any depth.
struct CopySpec {
    deep: bool,
    body: String,
}

impl CopySpec {
    fn pathspec(&self) -> String {
        format!(":(glob){}{}", if self.deep { "**/" } else { "" }, self.body)
    }

    /// The pathspec for what this pattern takes from the ignored folder `dir` (no trailing `/`):
    /// all of it when the pattern names the folder (`.idea/`), the rest of the path when the pattern
    /// leads into it (`config/dev.json` in an ignored `config`). None: nothing, the folder is not
    /// searched. Folder names are compared with `*` and `?` only.
    fn inside(&self, dir: &str) -> Option<String> {
        let pat: Vec<&str> = self.body.split('/').collect();
        let at: Vec<&str> = dir.split('/').collect();
        let rest = if self.deep {
            // `name` (a file: never found inside) or `name/**` (a folder called `name`, anywhere)
            let [name, "**"] = pat[..] else { return None };
            if !wild(name, at.last()?) {
                return None;
            }
            "**".to_string()
        } else {
            if pat.len() <= at.len() || !pat.iter().zip(&at).all(|(p, c)| *p != "**" && wild(p, c)) {
                return None;
            }
            pat[at.len()..].join("/")
        };
        let mut lit = String::new();
        for c in dir.chars() {
            if matches!(c, '*' | '?' | '[' | '\\') {
                lit.push('\\');
            }
            lit.push(c);
        }
        Some(format!(":(glob){lit}/{rest}"))
    }
}

/// Whether the file name `s` matches `pat`, in which `*` is any run of characters and `?` any one.
fn wild(pat: &str, s: &str) -> bool {
    let mut p = pat.chars();
    match p.next() {
        None => s.is_empty(),
        Some('*') => s.char_indices().map(|(i, _)| i).chain([s.len()]).any(|i| wild(p.as_str(), &s[i..])),
        Some(c) => {
            let mut rest = s.chars();
            rest.next().is_some_and(|x| c == '?' || c == x) && wild(p.as_str(), rest.as_str())
        }
    }
}

/// `patterns` (see copy_ignored) parsed, or an error naming a pattern that leads out of the checkout.
fn copy_specs(patterns: &[String]) -> R<Vec<CopySpec>> {
    let mut out = Vec::new();
    for p in patterns.iter().map(|p| p.trim()).filter(|p| !p.is_empty()) {
        let anchored = p.starts_with('/');
        let body = p.trim_start_matches('/');
        if body.is_empty() || body.split('/').any(|c| c == "..") {
            return Err(msg!("worktrees.badCopyPattern", pattern = p));
        }
        // `secrets/`: everything in that folder
        let body = match body.strip_suffix('/') {
            Some(dir) => format!("{dir}/**"),
            None => body.to_string(),
        };
        // like .gitignore: a pattern without a `/` (other than a trailing one) matches at any depth
        let deep = !anchored && !p.trim_end_matches('/').contains('/');
        out.push(CopySpec { deep, body });
    }
    Ok(out)
}

/// Copy the ignored files of checkout `repo` that match `patterns` to the same place in the new
/// worktree `dest`: what a fresh checkout lacks to run, such as `.env` or local settings. A pattern
/// without `/` matches at any depth (`.env`, `*.local.yml`); one with a `/` from the top
/// (`config/dev.json`, `/.env`); one ending in `/` a whole folder (`.secrets/`).
///
/// A folder that is ignored as a whole (`node_modules/` in .gitignore) is not searched: `.env` does
/// not find `node_modules/pkg/.env`, and git does not walk the folder. Files in it are copied only
/// when a pattern names the folder (`node_modules/`, `.idea/`: all of it) or a path into it
/// (`config/dev.json` when `config` is ignored).
///
/// `dest` is taken like worktree_add takes its path: a relative one starts at `repo`. A file that
/// already exists in `dest`, and a symbolic link, are left alone. Returns how many files were copied.
pub fn copy_ignored(repo: &Path, dest: &str, patterns: &[String]) -> R<u32> {
    let specs = copy_specs(patterns)?;
    if specs.is_empty() {
        return Ok(0);
    }
    let dest = repo.join(dest);
    if !dest.is_dir() {
        return Err(msg!("worktrees.copyNoDest", path = dest.display().to_string()));
    }
    const LIST: [&str; 5] = ["ls-files", "-z", "--others", "--ignored", "--exclude-standard"];
    let list = |more: &[&str]| -> R<Vec<String>> {
        let raw = run(repo, &[&LIST[..], more].concat())?;
        Ok(raw.split(|b| *b == 0).filter(|r| !r.is_empty()).map(lossy).collect())
    };
    // --directory: an ignored folder comes back as one `dir/` entry (whenever a pattern could match
    // in it) instead of being walked
    let top: Vec<String> = specs.iter().map(CopySpec::pathspec).collect();
    let mut args = vec!["--directory", "--"];
    args.extend(top.iter().map(String::as_str));
    let mut files = Vec::new();
    for entry in list(&args)? {
        let Some(dir) = entry.strip_suffix('/') else {
            files.push(entry);
            continue;
        };
        // one listing per pathspec, so that git walks no more than the folder it names
        for spec in specs.iter().filter_map(|s| s.inside(dir)) {
            files.extend(list(&["--", &spec])?);
        }
    }
    files.sort();
    files.dedup();
    let mut copied = 0;
    for rel in files {
        let (Ok(from), Ok(to)) = (in_repo(repo, &rel), in_repo(&dest, &rel)) else { continue };
        let is_file = std::fs::symlink_metadata(&from).is_ok_and(|m| m.file_type().is_file());
        if !is_file || std::fs::symlink_metadata(&to).is_ok() {
            continue;
        }
        if let Some(dir) = to.parent() {
            std::fs::create_dir_all(dir).map_err(|e| msg!("worktrees.copyFailed", path = rel.clone(), error = e.to_string()))?;
        }
        std::fs::copy(&from, &to).map_err(|e| msg!("worktrees.copyFailed", path = rel.clone(), error = e.to_string()))?;
        copied += 1;
    }
    Ok(copied)
}

pub fn worktree_action(repo: &Path, action: WorktreeAction, path: &str, arg: &str) -> R<String> {
    use WorktreeAction::*;
    match action {
        Remove => run_op(repo, &["worktree", "remove", path]),
        ForceRemove => run_op(repo, &["worktree", "remove", "--force", "--force", path]),
        Lock if arg.trim().is_empty() => run_op(repo, &["worktree", "lock", path]),
        Lock => run_op(repo, &["worktree", "lock", "--reason", arg, path]),
        Unlock => run_op(repo, &["worktree", "unlock", path]),
        Move => run_op(repo, &["worktree", "move", path, not_option("destination", arg)?]),
        Prune => run_op(repo, &["worktree", "prune", "-v"]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::test_util::*;
    use std::fs;

    #[test]
    fn a_new_worktree_gets_the_ignored_files_asked_for() {
        let r = tmp_repo("wt-copy");
        fs::write(r.join(".gitignore"), ".env\n*.local.yml\nnode_modules/\nsecrets/\n").unwrap();
        fs::create_dir_all(r.join("conf")).unwrap();
        fs::create_dir_all(r.join("node_modules/x")).unwrap();
        fs::create_dir_all(r.join("secrets/deep")).unwrap();
        fs::write(r.join(".env"), "KEY=1\n").unwrap();
        fs::write(r.join("conf/app.local.yml"), "port: 1\n").unwrap();
        fs::write(r.join("node_modules/x/i.js"), "x\n").unwrap();
        fs::write(r.join("secrets/deep/k.pem"), "k\n").unwrap();
        commit_with(&r, &[("a.txt", "a\n")], "base");
        let wt = r.with_file_name(format!("{}-new", r.file_name().unwrap().to_string_lossy()));
        let _ = fs::remove_dir_all(&wt);
        let wts = wt.to_string_lossy().into_owned();
        worktree_add(&r, &wts, WorktreeMode::New, "new", "main").unwrap();
        let n = copy_ignored(&r, &wts, &[".env".into(), "*.local.yml".into(), "secrets/".into()]).unwrap();
        assert_eq!(n, 3);
        assert_eq!(fs::read_to_string(wt.join(".env")).unwrap(), "KEY=1\n");
        assert!(wt.join("conf/app.local.yml").exists(), "a pattern without / matches at any depth");
        assert!(wt.join("secrets/deep/k.pem").exists());
        assert!(!wt.join("node_modules").exists(), "only what the patterns name");
        // a file the worktree already has stays as it is
        fs::write(wt.join(".env"), "MINE\n").unwrap();
        assert_eq!(copy_ignored(&r, &wts, &[".env".into()]).unwrap(), 0);
        assert_eq!(fs::read_to_string(wt.join(".env")).unwrap(), "MINE\n", "not overwritten");
        assert!(copy_ignored(&r, &wts, &["../outside".into()]).is_err());
        let _ = fs::remove_dir_all(&wt);
        let _ = fs::remove_dir_all(&r);
    }

    #[test]
    fn an_ignored_folder_is_copied_only_when_a_pattern_names_it() {
        let r = tmp_repo("wt-copy-dirs");
        fs::write(r.join(".gitignore"), ".env\nnode_modules/\n.idea/\nconfig/\n").unwrap();
        for d in ["node_modules/pkg/.idea", "sub/.idea", "config"] {
            fs::create_dir_all(r.join(d)).unwrap();
        }
        for f in [
            ".env",
            "sub/.env",
            "node_modules/pkg/.env",
            "node_modules/pkg/.idea/w.xml",
            "sub/.idea/w.xml",
            "config/dev.json",
            "config/other.json",
        ] {
            fs::write(r.join(f), "x\n").unwrap();
        }
        commit_with(&r, &[("a.txt", "a\n")], "base");
        // a relative folder starts at the repository, as it does for `git worktree add`
        let rel = format!("../{}-new", r.file_name().unwrap().to_string_lossy());
        let wt = r.join(&rel);
        let _ = fs::remove_dir_all(&wt);
        worktree_add(&r, &rel, WorktreeMode::New, "new", "main").unwrap();

        assert_eq!(copy_ignored(&r, &rel, &[".env".into()]).unwrap(), 2);
        assert!(wt.join(".env").exists() && wt.join("sub/.env").exists());
        assert!(!wt.join("node_modules").exists(), "an ignored folder is not searched");

        // `.idea/` is the ignored folder of that name, but not the one inside node_modules;
        // `config/dev.json` is a path into an ignored folder
        assert_eq!(copy_ignored(&r, &rel, &[".idea/".into(), "config/dev.json".into()]).unwrap(), 2);
        assert!(wt.join("sub/.idea/w.xml").exists() && wt.join("config/dev.json").exists());
        assert!(!wt.join("config/other.json").exists() && !wt.join("node_modules").exists());

        // naming the folder copies all of it
        assert_eq!(copy_ignored(&r, &rel, &["node_modules/".into()]).unwrap(), 2);
        assert!(wt.join("node_modules/pkg/.idea/w.xml").exists());
        let _ = fs::remove_dir_all(&wt);
        let _ = fs::remove_dir_all(&r);
    }

    #[test]
    fn worktrees() {
        let r = tmp_repo("wt");
        fs::write(r.join("a.txt"), "a\n").unwrap();
        stage(&r, &["a.txt".into()]).unwrap();
        commit(&r, "first", false, false).unwrap();
        let wt = r.with_file_name(format!("{}-feat", r.file_name().unwrap().to_string_lossy()));
        let _ = fs::remove_dir_all(&wt);
        let wts = wt.to_string_lossy().into_owned();
        worktree_add(&r, &wts, WorktreeMode::New, "feat", "main").unwrap();
        let l = worktree_list(&r).unwrap();
        assert_eq!(l.len(), 2);
        assert!(l[0].main && l[0].current && l[0].branch.as_deref() == Some("main"));
        assert!(!l[1].main && !l[1].current && l[1].branch.as_deref() == Some("feat"));
        assert!(is_linked_worktree(&wt) && !is_linked_worktree(&r));
        assert!(same_path(&main_worktree(&wt).unwrap(), &r.to_string_lossy()));
        assert!(summary(&wt).main.is_some() && summary(&r).main.is_none());
        assert!(summary(&r).last_activity > 0);
        assert_eq!(summary(&r).worktrees.len(), 1);
        assert!(summary(&wt).worktrees.is_empty());
        // together, sharing one worktree list: the same answers
        let both = summaries(&[r.to_string_lossy().into_owned(), wt.to_string_lossy().into_owned()]);
        assert!(both[0].main.is_none() && both[0].worktrees.len() == 1);
        assert!(both[1].main.is_some() && both[1].worktrees.is_empty());
        assert!(!both[0].worktrees[0].current, "the shared list is parsed per checkout");
        let b = branches(&r).unwrap();
        let feat = b.iter().find(|b| b.name == "feat").unwrap();
        assert!(same_path(feat.worktree.as_deref().unwrap(), &wts));
        worktree_action(&r, WorktreeAction::Lock, &wts, "usb drive").unwrap();
        assert_eq!(worktree_list(&r).unwrap()[1].locked.as_deref(), Some("usb drive"));
        worktree_action(&r, WorktreeAction::Unlock, &wts, "").unwrap();
        fs::write(wt.join("dirty.txt"), "x").unwrap();
        assert!(worktree_action(&r, WorktreeAction::Remove, &wts, "").is_err());
        // the git dirs, cached per path while `.git` leads to the same git dir
        let (dm, dw) = (dirs(&r).unwrap(), dirs(&wt).unwrap());
        assert!(!dm.linked && dw.linked && same_path(&dw.common_dir.to_string_lossy(), &dm.git_dir.to_string_lossy()));
        assert_eq!(dirs(&wt).unwrap(), dw);
        worktree_action(&r, WorktreeAction::ForceRemove, &wts, "").unwrap();
        assert_eq!(worktree_list(&r).unwrap().len(), 1);
        // a new repository in the removed worktree's folder: not the cached linked worktree
        fs::create_dir_all(&wt).unwrap();
        sh(&wt, &["init", "-q"]);
        let d = dirs(&wt).unwrap();
        assert!(!d.linked && same_path(&d.git_dir.to_string_lossy(), &wt.join(".git").to_string_lossy()));
        fs::remove_dir_all(&wt).ok();
    }
}
