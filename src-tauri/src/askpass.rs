//! Sign-in prompts. git asks for a username, a password or token through the program in
//! `GIT_ASKPASS`, and ssh asks for a key's passphrase or to accept an unknown host through
//! `SSH_ASKPASS`, when no credential helper or agent has the answer. Stashwick has no terminal for
//! them, so it gives git its own binary for both:
//!
//! - The app listens on 127.0.0.1 (a port the system picks) for the prompts, with a random token
//!   ([`start`]); [`env`] is what every git gets: the two variables, `SSH_ASKPASS_REQUIRE=force` (ssh
//!   uses the program even without a display) and `STASHWICK_ASKPASS=<port>:<token>`.
//! - Started that way, the binary is the helper ([`helper`], before anything else in `run`): it sends
//!   the prompt to the app, prints the answer for git or ssh and exits; 1 when the user cancels.
//! - The app sends each prompt to the window as an `askpass` event; the frontend asks the user and
//!   answers with `askpass_reply`. A password the user types is not kept: git hands it to the
//!   user's credential helper, if one is configured, once the sign-in worked.
//! - When the helper goes away before the user answers (the operation was cancelled, which stops
//!   git and the helper with it), the prompt is withdrawn: an `askpass-withdrawn` event with its id.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc;
use std::sync::{LazyLock, Mutex, OnceLock};

/// The variable that tells the helper where the app listens: `<port>:<token>`.
const VAR: &str = "STASHWICK_ASKPASS";

/// For a git nobody waits for (auto fetch): every prompt is refused without asking the user. git and
/// ssh still start the helper, which finds no address in VAR and fails; Git Credential Manager
/// (which has windows of its own) is told not to ask.
pub const REFUSE: [(&str, &str); 2] = [(VAR, "refuse"), ("GCM_INTERACTIVE", "never")];

/// What the helper sends: the token, and the prompt git or ssh gave it.
#[derive(Serialize, Deserialize)]
struct Ask {
    token: String,
    prompt: String,
}

/// What the app answers: the text to print, or none when the user cancelled.
#[derive(Serialize, Deserialize)]
struct Answer {
    answer: Option<String>,
}

/// A prompt for the window.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct AskpassPrompt {
    /// for askpass_reply
    pub id: u32,
    /// git's or ssh's prompt, e.g. `Password for 'https://user@example.com': `
    pub prompt: String,
    pub kind: PromptKind,
}

/// How the window asks: a text field, a hidden one, or yes or no.
#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub enum PromptKind {
    Text,
    Secret,
    YesNo,
}

/// The kind of field for `prompt`: ssh's unknown-host question is yes or no; passwords, tokens,
/// passphrases and PINs are hidden; anything else (`Username for …`) is shown. Only the words
/// before " for " count: what follows names the place (`Username for 'https://token@host'`).
pub fn kind_of(prompt: &str) -> PromptKind {
    let p = prompt.to_ascii_lowercase();
    let asked = p.split_once(" for ").map_or(&*p, |(a, _)| a);
    if p.contains("(yes/no") {
        PromptKind::YesNo
    } else if asked.split(|c: char| !c.is_ascii_alphanumeric()).any(|w| ["password", "passphrase", "token", "pin"].contains(&w)) {
        PromptKind::Secret
    } else {
        PromptKind::Text
    }
}

// ───────── the helper ─────────

/// Run as the askpass helper when git or ssh started this binary for a prompt: Some(exit code).
/// The variable alone doesn't tell (a hook could start `stashwick .`): git and ssh give exactly one
/// argument, the prompt, which is never a path that exists.
pub fn helper() -> Option<i32> {
    let var = std::env::var(VAR).ok()?;
    let args: Vec<String> = crate::cli::args();
    let [_, prompt] = &args[..] else { return None };
    if std::path::Path::new(prompt).exists() {
        return None;
    }
    // from here on it is a prompt: a broken variable fails it rather than starting the app
    let Some((port, token)) = var.split_once(':') else { return Some(1) };
    let answer = (|| -> std::io::Result<Option<String>> {
        let mut s = TcpStream::connect(("127.0.0.1", port.parse::<u16>().map_err(std::io::Error::other)?))?;
        serde_json::to_writer(&mut s, &Ask { token: token.into(), prompt: prompt.clone() })?;
        s.write_all(b"\n")?;
        let mut line = String::new();
        BufReader::new(s).read_line(&mut line)?;
        Ok(serde_json::from_str::<Answer>(&line).map_err(std::io::Error::other)?.answer)
    })();
    match answer {
        Ok(Some(a)) => {
            println!("{a}");
            Some(0)
        }
        _ => Some(1),
    }
}

