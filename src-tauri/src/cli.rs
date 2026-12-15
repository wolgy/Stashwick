//! The `stashwick` command line: `stashwick [path]` opens the repository at `path` in Stashwick.
//!
//! - Arguments: [`path_arg`] picks the path out of the command line (flags the OS adds, like
//!   macOS's `-psn_…`, are skipped), [`absolute`] resolves it against the launch folder and
//!   [`resolve`] finds the checkout's top level (and its main working tree for a linked worktree).
//!   lib.rs queues the paths; the frontend resolves them with the configured git (`take_launches`)
//!   and adds and selects the repository.
//! - A second launch hands its arguments to the running app (tauri-plugin-single-instance in lib.rs)
//!   and exits, so there is never a second window.
//! - From a terminal (release builds on macOS and Linux), [`detach`] checks the path, prints a
//!   problem to stderr and starts the app in a new session, so the terminal returns at once and
//!   closing it doesn't quit Stashwick.
//! - macOS has no `stashwick` on PATH: Settings → Install Command Line Tool… writes a small shell
//!   script ([`script`]) that runs the binary inside the app bundle ([`install_tool`]). The .deb and
//!   .rpm packages install `/usr/bin/stashwick` themselves.

// the install script is for macOS (and works on Linux); Windows only uses the argument handling
#![cfg_attr(not(unix), allow(dead_code))]

use crate::git::{self, R};
use serde::Serialize;
use std::path::{Path, PathBuf};

/// The command line as strings (anything not valid Unicode is replaced, like the single-instance
/// plugin does for a second launch).
pub fn args() -> Vec<String> {
    std::env::args_os().map(|a| a.to_string_lossy().into_owned()).collect()
}

/// The path to open from a command line (`args[0]` is the program): the first argument that is
/// not an option. Options are ignored: macOS passes `-psn_0_12345` to apps started from Finder on
/// old versions, and `-NSSomeDefault value` / `-AppleSomething value` pairs set user defaults.
/// After `--` everything is a path.
pub fn path_arg<S: AsRef<str>>(args: &[S]) -> Option<String> {
    let mut it = args.iter().skip(1).map(AsRef::as_ref);
    let mut options = true;
    while let Some(a) = it.next() {
        if options && a == "--" {
            options = false;
        } else if options && (a.starts_with("-NS") || a.starts_with("-Apple")) {
            it.next();
        } else if (options && a.starts_with('-')) || a.is_empty() {
            continue;
        } else {
            return Some(a.to_string());
        }
    }
    None
}

/// `arg` as an absolute path, relative to `cwd` (the folder the command was run in).
pub fn absolute(arg: &str, cwd: &Path) -> PathBuf {
    let p = cwd.join(arg);
    std::path::absolute(&p).unwrap_or(p)
}

/// What a command line asks to open: the checkout's top level and, for a linked worktree, the main
/// working tree it is listed under in the sidebar.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Target {
    pub path: String,
    pub main: Option<String>,
}

/// Why `resolve` found no checkout for a path.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Unresolved {
    Missing,
    NotInRepo,
}

impl Unresolved {
    /// For the terminal (stays English).
    #[cfg_attr(any(debug_assertions, not(unix)), allow(dead_code))]
    pub fn english(self, path: &Path) -> String {
        match self {
            Unresolved::Missing => format!("{}: no such file or folder", path.display()),
            Unresolved::NotInRepo => format!("{} is not inside a git repository", path.display()),
        }
    }

    /// For the app (a message key, see i18n.rs).
    pub fn message(self, path: &Path) -> String {
        let path = path.display().to_string();
        match self {
            Unresolved::Missing => msg!("cli.noSuchPath", path = path),
            Unresolved::NotInRepo => msg!("repo.notInRepo", path = path),
        }
    }
}

/// The repository (or linked worktree) that `path`, a folder or a file in it, belongs to.
pub fn resolve(path: &Path) -> Result<Target, Unresolved> {
    if !path.exists() {
        return Err(Unresolved::Missing);
    }
    let dir = if path.is_dir() { path } else { path.parent().unwrap_or(path) };
    let top = git::toplevel(dir).map_err(|_| Unresolved::NotInRepo)?;
    let main = if git::is_linked_worktree(Path::new(&top)) { git::main_worktree(Path::new(&top)) } else { None };
    Ok(Target { path: top, main })
}

