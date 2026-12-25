//! Merge conflicts: the three versions of a file and resolving them.

use super::*;

str_enum!(#[derive(Default)] ConflictSide { #[default] Ours = "ours", Theirs = "theirs" });

#[derive(Serialize, Debug, Clone, Default)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct ConflictVersions {
    pub base: Option<String>,
    pub ours: Option<String>,
    pub theirs: Option<String>,
    pub working: Option<String>,
    pub binary: bool,
    pub ours_label: String,
    pub theirs_label: String,
}

pub fn conflict_versions(repo: &Path, path: &str) -> R<ConflictVersions> {
    // a version over MAX_DIFF_BYTES isn't read: the file is resolved by picking a side, like binary
    let mut too_large = false;
    let mut stage = |n: u8| match run_capped(repo, &["show", &format!(":{n}:{path}")], MAX_DIFF_BYTES) {
        Ok(Some(v)) => Some(v),
        Ok(None) => {
            too_large = true;
            Some(Vec::new())
        }
        Err(_) => None,
    };
    let (b, o, t) = (stage(1), stage(2), stage(3));
    let full = in_repo(repo, path)?;
    let w = match std::fs::metadata(&full) {
        Ok(m) if m.len() as usize > MAX_DIFF_BYTES => {
            too_large = true;
            Some(Vec::new())
        }
        _ => std::fs::read(&full).ok(),
    };
    // Non-UTF-8 text (Latin-1, GBK…) would be corrupted by the lossy round
    // trip through the editor, so treat it like binary: pick a side only.
    let binary =
        too_large || [&b, &o, &t, &w].iter().any(|x| x.as_ref().is_some_and(|v| v.contains(&0) || std::str::from_utf8(v).is_err()));
    let st = repo_state(repo)?;
    let s = |v: Option<Vec<u8>>| v.map(|x| lossy(&x));
    Ok(ConflictVersions {
        base: s(b),
        ours: s(o),
        theirs: s(t),
        working: s(w),
        binary,
        ours_label: st.ours_label,
        theirs_label: st.theirs_label,
    })
}

pub fn resolve_conflict(repo: &Path, path: &str, content: &str) -> R<String> {
    std::fs::write(in_repo(repo, path)?, content.as_bytes()).map_err(|e| e.to_string())?;
    run_op(repo, &["add", "--", &lit(path)])
}