// ───────── the app's side ─────────

/// The variables every git gets once the app listens (see the module's doc); empty before, and in tests.
static ENV: OnceLock<Vec<(&'static str, String)>> = OnceLock::new();

/// What a waiting prompt hears first: the user's answer (None: cancelled), or that its helper went away.
enum Heard {
    Answer(Option<String>),
    HelperGone,
}

/// The prompts waiting for the user's answer, by id.
static WAITING: LazyLock<Mutex<HashMap<u32, mpsc::Sender<Heard>>>> = LazyLock::new(Default::default);

pub fn env() -> &'static [(&'static str, String)] {
    ENV.get().map(Vec::as_slice).unwrap_or_default()
}

/// A token no other program can guess: std's RandomState is seeded from the system's random source.
fn token() -> String {
    use std::hash::{BuildHasher, Hasher};
    let part = || {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos());
        h.finish()
    };
    format!("{:016x}{:016x}", part(), part())
}

/// Listen for prompts, each shown with `show` (the app sends it to the window) and, when its helper
/// goes away unanswered, taken back with `withdraw` (its id). Without a port or the binary's path,
/// git keeps failing as before when it would have to ask.
pub fn start(show: impl Fn(AskpassPrompt) + Send + Sync + 'static, withdraw: impl Fn(u32) + Send + Sync + 'static) {
    let (Ok(listener), Ok(exe)) = (TcpListener::bind(("127.0.0.1", 0)), std::env::current_exe()) else { return };
    let Ok(port) = listener.local_addr().map(|a| a.port()) else { return };
    let token = token();
    let exe = exe.to_string_lossy().into_owned();
    let _ = ENV.set(vec![
        ("GIT_ASKPASS", exe.clone()),
        ("SSH_ASKPASS", exe),
        ("SSH_ASKPASS_REQUIRE", "force".into()),
        (VAR, format!("{port}:{token}")),
    ]);
    let (show, withdraw) = (std::sync::Arc::new(show), std::sync::Arc::new(withdraw));
    std::thread::spawn(move || {
        for conn in listener.incoming().flatten() {
            let (show, withdraw, token) = (show.clone(), withdraw.clone(), token.clone());
            std::thread::spawn(move || serve(conn, &token, &*show, &*withdraw));
        }
    });
}

static NEXT_ID: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);

/// One helper's prompt: shown, then answered with what the user gave (none: cancelled); withdrawn
/// when the helper goes away first.
fn serve(conn: TcpStream, token: &str, show: &dyn Fn(AskpassPrompt), withdraw: &dyn Fn(u32)) {
    // the helper sends its prompt at once: a connection that sends nothing doesn't keep this thread
    let _ = conn.set_read_timeout(Some(std::time::Duration::from_secs(10)));
    let mut line = String::new();
    if BufReader::new(&conn).read_line(&mut line).is_err() {
        return;
    }
    let _ = conn.set_read_timeout(None);
    let Ok(ask) = serde_json::from_str::<Ask>(&line) else { return };
    if ask.token != token {
        return;
    }
    let id = NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let (tx, rx) = mpsc::channel();
    // the helper sends nothing after its prompt: a read that returns means it closed the connection
    // (it exited: cancelled with its git) or the connection broke. After an answer, the helper reads
    // it and exits, and this thread ends with it.
    if let Ok(mut watch) = conn.try_clone() {
        let gone = tx.clone();
        std::thread::spawn(move || {
            let _ = std::io::Read::read(&mut watch, &mut [0u8; 1]);
            let _ = gone.send(Heard::HelperGone);
        });
    }
    crate::lock(&WAITING).insert(id, tx);
    show(AskpassPrompt { id, kind: kind_of(&ask.prompt), prompt: ask.prompt.trim_end().to_string() });
    let heard = rx.recv();
    crate::lock(&WAITING).remove(&id);
    let answer = match heard {
        Ok(Heard::Answer(a)) => a,
        Ok(Heard::HelperGone) => return withdraw(id),
        Err(_) => None,
    };
    let mut w = &conn;
    let _ = serde_json::to_writer(&mut w, &Answer { answer });
    let _ = w.write_all(b"\n");
}

