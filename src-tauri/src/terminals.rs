//! Open in Terminal: the terminal app that opens a repository's or worktree's folder. The system's
//! own by default (Terminal on macOS; Windows Terminal, else Command Prompt; the desktop's terminal
//! on Linux), or one chosen under Settings → Editor and terminal: a known terminal or a command.
//!
//! The command for each is built by pure functions (`command`, `default_terminal`) that get what
//! they need to know about the computer in an `Env`, so every platform's rules are tested anywhere.

use crate::git::R;
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Os {
    Mac,
    Windows,
    Linux,
}

impl Os {
    pub fn this() -> Os {
        if cfg!(target_os = "macos") {
            Os::Mac
        } else if cfg!(windows) {
            Os::Windows
        } else {
            Os::Linux
        }
    }
}

/// The folder in a terminal's command line.
const DIR: &str = "{dir}";

/// The Settings value for a command of the user's own (`custom` in `command`).
const CUSTOM: &str = "custom";

struct Known {
    /// what Settings stores
    id: &'static str,
    name: &'static str,
    os: Os,
    /// the command line, with `{dir}` for the folder; one without it gets the folder only as the
    /// folder it starts in (the shell inherits it)
    words: &'static [&'static str],
}

impl Known {
    /// What `Env::installed` is asked for: the program; on macOS the app that `open` starts.
    fn program(&self) -> &'static str {
        self.words[if self.os == Os::Mac { 2 } else { 0 }]
    }
}

/// The terminals known, per system, the system's own first; Settings offers the installed ones. On
/// macOS through `open -a <app>` (or `-na`; `Known::program` reads the app's name there):
/// Launch Services finds the app wherever it is installed, so PATH (which a GUI app gets without
/// the shell's additions) doesn't matter; `-n` starts a new instance for the apps that take the
/// folder only as an option (`--args`), as a running one would ignore it.
const KNOWN: &[Known] = &[
    Known { id: "terminal", name: "Terminal", os: Os::Mac, words: &["open", "-a", "Terminal", DIR] },
    Known { id: "iterm2", name: "iTerm2", os: Os::Mac, words: &["open", "-a", "iTerm", DIR] },
    Known { id: "wezterm", name: "WezTerm", os: Os::Mac, words: &["open", "-na", "WezTerm", "--args", "start", "--cwd", DIR] },
    Known { id: "ghostty", name: "Ghostty", os: Os::Mac, words: &["open", "-na", "Ghostty", "--args", "--working-directory={dir}"] },
    Known { id: "alacritty", name: "Alacritty", os: Os::Mac, words: &["open", "-na", "Alacritty", "--args", "--working-directory", DIR] },
    Known { id: "kitty", name: "kitty", os: Os::Mac, words: &["open", "-na", "kitty", "--args", "--directory", DIR] },
    Known { id: "warp", name: "Warp", os: Os::Mac, words: &["open", "-a", "Warp", DIR] },
    Known { id: "wt", name: "Windows Terminal", os: Os::Windows, words: &["wt.exe", "-d", DIR] },
    Known { id: "cmd", name: "Command Prompt", os: Os::Windows, words: &["cmd.exe"] },
    Known { id: "powershell", name: "Windows PowerShell", os: Os::Windows, words: &["powershell.exe"] },
    Known { id: "pwsh", name: "PowerShell", os: Os::Windows, words: &["pwsh.exe"] },
    Known { id: "wezterm", name: "WezTerm", os: Os::Windows, words: &["wezterm-gui", "start", "--cwd", DIR] },
    Known { id: "alacritty", name: "Alacritty", os: Os::Windows, words: &["alacritty", "--working-directory", DIR] },
    Known { id: "gnome-terminal", name: "GNOME Terminal", os: Os::Linux, words: &["gnome-terminal", "--working-directory={dir}"] },
    Known { id: "ptyxis", name: "Ptyxis", os: Os::Linux, words: &["ptyxis", "--new-window", "--working-directory={dir}"] },
    Known { id: "kgx", name: "GNOME Console", os: Os::Linux, words: &["kgx", "--working-directory={dir}"] },
    Known { id: "konsole", name: "Konsole", os: Os::Linux, words: &["konsole", "--workdir", DIR] },
    Known { id: "xfce4-terminal", name: "Xfce Terminal", os: Os::Linux, words: &["xfce4-terminal", "--working-directory={dir}"] },
    Known { id: "mate-terminal", name: "MATE Terminal", os: Os::Linux, words: &["mate-terminal", "--working-directory={dir}"] },
    Known { id: "tilix", name: "Tilix", os: Os::Linux, words: &["tilix", "--working-directory={dir}"] },
    Known { id: "qterminal", name: "QTerminal", os: Os::Linux, words: &["qterminal", "--workdir", DIR] },
    Known { id: "lxterminal", name: "LXTerminal", os: Os::Linux, words: &["lxterminal", "--working-directory={dir}"] },
    Known { id: "wezterm", name: "WezTerm", os: Os::Linux, words: &["wezterm", "start", "--cwd", DIR] },
    Known { id: "ghostty", name: "Ghostty", os: Os::Linux, words: &["ghostty", "--working-directory={dir}"] },
    Known { id: "alacritty", name: "Alacritty", os: Os::Linux, words: &["alacritty", "--working-directory", DIR] },
    Known { id: "kitty", name: "kitty", os: Os::Linux, words: &["kitty", "--directory", DIR] },
    Known { id: "xterm", name: "XTerm", os: Os::Linux, words: &["xterm"] },
];