pub fn accept_side(repo: &Path, path: &str, side: ConflictSide) -> R<String> {
    // the index stage holding that side's version
    let n = if side == ConflictSide::Ours { 2 } else { 3 };
    if run(repo, &["cat-file", "-e", &format!(":{n}:{path}")]).is_ok() {
        run_op(repo, &["checkout", &format!("--{side}"), "--", &lit(path)])?;
        run_op(repo, &["add", "--", &lit(path)])
    } else {
        run_op(repo, &["rm", "-q", "--", &lit(path)])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::test_util::*;
    use std::fs;

    #[test]
    fn merge_conflict_flow() {
        let r = TempDir::repo("conflict");
        fs::write(r.join("f.txt"), "a\nb\nc\n").unwrap();
        stage(&r, &["f.txt".into()]).unwrap();
        commit(&r, "base", CommitOptions::default()).unwrap();
        create_branch(&r, "feature", "", true).unwrap();
        fs::write(r.join("f.txt"), "a\nFEATURE\nc\n").unwrap();
        stage(&r, &["f.txt".into()]).unwrap();
        commit(&r, "feat", CommitOptions::default()).unwrap();
        checkout(&r, "main", CheckoutKind::Local).unwrap();
        fs::write(r.join("f.txt"), "a\nMAIN\nc\n").unwrap();
        stage(&r, &["f.txt".into()]).unwrap();
        commit(&r, "main change", CommitOptions::default()).unwrap();

        assert!(merge(&r, "feature", MergeMethod::Merge, "").is_err());
        let st = status(&r).unwrap();
        assert_eq!(st.state.kind, "merging");
        assert!(st.files[0].conflict);
        let d = file_diff(&r, "f.txt", None, LocalChange::Unstaged, None, false).unwrap();
        assert!(d.note.is_some()); // combined diff not parsed
        let v = conflict_versions(&r, "f.txt").unwrap();
        assert_eq!(v.base.as_deref(), Some("a\nb\nc\n"));
        assert_eq!(v.ours.as_deref(), Some("a\nMAIN\nc\n"));
        assert_eq!(v.theirs.as_deref(), Some("a\nFEATURE\nc\n"));
        assert!(v.theirs_label.contains("feature"));
        resolve_conflict(&r, "f.txt", "a\nMAIN+FEATURE\nc\n").unwrap();
        sequencer(&r, SequencerOp::Merge, SequencerAction::Continue).unwrap();
        let st = status(&r).unwrap();
        assert_eq!(st.state.kind, "");
        let b = branches(&r).unwrap();
        assert!(b.iter().any(|x| x.name == "main" && x.current));
        let lg = log(&r, &LogQuery::default()).unwrap();
        assert_eq!(lg[0].parents.len(), 2);
    }

    #[test]
    fn non_utf8_conflict_is_binary() {
        let r = TempDir::repo("latin1");
        fs::write(r.join("f.txt"), b"a\nb\n").unwrap();
        stage(&r, &["f.txt".into()]).unwrap();
        commit(&r, "base", CommitOptions::default()).unwrap();
        create_branch(&r, "feature", "", true).unwrap();
        fs::write(r.join("f.txt"), b"a\ncaf\xe9\n").unwrap();
        stage(&r, &["f.txt".into()]).unwrap();
        commit(&r, "feat", CommitOptions::default()).unwrap();
        checkout(&r, "main", CheckoutKind::Local).unwrap();
        fs::write(r.join("f.txt"), b"a\nMAIN\n").unwrap();
        stage(&r, &["f.txt".into()]).unwrap();
        commit(&r, "main", CommitOptions::default()).unwrap();
        assert!(merge(&r, "feature", MergeMethod::Merge, "").is_err());
        assert!(conflict_versions(&r, "f.txt").unwrap().binary);
    }

    /// Taking one side of a conflict stages that side's version; when that side deleted the file,
    /// the file is removed (`git rm`).
    #[test]
    fn accept_side_takes_a_version_or_the_deletion() {
        let r = TempDir::repo("accept-side");
        commit_with(&r, &[("f.txt", "a\nb\nc\n"), ("gone.txt", "g\n")], "base");
        create_branch(&r, "feature", "", true).unwrap();
        commit_with(&r, &[("f.txt", "a\nFEATURE\nc\n")], "feature changes f");
        sh(&r, &["rm", "-q", "gone.txt"]);
        sh(&r, &["commit", "-q", "-m", "feature deletes gone"]);
        checkout(&r, "main", CheckoutKind::Local).unwrap();
        commit_with(&r, &[("f.txt", "a\nMAIN\nc\n"), ("gone.txt", "g changed\n")], "main changes both");
        assert!(merge(&r, "feature", MergeMethod::Merge, "").is_err());
        assert_eq!(status(&r).unwrap().files.iter().filter(|f| f.conflict).count(), 2);

        accept_side(&r, "f.txt", ConflictSide::Theirs).unwrap();
        assert_eq!(fs::read_to_string(r.join("f.txt")).unwrap(), "a\nFEATURE\nc\n");
        accept_side(&r, "gone.txt", ConflictSide::Theirs).unwrap();
        assert!(!r.join("gone.txt").exists());
        assert!(status(&r).unwrap().files.iter().all(|f| !f.conflict));
        sequencer(&r, SequencerOp::Merge, SequencerAction::Continue).unwrap();
        assert_eq!(run_s(&r, &["ls-tree", "--name-only", "HEAD"]).unwrap(), "f.txt\n");
    }
}
