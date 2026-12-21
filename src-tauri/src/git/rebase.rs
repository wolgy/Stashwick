//! Rewriting history: squash, reword and the interactive rebase.

use super::compare::resolve_commit;
use super::protect::ensure_not_protected;
use super::repo::{commit_parents, is_ancestor};
use super::*;

str_enum!(
    /// A row of the interactive rebase's todo list.
    RebaseAction { #[default] Pick = "pick", Reword = "reword", Edit = "edit", Squash = "squash", Fixup = "fixup", Drop = "drop" }
);

/// Quote for the POSIX shell git uses for editors and `exec` lines (also on Windows, with `/`).
fn sh_quote(s: &str) -> String {
    crate::cli::sh_quote(&if cfg!(windows) { s.replace('\\', "/") } else { s.to_string() })
}

/// Refuse to rewrite history while a merge / rebase / cherry-pick / revert is in progress.
pub(super) fn ensure_idle(repo: &Path) -> R<()> {
    if repo_state(repo)?.kind.in_progress() {
        return Err(msg!("rebase.busy"));
    }
    Ok(())
}

/// Full hash of commit `rev`, which must be on the current branch (an ancestor of HEAD).
fn commit_on_head(repo: &Path, rev: &str) -> R<String> {
    not_option("commit", rev)?;
    let full = resolve_commit(repo, rev).map_err(|_| msg!("rebase.unknownCommit", commit = rev))?;
    if !is_ancestor(repo, &full, "HEAD")? {
        return Err(msg!("rebase.notOnBranch", commit = short(&full)));
    }
    Ok(full)
}

/// Squash commits of the current branch into one, with `message`.
///
/// The commits don't have to be adjacent: the later ones are moved up to the
/// oldest selected commit (like IntelliJ), and the commits in between are
/// replayed after it. Runs `git rebase -i` with a prepared todo list, so a
/// conflict stops the rebase normally and can be resolved / continued / aborted.
pub fn squash(repo: &Path, hashes: &[String], message: &str) -> R<String> {
    if message.trim().is_empty() {
        return Err(msg!("rebase.emptyMessage"));
    }
    ensure_idle(repo)?;
    let mut sel: Vec<String> = Vec::new();
    for h in hashes {
        let full = commit_on_head(repo, h)?;
        if !sel.contains(&full) {
            sel.push(full);
        }
    }
    if sel.len() < 2 {
        return Err(msg!("rebase.squashTwo"));
    }
    rewrite_commits(repo, &sel, message, Rewrite::Squash)
}

/// Change the message of one commit on the current branch. HEAD is amended in
/// place (staged changes stay staged); older commits are rewritten with a rebase.
pub fn reword(repo: &Path, hash: &str, message: &str) -> R<String> {
    if message.trim().is_empty() {
        return Err(msg!("rebase.emptyMessage"));
    }
    ensure_idle(repo)?;
    let full = commit_on_head(repo, hash)?;
    if resolve_commit(repo, "HEAD").is_ok_and(|head| head == full) {
        ensure_not_protected(repo, &full)?;
        // --only with no paths: amend just the message, leave the index alone
        return run_op_in(
            repo,
            &["commit", "--amend", "--only", "--no-verify", "--allow-empty", "--cleanup=whitespace", "-F", "-"],
            Some(message.as_bytes().to_vec()),
        );
    }
    rewrite_commits(repo, &[full], message, Rewrite::Reword)
}

/// The commits a rebase starting at `from` (inclusive) rewrites, oldest first, and
/// the base it replays them onto (None: `from` is a root commit, use `--root`).
/// `what` the rewrite does, for the errors ("merge commits can't be squashed").
/// Refused when `from` is on a protected branch (see protect.rs); the commits after it can't be
/// on one when it isn't.
fn rebase_range(repo: &Path, from: &str, what: Rewrite) -> R<(Option<String>, Vec<String>)> {
    let full = commit_on_head(repo, from)?;
    ensure_not_protected(repo, &full)?;
    let base = commit_parents(repo, &full)?;
    if base.len() > 1 {
        let commit = short(&full);
        return Err(match what {
            Rewrite::Squash => msg!("rebase.mergeNoSquash", commit = commit),
            Rewrite::Reword => msg!("rebase.mergeNoReword", commit = commit),
            Rewrite::Interactive => msg!("rebase.mergeNoRebase", commit = commit),
            Rewrite::Fixup => msg!("rebase.mergeNoFixup", commit = commit),
        });
    }
    let range_spec = base.first().map(|p| format!("{p}..HEAD")).unwrap_or_else(|| "HEAD".into());
    let mut range = Vec::new();
    for line in run_s(repo, &["rev-list", "--reverse", "--parents", &range_spec])?.lines() {
        let mut it = line.split_whitespace();
        let Some(h) = it.next() else { continue };
        if it.count() > 1 {
            let (merge, from) = (short(h), short(&full));
            return Err(match what {
                Rewrite::Squash => msg!("rebase.mergeBetweenSquash", merge = merge, from = from),
                Rewrite::Reword => msg!("rebase.mergeBetweenReword", merge = merge, from = from),
                Rewrite::Interactive => msg!("rebase.mergeBetweenRebase", merge = merge, from = from),
                Rewrite::Fixup => msg!("rebase.mergeBetweenFixup", merge = merge, from = from),
            });
        }
        range.push(h.to_string());
    }
    Ok((base.into_iter().next(), range))
}

/// What a history rewrite does (rebase_range's errors name it).
#[derive(Clone, Copy)]
enum Rewrite {
    Squash,
    Reword,
    Interactive,
    Fixup,
}

/// One line of a generated rebase todo list.
enum Todo {
    /// a plain command such as `pick <hash>`
    Line(String),
    /// set the message of the commit just made (amends HEAD; no editor)
    Message(String),
}

/// Run `git rebase -i --autostash` onto `base` (None = `--root`) with a prepared todo
/// list instead of opening an editor. Messages are written to files and applied by
/// `exec git commit --amend -F <file>` lines. The files are moved into the rebase's
/// own state directory when it starts, so git deletes them when the rebase ends,
/// whether it finishes, is aborted, or is continued in a terminal. A conflict or an
/// `edit` line stops the rebase normally (rebase banner: continue / skip / abort).
fn run_rebase_todo(repo: &Path, base: Option<&str>, todo: &[Todo]) -> R<String> {
    let gd = git_dir(repo)?;
    let stage = gd.join("stashwick-rebase");
    let dest = gd.join("rebase-merge").join("stashwick");
    let _ = std::fs::remove_dir_all(&stage);
    std::fs::create_dir_all(&stage).map_err(|e| e.to_string())?;
    let mut text = String::new();
    let mut n = 0;
    for t in todo {
        match t {
            Todo::Line(l) => text.push_str(l),
            Todo::Message(m) => {
                n += 1;
                let name = format!("msg-{n}");
                std::fs::write(stage.join(&name), format!("{}\n", m.trim_end())).map_err(|e| e.to_string())?;
                // --no-verify: the content was already committed; a failing pre-commit hook would only strand the rebase
                text.push_str(&format!(
                    "exec {} commit --amend --no-verify --allow-empty --cleanup=whitespace -F {}",
                    sh_quote(&exe()),
                    sh_quote(&dest.join(&name).to_string_lossy())
                ));
            }
        }
        text.push('\n');
    }
    std::fs::write(stage.join("todo"), text).map_err(|e| e.to_string())?;
    // git runs the editor through its POSIX shell (Git's own sh on Windows) as `<editor> "$@"`
    // with the todo file as $1; the trailing `:` swallows that argument
    let editor = format!(
        "cp {} \"$1\" && mv {} {} && :",
        sh_quote(&stage.join("todo").to_string_lossy()),
        sh_quote(&stage.to_string_lossy()),
        sh_quote(&dest.to_string_lossy())
    );
    let mut args = vec!["rebase", "-i", "--autostash"];
    match base {
        Some(p) => args.push(p),
        None => args.push("--root"),
    }
    let res = run_op_env(repo, &args, None, &[("GIT_SEQUENCE_EDITOR", &editor)]);
    // still here only if git refused to start
    let _ = std::fs::remove_dir_all(&stage);
    res
}

/// Rebase that folds `sel` (full hashes, all ancestors of HEAD) into the oldest of
/// them with `message`, replaying the other commits after it. With a single
/// commit this just rewords it.
fn rewrite_commits(repo: &Path, sel: &[String], message: &str, what: Rewrite) -> R<String> {
    // the oldest selected commit is the one furthest from HEAD
    let mut oldest = (0usize, String::new());
    for h in sel {
        let d: usize = run_s(repo, &["rev-list", "--count", &format!("{h}..HEAD")])?.trim().parse().unwrap_or(0);
        if d >= oldest.0 {
            oldest = (d, h.clone());
        }
    }
    let oldest = oldest.1;
    let (base, range) = rebase_range(repo, &oldest, what)?;
    if let Some(h) = sel.iter().find(|h| !range.contains(h)) {
        return Err(msg!("rebase.notOnBranch", commit = short(h)));
    }
    let mut todo = vec![Todo::Line(format!("pick {oldest}"))];
    for h in range.iter().filter(|h| **h != oldest && sel.contains(h)) {
        todo.push(Todo::Line(format!("fixup {h}")));
    }
    todo.push(Todo::Message(message.to_string()));
    for h in range.iter().filter(|h| !sel.contains(h)) {
        todo.push(Todo::Line(format!("pick {h}")));
    }
    run_rebase_todo(repo, base.as_deref(), &todo)
}

#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct RebaseCommit {
    pub hash: String,
    pub author: String,
    pub time: i64,
    pub subject: String,
    /// full message
    pub message: String,
}

