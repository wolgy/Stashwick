//! The environment git and the tools it starts (hooks, ssh, credential helpers) run with.

/// The variables that point git at one repository or change how it reads one: the output of
/// `git rev-parse --local-env-vars` (git 2.55; a test compares it with the git installed).
const REPO_VARS: [&str; 15] = [
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_CONFIG",
    "GIT_CONFIG_PARAMETERS",
    "GIT_CONFIG_COUNT",
    "GIT_OBJECT_DIRECTORY",
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_IMPLICIT_WORK_TREE",
    "GIT_GRAFT_FILE",
    "GIT_INDEX_FILE",
    "GIT_NO_REPLACE_OBJECTS",
    "GIT_REPLACE_REF_BASE",
    "GIT_PREFIX",
    "GIT_SHALLOW_FILE",
    "GIT_COMMON_DIR",
];

/// What git also gives the hooks and aliases it runs (seen with git 2.55: a pre-commit hook gets
/// the author and GIT_EDITOR=":", an alias gets GIT_EXEC_PATH), and what a rebase gives its `exec`
/// lines. They describe that one git run, not the user's choice.
const GIT_RUN_VARS: [&str; 8] = [
    "GIT_EXEC_PATH",
    "GIT_AUTHOR_NAME",
    "GIT_AUTHOR_EMAIL",
    "GIT_COMMITTER_NAME",
    "GIT_COMMITTER_EMAIL",
    "GIT_EDITOR",
    "GIT_SEQUENCE_EDITOR",
    "GIT_REFLOG_ACTION",
];

/// Does `name` point git at one repository (`REPO_VARS`, and the GIT_CONFIG_KEY_<n> /
/// GIT_CONFIG_VALUE_<n> pairs that GIT_CONFIG_COUNT counts) or fix a commit's date?
fn is_repo_var(name: &str) -> bool {
    REPO_VARS.contains(&name)
        || name.starts_with("GIT_CONFIG_KEY_")
        || name.starts_with("GIT_CONFIG_VALUE_")
        || matches!(name, "GIT_AUTHOR_DATE" | "GIT_COMMITTER_DATE")
}

/// Of the environment variable `names`, those Stashwick must not run with:
/// - always: the variables that point git at one repository (`is_repo_var`). With GIT_DIR of
///   repository A set, `git -C B log` shows A's commits; with GIT_AUTHOR_DATE set, every commit
///   gets that date.
/// - when one of `REPO_VARS` is there, so Stashwick was started inside a git run (from a hook, an
///   alias or a rebase `exec`: git sets GIT_PREFIX for all of them): also `GIT_RUN_VARS`. Without
///   such a sign they are kept: they are then the user's own settings, such as a GIT_AUTHOR_NAME
///   from a shell profile or direnv.
pub fn inherited_git_vars<'a>(names: &[&'a str]) -> Vec<&'a str> {
    let inside_git = names.iter().any(|n| REPO_VARS.contains(n));
    names.iter().copied().filter(|n| is_repo_var(n) || (inside_git && GIT_RUN_VARS.contains(n))).collect()
}

/// Remove `inherited_git_vars` from this process. `stashwick <path>` starts the app with the whole
/// environment of its caller; from a git alias or hook that has GIT_DIR, GIT_INDEX_FILE and more,
/// and every git Stashwick runs would use that one repository.
///
/// # Safety
/// Changes the process environment: call it at startup, before any thread starts.
pub unsafe fn clear_inherited_git_vars() {
    let names: Vec<String> = std::env::vars_os().filter_map(|(k, _)| k.into_string().ok()).collect();
    for n in inherited_git_vars(&names.iter().map(String::as_str).collect::<Vec<_>>()) {
        // SAFETY: the caller's promise.
        unsafe { std::env::remove_var(n) };
    }
}

// ───────── PATH ─────────

/// GUI apps on macOS/Linux don't inherit the shell PATH, so git/zed from
/// Homebrew or ~/.local/bin would not be found. Append the usual locations.
pub fn extend_path() {
    #[cfg(not(windows))]
    {
        let mut path = std::env::var("PATH").unwrap_or_default();
        let home = std::env::var("HOME").unwrap_or_default();
        for extra in ["/opt/homebrew/bin", "/usr/local/bin", "/opt/local/bin", &format!("{home}/.local/bin"), &format!("{home}/bin")] {
            append_missing(&mut path, extra);
        }
        // SAFETY: called once at startup before any threads are spawned.
        unsafe { std::env::set_var("PATH", path) };
    }
}

