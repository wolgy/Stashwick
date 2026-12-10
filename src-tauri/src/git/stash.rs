//! The stash.

use super::*;

str_enum!(StashAction { #[default] Pop = "pop", Apply = "apply", Drop = "drop" });

#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct StashEntry {
    pub r#ref: String,
    pub time: i64,
    pub message: String,
}

pub fn stash_list(repo: &Path) -> R<Vec<StashEntry>> {
    let raw = run_s(repo, &["stash", "list", "--format=%gd%x1f%ct%x1f%gs"])?;
    Ok(raw
        .lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.splitn(3, '\x1f').collect();
            (f.len() == 3).then(|| StashEntry { r#ref: f[0].into(), time: f[1].parse().unwrap_or(0), message: f[2].into() })
        })
        .collect())
}

pub fn stash_push(repo: &Path, message: &str, untracked: bool) -> R<String> {
    let mut a = vec!["stash", "push"];
    if untracked {
        a.push("--include-untracked");
    }
    if !message.trim().is_empty() {
        a.push("-m");
        a.push(message);
    }
    run_op(repo, &a)
}

pub fn stash_action(repo: &Path, action: StashAction, r: &str) -> R<String> {
    run_op(repo, &["stash", action.as_str(), not_option("stash", r)?])
}