/// One `stashwick <path>` for the frontend: the repository to open, or why it can't be opened.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Launch {
    pub path: Option<String>,
    pub main: Option<String>,
    pub error: Option<String>,
}

pub fn launch(path: &Path) -> Launch {
    match resolve(path) {
        Ok(t) => Launch { path: Some(t.path), main: t.main, error: None },
        Err(e) => Launch { path: None, main: None, error: Some(e.message(path)) },
    }
}

/// Set for the app process that [`detach`] starts, so it doesn't detach again.
#[cfg(all(unix, not(debug_assertions)))]
const CHILD_ENV: &str = "STASHWICK_DETACHED";

/// Started from a terminal or with a path (release builds on macOS and Linux): check the path and
/// print a problem to stderr, then start the app again in a new session with the absolute path and
/// return the exit code for this process. The new process opens the path, or hands it to the
/// running Stashwick and exits. No path from a terminal means the current folder.
/// None: carry on as the app (started from Finder, the Dock or a desktop launcher, or the process
/// started here). Windows needs none of this: the app has no console, so shells don't wait for it.
#[cfg(all(unix, not(debug_assertions)))]
pub fn detach() -> Option<i32> {
    use std::io::IsTerminal;
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};
    if std::env::var_os(CHILD_ENV).is_some() {
        // SAFETY: called at startup before any threads are spawned.
        unsafe { std::env::remove_var(CHILD_ENV) };
        return None;
    }
    let arg = path_arg(&args());
    if arg.is_none() && !std::io::stderr().is_terminal() {
        return None;
    }
    let path = absolute(arg.as_deref().unwrap_or("."), &std::env::current_dir().unwrap_or_default());
    let mut code = 0;
    if let Err(e) = resolve(&path) {
        // a git that doesn't run here may be set in Settings: the app reports it then
        if !path.exists() || git::version().is_ok() {
            eprintln!("stashwick: {}", e.english(&path));
            code = 1;
        }
    }
    // An AppImage's files are unmounted once the process it started exits: run the AppImage again.
    let exe = match std::env::var_os("APPIMAGE").map(PathBuf::from).map_or_else(std::env::current_exe, Ok) {
        Ok(e) => e,
        Err(e) => {
            eprintln!("stashwick: {e}");
            return Some(1);
        }
    };
    unsafe extern "C" {
        fn setsid() -> i32;
    }
    let mut c = Command::new(&exe);
    c.arg(&path).env(CHILD_ENV, "1").current_dir("/").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    // SAFETY: setsid is async-signal-safe. In a session of its own the app has no controlling
    // terminal, so closing the terminal (SIGHUP) or Ctrl+C doesn't reach it.
    unsafe {
        c.pre_exec(|| {
            setsid();
            Ok(())
        });
    }
    match c.spawn() {
        Ok(_) => Some(code),
        Err(e) => {
            eprintln!("stashwick: could not start {}: {e}", exe.display());
            Some(1)
        }
    }
}

#[cfg(not(all(unix, not(debug_assertions))))]
pub fn detach() -> Option<i32> {
    None
}

// ───────── Install Command Line Tool (macOS) ─────────

/// In every script we write, so we know which `stashwick` files we may replace.
const SCRIPT_MARK: &str = "# Stashwick command line tool";

/// `s` quoted for sh: in single quotes, each `'` as `'\''`.
pub fn sh_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

/// The `stashwick` script: runs the app binary `exe` with the arguments (the current folder if
/// none). The binary checks the path, then detaches from the terminal (see [`detach`]).
pub fn script(exe: &Path) -> String {
    format!(
        "#!/bin/sh\n\
         {SCRIPT_MARK}: `stashwick [path]` opens the repository at path (default: the current folder).\n\
         # Written by Stashwick (Settings > Install Command Line Tool). Delete this file to remove the command.\n\
         [ \"$#\" -eq 0 ] && set -- .\n\
         exec {} \"$@\"\n",
        sh_quote(&exe.to_string_lossy())
    )
}

/// Is `dir` one of the folders in the PATH value `path_var`?
pub fn on_path(path_var: &str, dir: &Path) -> bool {
    path_var.split(':').any(|p| !p.is_empty() && Path::new(p) == dir)
}

