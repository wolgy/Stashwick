//! Editors installed on this computer, for the quick picks under Settings → Editor command.
//!
//! Each system's own list of installed apps is asked first, so an editor is found wherever it was
//! installed: Launch Services on macOS (by app ID), the installed-apps list of Windows (the
//! registry's Uninstall entries, as Settings → Apps shows them), and the `.desktop` entries of
//! Linux (the apps menu). Then PATH, for an editor installed only as a command. None of this needs
//! a permission: on macOS the folders whose files macOS asks the user about are not looked at.

use serde::Serialize;
use std::path::{Path, PathBuf};

/// An editor found, and the editor command that opens files with it.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct FoundEditor {
    pub name: String,
    /// for the editor command setting; a path with spaces is in double quotes (see `split_command`)
    pub command: String,
}

struct Known {
    name: &'static str,
    /// the command its installer or "Install CLI" puts on PATH
    cli: &'static str,
    /// the app's name in the installed-apps lists of Windows and Linux, where a version or edition
    /// may follow ("IntelliJ IDEA 2025.2", "PyCharm Community Edition")
    names: &'static [&'static str],
    /// macOS: its app IDs (CFBundleIdentifier), and its command line tool inside the app
    mac_ids: &'static [&'static str],
    mac_tool: &'static str,
    /// Windows: its command line tool, relative to the install folder
    win_tool: &'static str,
}

const KNOWN: &[Known] = &[
    Known {
        name: "Zed",
        cli: "zed",
        names: &["Zed"],
        mac_ids: &["dev.zed.Zed", "dev.zed.Zed-Preview"],
        mac_tool: "Contents/MacOS/cli",
        win_tool: r"bin\zed.exe",
    },
    Known {
        name: "VS Code",
        cli: "code",
        names: &["Visual Studio Code", "Microsoft Visual Studio Code"],
        mac_ids: &["com.microsoft.VSCode"],
        mac_tool: "Contents/Resources/app/bin/code",
        win_tool: r"bin\code.cmd",
    },
    Known {
        name: "Cursor",
        cli: "cursor",
        names: &["Cursor"],
        mac_ids: &["com.todesktop.230313mzl4w4u92"],
        mac_tool: "Contents/Resources/app/bin/cursor",
        win_tool: r"resources\app\bin\cursor.cmd",
    },
    Known {
        name: "Windsurf",
        cli: "windsurf",
        names: &["Windsurf"],
        mac_ids: &["com.exafunction.windsurf"],
        mac_tool: "Contents/Resources/app/bin/windsurf",
        win_tool: r"bin\windsurf.cmd",
    },
    Known {
        name: "IntelliJ IDEA",
        cli: "idea",
        names: &["IntelliJ IDEA"],
        mac_ids: &["com.jetbrains.intellij", "com.jetbrains.intellij.ce"],
        mac_tool: "Contents/MacOS/idea",
        win_tool: r"bin\idea64.exe",
    },
    Known {
        name: "WebStorm",
        cli: "webstorm",
        names: &["WebStorm"],
        mac_ids: &["com.jetbrains.WebStorm"],
        mac_tool: "Contents/MacOS/webstorm",
        win_tool: r"bin\webstorm64.exe",
    },
    Known {
        name: "PyCharm",
        cli: "pycharm",
        names: &["PyCharm"],
        mac_ids: &["com.jetbrains.pycharm", "com.jetbrains.pycharm.ce"],
        mac_tool: "Contents/MacOS/pycharm",
        win_tool: r"bin\pycharm64.exe",
    },
    Known {
        name: "GoLand",
        cli: "goland",
        names: &["GoLand"],
        mac_ids: &["com.jetbrains.goland"],
        mac_tool: "Contents/MacOS/goland",
        win_tool: r"bin\goland64.exe",
    },
    Known {
        name: "RustRover",
        cli: "rustrover",
        names: &["RustRover"],
        mac_ids: &["com.jetbrains.rustrover"],
        mac_tool: "Contents/MacOS/rustrover",
        win_tool: r"bin\rustrover64.exe",
    },
    Known {
        name: "CLion",
        cli: "clion",
        names: &["CLion"],
        mac_ids: &["com.jetbrains.CLion"],
        mac_tool: "Contents/MacOS/clion",
        win_tool: r"bin\clion64.exe",
    },
    Known {
        name: "Android Studio",
        cli: "studio",
        names: &["Android Studio"],
        mac_ids: &["com.google.android.studio"],
        mac_tool: "Contents/MacOS/studio",
        win_tool: r"bin\studio64.exe",
    },
    Known {
        name: "Sublime Text",
        cli: "subl",
        names: &["Sublime Text"],
        mac_ids: &["com.sublimetext.4", "com.sublimetext.3"],
        mac_tool: "Contents/SharedSupport/bin/subl",
        win_tool: "subl.exe",
    },
];