/// The user's answer to prompt `id`; None: cancelled. False when nothing waits for it any more.
pub fn reply(id: u32, answer: Option<String>) -> bool {
    crate::lock(&WAITING).get(&id).is_some_and(|tx| tx.send(Heard::Answer(answer)).is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prompts_get_the_right_field() {
        assert_eq!(kind_of("Username for 'https://github.com': "), PromptKind::Text);
        assert_eq!(kind_of("Password for 'https://me@github.com': "), PromptKind::Secret);
        assert_eq!(kind_of("Enter passphrase for key '/home/me/.ssh/id_ed25519': "), PromptKind::Secret);
        assert_eq!(
            kind_of(
                "The authenticity of host 'example.com' can't be established.\nED25519 key fingerprint is SHA256:x.\nAre you sure you want to continue connecting (yes/no/[fingerprint])? "
            ),
            PromptKind::YesNo
        );
        // the words before " for " decide, not the place after it
        assert_eq!(kind_of("Username for 'https://token@tokens.example.com': "), PromptKind::Text);
        assert_eq!(kind_of("Enter PIN for 'PIV Card': "), PromptKind::Secret);
    }

    /// A helper that goes away unanswered (the fetch was cancelled, which stops git and the helper)
    /// has its prompt withdrawn, and a late reply finds nothing waiting.
    #[test]
    fn a_prompt_whose_helper_went_away_is_withdrawn() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let (shown_tx, shown) = mpsc::channel::<u32>();
        let (gone_tx, gone) = mpsc::channel::<u32>();
        std::thread::spawn(move || {
            let c = listener.incoming().flatten().next().unwrap();
            serve(c, "t0k", &move |p| shown_tx.send(p.id).unwrap(), &move |id| gone_tx.send(id).unwrap());
        });
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        serde_json::to_writer(&mut s, &Ask { token: "t0k".into(), prompt: "Password: ".into() }).unwrap();
        s.write_all(b"\n").unwrap();
        let id = shown.recv_timeout(std::time::Duration::from_secs(5)).unwrap();
        drop(s);
        assert_eq!(gone.recv_timeout(std::time::Duration::from_secs(5)), Ok(id));
        assert!(!reply(id, Some("late".into())));
    }

    /// The app's side of the round trip: a helper's prompt is shown, and the user's answer goes back
    /// to it; a connection without the token gets nothing.
    #[test]
    fn serve_answers_the_helper_with_the_users_reply() {
        let token = "t0k";
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let shown: std::sync::Arc<Mutex<Vec<AskpassPrompt>>> = Default::default();
        let s2 = shown.clone();
        std::thread::spawn(move || {
            for c in listener.incoming().flatten() {
                let s2 = s2.clone();
                std::thread::spawn(move || {
                    let show = move |p: AskpassPrompt| {
                        let id = p.id;
                        s2.lock().unwrap().push(p);
                        // the user types an answer a moment later
                        std::thread::spawn(move || {
                            std::thread::sleep(std::time::Duration::from_millis(50));
                            reply(id, Some("hunter2".into()));
                        });
                    };
                    serve(c, token, &show, &|_| panic!("withdrawn"))
                });
            }
        });
        let ask = |token: &str| {
            let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
            serde_json::to_writer(&mut s, &Ask { token: token.into(), prompt: "Password for 'https://x': ".into() }).unwrap();
            s.write_all(b"\n").unwrap();
            let mut line = String::new();
            BufReader::new(s).read_line(&mut line).unwrap();
            line
        };
        let line = ask("t0k");
        assert_eq!(serde_json::from_str::<Answer>(&line).unwrap().answer.as_deref(), Some("hunter2"));
        let p = shown.lock().unwrap()[0].clone();
        assert_eq!((p.kind, p.prompt.as_str()), (PromptKind::Secret, "Password for 'https://x':"));
        // a wrong token gets no answer and shows nothing
        assert_eq!(ask("nope"), "");
        assert_eq!(shown.lock().unwrap().len(), 1);
    }
}