/// Add folder `dir` at the end of the `:`-separated PATH value `path`, unless it is there already.
#[cfg_attr(windows, allow(dead_code))]
fn append_missing(path: &mut String, dir: &str) {
    if path.split(':').any(|p| p == dir) {
        return;
    }
    if !path.is_empty() {
        path.push(':');
    }
    path.push_str(dir);
}

/// The absolute folders of a PATH value: a relative one would depend on the current folder.
pub fn absolute_dirs(path: &std::ffi::OsStr) -> Vec<std::path::PathBuf> {
    std::env::split_paths(path).filter(|d| d.is_absolute()).collect()
}

/// The absolute folders of this process's PATH.
pub fn path_dirs() -> Vec<std::path::PathBuf> {
    std::env::var_os("PATH").map(|p| absolute_dirs(&p)).unwrap_or_default()
}

// ───────── the login shell's environment ─────────

/// Around each of the two listings `shell_command` prints, so what the shell's startup files print stays out.
#[cfg(unix)]
const MARK: &str = "__STASHWICK_ENV__";

/// `shell` as an interactive login shell (so it reads .zprofile and .zshrc, or .profile and
/// .bashrc, …) that prints its environment twice: NUL-separated (`env -0`: values may have line
/// breaks), then one per line for an `env` without `-0`. `command` skips an alias named env.
/// These words mean the same in sh, bash, zsh and fish.
#[cfg(unix)]
fn shell_command(shell: &str) -> std::process::Command {
    let mut c = std::process::Command::new(shell);
    c.args(["-ilc", &format!("echo {MARK}; command env -0; echo {MARK}; command env")]);
    c
}

/// The user's shell: $SHELL, else /bin/sh.
#[cfg(unix)]
fn user_shell() -> String {
    std::env::var("SHELL").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| "/bin/sh".into())
}

/// The variables of the user's login shell, read now. None if the shell fails or takes more than 5 seconds.
#[cfg(unix)]
pub fn login_shell_vars() -> Option<Vars> {
    read_shell_env(shell_command(&user_shell()), std::time::Duration::from_secs(5))
}

/// Run `cmd` (a `shell_command`) and return the variables it prints. None if the shell doesn't
/// start, takes longer than `timeout` (it is killed) or prints no listing.
#[cfg(unix)]
fn read_shell_env(mut cmd: std::process::Command, timeout: std::time::Duration) -> Option<Vars> {
    use std::io::Read;
    use std::process::Stdio;
    // its own process group, so that a timeout can stop what the rc files started too (a hung
    // `nvm` or network call) and not only the shell
    std::os::unix::process::CommandExt::process_group(&mut cmd, 0);
    let mut child = cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let mut out = child.stdout.take()?;
    // read while it runs (a full pipe would block the shell), in pieces: a job the rc file starts
    // in the background can keep the pipe open after the shell exits, so nothing waits for its end
    let (tx, rx) = std::sync::mpsc::channel::<Vec<u8>>();
    std::thread::spawn(move || {
        let mut b = [0u8; 16384];
        while let Ok(n) = out.read(&mut b) {
            if n == 0 || tx.send(b[..n].to_vec()).is_err() {
                break;
            }
        }
    });
    let mut buf = Vec::new();
    let mut take = |wait: std::time::Duration| match rx.recv_timeout(wait) {
        Ok(piece) => {
            buf.extend_from_slice(&piece);
            true
        }
        Err(_) => false,
    };
    let start = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if start.elapsed() < timeout => {
                take(std::time::Duration::from_millis(10));
            }
            _ => {
                crate::git::signal_group(child.id(), libc::SIGKILL);
                let _ = child.wait();
                return None;
            }
        }
    }
    // after the shell exits: what is still in the pipe, until 200 ms of quiet, and 1 s at most
    // (a background job may go on writing)
    let exited = std::time::Instant::now();
    while exited.elapsed() < std::time::Duration::from_secs(1) && take(std::time::Duration::from_millis(200)) {}
    parse_listing(&String::from_utf8_lossy(&buf))
}