/// The commits an interactive rebase from `from` (inclusive) up to HEAD would rewrite, oldest first.
pub fn rebase_plan(repo: &Path, from: &str) -> R<Vec<RebaseCommit>> {
    let (base, range) = rebase_range(repo, from, Rewrite::Interactive)?;
    // the range is linear, so this lists the same commits in the same order
    let spec = base.map(|p| format!("{p}..HEAD")).unwrap_or_else(|| "HEAD".into());
    let raw = run_s(repo, &["log", "--reverse", "--format=%H%x1f%aN%x1f%at%x1f%s%x1f%B%x1e", &spec, "--"])?;
    let list: Vec<RebaseCommit> = raw
        .split(RECORD_SEP)
        .filter_map(|rec| {
            let [hash, author, time, subject, message] = fields(rec.trim_start_matches('\n'))?;
            Some(RebaseCommit {
                hash: hash.into(),
                author: author.into(),
                time: time.parse().unwrap_or(0),
                subject: subject.into(),
                message: message.trim_end().into(),
            })
        })
        .collect();
    if list.iter().map(|c| &c.hash).ne(range.iter()) {
        return Err(msg!("rebase.listFailed"));
    }
    Ok(list)
}

#[derive(Deserialize, Debug, Clone)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct RebaseStep {
    pub hash: String,
    pub action: RebaseAction,
    /// For the first commit of a group (it and the squash/fixup rows after it): the
    /// group's final message. Required when it is reworded or the group has a squash.
    #[serde(default)]
    pub message: Option<String>,
}

