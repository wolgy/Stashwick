//! Starting other programs: the browser, the editor, a terminal. Also the words of an editor or
//! terminal command as the user writes them in Settings (`split_command`, `quote_word`).

use crate::git::R;
use std::path::Path;
use std::process::Command;

/// Windows process creation flag: no console window (for programs that would open one).
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// Windows process creation flag: a console of the program's own (Command Prompt, PowerShell).
pub const CREATE_NEW_CONSOLE: u32 = 0x10;

/// Start a program with the Windows `creation_flags` (ignored elsewhere) and reap it when it
/// exits, so it doesn't linger as a zombie process (Unix).
#[cfg_attr(not(windows), allow(unused_variables))]
pub fn spawn_detached(c: &mut Command, creation_flags: u32) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(creation_flags);
    }
    let mut child = c.spawn()?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// Open a web address in the default browser.
pub fn launch_url(url: &str) -> R<()> {
    #[cfg(target_os = "macos")]
    let mut c = Command::new("open");
    #[cfg(windows)]
    let mut c = {
        // not `cmd /c start`: cmd would treat `&` in the URL as a command separator
        let mut c = Command::new("rundll32");
        c.arg("url.dll,FileProtocolHandler");
        c
    };
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut c = Command::new("xdg-open");
    spawn_detached(c.arg(url), CREATE_NO_WINDOW).map_err(|e| msg!("app.browserFailed", error = e.to_string()))
}

/// Open a web page (a link in a commit message, Create Pull Request): http(s) only, so a link
/// can't open a local file or another app.
pub fn open_web_page(url: &str) -> R<()> {
    let lower = url.to_ascii_lowercase();
    let web = lower.starts_with("https://") || lower.starts_with("http://");
    if !web || url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(msg!("app.notWebAddress", url = url));
    }
    launch_url(url)
}

/// Run the editor command `command` (e.g. `zed`) on `args`, files or folders relative to `cwd`.
pub fn launch_editor(command: &str, args: &[String], cwd: &str) -> R<()> {
    let parts = split_command(command);
    let mut parts = parts.iter();
    let prog = parts.next().ok_or_else(|| msg!("app.noEditor"))?;
    let mut c = Command::new(crate::editors::program(prog));
    // Absolute paths, so a repo file named e.g. `--some-flag` can't become an editor option.
    let base = Path::new(cwd);
    c.args(parts).args(args.iter().map(|a| base.join(a))).current_dir(cwd);
    spawn_detached(&mut c, CREATE_NO_WINDOW).map_err(|e| msg!("app.editorFailed", prog = prog, error = e.to_string()))
}

/// The editor command's words: split at spaces, except inside "double" or 'single' quotes, so a
/// program in `C:\Program Files\…` or an argument with spaces can be given. No other shell syntax.
pub fn split_command(command: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word: Option<String> = None;
    let mut quote: Option<char> = None;
    for ch in command.chars() {
        match (quote, ch) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), c) => word.get_or_insert_default().push(c),
            (None, '"' | '\'') => {
                quote = Some(ch);
                word.get_or_insert_default();
            }
            (None, c) if c.is_whitespace() => words.extend(word.take()),
            (None, c) => word.get_or_insert_default().push(c),
        }
    }
    words.extend(word);
    words
}

/// `word` as one word of an editor command, the way `split_command` reads it back: in quotes when
/// it has a space or a quote (in '…' when it has a ", else in "…"). There is no escape, so a word
/// with both kinds of quote can't be given.
pub fn quote_word(word: &str) -> String {
    if word.contains('"') {
        format!("'{word}'")
    } else if word.contains(|c: char| c.is_whitespace() || c == '\'') {
        format!("\"{word}\"")
    } else {
        word.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editor_command_words() {
        let w = |s: &str| split_command(s);
        assert_eq!(w("zed"), ["zed"]);
        assert_eq!(w("  code   --goto "), ["code", "--goto"]);
        assert_eq!(w(r#""C:\Program Files\Sublime Text\subl.exe" -n"#), [r"C:\Program Files\Sublime Text\subl.exe", "-n"]);
        assert_eq!(w("'/Applications/My Editor.app/bin/ed' --wait"), ["/Applications/My Editor.app/bin/ed", "--wait"]);
        assert_eq!(w(r#"ed --title="a b""#), ["ed", "--title=a b"]);
        assert_eq!(w(r#"ed """#), ["ed", ""]);
        assert!(w("   ").is_empty());
    }
}