/// The variables in the output of a `shell_command`: the NUL-separated listing, or the line listing
/// when the shell's `env` has no `-0` (the first is then empty). What the startup files print
/// before the first marker is skipped. None without both markers or without a variable.
#[cfg(unix)]
fn parse_listing(out: &str) -> Option<Vars> {
    let (_, rest) = out.split_once(&format!("{MARK}\n"))?;
    let (nul, lines) = rest.split_once(&format!("{MARK}\n"))?;
    let entries: Vec<&str> = if nul.contains('\0') { nul.split('\0').collect() } else { lines.lines().collect() };
    let vars: Vars = entries
        .into_iter()
        .filter_map(|e| e.split_once('='))
        .filter(|(k, _)| !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    (!vars.is_empty()).then_some(vars)
}

/// What git runs get of the login shell's variables `shell`: all but
/// - the repository variables (`is_repo_var`), as at startup;
/// - the shell's own state (PWD, OLDPWD, SHLVL, `_`).
///
/// PATH is the shell's, followed by the folders of this process's `own_path` it doesn't have
/// (the fixed folders of `extend_path`), so nothing found before is lost.
#[cfg(unix)]
fn shell_vars_for_git(shell: Vars, own_path: &str) -> Vars {
    shell
        .into_iter()
        .filter(|(k, _)| !is_repo_var(k) && !matches!(k.as_str(), "PWD" | "OLDPWD" | "SHLVL" | "_"))
        .map(|(k, mut v)| {
            if k == "PATH" {
                for d in own_path.split(':').filter(|d| !d.is_empty()) {
                    append_missing(&mut v, d);
                }
            }
            (k, v)
        })
        .collect()
}

/// The thread of `load_shell_env`, until `shell_env` takes its result.
static LOADING: std::sync::Mutex<Option<std::thread::JoinHandle<Vars>>> = std::sync::Mutex::new(None);
static SHELL_ENV: std::sync::OnceLock<Vars> = std::sync::OnceLock::new();
/// Environment variables: (name, value).
type Vars = Vec<(String, String)>;

/// Start reading the login shell's environment for the git runs (`apply_shell_env`). Opened from
/// Finder, the Dock or a desktop launcher, the app has the session's environment, not the shell's:
/// PATH lacks the folders the shell startup files add, so hooks that call node, npx, bun, cargo or
/// go fail, and the proxy variables, SSH_AUTH_SOCK or GIT_SSH_COMMAND set there are missing.
///
/// Nothing to do when TERM is set: the app was started from a terminal (the `stashwick` command,
/// or `tauri dev`) and has that shell's environment. Nothing on Windows: its apps get the user's
/// variables whichever way they start.
///
/// The shell runs on a thread of its own, so the window opens meanwhile; the first git run waits
/// for it (`shell_env`), at most 5 seconds. The process environment is not changed: other threads
/// run by then, and changing it is not safe with them. If the shell fails or takes too long, git
/// runs with the process environment as before.
pub fn load_shell_env() {
    #[cfg(unix)]
    {
        if std::env::var_os("TERM").is_some_and(|t| !t.is_empty()) {
            return;
        }
        let handle = std::thread::spawn(|| {
            let own_path = std::env::var("PATH").unwrap_or_default();
            login_shell_vars().map(|v| shell_vars_for_git(v, &own_path)).unwrap_or_default()
        });
        *crate::lock(&LOADING) = Some(handle);
    }
}

/// The variables of `load_shell_env`, waiting for them the first time; empty when not loaded.
fn shell_env() -> &'static [(String, String)] {
    SHELL_ENV.get_or_init(|| {
        let handle = crate::lock(&LOADING).take();
        handle.and_then(|h| h.join().ok()).unwrap_or_default()
    })
}

/// A command for `program` with the login shell's variables (`load_shell_env`). The callers set
/// their own variables after this, so those win.
pub fn command_with_shell_env(program: &str) -> std::process::Command {
    command_with(program, shell_env())
}

/// A command for `program` with the variables `vars`. A bare program name is looked up in the
/// PATH of `vars` here: std would do the same, but with a changed PATH it starts the process
/// with fork and exec in place of the faster posix_spawn.
fn command_with(program: &str, vars: &[(String, String)]) -> std::process::Command {
    let path = vars.iter().find(|(k, _)| k == "PATH").map(|(_, v)| v.as_str());
    let found = path
        .filter(|_| cfg!(unix) && !program.contains('/'))
        .and_then(|p| absolute_dirs(p.as_ref()).into_iter().map(|d| d.join(program)).find(|f| is_executable(f)));
    let mut c = match found {
        Some(f) => std::process::Command::new(f),
        None => std::process::Command::new(program),
    };
    c.envs(vars.iter().map(|(k, v)| (k, v)));
    c
}