/// Interactive rebase of the commits from `from` (inclusive) to HEAD, in the order and
/// with the actions of `steps` (which must list each of those commits exactly once).
///
/// No editor is opened: reword and squash become `pick` / `fixup` followed by an
/// `exec git commit --amend -F <file>` with the message chosen in the dialog, so
/// they behave the same with any `core.editor`. `edit` stops the rebase after
/// that commit; conflicts stop it as usual. Uncommitted changes are autostashed.
pub fn interactive_rebase(repo: &Path, from: &str, steps: &[RebaseStep]) -> R<String> {
    ensure_idle(repo)?;
    for s in steps {
        not_option("commit", &s.hash)?;
    }
    let (base, range) = rebase_range(repo, from, Rewrite::Interactive)?;
    let mut seen = HashSet::new();
    if steps.len() != range.len() || steps.iter().any(|s| !range.contains(&s.hash) || !seen.insert(s.hash.as_str())) {
        return Err(msg!("rebase.branchChanged"));
    }
    let empty_msg = |s: &RebaseStep| s.message.as_deref().is_none_or(|m| m.trim().is_empty());
    let mut todo = Vec::new();
    // a pick / reword / edit row and the squash / fixup rows after it, folded into one commit
    struct Group<'a> {
        lead: &'a RebaseStep,
        has_squash: bool,
    }
    let mut group: Option<Group> = None;
    // a group whose message the dialog chose: an `exec` that sets it follows the group's rows
    let close = |group: Option<Group>, todo: &mut Vec<Todo>| -> R<()> {
        if let Some(Group { lead: l, has_squash }) = group
            && (l.action == RebaseAction::Reword || has_squash)
        {
            if empty_msg(l) {
                return Err(msg!("rebase.emptyMessageOf", commit = short(&l.hash)));
            }
            todo.push(Todo::Message(l.message.clone().unwrap_or_default()));
        }
        Ok(())
    };
    for s in steps {
        use RebaseAction::*;
        match s.action {
            Drop => todo.push(Todo::Line(format!("drop {}", s.hash))),
            Squash | Fixup => {
                let Some(g) = group.as_mut() else {
                    let commit = short(&s.hash);
                    return Err(if s.action == Squash {
                        msg!("rebase.squashFirst", commit = commit)
                    } else {
                        msg!("rebase.fixupFirst", commit = commit)
                    });
                };
                g.has_squash |= s.action == Squash;
                // squash too: its message is part of the one the dialog sends
                todo.push(Todo::Line(format!("fixup {}", s.hash)));
            }
            Pick | Reword | Edit => {
                close(group.take(), &mut todo)?;
                group = Some(Group { lead: s, has_squash: false });
                todo.push(Todo::Line(format!("{} {}", if s.action == Edit { "edit" } else { "pick" }, s.hash)));
            }
        }
    }
    if group.is_none() {
        return Err(msg!("rebase.allDropped"));
    }
    close(group, &mut todo)?;
    run_rebase_todo(repo, base.as_deref(), &todo)
}

/// Undo the last commit: `git reset --soft` to its parent, so its changes stay staged.
/// `hash` must still be HEAD (the Log may be stale); merge and root commits are refused.
pub fn undo_commit(repo: &Path, hash: &str) -> R<String> {
    ensure_idle(repo)?;
    let full = commit_on_head(repo, hash)?;
    if resolve_commit(repo, "HEAD")? != full {
        return Err(msg!("rebase.notHead", commit = short(&full)));
    }
    ensure_not_protected(repo, &full)?;
    match commit_parents(repo, &full)?.as_slice() {
        [] => Err(msg!("rebase.undoRoot")),
        [p] => reset(repo, p, ResetMode::Soft),
        _ => Err(msg!("rebase.undoMerge", commit = short(&full))),
    }
}

