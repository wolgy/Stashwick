//! Clone and init.

use super::*;
use super::worktrees::same_path;

/// The folder name `git clone` would pick for a URL or path:
/// `git@host:org/foo.git`, `https://host/org/foo/`, `/srv/foo/.git`, `C:\repos\foo` → `foo`.
pub fn clone_dir_name(url: &str) -> String {
    let seps = ['/', '\\'];
    let mut s = url.trim().trim_end_matches(seps);
    if let Some(x) = s.strip_suffix("/.git").or_else(|| s.strip_suffix("\\.git")) {
        s = x.trim_end_matches(seps);
    }
    let (scheme, rest) = match s.split_once("://") {
        Some((_, r)) => (true, r),
        None => (false, s),
    };
    let name = if rest.contains(seps) {
        rest.rsplit(seps).next().unwrap_or("")
    } else if scheme {
        // host only (`https://user@host:8080`): the host name
        let host = rest.rsplit('@').next().unwrap_or("");
        host.split(':').next().unwrap_or("")
    } else {
        // scp-like `host:foo.git`, or a plain folder name
        rest.rsplit(':').next().unwrap_or("")
    };
    let name = name.strip_suffix(".git").or_else(|| name.strip_suffix(".bundle")).unwrap_or(name);
    if name.is_empty() { "repo".into() } else { name.to_string() }
}

/// Clone `url` into `parent/name` (`name` empty = derived from the URL). Returns git's output.
/// Credentials come from the credential helper / SSH agent; git never prompts (GIT_TERMINAL_PROMPT=0).
pub fn clone_repo(parent: &Path, url: &str, name: &str) -> R<String> {
    let url = not_option("URL", url.trim())?;
    if url.is_empty() {
        return Err(msg!("clone.enterUrl"));
    }
    if !parent.is_dir() {
        return Err(msg!("clone.noFolder", path = parent.display().to_string()));
    }
    let name = match name.trim() {
        "" => clone_dir_name(url),
        n => n.to_string(),
    };
    not_option("folder name", &name)?;
    let mut comps = Path::new(&name).components();
    if !matches!((comps.next(), comps.next()), (Some(std::path::Component::Normal(_)), None)) {
        return Err(msg!("clone.badFolderName", name = name));
    }
    let target = parent.join(&name);
    if target.is_file() || std::fs::read_dir(&target).map(|mut d| d.next().is_some()).unwrap_or(false) {
        return Err(msg!("clone.notEmpty", path = target.display().to_string()));
    }
    run_op(parent, &["clone", "--", url, &name])
}

/// `git init` in `dir` (respects `init.defaultBranch`). Does nothing when `dir` already is the top
/// of a repository. A folder inside another repository is only initialised with `nested`.
pub fn init_repo(dir: &Path, nested: bool) -> R<String> {
    if !dir.is_dir() {
        return Err(msg!("clone.noFolder", path = dir.display().to_string()));
    }
    if let Ok(top) = toplevel(dir) {
        if same_path(&top, &dir.to_string_lossy()) {
            return Ok(msg!("clone.alreadyRepo", path = dir.display().to_string()));
        }
        if !nested {
            return Err(msg!("clone.insideRepo", repo = top, path = dir.display().to_string()));
        }
    }
    run_op(dir, &["init"])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::test_util::*;
    use crate::i18n::has_msg;
    use std::fs;

    #[test]
    fn clone_dir_names() {
        for (url, want) in [
            ("git@github.com:org/foo.git", "foo"),
            ("git@host:foo.git", "foo"),
            ("https://host/org/foo", "foo"),
            ("https://host/org/foo.git/", "foo"),
            ("ssh://git@host:2222/org/foo.git", "foo"),
            ("https://user@host:8080", "host"),
            ("file:///srv/git/foo.git", "foo"),
            ("/srv/git/foo/.git", "foo"),
            ("../foo", "foo"),
            ("C:\\repos\\foo\\", "foo"),
            ("  https://host/foo.bundle  ", "foo"),
            ("foo", "foo"),
            ("", "repo"),
        ] {
            assert_eq!(clone_dir_name(url), want, "{url}");
        }
    }

    #[test]
    fn clone_and_init() {
        let src = tmp_repo("clone-src");
        fs::write(src.join("a.txt"), "a\n").unwrap();
        stage(&src, &["a.txt".into()]).unwrap();
        commit(&src, "first", false, false).unwrap();
        let parent = std::env::temp_dir().join(format!("stashwick-test-clone-dst-{}", std::process::id()));
        let _ = fs::remove_dir_all(&parent);
        fs::create_dir_all(&parent).unwrap();
        let url = src.to_string_lossy().into_owned();
        // empty name: derived from the URL
        clone_repo(&parent, &url, "").unwrap();
        let dst = parent.join(clone_dir_name(&url));
        assert!(dst.join("a.txt").is_file());
        assert!(same_path(&toplevel(&dst).unwrap(), &dst.to_string_lossy()));
        assert_eq!(run_s(&dst, &["log", "--format=%s"]).unwrap(), "first\n");
        // the target exists and is not empty
        assert!(has_msg(&clone_repo(&parent, &url, "").unwrap_err(), "clone.notEmpty"));
        // an empty folder is fine; bad names are refused
        fs::create_dir(parent.join("empty")).unwrap();
        clone_repo(&parent, &url, "empty").unwrap();
        assert!(parent.join("empty/a.txt").is_file());
        assert!(clone_repo(&parent, &url, "-x").is_err());
        assert!(clone_repo(&parent, &url, "../x").is_err());
        assert!(clone_repo(&parent, "--upload-pack=x", "y").is_err());

        // init: a new repo, then "already a repo"; a folder inside a repo needs `nested`
        let fresh = parent.join("fresh");
        fs::create_dir(&fresh).unwrap();
        init_repo(&fresh, false).unwrap();
        assert!(same_path(&toplevel(&fresh).unwrap(), &fresh.to_string_lossy()));
        assert!(has_msg(&init_repo(&fresh, false).unwrap(), "clone.alreadyRepo"));
        let sub = fresh.join("sub");
        fs::create_dir(&sub).unwrap();
        assert!(has_msg(&init_repo(&sub, false).unwrap_err(), "clone.insideRepo"));
        init_repo(&sub, true).unwrap();
        assert!(same_path(&toplevel(&sub).unwrap(), &sub.to_string_lossy()));
        assert!(init_repo(&parent.join("missing"), false).is_err());
        fs::remove_dir_all(&src).ok();
        fs::remove_dir_all(&parent).ok();
    }
}