/// The editors installed, in `KNOWN` order.
pub fn find() -> Vec<FoundEditor> {
    let mac = cfg!(target_os = "macos");
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let path_dirs: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).filter(|d| may_look_in(d, mac, home.as_deref())).collect())
        .unwrap_or_default();
    let installed = Installed::read(home.as_deref());
    KNOWN
        .iter()
        .filter_map(|k| {
            let command = installed.command(k, home.as_deref()).or_else(|| on_path(&path_dirs, k.cli))?;
            Some(FoundEditor { name: k.name.into(), command })
        })
        .collect()
}

/// The editor command for a program the user picked (Settings → Editor command → Browse…). On
/// macOS an app: its command line tool when it is a known editor (by its app ID: Cursor's app has
/// VS Code's `code` tool too), else `open -a <app>`.
pub fn command_for(path: &Path) -> String {
    if path.extension().is_some_and(|e| e == "app") && path.is_dir() {
        let id = mac_app_id(path);
        let tool = KNOWN.iter().find(|k| id.as_deref().is_some_and(|id| k.mac_ids.contains(&id))).map(|k| path.join(k.mac_tool));
        return match tool.filter(|t| t.is_file()) {
            Some(t) => quote(&t),
            None => format!("open -a {}", quote(path)),
        };
    }
    quote(path)
}

/// The system's list of installed apps, as far as it names a known editor.
enum Installed {
    /// macOS: Launch Services is asked per app ID
    Mac,
    /// Windows: each entry's name and the folders its editor may be in
    Windows(Vec<(String, Vec<PathBuf>)>),
    /// Linux: each `.desktop` entry's name and launch line (Exec)
    Linux(Vec<(String, String)>),
    None,
}

impl Installed {
    fn read(home: Option<&Path>) -> Self {
        if cfg!(target_os = "macos") {
            Installed::Mac
        } else if cfg!(windows) {
            Installed::Windows(windows_apps())
        } else if let Some(home) = home {
            Installed::Linux(desktop_dirs(home).iter().flat_map(|d| desktop_entries(d)).collect())
        } else {
            Installed::None
        }
    }

    fn command(&self, k: &Known, home: Option<&Path>) -> Option<String> {
        match self {
            // the first app Launch Services lists is the one it opens by default
            Installed::Mac => k
                .mac_ids
                .iter()
                .flat_map(|id| mac_apps(id))
                .filter(|app| may_look_in(app, true, home))
                .map(|app| app.join(k.mac_tool))
                .find(|t| t.is_file())
                .map(|t| quote(&t)),
            Installed::Windows(apps) => apps
                .iter()
                .filter(|(name, _)| named(k, name))
                .flat_map(|(_, dirs)| dirs.iter().map(|d| d.join(k.win_tool)))
                .find(|t| t.is_file())
                .map(|t| quote(&t)),
            Installed::Linux(entries) => entries.iter().find(|(name, _)| named(k, name)).map(|(_, exec)| exec.clone()),
            Installed::None => None,
        }
    }
}

/// Whether an installed-apps entry named `name` is editor `k`: one of its names, alone or followed
/// by a version or edition ("IntelliJ IDEA 2025.2"), not by more of a word ("Zedit").
fn named(k: &Known, name: &str) -> bool {
    k.names.iter().any(|n| name.strip_prefix(n).is_some_and(|rest| !rest.starts_with(|c: char| c.is_alphanumeric())))
}

