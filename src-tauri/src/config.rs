//! The settings file, `config.json` in the app's config folder. The frontend owns its contents;
//! here it is only read and written as a whole.

use crate::git::R;
use std::path::{Path, PathBuf};

/// Config reads and writes run one at a time (they share the temporary file).
static CONFIG_IO: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn config_file(dir: &Path) -> R<PathBuf> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    Ok(dir.join("config.json"))
}

/// The config in folder `dir`; Null when there is none yet.
pub fn read(dir: &Path) -> R<serde_json::Value> {
    let _io = crate::lock(&CONFIG_IO);
    let p = config_file(dir)?;
    let s = match std::fs::read_to_string(&p) {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(serde_json::Value::Null),
        // not "no config yet": the frontend would save its defaults over the file
        Err(e) => return Err(e.to_string()),
    };
    serde_json::from_str(&s).map_err(|e| {
        // Move the unreadable file aside so the next save (with defaults)
        // doesn't silently destroy the user's workspaces.
        let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let bak = p.with_extension(format!("json.broken-{secs}"));
        match std::fs::rename(&p, &bak) {
            Ok(()) => msg!("app.configMovedAside", error = e.to_string(), path = bak.display().to_string()),
            Err(re) => msg!("app.configBackupFailed", error = e.to_string(), reason = re.to_string()),
        }
    })
}

/// Replace the config in folder `dir` in one step (a temporary file renamed over it), so a crash
/// halfway leaves the old one whole.
pub fn write(dir: &Path, config: &serde_json::Value) -> R<()> {
    let _io = crate::lock(&CONFIG_IO);
    let p = config_file(dir)?;
    let tmp = p.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(config).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &p).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::has_msg;

    /// A config that can't be read is moved aside, not left for the next save to overwrite with
    /// the defaults (the user's workspaces would be gone).
    #[test]
    fn a_broken_config_is_kept_aside() {
        let dir = std::env::temp_dir().join(format!("stashwick-test-config-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(read(&dir).unwrap(), serde_json::Value::Null, "no config yet");

        let config = serde_json::json!({ "workspaces": [{ "name": "w" }] });
        write(&dir, &config).unwrap();
        assert_eq!(read(&dir).unwrap(), config);

        std::fs::write(dir.join("config.json"), "{ not json").unwrap();
        let e = read(&dir).unwrap_err();
        assert!(has_msg(&e, "app.configMovedAside"), "{e}");
        assert!(!dir.join("config.json").exists());
        let kept: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .filter(|f| f.file_name().to_string_lossy().starts_with("config.json.broken-"))
            .collect();
        assert_eq!(kept.len(), 1);
        assert_eq!(std::fs::read_to_string(kept[0].path()).unwrap(), "{ not json");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