/// Where the script may go, in order of preference: the `candidates` that exist and, when the
/// shell's PATH is known, are on it.
pub fn install_dirs(candidates: &[PathBuf], shell_path: Option<&str>) -> Vec<PathBuf> {
    candidates.iter().filter(|d| d.is_dir() && shell_path.is_none_or(|p| on_path(p, d))).cloned().collect()
}

/// Write the script as `file` (mode 755), replacing it in one step.
pub fn write_script(file: &Path, script: &str) -> R<()> {
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;
    let tmp = file.with_file_name(".stashwick.tmp");
    let res = (|| {
        std::fs::write(&tmp, script)?;
        #[cfg(unix)]
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755))?;
        std::fs::rename(&tmp, file)
    })();
    if res.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    res.map_err(|e| msg!("cli.writeFailed", path = file.display().to_string(), error = e.to_string()))
}

/// Install the script as `stashwick` in the first of `dirs` that can be written to (None: none
/// can). A `stashwick` there that isn't one of ours is left alone: that is an error.
pub fn install(dirs: &[PathBuf], script: &str) -> R<Option<PathBuf>> {
    for d in dirs {
        let f = d.join("stashwick");
        if f.symlink_metadata().is_ok() && !std::fs::read_to_string(&f).is_ok_and(|s| s.contains(SCRIPT_MARK)) {
            return Err(msg!("cli.notOurs", path = f.display().to_string()));
        }
        if write_script(&f, script).is_ok() {
            return Ok(Some(f));
        }
    }
    Ok(None)
}

/// The PATH your terminal gets: the login shell's (`$SHELL -ilc env`), as GUI apps on macOS get
/// a minimal one. None if the shell fails or takes more than 5 seconds.
#[cfg(unix)]
pub fn shell_path() -> Option<String> {
    use std::io::Read;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};
    const MARK: &str = "__STASHWICK_ENV__";
    let shell = std::env::var("SHELL").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| "/bin/sh".into());
    let mut child = Command::new(shell)
        .args(["-ilc", &format!("echo {MARK}; env")])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut out = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = out.read_to_string(&mut s);
        s
    });
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if start.elapsed() < Duration::from_secs(5) => std::thread::sleep(Duration::from_millis(30)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
    let s = reader.join().ok()?;
    let (_, env) = s.split_once(MARK)?;
    env.lines().find_map(|l| l.strip_prefix("PATH=")).map(str::to_string)
}

/// Result of Install Command Line Tool.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, rename = "CliInstalled"))]
pub struct Installed {
    /// the script written
    pub path: String,
    /// its folder is on the shell's PATH (None: the shell's PATH could not be read)
    pub on_path: Option<bool>,
    /// when no folder on PATH could be written to: the command that links the script into one
    pub command: Option<String>,
}

/// Install the `stashwick` command for this app binary (Settings → Install Command Line Tool…):
/// into `~/.local/bin`, `/opt/homebrew/bin` or `/usr/local/bin`, the first that exists, is on the
/// shell's PATH and can be written to. Never asks for an administrator password: if none can be
/// written to, the script goes to `fallback` and the result has the `sudo ln` to run in a terminal.
#[cfg(unix)]
pub fn install_tool(fallback: &Path) -> R<Installed> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe = std::fs::canonicalize(&exe).unwrap_or(exe);
    let s = exe.to_string_lossy();
    if s.contains("/AppTranslocation/") || s.starts_with("/Volumes/") {
        return Err(msg!("cli.translocated"));
    }
    let script = script(&exe);
    let home = std::env::var_os("HOME").map(PathBuf::from).ok_or_else(|| msg!("cli.noHome"))?;
    let shell = shell_path();
    let candidates = [home.join(".local/bin"), PathBuf::from("/opt/homebrew/bin"), PathBuf::from("/usr/local/bin")];
    if let Some(f) = install(&install_dirs(&candidates, shell.as_deref()), &script)? {
        return Ok(Installed { path: f.to_string_lossy().into_owned(), on_path: shell.map(|_| true), command: None });
    }
    std::fs::create_dir_all(fallback).map_err(|e| msg!("cli.createFailed", path = fallback.display().to_string(), error = e.to_string()))?;
    let f = fallback.join("stashwick");
    write_script(&f, &script)?;
    let command = format!("sudo mkdir -p /usr/local/bin && sudo ln -sf {} /usr/local/bin/stashwick", sh_quote(&f.to_string_lossy()));
    Ok(Installed { path: f.to_string_lossy().into_owned(), on_path: Some(false), command: Some(command) })
}