fn is_executable(f: &std::path::Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(f).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        f.is_file()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::{self, test_util::*};
    use std::process::Command;

    /// Started from a hook of repository A, Stashwick must still read repository B: with the
    /// variables a hook has, git reads A; without those `inherited_git_vars` names, it reads B.
    #[test]
    fn git_vars_of_a_hook_are_cleared() {
        let a = tmp_repo("env-a");
        let b = tmp_repo("env-b");
        commit_with(&a, &[("a.txt", "a\n")], "in a");
        commit_with(&b, &[("b.txt", "b\n")], "in b");
        let git_dir = a.join(".git").to_string_lossy().into_owned();
        let index = a.join(".git/index").to_string_lossy().into_owned();
        let hook_env = [
            ("GIT_DIR", git_dir.as_str()),
            ("GIT_INDEX_FILE", index.as_str()),
            ("GIT_PREFIX", ""),
            ("GIT_CONFIG_COUNT", "1"),
            ("GIT_CONFIG_KEY_0", "log.date"),
            ("GIT_CONFIG_VALUE_0", "unix"),
            ("GIT_AUTHOR_DATE", "@1 +0000"),
            ("GIT_AUTHOR_NAME", "Hook Author"),
            ("GIT_EDITOR", ":"),
            ("GIT_EXEC_PATH", "/nonexistent"),
        ];
        let log = |clear: bool| {
            let mut c = Command::new("git");
            c.arg("-C").arg(&b).args(["log", "--format=%s"]).envs(hook_env);
            if clear {
                let names: Vec<&str> = hook_env.iter().map(|(k, _)| *k).collect();
                let cleared = inherited_git_vars(&names);
                assert_eq!(cleared, names, "every variable of the hook goes");
                for n in cleared {
                    c.env_remove(n);
                }
            }
            String::from_utf8_lossy(&c.output().unwrap().stdout).trim().to_string()
        };
        assert_eq!(log(false), "in a", "the problem: git reads the hook's repository");
        assert_eq!(log(true), "in b");

        // outside a git run, the user's own settings stay
        assert_eq!(
            inherited_git_vars(&["PATH", "GIT_AUTHOR_NAME", "GIT_EDITOR", "GIT_SSH_COMMAND", "GIT_CONFIG_GLOBAL", "GIT_COMMITTER_DATE"]),
            ["GIT_COMMITTER_DATE"]
        );

        // a newer git with one more repository variable fails here
        let local = git::run_s(&b, &["rev-parse", "--local-env-vars"]).unwrap();
        let unknown: Vec<&str> = local.lines().filter(|l| !is_repo_var(l)).collect();
        assert!(unknown.is_empty(), "not in REPO_VARS: {unknown:?}");
        let _ = std::fs::remove_dir_all(&a);
        let _ = std::fs::remove_dir_all(&b);
    }

    /// The two listings a login shell prints: NUL-separated when its `env` has `-0` (values may have
    /// line breaks), else one per line; whatever the startup files print comes before the marker.
    #[cfg(unix)]
    #[test]
    fn shell_listings() {
        let v = |pairs: &[(&str, &str)]| Some(pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<Vars>());
        let nul = format!("noise\n{MARK}\nA=1\0TWO=a\nb\0{MARK}\nA=1\nTWO=a\nb\n");
        assert_eq!(parse_listing(&nul), v(&[("A", "1"), ("TWO", "a\nb")]));
        // an `env` without -0 lists nothing the first time
        let lines = format!("{MARK}\n{MARK}\nA=1\nB=x=y\n");
        assert_eq!(parse_listing(&lines), v(&[("A", "1"), ("B", "x=y")]));
        // not variables: a line without `=`, a name with other characters
        assert_eq!(parse_listing(&format!("{MARK}\n{MARK}\nplain line\nBAD-NAME=1\nOK_1=2\n")), v(&[("OK_1", "2")]));
        assert_eq!(parse_listing("A=1\nB=2\n"), None, "no marker");
        assert_eq!(parse_listing(&format!("{MARK}\nA=1\0")), None, "the second marker is missing");
        assert_eq!(parse_listing(&format!("{MARK}\n{MARK}\n")), None, "no variable");
    }

    /// A startup file that hangs in a program it runs (a network call, a slow `nvm`): the read gives
    /// up at its timeout and stops that program too, not only the shell.
    #[cfg(unix)]
    #[test]
    fn a_hanging_startup_file_is_stopped_whole() {
        let home = std::env::temp_dir().join(format!("stashwick-env-hang-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        // the shell's pid is its process group's id
        let pgid_file = home.join("shell.pid");
        std::fs::write(home.join(".profile"), format!("echo $$ > '{}'\nsleep 30 &\nwait\n", pgid_file.display())).unwrap();
        let mut sh = shell_command("/bin/sh");
        sh.env("HOME", &home).env_remove("ENV").env_remove("BASH_ENV");
        assert_eq!(read_shell_env(sh, std::time::Duration::from_secs(1)), None);
        let pgid: libc::pid_t = std::fs::read_to_string(&pgid_file).unwrap().trim().parse().unwrap();
        assert!(!group_alive(pgid), "the startup file's program was left running");
        let _ = std::fs::remove_dir_all(&home);
    }

    /// A hook that calls a program only the login shell's PATH has: it fails with the process
    /// environment and runs with the shell's variables, as read from a real `sh -ilc`.
    #[cfg(unix)]
    #[test]
    fn hooks_find_the_programs_of_the_login_shell() {
        use std::os::unix::fs::PermissionsExt;
        let r = tmp_repo("env-shell");
        // a home folder whose .profile adds a folder to PATH, as nvm, bun or cargo do
        let home = r.with_file_name(format!("{}-home", r.file_name().unwrap().to_string_lossy()));
        let _ = std::fs::remove_dir_all(&home);
        let bin = home.join("tools");
        std::fs::create_dir_all(&bin).unwrap();
        let ran = home.join("ran");
        let tool = bin.join("stashwick-test-tool");
        std::fs::write(&tool, format!("#!/bin/sh\ntouch '{}'\n", ran.display())).unwrap();
        std::fs::set_permissions(&tool, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::write(
            home.join(".profile"),
            format!("export PATH='{}':\"$PATH\"\nexport GIT_DIR=/nonexistent GIT_AUTHOR_DATE='@1 +0000'\nexport TWO_LINES='a\nb'\necho noise\nsleep 30 &\necho $! > '{}'\n", bin.display(), home.join("sleep.pid").display()),
        )
        .unwrap();
        let hook = r.join(".git/hooks/pre-commit");
        std::fs::write(&hook, "#!/bin/sh\nstashwick-test-tool\n").unwrap();
        std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();

        let mut sh = shell_command("/bin/sh");
        sh.env("HOME", &home).env_remove("ENV").env_remove("BASH_ENV");
        // its `sleep 30 &` keeps the shell's output open after the shell exits: no waiting for it
        let start = std::time::Instant::now();
        let read = read_shell_env(sh, std::time::Duration::from_secs(5)).expect("the shell's environment");
        assert!(start.elapsed() < std::time::Duration::from_secs(4), "waited for the background job: {:?}", start.elapsed());
        if let Ok(pid) = std::fs::read_to_string(home.join("sleep.pid")) {
            let _ = std::process::Command::new("kill").arg(pid.trim()).status();
        }
        let vars = shell_vars_for_git(read, "/usr/bin:/stashwick-own");
        let get = |k: &str| vars.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
        let path = get("PATH").unwrap();
        assert!(path.starts_with(&format!("{}:", bin.display())) && path.ends_with(":/stashwick-own"));
        assert_eq!(path.split(':').filter(|d| *d == "/usr/bin").count(), 1, "a folder the shell has is not added again");
        assert_eq!(get("TWO_LINES"), Some("a\nb"));
        for k in ["GIT_DIR", "GIT_AUTHOR_DATE", "PWD", "SHLVL", "_"] {
            assert_eq!(get(k), None, "{k}");
        }

        let commit = |vars: &[(String, String)]| {
            let mut c = command_with("git", vars);
            c.arg("-C").arg(&r).args(["commit", "-q", "--allow-empty", "-m", "x"]);
            c.output().unwrap().status.success()
        };
        assert!(!commit(&[]), "the problem: the hook's program is not on the process PATH");
        assert!(commit(&vars) && ran.exists());
        let _ = std::fs::remove_dir_all(&home);
        let _ = std::fs::remove_dir_all(&r);
    }
}
