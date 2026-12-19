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
        assert_eq!(inherited_git_vars(&["PATH", "GIT_AUTHOR_NAME", "GIT_EDITOR", "GIT_SSH_COMMAND", "GIT_CONFIG_GLOBAL", "GIT_COMMITTER_DATE"]), ["GIT_COMMITTER_DATE"]);

        // a newer git with one more repository variable fails here
        let local = git::run_s(&b, &["rev-parse", "--local-env-vars"]).unwrap();
        let unknown: Vec<&str> = local.lines().filter(|l| !is_repo_var(l)).collect();
        assert!(unknown.is_empty(), "not in REPO_VARS: {unknown:?}");
        let _ = std::fs::remove_dir_all(&a);
        let _ = std::fs::remove_dir_all(&b);
    }
}