/// Linux: the terminals of each desktop (a word of XDG_CURRENT_DESKTOP), the newest first.
const DESKTOPS: &[(&str, &[&str])] = &[
    ("GNOME", &["ptyxis", "kgx", "gnome-terminal"]),
    ("Unity", &["gnome-terminal"]),
    ("X-Cinnamon", &["gnome-terminal"]),
    ("Budgie", &["gnome-terminal", "tilix"]),
    ("KDE", &["konsole"]),
    ("XFCE", &["xfce4-terminal"]),
    ("MATE", &["mate-terminal"]),
    ("LXQt", &["qterminal"]),
    ("LXDE", &["lxterminal"]),
];

/// What the commands depend on besides the settings.
pub struct Env<'a> {
    pub os: Os,
    /// Linux: $TERMINAL, the terminal command the user set for programs to use
    pub terminal_var: Option<&'a str>,
    /// Linux: XDG_CURRENT_DESKTOP ("GNOME", "KDE", "ubuntu:GNOME"…)
    pub desktop: &'a str,
    /// whether a terminal's program is installed: on PATH; on macOS an app by its name
    pub installed: &'a dyn Fn(&str) -> bool,
}

impl Env<'_> {
    fn known(&self, id: &str) -> Option<&'static Known> {
        KNOWN.iter().find(|k| k.os == self.os && k.id == id)
    }
}

/// A terminal to start: its name (for Settings) and its command line, with `{dir}` for the folder.
#[derive(Debug, PartialEq)]
struct Terminal {
    name: String,
    words: Vec<String>,
}

impl From<&Known> for Terminal {
    fn from(k: &Known) -> Self {
        Terminal { name: k.name.into(), words: k.words.iter().map(|w| w.to_string()).collect() }
    }
}

/// The system's terminal. Windows: Windows Terminal when it is installed (Windows 11 has it; on 10
/// it comes from the Store), else Command Prompt. Linux: $TERMINAL, then the desktop's own terminal
/// (given the folder as an option: GNOME Terminal's windows belong to a server that doesn't start
/// in our folder), then Debian's `x-terminal-emulator`, then any terminal known. None: no terminal.
fn default_terminal(env: &Env) -> Option<Terminal> {
    match env.os {
        Os::Mac => env.known("terminal").map(Terminal::from),
        Os::Windows => env.known("wt").filter(|k| (env.installed)(k.program())).or_else(|| env.known("cmd")).map(Terminal::from),
        Os::Linux => {
            if let Some(var) = env.terminal_var.map(str::trim).filter(|v| !v.is_empty()) {
                return Some(Terminal { name: var.into(), words: crate::launch::split_command(var) });
            }
            let desktop: Vec<&str> = env.desktop.split(':').collect();
            let desktop_ids: Vec<&str> = DESKTOPS
                .iter()
                .filter(|(d, _)| desktop.iter().any(|w| w.eq_ignore_ascii_case(d)))
                .flat_map(|(_, ids)| ids.iter().copied())
                .collect();
            let all_ids: Vec<&str> = KNOWN.iter().filter(|k| k.os == Os::Linux).map(|k| k.id).collect();
            let found = |ids: &[&str]| ids.iter().filter_map(|id| env.known(id)).find(|k| (env.installed)(k.program())).map(Terminal::from);
            found(&desktop_ids)
                .or_else(|| {
                    (env.installed)("x-terminal-emulator")
                        .then(|| Terminal { name: "x-terminal-emulator".into(), words: vec!["x-terminal-emulator".into()] })
                })
                .or_else(|| found(&all_ids))
        }
    }
}