/// Whether to look in folder `dir`. Not in a relative one (it would depend on the current folder).
/// On macOS (`mac`), not in the folders whose files macOS asks the user before an app touches
/// (Desktop, Documents, Downloads, iCloud Drive and other cloud storage, other volumes), nor in the
/// Trash: opening Settings must never bring up such a request.
fn may_look_in(dir: &Path, mac: bool, home: Option<&Path>) -> bool {
    if !dir.is_absolute() {
        return false;
    }
    if !mac {
        return true;
    }
    if dir.starts_with("/Volumes") {
        return false;
    }
    let protected = ["Desktop", "Documents", "Downloads", "Library/Mobile Documents", "Library/CloudStorage", ".Trash"];
    !home.is_some_and(|h| protected.iter().any(|p| dir.starts_with(h.join(p))))
}

/// The command for `cli` when it is on PATH: its name (see `program` for Windows).
fn on_path(dirs: &[PathBuf], cli: &str) -> Option<String> {
    find_on_path(dirs, cli).map(|_| cli.to_string())
}

/// Program `name` in one of `dirs`; on Windows as `name.exe`, `.cmd` or `.bat`.
fn find_on_path(dirs: &[PathBuf], name: &str) -> Option<PathBuf> {
    let files: Vec<String> =
        if cfg!(windows) { ["exe", "cmd", "bat"].iter().map(|e| format!("{name}.{e}")).collect() } else { vec![name.to_string()] };
    dirs.iter().flat_map(|d| files.iter().map(move |f| d.join(f))).find(|p| p.is_file())
}

/// The program to start for an editor command's first word. On Windows a bare name (`code`) is
/// looked up on PATH with `.exe`, `.cmd` and `.bat`: Windows itself finds only an `.exe` by name,
/// and editors install their command as `code.cmd`, `cursor.cmd`…
pub fn program(word: &str) -> PathBuf {
    let bare = Path::new(word).extension().is_none() && !word.contains(['/', '\\']);
    if cfg!(windows) && bare {
        let dirs: Vec<PathBuf> =
            std::env::var_os("PATH").map(|p| std::env::split_paths(&p).filter(|d| d.is_absolute()).collect()).unwrap_or_default();
        if let Some(p) = find_on_path(&dirs, word) {
            return p;
        }
    }
    PathBuf::from(word)
}

fn quote(p: &Path) -> String {
    crate::quote_word(&p.to_string_lossy())
}

// ───── macOS: Launch Services ─────

/// The apps with app ID `id` that Launch Services knows, the default one first.
#[cfg(target_os = "macos")]
fn mac_apps(id: &str) -> Vec<PathBuf> {
    use core_foundation::array::{CFArray, CFArrayRef};
    use core_foundation::base::TCFType;
    use core_foundation::error::CFErrorRef;
    use core_foundation::string::{CFString, CFStringRef};
    use core_foundation::url::CFURL;
    #[link(name = "CoreServices", kind = "framework")]
    unsafe extern "C" {
        fn LSCopyApplicationURLsForBundleIdentifier(id: CFStringRef, error: *mut CFErrorRef) -> CFArrayRef;
    }
    let id = CFString::new(id);
    // SAFETY: a valid CFString; the array returned (or null when there is no such app) is ours to release
    let urls = unsafe { LSCopyApplicationURLsForBundleIdentifier(id.as_concrete_TypeRef(), std::ptr::null_mut()) };
    if urls.is_null() {
        return Vec::new();
    }
    let urls: CFArray<CFURL> = unsafe { CFArray::wrap_under_create_rule(urls) };
    urls.iter().filter_map(|u| u.to_path()).collect()
}
#[cfg(not(target_os = "macos"))]
fn mac_apps(_id: &str) -> Vec<PathBuf> {
    Vec::new()
}

