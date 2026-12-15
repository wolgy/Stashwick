//! Messages for the user leave the backend as keys, not English text, so the frontend can show them
//! in the user's language (src/lib/i18n: `localize`, the texts are in src/lib/i18n/<locale>/be.ts).
//!
//! `msg!("remote.noUpstream", branch = name)` makes `\x01remote.noUpstream\x02{"branch":"main"}\x03`.
//! The frontend looks up `be.remote.noUpstream` and fills in `{branch}`. A message can be part of
//! a longer string (git's output after it) and a parameter can hold another message. git's own
//! output stays as git prints it.

/// The encoded message `key` (without `be.`) with its parameters, a JSON object. See the module docs; use `msg!`.
pub fn encode(key: &str, params: serde_json::Value) -> String {
    format!("\u{1}{key}\u{2}{params}\u{3}")
}

/// A message for the user, by key: `msg!("key")` or `msg!("key", name = value, …)`; each value is
/// anything serde can serialize (strings, numbers; use `.display().to_string()` for paths).
macro_rules! msg {
    ($key:literal $(, $name:ident = $val:expr)* $(,)?) => {
        $crate::i18n::encode($key, serde_json::json!({ $( stringify!($name): $val ),* }))
    };
}

/// Whether `text` holds the message `key`, also as a parameter of another one, where it is
/// JSON-escaped (for error codes and tests).
pub fn has_msg(text: &str, key: &str) -> bool {
    text.contains(&format!("\u{1}{key}\u{2}")) || text.contains(&format!("\\u0001{key}\\u0002"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn encodes_key_and_params() {
        let name = "feature/x";
        let s = msg!("remote.noUpstream", branch = name, count = 3);
        assert_eq!(s, "\u{1}remote.noUpstream\u{2}{\"branch\":\"feature/x\",\"count\":3}\u{3}");
        assert!(super::has_msg(&s, "remote.noUpstream"));
        assert_eq!(msg!("log.noCommit"), "\u{1}log.noCommit\u{2}{}\u{3}");
        let nested = msg!("outer", op = msg!("op.merge"));
        assert!(super::has_msg(&nested, "outer") && super::has_msg(&nested, "op.merge") && !super::has_msg(&nested, "op.rebase"));
        // control characters in a parameter are escaped, so \x03 only ends the message
        assert!(!msg!("x", v = "a\u{3}b").trim_end_matches('\u{3}').contains('\u{3}'));
    }
}