/// The command line that opens a terminal in `dir`: for the setting `choice` ("" = the system's
/// terminal, a known terminal's id, or "custom" for `custom`, the user's command).
pub fn command(choice: &str, custom: &str, dir: &str, env: &Env) -> R<Vec<String>> {
    let terminal = match choice {
        "" => default_terminal(env).ok_or_else(|| msg!("app.noTerminal"))?,
        CUSTOM => {
            let words = crate::launch::split_command(custom);
            if words.is_empty() {
                return Err(msg!("app.noTerminal"));
            }
            // the folder goes where `{dir}` is, else at the end (as for the editor command)
            let words = if words.iter().any(|w| w.contains(DIR)) { words } else { words.into_iter().chain([DIR.to_string()]).collect() };
            Terminal { name: String::new(), words }
        }
        id => env.known(id).map(Terminal::from).ok_or_else(|| msg!("app.noTerminal"))?,
    };
    // Windows Terminal ends a command at a `;`, also inside an argument, and would run the rest of
    // the folder's name as the next command; `\;` is how it is given a `;`
    let wt = Path::new(&terminal.words[0]).file_stem().is_some_and(|s| s.eq_ignore_ascii_case("wt"));
    let dir = if wt { dir.replace(';', r"\;") } else { dir.to_string() };
    Ok(terminal.words.iter().map(|w| w.replace(DIR, &dir)).collect())
}

/// For the terminal setting: the system's terminal (none: no terminal found) and the ones to offer.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct TerminalChoices {
    pub default_name: Option<String>,
    pub terminals: Vec<TerminalChoice>,
}

#[derive(Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct TerminalChoice {
    pub id: String,
    pub name: String,
}

/// The known terminals that are installed, and the one the setting has (`chosen`) even when it is
/// not, so the list can show it.
fn choices(chosen: &str, env: &Env) -> TerminalChoices {
    let offered = |k: &&Known| k.os == env.os && (k.id == chosen || (env.installed)(k.program()));
    TerminalChoices {
        default_name: default_terminal(env).map(|t| t.name),
        terminals: KNOWN.iter().filter(offered).map(|k| TerminalChoice { id: k.id.into(), name: k.name.into() }).collect(),
    }
}

// ───── this computer ─────

/// `f` with this computer's `Env`.
fn with_env<T>(f: impl FnOnce(&Env) -> T) -> T {
    let terminal_var = std::env::var("TERMINAL").ok();
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    let installed = |p: &str| if cfg!(target_os = "macos") { mac_app(p) } else { on_path(p) };
    f(&Env { os: Os::this(), terminal_var: terminal_var.as_deref(), desktop: &desktop, installed: &installed })
}

/// The terminal setting's choices on this computer; `chosen` is the setting's value.
pub fn this_computer(chosen: &str) -> TerminalChoices {
    with_env(|env| choices(chosen, env))
}

/// Whether program `name` is on PATH; on Windows also as `name.exe`. Its entry is enough: Windows
/// Terminal's `wt.exe` is an app alias, a link that can't be followed to a file.
fn on_path(name: &str) -> bool {
    let files: Vec<String> =
        if cfg!(windows) && Path::new(name).extension().is_none() { vec![format!("{name}.exe"), name.into()] } else { vec![name.into()] };
    crate::env::path_dirs().iter().flat_map(|d| files.iter().map(move |f| d.join(f))).any(|p| p.symlink_metadata().is_ok())
}

/// Whether app `name` is in one of the macOS app folders (Terminal is in the system's Utilities).
/// An app kept elsewhere is not offered in Settings; a custom `open -a` command still starts it.
fn mac_app(name: &str) -> bool {
    let home = std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Applications"));
    let dirs = ["/Applications", "/Applications/Utilities", "/System/Applications/Utilities"].map(PathBuf::from);
    dirs.iter().chain(&home).any(|d| d.join(format!("{name}.app")).is_dir())
}