/// The app ID (CFBundleIdentifier) of the app at `app`.
#[cfg(target_os = "macos")]
fn mac_app_id(app: &Path) -> Option<String> {
    use core_foundation::base::TCFType;
    use core_foundation::bundle::{CFBundle, CFBundleGetIdentifier};
    use core_foundation::string::CFString;
    use core_foundation::url::CFURL;
    let bundle = CFBundle::new(CFURL::from_path(app, true)?)?;
    // SAFETY: a valid bundle; the identifier (or null) belongs to it, so it is retained to keep
    let id = unsafe { CFBundleGetIdentifier(bundle.as_concrete_TypeRef()) };
    (!id.is_null()).then(|| unsafe { CFString::wrap_under_get_rule(id) }.to_string())
}
#[cfg(not(target_os = "macos"))]
fn mac_app_id(_app: &Path) -> Option<String> {
    None
}

// ───── Windows: the installed-apps list ─────

/// The installed apps named like a known editor, from the registry's Uninstall entries (per user,
/// for all users, and 32-bit apps), with the folders their tool may be in: the install folder,
/// and the uninstaller's folder and the one above it (where an installer doesn't give the first).
/// Other apps' entries are passed over at their name.
#[cfg(windows)]
fn windows_apps() -> Vec<(String, Vec<PathBuf>)> {
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ};
    const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
    const UNINSTALL_32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall";
    let mut apps = Vec::new();
    for (root, path) in [(HKEY_CURRENT_USER, UNINSTALL), (HKEY_LOCAL_MACHINE, UNINSTALL), (HKEY_LOCAL_MACHINE, UNINSTALL_32)] {
        let Ok(list) = RegKey::predef(root).open_subkey_with_flags(path, KEY_READ) else { continue };
        for key in list.enum_keys().flatten() {
            let Ok(app) = list.open_subkey_with_flags(&key, KEY_READ) else { continue };
            let Ok(name) = app.get_value::<String, _>("DisplayName") else { continue };
            if !KNOWN.iter().any(|k| named(k, &name)) {
                continue;
            }
            let mut dirs = Vec::new();
            if let Ok(dir) = app.get_value::<String, _>("InstallLocation") {
                let dir = dir.trim().trim_matches('"');
                if !dir.is_empty() {
                    dirs.push(PathBuf::from(dir));
                }
            }
            if let Some(exe) = app.get_value::<String, _>("UninstallString").ok().and_then(|u| program_of(&u)) {
                dirs.extend(exe.ancestors().skip(1).take(2).map(Path::to_path_buf));
            }
            apps.push((name, dirs));
        }
    }
    apps
}
#[cfg(not(windows))]
fn windows_apps() -> Vec<(String, Vec<PathBuf>)> {
    Vec::new()
}

/// The program of a Windows command line: `"C:\…\unins000.exe" /SILENT` or `C:\…\Uninstall.exe`.
#[cfg_attr(not(windows), allow(dead_code))]
fn program_of(command: &str) -> Option<PathBuf> {
    let command = command.trim();
    let program = match command.strip_prefix('"') {
        Some(rest) => &rest[..rest.find('"')?],
        None => {
            let end = command.to_ascii_lowercase().find(".exe").map_or(command.len(), |i| i + 4);
            &command[..end]
        }
    };
    (!program.is_empty()).then(|| PathBuf::from(program))
}

// ───── Linux: the `.desktop` entries ─────

/// The folders of `.desktop` entries (XDG Base Directory), the user's first, with Flatpak's and
/// Snap's even when XDG_DATA_DIRS lacks them (an app started from a terminal or launcher may).
fn desktop_dirs(home: &Path) -> Vec<PathBuf> {
    let env_dirs = |key: &str| std::env::var_os(key).filter(|v| !v.is_empty()).map(|v| std::env::split_paths(&v).collect::<Vec<_>>());
    let mut dirs = env_dirs("XDG_DATA_HOME").unwrap_or_else(|| vec![home.join(".local/share")]);
    dirs.extend(env_dirs("XDG_DATA_DIRS").unwrap_or_else(|| vec!["/usr/local/share".into(), "/usr/share".into()]));
    dirs.extend([
        home.join(".local/share/flatpak/exports/share"),
        "/var/lib/flatpak/exports/share".into(),
        "/var/lib/snapd/desktop".into(),
    ]);
    let mut out: Vec<PathBuf> = Vec::new();
    for d in dirs.into_iter().filter(|d| d.is_absolute()).map(|d| d.join("applications")) {
        if !out.contains(&d) {
            out.push(d);
        }
    }
    out
}