/// Fold the staged changes into commit `hash` of the current branch, keeping its message.
/// HEAD is amended; for an older commit the staged tree becomes a `fixup!` commit that is
/// not on any branch, and a rebase folds it in right after `hash`, rewriting the commits
/// after it. Uncommitted changes are autostashed, so aborting a conflicted rebase leaves
/// the branch as it was and the changes in the working tree.
pub fn fixup_commit(repo: &Path, hash: &str) -> R<String> {
    ensure_idle(repo)?;
    let full = commit_on_head(repo, hash)?;
    if super::repo::nothing_staged(repo)? {
        return Err(msg!("rebase.nothingStaged"));
    }
    let (base, range) = rebase_range(repo, &full, Rewrite::Fixup)?;
    if range.last() == Some(&full) {
        return run_op(repo, &["commit", "--amend", "--no-edit"]);
    }
    let tree = run_s(repo, &["write-tree"])?;
    let fixup = run_s(repo, &["commit-tree", tree.trim(), "-p", "HEAD", "-m", &format!("fixup! {full}")])?;
    let mut todo = Vec::new();
    for h in &range {
        todo.push(Todo::Line(format!("pick {h}")));
        if *h == full {
            todo.push(Todo::Line(format!("fixup {}", fixup.trim())));
        }
    }
    run_rebase_todo(repo, base.as_deref(), &todo)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::test_util::*;
    use crate::i18n::has_msg;
    use std::fs;

    #[test]
    fn reword_commits() {
        let r = tmp_repo("reword");
        for i in 1..=3 {
            fs::write(r.join(format!("f{i}.txt")), format!("{i}\n")).unwrap();
            stage(&r, &[format!("f{i}.txt")]).unwrap();
            commit(&r, &format!("c{i}"), CommitOptions::default()).unwrap();
        }
        let subjects = |r: &Path| {
            log(r, &LogQuery { branches: vec!["HEAD".into()], ..Default::default() })
                .unwrap()
                .into_iter()
                .map(|c| c.subject)
                .collect::<Vec<_>>()
        };
        let tree = run_s(&r, &["rev-parse", "HEAD^{tree}"]).unwrap();
        // HEAD: amended in place, staged changes stay staged and out of the commit
        fs::write(r.join("f1.txt"), "staged\n").unwrap();
        stage(&r, &["f1.txt".into()]).unwrap();
        let head = run_s(&r, &["rev-parse", "HEAD"]).unwrap().trim().to_string();
        reword(&r, &head, "c3 new\n\n#7 body").unwrap();
        assert_eq!(subjects(&r), ["c3 new", "c2", "c1"]);
        assert_eq!(run_s(&r, &["log", "-1", "--format=%B"]).unwrap().trim_end(), "c3 new\n\n#7 body");
        assert_eq!(run_s(&r, &["rev-parse", "HEAD^{tree}"]).unwrap(), tree);
        assert!(status(&r).unwrap().files.iter().any(|f| f.path == "f1.txt" && f.index == 'M'));
        // older commit: rewritten by rebase, working tree changes survive
        let c1 = run_s(&r, &["rev-parse", "HEAD~2"]).unwrap().trim().to_string();
        reword(&r, &c1, "c1 new").unwrap();
        assert_eq!(subjects(&r), ["c3 new", "c2", "c1 new"]);
        assert_eq!(run_s(&r, &["rev-parse", "HEAD^{tree}"]).unwrap(), tree);
        assert_eq!(fs::read_to_string(r.join("f1.txt")).unwrap(), "staged\n");
        assert_eq!(status(&r).unwrap().state.kind, "");
        assert!(reword(&r, "HEAD", "  ").is_err());
    }

    #[test]
    fn squash_commits() {
        let r = tmp_repo("squash");
        let mut ids = Vec::new();
        for i in 1..=5 {
            fs::write(r.join(format!("f{i}.txt")), format!("{i}\n")).unwrap();
            stage(&r, &[format!("f{i}.txt")]).unwrap();
            commit(&r, &format!("c{i}"), CommitOptions::default()).unwrap();
            ids.push(run_s(&r, &["rev-parse", "HEAD"]).unwrap().trim().to_string());
        }
        let tree = |r: &Path| run_s(r, &["rev-parse", "HEAD^{tree}"]).unwrap();
        let subjects = |r: &Path| {
            log(r, &LogQuery { branches: vec!["HEAD".into()], ..Default::default() })
                .unwrap()
                .into_iter()
                .map(|c| c.subject)
                .collect::<Vec<_>>()
        };
        let before = tree(&r);
        // uncommitted changes survive (autostash)
        fs::write(r.join("f1.txt"), "dirty\n").unwrap();

        // not adjacent: c4 moves up into c2, c3 and c5 are replayed after it
        squash(&r, &[ids[3].clone(), ids[1].clone()], "c2+c4\n\n#123 body").unwrap();
        assert_eq!(subjects(&r), ["c5", "c3", "c2+c4", "c1"]);
        assert_eq!(tree(&r), before);
        assert_eq!(run_s(&r, &["log", "-1", "--format=%B", "HEAD~2"]).unwrap().trim_end(), "c2+c4\n\n#123 body");
        assert_eq!(fs::read_to_string(r.join("f1.txt")).unwrap(), "dirty\n");
        assert_eq!(status(&r).unwrap().state.kind, "");
        assert!(!git_dir(&r).unwrap().join("stashwick-rebase").exists());

        // including the root commit
        let h = |rev: &str| run_s(&r, &["rev-parse", rev]).unwrap().trim().to_string();
        squash(&r, &[h("HEAD~3"), h("HEAD~2")], "start").unwrap();
        assert_eq!(subjects(&r), ["c5", "c3", "start"]);
        assert_eq!(tree(&r), before);

        // refused: one commit, empty message, commit not on the branch, merge in the range
        assert!(squash(&r, &[h("HEAD")], "x").is_err());
        assert!(squash(&r, &[h("HEAD"), h("HEAD~1")], "  ").is_err());
        create_branch(&r, "side", "HEAD~1", true).unwrap();
        fs::write(r.join("side.txt"), "s\n").unwrap();
        stage(&r, &["side.txt".into()]).unwrap();
        commit(&r, "side", CommitOptions::default()).unwrap();
        let side = h("HEAD");
        checkout(&r, "main", CheckoutKind::Local).unwrap();
        assert!(has_msg(&squash(&r, &[side.clone(), h("HEAD")], "x").unwrap_err(), "rebase.notOnBranch"));
        merge(&r, "side", MergeMethod::Merge, "").unwrap();
        let e = squash(&r, &[h("HEAD~1"), h("HEAD~2")], "x").unwrap_err();
        assert!(has_msg(&e, "rebase.mergeNoSquash") || has_msg(&e, "rebase.mergeBetweenSquash"), "{e}");
        fs::remove_dir_all(&r).ok();
    }

    #[test]
    fn squash_conflict_then_continue() {
        let r = tmp_repo("squash-conflict");
        let mut ids = Vec::new();
        for (i, v) in ["a", "b", "c", "d"].iter().enumerate() {
            fs::write(r.join("f.txt"), format!("{v}\n")).unwrap();
            stage(&r, &["f.txt".into()]).unwrap();
            commit(&r, &format!("c{}", i + 1), CommitOptions::default()).unwrap();
            ids.push(run_s(&r, &["rev-parse", "HEAD"]).unwrap().trim().to_string());
        }
        // moving c4 (c->d) up to c2 (a->b) can't apply without c3
        assert!(squash(&r, &[ids[1].clone(), ids[3].clone()], "b and d").is_err());
        assert_eq!(status(&r).unwrap().state.kind, "rebasing");
        resolve_conflict(&r, "f.txt", "d\n").unwrap();
        sequencer(&r, SequencerOp::Rebase, SequencerAction::Continue).unwrap_or_else(|e| {
            // c3 (b->c) now conflicts too; keep "d"
            assert!(e.contains("onflict"), "{e}");
            resolve_conflict(&r, "f.txt", "d\n").unwrap();
            sequencer(&r, SequencerOp::Rebase, SequencerAction::Continue).unwrap()
        });
        assert_eq!(status(&r).unwrap().state.kind, "");
        // the pending exec still applied the new message (c3 became empty with "d" kept, so git dropped it)
        assert_eq!(run_s(&r, &["log", "--format=%s", "HEAD"]).unwrap(), "b and d\nc1\n");
        assert!(!git_dir(&r).unwrap().join("stashwick-rebase").exists());
        fs::remove_dir_all(&r).ok();
    }

    fn step(hash: &str, action: &str, message: Option<&str>) -> RebaseStep {
        RebaseStep { hash: hash.into(), action: action.parse().unwrap(), message: message.map(String::from) }
    }

    fn rebase_leftovers(r: &Path) -> bool {
        let gd = git_dir(r).unwrap();
        gd.join("stashwick-rebase").exists() || gd.join("rebase-merge").exists()
    }

    #[test]
    fn interactive_rebase_reorder_drop_reword() {
        let r = tmp_repo("irebase");
        commit_with(&r, &[("base.txt", "0\n")], "c0");
        let ids: Vec<String> = (1..=5).map(|i| commit_with(&r, &[(&format!("f{i}.txt"), &format!("{i}\n"))], &format!("c{i}"))).collect();
        // the plan: oldest first, with full messages
        let plan = rebase_plan(&r, &ids[0]).unwrap();
        assert_eq!(plan.iter().map(|c| c.hash.clone()).collect::<Vec<_>>(), ids);
        assert_eq!((plan[0].subject.as_str(), plan[0].message.as_str(), plan[0].author.as_str()), ("c1", "c1", "T"));
        assert_eq!(rebase_plan(&r, "HEAD").unwrap().len(), 1);
        // uncommitted changes survive (autostash)
        fs::write(r.join("f1.txt"), "dirty\n").unwrap();
        fs::write(r.join("untracked.txt"), "u\n").unwrap();

        let steps = [
            step(&ids[2], "pick", None),
            step(&ids[0], "reword", Some("c1 new\n\n#5 body\n")),
            step(&ids[1], "drop", None),
            step(&ids[4], "pick", Some("ignored: not reworded")),
            step(&ids[3], "pick", None),
        ];
        interactive_rebase(&r, &ids[0], &steps).unwrap();
        assert_eq!(subjects_of(&r), ["c4", "c5", "c1 new", "c3", "c0"]);
        assert_eq!(run_s(&r, &["log", "-1", "--format=%B", "HEAD~2"]).unwrap().trim_end(), "c1 new\n\n#5 body");
        assert!(run(&r, &["cat-file", "-e", "HEAD:f2.txt"]).is_err(), "c2 was dropped");
        assert_eq!(fs::read_to_string(r.join("f1.txt")).unwrap(), "dirty\n");
        assert!(r.join("untracked.txt").exists());
        assert_eq!(status(&r).unwrap().state.kind, "");
        assert!(!rebase_leftovers(&r));

        // from the root commit (--root): c0 moves to the top
        let all = rebase_plan(&r, run_s(&r, &["rev-list", "--max-parents=0", "HEAD"]).unwrap().trim()).unwrap();
        assert_eq!(all.len(), 5);
        let mut steps: Vec<RebaseStep> = all.iter().skip(1).map(|c| step(&c.hash, "pick", None)).collect();
        steps.push(step(&all[0].hash, "pick", None));
        interactive_rebase(&r, &all[0].hash, &steps).unwrap();
        assert_eq!(subjects_of(&r), ["c0", "c4", "c5", "c1 new", "c3"]);
        assert_eq!(fs::read_to_string(r.join("f1.txt")).unwrap(), "dirty\n");
        fs::remove_dir_all(&r).ok();
    }

    #[test]
    fn interactive_rebase_squash_and_fixup() {
        let r = tmp_repo("irebase-squash");
        commit_with(&r, &[("base.txt", "0\n")], "c0");
        let ids: Vec<String> =
            (1..=5).map(|i| commit_with(&r, &[(&format!("f{i}.txt"), &format!("{i}\n"))], &format!("c{i}\n\nbody {i}"))).collect();
        let tree = run_s(&r, &["rev-parse", "HEAD^{tree}"]).unwrap();
        let steps = [
            step(&ids[0], "pick", Some("c1 + c2\n\nbody 1\n\nbody 2")),
            step(&ids[1], "squash", None),
            step(&ids[2], "reword", Some("c3 + c4 fixed")),
            step(&ids[3], "fixup", None),
            step(&ids[4], "fixup", None),
        ];
        interactive_rebase(&r, &ids[0], &steps).unwrap();
        assert_eq!(subjects_of(&r), ["c3 + c4 fixed", "c1 + c2", "c0"]);
        assert_eq!(run_s(&r, &["log", "-1", "--format=%B", "HEAD~1"]).unwrap().trim_end(), "c1 + c2\n\nbody 1\n\nbody 2");
        assert_eq!(run_s(&r, &["log", "-1", "--format=%B", "HEAD"]).unwrap().trim_end(), "c3 + c4 fixed");
        assert_eq!(run_s(&r, &["rev-parse", "HEAD^{tree}"]).unwrap(), tree);
        assert!(!rebase_leftovers(&r));

        // fixup only: the first commit keeps its message
        let h = |rev: &str| run_s(&r, &["rev-parse", rev]).unwrap().trim().to_string();
        let (a, b) = (h("HEAD~1"), h("HEAD"));
        interactive_rebase(&r, &a, &[step(&a, "pick", None), step(&b, "fixup", None)]).unwrap();
        assert_eq!(subjects_of(&r), ["c1 + c2", "c0"]);
        assert_eq!(run_s(&r, &["rev-parse", "HEAD^{tree}"]).unwrap(), tree);
        fs::remove_dir_all(&r).ok();
    }

    #[test]
    fn interactive_rebase_edit_stops_then_continue() {
        let r = tmp_repo("irebase-edit");
        commit_with(&r, &[("base.txt", "0\n")], "c0");
        let ids: Vec<String> = (1..=3).map(|i| commit_with(&r, &[(&format!("f{i}.txt"), &format!("{i}\n"))], &format!("c{i}"))).collect();
        // a squash after the edited commit still gets its message once the rebase goes on
        let steps = [step(&ids[0], "edit", Some("c1 and c3")), step(&ids[2], "squash", None), step(&ids[1], "pick", None)];
        let out = interactive_rebase(&r, &ids[0], &steps).unwrap();
        assert!(out.contains("Stopped"), "{out}");
        let st = status(&r).unwrap().state;
        assert_eq!(st.kind, "rebasing");
        assert!(has_msg(st.detail.as_deref().unwrap_or(""), "repo.rebasingStepEdit"), "{:?}", st.detail);
        assert_eq!(subjects_of(&r), ["c1", "c0"]);
        // amend the stopped commit, then continue
        fs::write(r.join("f1.txt"), "1 edited\n").unwrap();
        stage(&r, &["f1.txt".into()]).unwrap();
        sequencer(&r, SequencerOp::Rebase, SequencerAction::Continue).unwrap();
        assert_eq!(status(&r).unwrap().state.kind, "");
        assert_eq!(subjects_of(&r), ["c2", "c1 and c3", "c0"]);
        assert_eq!(run_s(&r, &["show", "HEAD~1:f1.txt"]).unwrap(), "1 edited\n");
        assert_eq!(run_s(&r, &["show", "HEAD~1:f3.txt"]).unwrap(), "3\n");
        assert!(!rebase_leftovers(&r));
        fs::remove_dir_all(&r).ok();
    }

    #[test]
    fn interactive_rebase_conflict_stops_then_abort() {
        let r = tmp_repo("irebase-conflict");
        commit_with(&r, &[("f.txt", "a\n")], "c0");
        let ids: Vec<String> = ["b", "c", "d"]
            .iter()
            .enumerate()
            .map(|(i, v)| commit_with(&r, &[("f.txt", &format!("{v}\n"))], &format!("c{}", i + 1)))
            .collect();
        let head = ids[2].clone();
        fs::write(r.join("dirty.txt"), "x\n").unwrap();
        stage(&r, &["dirty.txt".into()]).unwrap();
        // c3 (c -> d) can't apply before c2 (b -> c)
        let steps = [step(&ids[0], "pick", None), step(&ids[2], "reword", Some("c3 first")), step(&ids[1], "pick", None)];
        assert!(interactive_rebase(&r, &ids[0], &steps).is_err());
        let st = status(&r).unwrap();
        assert_eq!(st.state.kind, "rebasing");
        assert!(st.files.iter().any(|f| f.path == "f.txt" && f.conflict), "{:?}", st.files);
        // the pending message is kept with the rebase state
        assert!(git_dir(&r).unwrap().join("rebase-merge/stashwick/msg-1").exists());
        sequencer(&r, SequencerOp::Rebase, SequencerAction::Abort).unwrap();
        assert_eq!(status(&r).unwrap().state.kind, "");
        assert_eq!(run_s(&r, &["rev-parse", "HEAD"]).unwrap().trim(), head);
        assert_eq!(fs::read_to_string(r.join("dirty.txt")).unwrap(), "x\n");
        assert!(!rebase_leftovers(&r));
        fs::remove_dir_all(&r).ok();
    }

    #[test]
    fn interactive_rebase_rejects_bad_plans() {
        let r = tmp_repo("irebase-bad");
        commit_with(&r, &[("base.txt", "0\n")], "c0");
        let ids: Vec<String> = (1..=3).map(|i| commit_with(&r, &[(&format!("f{i}.txt"), &format!("{i}\n"))], &format!("c{i}"))).collect();
        let head = ids[2].clone();
        let all = |a: [&str; 3]| ids.iter().zip(a).map(|(h, a)| step(h, a, None)).collect::<Vec<_>>();
        let err = |from: &str, steps: &[RebaseStep]| interactive_rebase(&r, from, steps).unwrap_err();
        // option-like hashes
        assert!(err("--root", &all(["pick"; 3])) == msg!("git.badCommit", value = "--root"));
        assert!(rebase_plan(&r, "--all").is_err());
        let mut s = all(["pick"; 3]);
        s[1].hash = "--exec=touch pwned".into();
        assert!(err(&ids[0], &s) == msg!("git.badCommit", value = "--exec=touch pwned"));
        // nothing before a squash / fixup, all dropped, empty or missing messages, unknown action
        assert!(has_msg(&err(&ids[0], &all(["squash", "pick", "pick"])), "rebase.squashFirst"));
        assert!(has_msg(&err(&ids[0], &all(["drop", "fixup", "pick"])), "rebase.fixupFirst"));
        assert!(err(&ids[0], &all(["drop"; 3])) == msg!("rebase.allDropped"));
        assert!(has_msg(&err(&ids[0], &all(["reword", "pick", "pick"])), "rebase.emptyMessageOf"));
        assert!(has_msg(&err(&ids[0], &all(["pick", "squash", "pick"])), "rebase.emptyMessageOf"));
        // an unknown action is refused when the command's arguments are read
        assert!(serde_json::from_str::<RebaseStep>(r#"{"hash":"x","action":"exec"}"#).is_err());
        // the list must name each commit in the range exactly once
        assert!(err(&ids[0], &all(["pick"; 3])[..2]) == msg!("rebase.branchChanged"));
        let mut dup = all(["pick"; 3]);
        dup[2].hash = ids[0].clone();
        assert!(err(&ids[0], &dup) == msg!("rebase.branchChanged"));
        assert!(err(&ids[1], &all(["pick"; 3])) == msg!("rebase.branchChanged"));
        // merges in the range are refused
        create_branch(&r, "side", &ids[1], true).unwrap();
        commit_with(&r, &[("side.txt", "s\n")], "side");
        checkout(&r, "main", CheckoutKind::Local).unwrap();
        merge(&r, "side", MergeMethod::Merge, "").unwrap();
        let e = rebase_plan(&r, &ids[0]).unwrap_err();
        assert!(has_msg(&e, "rebase.mergeNoRebase") || has_msg(&e, "rebase.mergeBetweenRebase"), "{e}");
        assert!(has_msg(&rebase_plan(&r, "HEAD").unwrap_err(), "rebase.mergeNoRebase"));
        sh(&r, &["reset", "-q", "--hard", &head]);
        assert_eq!(run_s(&r, &["rev-parse", "HEAD"]).unwrap().trim(), head);
        assert_eq!(status(&r).unwrap().state.kind, "");
        assert!(!rebase_leftovers(&r));
        fs::remove_dir_all(&r).ok();
    }

    #[test]
    fn undo_last_commit() {
        let r = tmp_repo("undo");
        let c1 = commit_with(&r, &[("a.txt", "a\n")], "c1");
        assert!(undo_commit(&r, &c1).unwrap_err() == msg!("rebase.undoRoot"));
        let c2 = commit_with(&r, &[("b.txt", "b\n")], "c2");
        assert!(has_msg(&undo_commit(&r, &c1).unwrap_err(), "rebase.notHead"));
        undo_commit(&r, &c2).unwrap();
        assert_eq!(subjects_of(&r), ["c1"]);
        // the commit's changes are staged again
        assert!(status(&r).unwrap().files.iter().any(|f| f.path == "b.txt" && f.index == 'A'));
        // merge commits are refused
        commit(&r, "c2", CommitOptions::default()).unwrap();
        create_branch(&r, "side", &c1, true).unwrap();
        commit_with(&r, &[("s.txt", "s\n")], "side");
        checkout(&r, "main", CheckoutKind::Local).unwrap();
        sh(&r, &["merge", "-q", "--no-ff", "--no-edit", "side"]);
        assert!(has_msg(&undo_commit(&r, "HEAD").unwrap_err(), "rebase.undoMerge"));
        fs::remove_dir_all(&r).ok();
    }

    #[test]
    fn fixup_commits() {
        let r = tmp_repo("fixup");
        let ids: Vec<String> = (1..=3).map(|i| commit_with(&r, &[(&format!("f{i}.txt"), &format!("{i}\n"))], &format!("c{i}"))).collect();
        let show = |rev: &str, path: &str| run_s(&r, &["show", &format!("{rev}:{path}")]).unwrap();
        assert!(fixup_commit(&r, &ids[0]).unwrap_err() == msg!("rebase.nothingStaged"));

        // an older commit: the staged change goes into it, the unstaged one survives
        fs::write(r.join("f1.txt"), "1 fixed\n").unwrap();
        stage(&r, &["f1.txt".into()]).unwrap();
        fs::write(r.join("f2.txt"), "dirty\n").unwrap();
        fixup_commit(&r, &ids[0]).unwrap();
        assert_eq!(subjects_of(&r), ["c3", "c2", "c1"]);
        assert_eq!(show("HEAD~2", "f1.txt"), "1 fixed\n");
        assert_eq!(fs::read_to_string(r.join("f2.txt")).unwrap(), "dirty\n");
        assert_eq!(status(&r).unwrap().state.kind, "");
        assert!(!rebase_leftovers(&r));

        // HEAD: amended, message kept
        fs::write(r.join("f3.txt"), "3 fixed\n").unwrap();
        stage(&r, &["f3.txt".into()]).unwrap();
        fixup_commit(&r, "HEAD").unwrap();
        assert_eq!(subjects_of(&r), ["c3", "c2", "c1"]);
        assert_eq!(show("HEAD", "f3.txt"), "3 fixed\n");

        // a commit not on the branch (made, then reset away) is refused and nothing is committed
        sh(&r, &["commit", "-q", "--allow-empty", "-m", "x"]);
        let x = run_s(&r, &["rev-parse", "HEAD"]).unwrap().trim().to_string();
        sh(&r, &["reset", "-q", "--soft", "HEAD~1"]);
        stage(&r, &["f2.txt".into()]).unwrap();
        assert!(has_msg(&fixup_commit(&r, &x).unwrap_err(), "rebase.notOnBranch"));
        assert_eq!(subjects_of(&r), ["c3", "c2", "c1"]);

        // a conflict (f2.txt doesn't exist yet in c1), then Abort: the branch is as it was, the change is kept
        let head = run_s(&r, &["rev-parse", "HEAD"]).unwrap();
        let c1 = run_s(&r, &["rev-parse", "HEAD~2"]).unwrap();
        assert!(fixup_commit(&r, c1.trim()).is_err());
        assert_eq!(status(&r).unwrap().state.kind, "rebasing");
        sequencer(&r, SequencerOp::Rebase, SequencerAction::Abort).unwrap();
        assert_eq!(run_s(&r, &["rev-parse", "HEAD"]).unwrap(), head);
        assert_eq!(fs::read_to_string(r.join("f2.txt")).unwrap(), "dirty\n");
        assert!(!rebase_leftovers(&r));
        fs::remove_dir_all(&r).ok();
    }
}