#[cfg(not(unix))]
pub fn install_tool(_fallback: &Path) -> R<Installed> {
    Err(msg!("cli.unsupported"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::has_msg;
    use std::fs;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("stashwick-cli-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        fs::canonicalize(&d).unwrap()
    }

    fn git(dir: &Path, args: &[&str]) {
        git::run(dir, args).unwrap_or_else(|e| panic!("git {args:?}: {e}"));
    }

    fn canon(p: &str) -> PathBuf {
        fs::canonicalize(p).unwrap()
    }

    #[test]
    fn path_args() {
        let p = |a: &[&str]| path_arg(a);
        assert_eq!(p(&["stashwick"]), None);
        assert_eq!(p(&["stashwick", "."]), Some(".".into()));
        assert_eq!(p(&["/Applications/Stashwick.app/Contents/MacOS/stashwick", "-psn_0_1234567", "repo"]), Some("repo".into()));
        assert_eq!(p(&["stashwick", "-psn_0_1234567"]), None);
        assert_eq!(p(&["stashwick", "--some-flag", "-x", "", "a b/c"]), Some("a b/c".into()));
        // -NS… / -Apple… user defaults take a value
        assert_eq!(p(&["stashwick", "-NSDocumentRevisionsDebugMode", "YES", "/r"]), Some("/r".into()));
        assert_eq!(p(&["stashwick", "-AppleLanguages", "(en)"]), None);
        // after --, a leading dash is part of the name
        assert_eq!(p(&["stashwick", "--", "-odd"]), Some("-odd".into()));
        assert_eq!(p(&["stashwick", "first", "second"]), Some("first".into()));
    }

    #[test]
    fn absolute_paths() {
        let cwd = Path::new(if cfg!(windows) { r"C:\work" } else { "/work" });
        assert_eq!(absolute(".", cwd), cwd);
        assert_eq!(absolute("repo", cwd), cwd.join("repo"));
        assert_eq!(absolute("./repo/./sub", cwd), cwd.join("repo").join("sub"));
        let abs = if cfg!(windows) { r"D:\other" } else { "/other" };
        assert_eq!(absolute(abs, cwd), Path::new(abs));
    }

    #[test]
    fn resolves_repos_and_worktrees() {
        let base = tmp("resolve");
        let r = base.join("repo");
        fs::create_dir_all(r.join("sub/deeper")).unwrap();
        git(&r, &["init", "-q", "-b", "main"]);
        fs::write(r.join("sub/file.txt"), "x\n").unwrap();
        git(&r, &["add", "."]);
        git(&r, &["-c", "user.name=T", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false", "commit", "-q", "-m", "first"]);

        // the top level itself, a subfolder (relative to the launch folder), a file in it
        for arg in ["repo", "repo/sub/deeper", "./repo/sub/file.txt"] {
            let t = resolve(&absolute(arg, &base)).unwrap();
            assert_eq!(canon(&t.path), r, "{arg}");
            assert_eq!(t.main, None, "{arg}");
        }

        // a linked worktree opens itself, listed under its main working tree
        git(&r, &["worktree", "add", "-q", "-b", "feat", "../wt"]);
        let t = resolve(&absolute("wt/sub", &base)).unwrap();
        assert_eq!(canon(&t.path), base.join("wt"));
        assert_eq!(canon(t.main.as_deref().unwrap()), r);
        let l = launch(&base.join("wt"));
        assert!(l.path.is_some() && l.main.is_some() && l.error.is_none());

        // not a repository, or missing
        let plain = base.join("plain");
        fs::create_dir(&plain).unwrap();
        assert_eq!(resolve(&plain).unwrap_err(), Unresolved::NotInRepo);
        assert!(Unresolved::NotInRepo.english(&plain).ends_with("is not inside a git repository"));
        let missing = base.join("missing");
        assert_eq!(resolve(&missing).unwrap_err(), Unresolved::Missing);
        assert!(Unresolved::Missing.english(&missing).ends_with(": no such file or folder"));
        let l = launch(&plain);
        assert!(l.path.is_none() && has_msg(l.error.as_deref().unwrap(), "repo.notInRepo"));
        fs::remove_dir_all(&base).ok();
    }

    #[test]
    fn quoting() {
        assert_eq!(sh_quote("/a b"), "'/a b'");
        assert_eq!(sh_quote("it's"), r"'it'\''s'");
        let s = script(Path::new("/Applications/My Apps/Stash'wick.app/Contents/MacOS/stashwick"));
        assert!(s.starts_with("#!/bin/sh\n") && s.contains(SCRIPT_MARK));
        assert!(s.contains(r#"exec '/Applications/My Apps/Stash'\''wick.app/Contents/MacOS/stashwick' "$@""#), "{s}");
    }

    /// The script runs the binary with the arguments as given (spaces and quotes intact), or `.`.
    #[cfg(unix)]
    #[test]
    fn script_runs_binary() {
        let base = tmp("script");
        let dir = base.join("My Apps/it's here");
        fs::create_dir_all(&dir).unwrap();
        let out = base.join("args.txt");
        let exe = dir.join("stashwick");
        write_script(&exe, &format!("#!/bin/sh\nprintf '%s\\n' \"$@\" > {}\n", sh_quote(&out.to_string_lossy()))).unwrap();
        let cli = base.join("stashwick");
        write_script(&cli, &script(&exe)).unwrap();
        let run = |args: &[&str]| {
            let st = std::process::Command::new(&cli).args(args).status().unwrap();
            assert!(st.success());
            fs::read_to_string(&out).unwrap()
        };
        assert_eq!(run(&[]), ".\n");
        assert_eq!(run(&["a b", "it's", "$HOME"]), "a b\nit's\n$HOME\n");
        fs::remove_dir_all(&base).ok();
    }

    #[cfg(unix)]
    #[test]
    fn installs_into_path() {
        use std::os::unix::fs::PermissionsExt;
        let base = tmp("install");
        let (local, brew, usr) = (base.join("local/bin"), base.join("brew/bin"), base.join("usr/bin"));
        for d in [&brew, &usr] {
            fs::create_dir_all(d).unwrap();
        }
        let cands = [local.clone(), brew.clone(), usr.clone()];
        // missing folders and folders not on PATH are skipped; unknown PATH: every existing one
        let path = format!("/bin:{}:{}/", usr.display(), brew.display());
        assert!(on_path(&path, &brew) && on_path(&path, &usr) && !on_path(&path, &local));
        assert_eq!(install_dirs(&cands, Some(&path)), vec![brew.clone(), usr.clone()]);
        assert_eq!(install_dirs(&cands, Some(&format!("/bin:{}", usr.display()))), vec![usr.clone()]);
        assert_eq!(install_dirs(&cands, None), vec![brew.clone(), usr.clone()]);

        let s = script(Path::new("/Applications/Stashwick.app/Contents/MacOS/stashwick"));
        // a folder that can't be written to is skipped
        fs::set_permissions(&brew, fs::Permissions::from_mode(0o555)).unwrap();
        let f = install(&[brew.clone(), usr.clone()], &s).unwrap().unwrap();
        assert_eq!(f, usr.join("stashwick"));
        assert_eq!(fs::read_to_string(&f).unwrap(), s);
        assert_eq!(fs::metadata(&f).unwrap().permissions().mode() & 0o777, 0o755);
        assert!(!usr.join(".stashwick.tmp").exists());
        // nothing writable
        assert_eq!(install(std::slice::from_ref(&brew), &s).unwrap(), None);
        fs::set_permissions(&brew, fs::Permissions::from_mode(0o755)).unwrap();
        // our own script is replaced, anybody else's `stashwick` is not
        install(std::slice::from_ref(&usr), &script(Path::new("/elsewhere/stashwick"))).unwrap().unwrap();
        assert!(fs::read_to_string(&f).unwrap().contains("/elsewhere/stashwick"));
        fs::write(brew.join("stashwick"), "#!/bin/sh\necho other tool\n").unwrap();
        let e = install(&[brew.clone(), usr.clone()], &s).unwrap_err();
        assert!(has_msg(&e, "cli.notOurs"), "{e}");
        assert_eq!(fs::read_to_string(brew.join("stashwick")).unwrap(), "#!/bin/sh\necho other tool\n");
        fs::remove_dir_all(&base).ok();
    }
}