/// The apps of a folder's `.desktop` files that are named like a known editor.
fn desktop_entries(dir: &Path) -> Vec<(String, String)> {
    let Ok(files) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut files: Vec<PathBuf> = files.flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "desktop")).collect();
    files.sort();
    files
        .iter()
        .filter_map(|f| parse_desktop(&std::fs::read_to_string(f).ok()?))
        .filter(|(name, _)| KNOWN.iter().any(|k| named(k, name)))
        .collect()
}

/// A `.desktop` file's app: its name and its launch line as an editor command, from the
/// `[Desktop Entry]` group (not its actions'); none for an entry the apps menu doesn't show.
fn parse_desktop(text: &str) -> Option<(String, String)> {
    let (mut name, mut exec, mut app, mut shown) = (None, None, true, true);
    let mut in_entry = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        let Some((key, value)) = line.split_once('=').filter(|_| in_entry) else { continue };
        match key.trim() {
            "Name" => name = Some(value.trim().to_string()),
            "Exec" => exec = Some(value.trim().to_string()),
            "Type" => app = value.trim() == "Application",
            "NoDisplay" | "Hidden" if value.trim() == "true" => shown = false,
            _ => {}
        }
    }
    let command = exec_command(&exec?);
    (app && shown && !command.is_empty()).then_some((name?, command))
}