/// Open a terminal in `dir` (see `command`).
pub fn open(choice: &str, custom: &str, dir: &str) -> R<()> {
    let words = with_env(|env| command(choice, custom, dir, env))?;
    let prog = &words[0];
    let failed = |error: String| msg!("app.terminalFailed", prog = prog, error = error);
    let mut c = std::process::Command::new(crate::editors::program(prog));
    c.args(&words[1..]).current_dir(dir);
    // macOS `open` returns once the app has the folder: wait for it, so a terminal that isn't
    // installed shows its message ("Unable to find application named 'iTerm'")
    if cfg!(target_os = "macos") && prog == "open" {
        let out = c.output().map_err(|e| failed(e.to_string()))?;
        return if out.status.success() { Ok(()) } else { Err(failed(String::from_utf8_lossy(&out.stderr).trim().to_string())) };
    }
    // a console of its own for Command Prompt and PowerShell
    crate::launch::spawn_detached(&mut c, crate::launch::CREATE_NEW_CONSOLE).map_err(|e| failed(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env<'a>(os: Os, installed: &'a dyn Fn(&str) -> bool) -> Env<'a> {
        Env { os, terminal_var: None, desktop: "", installed }
    }
    const NONE: &dyn Fn(&str) -> bool = &|_| false;
    const ALL: &dyn Fn(&str) -> bool = &|_| true;

    #[test]
    fn macos_terminals() {
        let e = env(Os::Mac, NONE);
        let c = |choice: &str| command(choice, "", "/Users/u/my repo", &e).unwrap();
        assert_eq!(c(""), ["open", "-a", "Terminal", "/Users/u/my repo"]);
        assert_eq!(c("iterm2"), ["open", "-a", "iTerm", "/Users/u/my repo"]);
        assert_eq!(c("wezterm"), ["open", "-na", "WezTerm", "--args", "start", "--cwd", "/Users/u/my repo"]);
        assert_eq!(c("ghostty"), ["open", "-na", "Ghostty", "--args", "--working-directory=/Users/u/my repo"]);
        assert_eq!(c("alacritty"), ["open", "-na", "Alacritty", "--args", "--working-directory", "/Users/u/my repo"]);
        assert_eq!(c("kitty"), ["open", "-na", "kitty", "--args", "--directory", "/Users/u/my repo"]);
        // another system's terminal is not one here
        assert!(command("konsole", "", "/r", &e).is_err());
        assert_eq!(choices("", &e).default_name.as_deref(), Some("Terminal"));
    }

    #[test]
    fn windows_terminal_else_command_prompt() {
        let wt = |p: &str| p == "wt.exe";
        let dir = r"C:\Users\u\my repo";
        assert_eq!(command("", "", dir, &env(Os::Windows, &wt)).unwrap(), ["wt.exe", "-d", dir]);
        assert_eq!(command("", "", dir, &env(Os::Windows, NONE)).unwrap(), ["cmd.exe"]);
        assert_eq!(choices("", &env(Os::Windows, NONE)).default_name.as_deref(), Some("Command Prompt"));
        assert_eq!(command("pwsh", "", dir, &env(Os::Windows, NONE)).unwrap(), ["pwsh.exe"]);
        assert_eq!(command("wezterm", "", dir, &env(Os::Windows, NONE)).unwrap(), ["wezterm-gui", "start", "--cwd", dir]);
    }

    #[test]
    fn linux_default_terminal() {
        let dir = "/home/u/repo";
        // $TERMINAL first: the folder only as the one it starts in
        let mut e = env(Os::Linux, ALL);
        e.terminal_var = Some("foot");
        e.desktop = "KDE";
        assert_eq!(command("", "", dir, &e).unwrap(), ["foot"]);
        // then the desktop's own, with its option for the folder
        e.terminal_var = Some("  ");
        assert_eq!(command("", "", dir, &e).unwrap(), ["konsole", "--workdir", dir]);
        let gnome_terminal = |p: &str| p == "gnome-terminal" || p == "x-terminal-emulator";
        let mut e = env(Os::Linux, &gnome_terminal);
        e.desktop = "ubuntu:GNOME";
        assert_eq!(command("", "", dir, &e).unwrap(), ["gnome-terminal", "--working-directory=/home/u/repo"]);
        // then x-terminal-emulator, then any known one
        e.desktop = "Hyprland";
        assert_eq!(command("", "", dir, &e).unwrap(), ["x-terminal-emulator"]);
        let kitty = |p: &str| p == "kitty";
        assert_eq!(command("", "", dir, &env(Os::Linux, &kitty)).unwrap(), ["kitty", "--directory", dir]);
        assert!(command("", "", dir, &env(Os::Linux, NONE)).is_err());
        assert_eq!(choices("", &env(Os::Linux, NONE)).default_name, None);
        // a chosen one even when not found on PATH: starting it tells what is wrong
        assert_eq!(
            command("xfce4-terminal", "", dir, &env(Os::Linux, NONE)).unwrap(),
            ["xfce4-terminal", "--working-directory=/home/u/repo"]
        );
    }

    #[test]
    fn custom_commands() {
        let e = env(Os::Linux, NONE);
        let c = |cmd: &str| command("custom", cmd, "/home/u/my repo", &e);
        assert_eq!(c("wezterm start --cwd").unwrap(), ["wezterm", "start", "--cwd", "/home/u/my repo"]);
        assert_eq!(c("foot --working-directory={dir}").unwrap(), ["foot", "--working-directory=/home/u/my repo"]);
        assert_eq!(c(r#""/opt/My Term/term" -d {dir} --new"#).unwrap(), ["/opt/My Term/term", "-d", "/home/u/my repo", "--new"]);
        assert!(c("  ").is_err());
    }

    #[test]
    fn the_folder_is_one_argument_whatever_its_name() {
        // no shell reads the command: quotes, `;`, `$` and spaces stay in the folder's argument
        let dir = r#"/home/u/a b's "c"; rm -rf $HOME &日本"#;
        let e = env(Os::Linux, NONE);
        assert_eq!(command("konsole", "", dir, &e).unwrap(), ["konsole", "--workdir", dir]);
        assert_eq!(command("gnome-terminal", "", dir, &e).unwrap(), ["gnome-terminal".to_string(), format!("--working-directory={dir}")]);
        assert_eq!(command("custom", "foot -D {dir} --hold", dir, &e).unwrap(), ["foot", "-D", dir, "--hold"]);
        // Windows Terminal would end its command at the `;`
        let e = env(Os::Windows, NONE);
        assert_eq!(command("wt", "", r"C:\a;calc\;b", &e).unwrap(), ["wt.exe", "-d", r"C:\a\;calc\\;b"]);
        assert_eq!(command("custom", "WT.exe -w 0 nt -d", r"C:\a;b", &e).unwrap(), ["WT.exe", "-w", "0", "nt", "-d", r"C:\a\;b"]);
        assert_eq!(command("alacritty", "", r"C:\a;b", &e).unwrap(), ["alacritty", "--working-directory", r"C:\a;b"]);
    }

    #[test]
    fn settings_offer_the_installed_terminals_and_the_chosen_one() {
        let ids = |chosen: &str, e: &Env| choices(chosen, e).terminals.into_iter().map(|c| c.id).collect::<Vec<_>>();
        let apps = |p: &str| p == "Terminal" || p == "Ghostty";
        assert_eq!(ids("", &env(Os::Mac, &apps)), ["terminal", "ghostty"]);
        assert_eq!(ids("kitty", &env(Os::Mac, &apps)), ["terminal", "ghostty", "kitty"]);
        let programs = |p: &str| p == "cmd.exe" || p == "powershell.exe" || p == "wezterm-gui";
        assert_eq!(ids("", &env(Os::Windows, &programs)), ["cmd", "powershell", "wezterm"]);
        assert!(ids("", &env(Os::Linux, NONE)).is_empty());
    }

    /// `Known::program` reads a macOS terminal's app name as the third word of `open -a <App>`.
    #[test]
    fn every_macos_terminal_starts_with_open_and_its_app() {
        for k in KNOWN.iter().filter(|k| k.os == Os::Mac) {
            assert!(matches!(k.words, ["open", "-a" | "-na", app, ..] if !app.starts_with('-') && *app != DIR), "{}", k.id);
        }
    }

    #[test]
    fn every_known_terminal_has_a_unique_id_per_system() {
        for os in [Os::Mac, Os::Windows, Os::Linux] {
            let ids: Vec<&str> = KNOWN.iter().filter(|k| k.os == os).map(|k| k.id).collect();
            assert!(ids.iter().all(|id| *id != CUSTOM && ids.iter().filter(|i| *i == id).count() == 1), "{os:?}");
        }
    }
}