/// A launch line (Exec) as an editor command: without its field codes (`%F`, `%U`…, where the
/// files would go: Stashwick adds them at the end), nor Flatpak's file forwarding (`--file-forwarding`
/// and its `@@` marks around the files): the files are given as they are.
fn exec_command(exec: &str) -> String {
    let field_code = |w: &str| w.len() == 2 && w.starts_with('%') && w != "%%";
    let words: Vec<String> = crate::split_command(exec)
        .into_iter()
        .filter(|w| !field_code(w) && !w.starts_with("@@") && w != "--file-forwarding")
        .map(|w| crate::quote_word(&w.replace("%%", "%")))
        .collect();
    words.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn known(name: &str) -> &'static Known {
        KNOWN.iter().find(|k| k.name == name).unwrap()
    }

    #[test]
    fn names_match_with_a_version_or_edition() {
        assert!(named(known("IntelliJ IDEA"), "IntelliJ IDEA 2025.2"));
        assert!(named(known("IntelliJ IDEA"), "IntelliJ IDEA Community Edition"));
        assert!(named(known("VS Code"), "Microsoft Visual Studio Code (User)"));
        assert!(named(known("Zed"), "Zed"));
        assert!(!named(known("Zed"), "Zedit"));
        assert!(!named(known("PyCharm"), "My PyCharm"));
    }

    #[test]
    fn desktop_entries_give_their_launch_line() {
        let code = "[Desktop Entry]\nName=Visual Studio Code\nName[de]=Visual Studio Code\nExec=/usr/share/code/code %F\nType=Application\n\
                    [Desktop Action new-empty-window]\nName=New Empty Window\nExec=/usr/share/code/code --new-window %F\n";
        assert_eq!(parse_desktop(code), Some(("Visual Studio Code".into(), "/usr/share/code/code".into())));
        let flatpak = "[Desktop Entry]\nName=Visual Studio Code\nExec=/usr/bin/flatpak run --branch=stable --arch=x86_64 --command=code --file-forwarding com.visualstudio.code @@ %F @@\n";
        assert_eq!(
            parse_desktop(flatpak).unwrap().1,
            "/usr/bin/flatpak run --branch=stable --arch=x86_64 --command=code com.visualstudio.code"
        );
        let toolbox = "[Desktop Entry]\nName=IntelliJ IDEA Ultimate 2025.2\nExec=\"/home/u/.local/share/JetBrains/Toolbox/apps/intellij idea/bin/idea\" %u\n";
        let (_, cmd) = parse_desktop(toolbox).unwrap();
        assert_eq!(crate::split_command(&cmd), vec!["/home/u/.local/share/JetBrains/Toolbox/apps/intellij idea/bin/idea"]);
        // what the apps menu hides is not an app to offer (VS Code's URL handler)
        assert_eq!(
            parse_desktop("[Desktop Entry]\nName=Visual Studio Code - URL Handler\nExec=code --open-url %U\nNoDisplay=true\n"),
            None
        );
    }

    #[test]
    fn windows_programs_of_command_lines() {
        assert_eq!(
            program_of(r#""C:\Users\u\AppData\Local\Programs\Microsoft VS Code\unins000.exe" /SILENT"#),
            Some(PathBuf::from(r"C:\Users\u\AppData\Local\Programs\Microsoft VS Code\unins000.exe"))
        );
        assert_eq!(
            program_of(r"C:\Program Files\JetBrains\IntelliJ IDEA 2025.2\bin\Uninstall.exe /S"),
            Some(PathBuf::from(r"C:\Program Files\JetBrains\IntelliJ IDEA 2025.2\bin\Uninstall.exe"))
        );
        assert_eq!(program_of(""), None);
    }

    // Unix paths: on Windows `/opt/…` is not absolute
    #[cfg(unix)]
    #[test]
    fn skips_folders_macos_guards() {
        let home = Some(Path::new("/Users/u"));
        for d in ["/opt/homebrew/bin", "/usr/local/bin", "/Users/u/.local/bin", "/Users/u/DocumentsOld/bin", "/Applications/Zed.app"] {
            assert!(may_look_in(Path::new(d), true, home), "{d}");
        }
        for d in [
            "/Users/u/Documents/bin",
            "/Users/u/Desktop",
            "/Users/u/Downloads/Zed.app",
            "/Users/u/Library/Mobile Documents/x",
            "/Users/u/Library/CloudStorage/Dropbox/bin",
            "/Users/u/.Trash/Zed.app",
            "/Volumes/Zed/Zed.app",
            "bin",
            "./node_modules/.bin",
        ] {
            assert!(!may_look_in(Path::new(d), true, home), "{d}");
        }
        // elsewhere only relative folders are skipped
        assert!(may_look_in(Path::new("/Users/u/Documents/bin"), false, home));
        assert!(!may_look_in(Path::new("bin"), false, home));
    }

    #[test]
    fn picked_apps_and_programs() {
        let d = std::env::temp_dir().join(format!("stashwick-test-editor-pick-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        // an app with its app ID and tools, as Cursor's: VS Code's `code` is in it too
        let app = |name: &str, id: &str, tools: &[&str]| {
            let a = d.join(name);
            std::fs::create_dir_all(a.join("Contents/Resources/app/bin")).unwrap();
            let plist = format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict><key>CFBundleIdentifier</key><string>{id}</string></dict></plist>\n"
            );
            std::fs::write(a.join("Contents/Info.plist"), plist).unwrap();
            for t in tools {
                std::fs::write(a.join(t), "").unwrap();
            }
            a
        };
        let cursor =
            app("Cursor.app", "com.todesktop.230313mzl4w4u92", &["Contents/Resources/app/bin/code", "Contents/Resources/app/bin/cursor"]);
        let other = app("Other.app", "com.example.other", &[]);
        if cfg!(target_os = "macos") {
            assert_eq!(command_for(&cursor), cursor.join("Contents/Resources/app/bin/cursor").to_string_lossy());
        }
        assert_eq!(command_for(&other), format!("open -a {}", quote(&other)));
        assert_eq!(command_for(Path::new("/usr/bin/vim")), "/usr/bin/vim");
        assert_eq!(command_for(Path::new("/opt/My Editor/edit")), "\"/opt/My Editor/edit\"");
        // quotes in a path: still one word of the editor command
        for p in ["/opt/o'neil/edit", "/opt/say \"hi\"/edit"] {
            assert_eq!(crate::split_command(&command_for(Path::new(p))), vec![p]);
        }
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// The editors Launch Services knows here (printed: which are installed differs per machine).
    #[cfg(target_os = "macos")]
    #[test]
    fn launch_services_answers() {
        assert!(mac_apps("com.example.no-such-app").is_empty());
        println!("editors found: {:?}", find());
    }
}
