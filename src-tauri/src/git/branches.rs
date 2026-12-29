//! Branches and tags: list, check out, create, delete, merge, rebase, reset.

use super::base::{base_ref, default_branches};
use super::cache::Recent;
use super::finish::{Squashed, end_pending_squash, squash_merge};
use super::protect::{ensure_rebase_keeps_protected, protected_names};
use super::remote::{split_remote, split_remote_ref};
use super::repo::{commit_parents, current_branch, has_branch, has_conflicts, nothing_staged, run_checkout};
use super::*;

str_enum!(
    /// A branch list entry: `Stash` is refs/stash (the latest stash; the frontend only keeps its hash).
    #[derive(Default)]
    BranchKind { #[default] Local = "local", Remote = "remote", Tag = "tag", Stash = "stash" }
);

str_enum!(
    /// What checkout is given: a local or remote branch, a tag or any commit (the last two detach).
    #[derive(Default)]
    CheckoutKind { #[default] Local = "local", Remote = "remote", Tag = "tag", Commit = "commit" }
);
str_enum!(
    /// A local branch, or a remote-tracking one (delete it on the server, pull it into the current one).
    #[derive(Default)]
    BranchScope { #[default] Local = "local", Remote = "remote" }
);
str_enum!(#[derive(Default)] ResetMode { #[default] Mixed = "mixed", Soft = "soft", Keep = "keep", Hard = "hard" });
str_enum!(
    /// What the banner continues, skips or aborts.
    #[derive(Default)]
    SequencerOp { #[default] Merge = "merge", Rebase = "rebase", CherryPick = "cherry-pick", Revert = "revert" }
);
str_enum!(#[derive(Default)] SequencerAction { #[default] Continue = "continue", Abort = "abort", Skip = "skip" });

#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct BranchInfo {
    pub name: String,
    pub full: String,
    pub kind: BranchKind,
    pub hash: String,
    pub upstream: Option<String>,
    /// a remote-tracking branch's remote (names may contain '/', so don't split `name` at the first one)
    pub remote: Option<String>,
    pub ahead: i64,
    pub behind: i64,
    pub gone: bool,
    pub current: bool,
    /// the creator date: the tagger's for an annotated tag, else the commit's
    pub time: i64,
    /// Path of the worktree that has this branch checked out (local branches only).
    pub worktree: Option<String>,
    /// tags only: an annotated tag (vs a lightweight one)
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(test, ts(as = "Option<bool>", optional))]
    pub annotated: bool,
    /// tags only: subject of the tag message (annotated) or of the commit (lightweight)
    #[serde(skip_serializing_if = "String::is_empty")]
    #[cfg_attr(test, ts(as = "Option<String>", optional))]
    pub subject: String,
    /// remote branches only: a protected branch (a remote's main, master or default branch, or the
    /// chosen base branch, see protect.rs), which can't be deleted, force-pushed or have its commits rewritten
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(test, ts(as = "Option<bool>", optional))]
    pub protected: bool,
    /// the base branch work is compared with and merged into (the chosen one, else the automatic
    /// one: see base.rs base_ref), marked in the branch tree
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(test, ts(as = "Option<bool>", optional))]
    pub base: bool,
    /// local branches only: the remote base branch's own local branch (origin/main → main), whether
    /// or not it tracks it; as base.rs local_base, without its MAIN_BRANCH_NAMES fallback
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(test, ts(as = "Option<bool>", optional))]
    pub base_local: bool,
}

/// for-each-ref's format for the branch list: full name, commit, upstream (short, full), `*` on the
/// current branch, creator date, worktree, object type, and a tag's subject.
const BRANCH_FORMAT: &str = "--format=%(refname)%1f%(if)%(*objectname)%(then)%(*objectname)%(else)%(objectname)%(end)%1f%(upstream:short)%1f%(upstream)%1f%(HEAD)%1f%(creatordate:unix)%1f%(worktreepath)%1f%(objecttype)%1f%(if:equals=refs/tags)%(refname:rstrip=-2)%(then)%(contents:subject)%(end)";
const BRANCH_FIELDS: usize = 9;

/// The tags' entries by repository, with the tag list (names and ids) they were read for: the
/// branches are read again on every ref move, and each tag's date and subject mean reading its
/// tag object, thousands of them in some repositories, while the tags themselves rarely change.
static TAGS: Mutex<Recent<PathBuf, (String, Vec<BranchInfo>)>> = Mutex::new(Recent::new(8));

fn tags(repo: &Path) -> R<Vec<BranchInfo>> {
    // only the refs themselves, no objects read
    let list = run_s(repo, &["for-each-ref", "--format=%(refname) %(objectname)", "refs/tags"])?;
    if let Some((_, t)) = lock(&TAGS).get(&repo.to_path_buf()).filter(|(l, _)| *l == list) {
        return Ok(t.clone());
    }
    let t = parse_branches(&run_s(repo, &["for-each-ref", BRANCH_FORMAT, "refs/tags"])?, &[]);
    lock(&TAGS).put(repo.to_path_buf(), (list, t.clone()));
    Ok(t)
}

/// Ahead/behind by repository, branch tip and upstream tip: `%(upstream:track)` walks the history
/// of every local branch, and the branches are read again on every ref move (a fetch, a commit),
/// which leaves most pairs as they were.
type TrackKey = (PathBuf, String, String);
static TRACK: LazyLock<Mutex<HashMap<TrackKey, (i64, i64)>>> = LazyLock::new(Default::default);
const TRACK_KEPT: usize = 4096;

/// Fill in the local branches' ahead/behind and gone. `raw`: their for-each-ref lines in
/// BRANCH_FORMAT, which has the upstream's full name. Only pairs not seen before are asked of git,
/// in one call.
fn fill_tracking(repo: &Path, raw: &str, out: &mut [BranchInfo]) -> R<()> {
    let tips: HashMap<&str, &str> = out.iter().map(|b| (b.full.as_str(), b.hash.as_str())).collect();
    let mut found: HashMap<String, (i64, i64, bool)> = HashMap::new();
    let mut ask: Vec<(String, Option<TrackKey>)> = Vec::new();
    for l in raw.lines() {
        let Some([full, hash, _, up, ..]) = fields::<BRANCH_FIELDS>(l) else { continue };
        if up.is_empty() || !full.starts_with("refs/heads/") {
            continue;
        }
        // an upstream outside the refs listed (or gone): git says which
        let Some(up_hash) = tips.get(up) else {
            ask.push((full.to_string(), None));
            continue;
        };
        let key = (repo.to_path_buf(), hash.to_string(), up_hash.to_string());
        match lock(&TRACK).get(&key) {
            Some(&(a, b)) => {
                found.insert(full.to_string(), (a, b, false));
            }
            None => ask.push((full.to_string(), Some(key))),
        }
    }
    if !ask.is_empty() {
        let mut args = vec!["for-each-ref", "--format=%(refname)%1f%(upstream:track,nobracket)"];
        args.extend(ask.iter().map(|(r, _)| r.as_str()));
        let answer = run_s(repo, &args)?;
        let keys: HashMap<&str, &Option<TrackKey>> = ask.iter().map(|(r, k)| (r.as_str(), k)).collect();
        let mut kept = lock(&TRACK);
        if kept.len() > TRACK_KEPT {
            kept.clear();
        }
        for l in answer.lines() {
            let Some([full, track]) = fields(l) else { continue };
            let (ahead, behind) = parse_track(track);
            if let Some(Some(k)) = keys.get(full) {
                kept.insert(k.clone(), (ahead, behind));
            }
            found.insert(full.to_string(), (ahead, behind, track == "gone"));
        }
    }
    for b in out.iter_mut() {
        if let Some(&(a, bh, gone)) = found.get(&b.full) {
            (b.ahead, b.behind, b.gone) = (a, bh, gone);
        }
    }
    Ok(())
}

/// `ahead 2, behind 1` (from `%(upstream:track,nobracket)`) as (2, 1).
pub(super) fn parse_track(t: &str) -> (i64, i64) {
    let (mut ahead, mut behind) = (0, 0);
    for p in t.split(", ") {
        if let Some(a) = p.strip_prefix("ahead ") {
            ahead = a.parse().unwrap_or(0);
        } else if let Some(b) = p.strip_prefix("behind ") {
            behind = b.parse().unwrap_or(0);
        }
    }
    (ahead, behind)
}

pub fn branches(repo: &Path) -> R<Vec<BranchInfo>> {
    let raw = run_s(repo, &["for-each-ref", BRANCH_FORMAT, "refs/heads", "refs/remotes", "refs/stash"])?;
    let remotes = if raw.lines().any(|l| l.starts_with("refs/remotes/")) { remote_names(repo)? } else { Vec::new() };
    let mut out = parse_branches(&raw, &remotes);
    fill_tracking(repo, &raw, &mut out)?;
    if !remotes.is_empty() {
        let protected = protected_names(&default_branches(repo), &remotes);
        for b in out.iter_mut().filter(|b| b.kind == BranchKind::Remote) {
            b.protected = protected.contains(&b.full);
        }
    }
    if let Some(base) = base_ref(repo) {
        out.iter_mut().filter(|b| b.full == base).for_each(|b| b.base = true);
        let own_local = out.iter().find(|b| b.base && b.kind == BranchKind::Remote).and_then(|b| {
            let remote = b.remote.as_deref()?;
            Some(b.name.strip_prefix(remote)?.strip_prefix('/')?.to_string())
        });
        if let Some(own_local) = own_local {
            out.iter_mut().filter(|b| b.kind == BranchKind::Local && b.name == own_local).for_each(|b| b.base_local = true);
        }
    }
    out.extend(tags(repo)?);
    // newest first, like for-each-ref --sort=-creatordate (ties by name)
    out.sort_by(|a, b| b.time.cmp(&a.time).then_with(|| a.full.cmp(&b.full)));
    Ok(out)
}

/// for-each-ref lines in BRANCH_FORMAT; `remotes`: the remote names, to split remote branches.
fn parse_branches(raw: &str, remotes: &[String]) -> Vec<BranchInfo> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let Some([full, hash, upstream, _, head, time, worktree, object_type, subject]) = fields::<BRANCH_FIELDS>(line) else {
            continue;
        };
        let (kind, name) = if let Some(n) = full.strip_prefix("refs/heads/") {
            (BranchKind::Local, n)
        } else if let Some(n) = full.strip_prefix("refs/remotes/") {
            if n.ends_with("/HEAD") {
                continue;
            }
            (BranchKind::Remote, n)
        } else if let Some(n) = full.strip_prefix("refs/tags/") {
            (BranchKind::Tag, n)
        } else if full == "refs/stash" {
            (BranchKind::Stash, "stash")
        } else {
            continue;
        };
        // ahead, behind and gone: fill_tracking
        out.push(BranchInfo {
            name: name.into(),
            full: full.into(),
            kind,
            hash: hash.into(),
            upstream: (!upstream.is_empty()).then(|| upstream.into()),
            remote: if kind == BranchKind::Remote { split_remote(remotes, name).map(|(r, _)| r.to_string()) } else { None },
            ahead: 0,
            behind: 0,
            gone: false,
            current: head == "*",
            time: time.parse().unwrap_or(0),
            worktree: (!worktree.is_empty()).then(|| worktree.into()),
            annotated: kind == BranchKind::Tag && object_type == "tag",
            subject: subject.into(),
            protected: false,  // branches()
            base: false,       // branches()
            base_local: false, // branches()
        });
    }
    out
}

/// The names of the configured remotes (remote_list has their URLs too).
pub fn remote_names(repo: &Path) -> R<Vec<String>> {
    Ok(run_s(repo, &["remote"])?.lines().map(String::from).filter(|s| !s.is_empty()).collect())
}

/// Check out `name`: a remote branch through its local branch (created to track it if missing),
/// a tag or commit detached. A failing post-checkout hook doesn't undo it (see run_checkout).
pub fn checkout(repo: &Path, name: &str, kind: CheckoutKind) -> R<String> {
    not_option("branch", name)?;
    let local;
    let args: &[&str] = match kind {
        CheckoutKind::Remote => {
            local = split_remote_ref(repo, name)?.1;
            // `origin/--x` passes the check above; its branch half becomes an argument of its own
            not_option("branch", &local)?;
            if has_branch(repo, &local) { &["checkout", &local] } else { &["checkout", "-b", &local, "--track", name] }
        }
        CheckoutKind::Tag | CheckoutKind::Commit => &["checkout", "--detach", name],
        CheckoutKind::Local => &["checkout", name],
    };
    run_checkout(repo, || run_op(repo, args))
}

/// What checkout_carry did with the uncommitted changes.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct CarryOutcome {
    /// git's output, with the message of a failed `stash pop`
    pub output: String,
    /// the changes came back with conflicts, marked in the files (the stash is kept)
    pub conflicts: bool,
    /// only some of the changes came back, without conflicts: git stopped part-way, for example at
    /// an untracked file that the new branch has too (the stash is kept, `error` says where)
    pub partial: bool,
    /// the changes are (still) in the stash: asked for, or not all of them could be put back
    /// (`error` says why)
    pub stashed: bool,
    /// git's message when the changes couldn't (all) be put back
    #[cfg_attr(test, ts(optional = nullable))]
    pub error: Option<String>,
}

/// Check out `name` when git refused it because uncommitted changes would be overwritten (IntelliJ's
/// smart checkout): stash the changes (untracked files too), check out, and with `carry` put the
/// changes back on the new branch (`git stash pop`, staged changes staged again where possible).
/// Without `carry` they stay in the stash. If the checkout still fails, the changes are put back
/// where they were and its error returned.
pub fn checkout_carry(repo: &Path, name: &str, kind: CheckoutKind, carry: bool) -> R<CarryOutcome> {
    not_option("branch", name)?;
    let top = || run_s(repo, &["rev-parse", "-q", "--verify", "refs/stash"]).unwrap_or_default();
    let before = top();
    let current = current_branch(repo).unwrap_or_else(|| "HEAD".into());
    let message = format!("Stashwick: changes on {current} before checking out {name}");
    let mut output = stash_push(repo, &message, true)?;
    let stashed = top() != before;
    let out = match checkout(repo, name, kind) {
        Ok(o) => o,
        Err(e) => {
            if stashed {
                // back as they were: the checkout changed nothing
                if let Err(p) = run_op(repo, &["stash", "pop", "--index"]) {
                    return Err(join_output(&[e, p]));
                }
            }
            return Err(e);
        }
    };
    output = join_output(&[output, out]);
    if !stashed || !carry {
        return Ok(CarryOutcome { output, conflicts: false, partial: false, stashed, error: None });
    }
    // What a failed pop left behind decides what comes next, and git's exit code doesn't say: the
    // work tree is clean here (everything was stashed), so any change to it is the pop's doing.
    let state = || run(repo, &["status", "--porcelain", "-z"]).ok();
    let clean = state();
    let popped = run_op(repo, &["stash", "pop", "--index"]).or_else(|e| {
        // --index fails without touching anything when the staged changes don't apply to the new
        // branch's index ("conflicts in index. Try without --index."): put the changes back
        // unstaged instead. When it did restore something (the tracked changes, then it stopped at
        // an untracked file the branch has too), a second pop would only fail on what is already
        // back and hide the real reason.
        if clean.is_some() && state() == clean && top() != before { run_op(repo, &["stash", "pop"]) } else { Err(e) }
    });
    match popped {
        Ok(o) => Ok(CarryOutcome { output: join_output(&[output, o]), conflicts: false, partial: false, stashed: false, error: None }),
        Err(e) => {
            let conflicts = has_conflicts(repo).unwrap_or(false);
            let partial = !conflicts && clean.as_ref().zip(state()).is_some_and(|(c, now)| *c != now);
            Ok(CarryOutcome { output: join_output(&[&output, &e]), conflicts, partial, stashed: top() != before, error: Some(e) })
        }
    }
}

/// `--no-track` for a new branch `name` that starts at a remote branch of another name. By default
/// git makes that one its upstream, and a push of `feat` made from `origin/main` then goes to `main`
/// (push_target). Without an upstream, the first push publishes `feat`. From any other start, and for
/// a remote branch of the same name, git's own default and settings decide.
pub(super) fn no_track(repo: &Path, name: &str, start: &str) -> Option<&'static str> {
    let full = run_s(repo, &["rev-parse", "-q", "--verify", "--symbolic-full-name", start]).ok()?;
    let (_, branch) = split_remote_ref(repo, full.trim().strip_prefix("refs/remotes/")?).ok()?;
    (branch != name).then_some("--no-track")
}

/// Create branch `name` at `start` (empty: HEAD); see no_track for its upstream.
pub fn create_branch(repo: &Path, name: &str, start: &str, do_checkout: bool) -> R<String> {
    not_option("branch name", name)?;
    let start = if start.is_empty() { "HEAD" } else { not_option("start point", start)? };
    let mut args = if do_checkout { vec!["checkout"] } else { vec!["branch"] };
    args.extend(no_track(repo, name, start));
    if do_checkout {
        args.extend(["-b", name, start]);
        return run_checkout(repo, || run_op(repo, &args));
    }
    args.extend([name, start]);
    run_op(repo, &args)
}

pub fn delete_branch(repo: &Path, name: &str, kind: BranchScope, force: bool) -> R<String> {
    match kind {
        BranchScope::Remote => {
            let rs = remote_names(repo)?;
            if protected_names(&default_branches(repo), &rs).contains(&format!("refs/remotes/{name}")) {
                return Err(msg!("protect.delete", branch = name));
            }
            let (r, b) = split_remote(&rs, name).ok_or_else(|| msg!("branches.notRemote", name = name))?;
            run_op(repo, &["push", not_option("remote", r)?, "--delete", &format!("refs/heads/{b}")])
        }
        BranchScope::Local => run_op(repo, &["branch", if force { "-D" } else { "-d" }, "--", name]),
    }
}

pub fn delete_tag(repo: &Path, name: &str) -> R<String> {
    run_op(repo, &["tag", "-d", "--", name])
}

pub fn rename_branch(repo: &Path, old: &str, new: &str) -> R<String> {
    run_op(repo, &["branch", "-m", "--", old, not_option("branch name", new)?])
}

str_enum!(
    /// How Merge brings a branch into the current one.
    #[derive(Default)]
    MergeMethod {
        /// fast-forward when possible, else a merge commit (git's default)
        #[default]
        Merge = "merge",
        /// always a merge commit (`--no-ff`)
        NoFf = "no-ff",
        /// all its changes as one new commit (`--squash`, then a commit with the given message)
        Squash = "squash",
    }
);

/// Merge `rev` into the current branch with `method`. `message`: the squash commit's message.
/// A squash that stops (conflicts, or a commit hook refusing) is left as Finish Worktree leaves
/// one: the banner shows it as a merge, Continue commits it with `message`, Abort resets it.
pub fn merge(repo: &Path, rev: &str, method: MergeMethod, message: &str) -> R<String> {
    let rev = not_option("revision", rev)?;
    match method {
        MergeMethod::Merge => run_op(repo, &["merge", "--no-edit", rev]),
        MergeMethod::NoFf => run_op(repo, &["merge", "--no-edit", "--no-ff", rev]),
        MergeMethod::Squash => {
            // everything staged afterwards is taken as the squash: nothing else may be staged, nor
            // another operation stopped (its conflicts would look like the squash's, its message lost)
            super::rebase::ensure_idle(repo)?;
            if !nothing_staged(repo)? {
                return Err(msg!("branches.squashStaged"));
            }
            let current = current_branch(repo).unwrap_or_else(|| "HEAD".into());
            let run = |args: &[&str], input: Option<&str>| run_op_in(repo, args, input.map(|s| s.as_bytes().to_vec()));
            match squash_merge(repo, rev, &current, message, run)? {
                Squashed::Committed(out) | Squashed::Empty(out) => Ok(out),
                Squashed::Stopped(e) | Squashed::Failed(e) => Err(e),
            }
        }
    }
}

pub fn rebase(repo: &Path, onto: &str) -> R<String> {
    ensure_rebase_keeps_protected(repo, onto)?;
    run_op(repo, &["rebase", onto])
}

/// The comment prefix git writes its `Conflicts:` block with: core.commentString / core.commentChar
/// (the last one set wins, as in git), else `#`. `auto` only matters in an editor; the block gets `#`.
fn comment_prefix(repo: &Path) -> String {
    let set = run_s(repo, &["config", "--get-regexp", r"^core\.comment(char|string)$"]).unwrap_or_default();
    match set.lines().last().and_then(|l| l.split_once(' ')).map(|(_, v)| v) {
        Some(v) if !v.is_empty() && v != "auto" => v.to_string(),
        _ => "#".to_string(),
    }
}

/// `msg` (a MERGE_MSG) without the block git appends when a merge or pick stops on conflicts:
/// `# Conflicts:` and one `#\t<path>` line per file, at the very end. Nothing else is taken out:
/// other lines that start with the comment prefix (`#123 fix…`) are the message's own.
fn without_conflicts_block<'a>(msg: &'a [u8], comment: &str) -> &'a [u8] {
    let head = format!("{comment} Conflicts:\n").into_bytes();
    let path = format!("{comment}\t").into_bytes();
    let (mut at, mut cut) = (0, None);
    for line in msg.split_inclusive(|b| *b == b'\n') {
        if line == head {
            cut = Some(at);
        } else if !line.starts_with(&path) {
            cut = None;
        }
        at += line.len();
    }
    &msg[..cut.unwrap_or(msg.len())]
}

/// Commit a resolved merge or cherry-pick with the message git prepared (MERGE_MSG), as written
/// except for the trailing `# Conflicts:` block. git's own ways both get it wrong without an
/// editor: `commit --no-edit` keeps that block in the message, and `cherry-pick --continue` takes
/// every line that starts with `#` out of it, the commit's own lines too. A commit made while
/// CHERRY_PICK_HEAD is there keeps the picked commit's author and date. None: no MERGE_MSG.
fn commit_prepared(repo: &Path, git_dir: &Path) -> Option<R<String>> {
    let msg = std::fs::read(git_dir.join("MERGE_MSG")).ok()?;
    let msg = without_conflicts_block(&msg, &comment_prefix(repo)).to_vec();
    Some(run_op_in(repo, &["commit", "--cleanup=whitespace", "-F", "-"], Some(msg)))
}

/// op: merge | rebase | cherry-pick | revert ; action: continue | abort | skip
pub fn sequencer(repo: &Path, op: SequencerOp, action: SequencerAction) -> R<String> {
    if op == SequencerOp::Merge {
        if let Some(res) = end_pending_squash(repo, action)? {
            return res;
        }
        return match action {
            SequencerAction::Abort => run_op(repo, &["merge", "--abort"]),
            SequencerAction::Continue => commit_prepared(repo, &git_dir(repo)?).unwrap_or_else(|| run_op(repo, &["commit", "--no-edit"])),
            SequencerAction::Skip => Err(msg!("branches.mergeNoSkip")),
        };
    }
    // `revert --continue` and `rebase --continue` already give the right message.
    if op == SequencerOp::CherryPick && action == SequencerAction::Continue {
        let gd = git_dir(repo)?;
        // the stopped pick is not committed yet (the user may have committed it in a terminal)
        if gd.join("CHERRY_PICK_HEAD").exists()
            && let Some(res) = commit_prepared(repo, &gd)
        {
            let out = res?;
            // more commits to pick: git removed its sequencer state if that was the last one
            if !gd.join("sequencer/todo").exists() {
                return Ok(out);
            }
            let rest = run_op(repo, &["cherry-pick", "--continue"]);
            return rest.map(|r| join_output(&[out, r]));
        }
    }
    run_op(repo, &[op.as_str(), &format!("--{action}")])
}

/// How Cherry-Pick and Revert apply a commit.
#[derive(Deserialize, Debug, Default, Clone)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct PickOptions {
    /// cherry-pick only: add "(cherry picked from commit …)" to the message (`-x`)
    #[serde(default)]
    #[cfg_attr(test, ts(as = "Option<bool>", optional))]
    pub record_origin: bool,
    /// change the files and the index only, make no commit (`--no-commit`)
    #[serde(default)]
    #[cfg_attr(test, ts(as = "Option<bool>", optional))]
    pub no_commit: bool,
    /// a merge commit: take its changes relative to this parent (1 = the first, `-m`); None: 1
    #[cfg_attr(test, ts(optional = nullable))]
    pub mainline: Option<u32>,
}

/// `git cherry-pick` or `git revert` (`op`) of `hash` with `o`. A merge commit needs a parent to
/// take its changes relative to: `o.mainline`, else the first.
fn pick(repo: &Path, op: &str, hash: &str, o: &PickOptions) -> R<String> {
    not_option("commit", hash)?;
    let mut a: Vec<String> = vec![op.into()];
    if op == "revert" && !o.no_commit {
        a.push("--no-edit".into());
    }
    if op == "cherry-pick" && o.record_origin {
        a.push("-x".into());
    }
    if o.no_commit {
        a.push("--no-commit".into());
    }
    let parents = commit_parents(repo, hash)?.len();
    if parents > 1 {
        let m = o.mainline.unwrap_or(1);
        if m == 0 || m as usize > parents {
            return Err(msg!("git.badParent", parent = m, count = parents));
        }
        a.extend(["-m".into(), m.to_string()]);
    }
    a.push(hash.into());
    run_op(repo, &a.iter().map(String::as_str).collect::<Vec<_>>())
}

pub fn cherry_pick(repo: &Path, hash: &str, o: &PickOptions) -> R<String> {
    pick(repo, "cherry-pick", hash, o)
}

pub fn revert(repo: &Path, hash: &str, o: &PickOptions) -> R<String> {
    pick(repo, "revert", hash, o)
}

pub fn reset(repo: &Path, hash: &str, mode: ResetMode) -> R<String> {
    run_op(repo, &["reset", &format!("--{mode}"), not_option("commit", hash)?, "--"])
}

pub fn create_tag(repo: &Path, name: &str, rev: &str, message: &str) -> R<String> {
    not_option("tag name", name)?;
    not_option("revision", rev)?;
    if message.trim().is_empty() { run_op(repo, &["tag", name, rev]) } else { run_op(repo, &["tag", "-a", name, "-m", message, rev]) }
}

fn tag_args<'a>(remote: &'a str, name: &str) -> R<(&'a str, String)> {
    let name = not_option("tag name", name.trim())?;
    if name.is_empty() {
        return Err(msg!("branches.noTagName"));
    }
    Ok((not_option("remote", remote)?, format!("refs/tags/{name}")))
}

/// `git push <remote> refs/tags/<name>`
pub fn push_tag(repo: &Path, remote: &str, name: &str) -> R<String> {
    let (remote, refspec) = tag_args(remote, name)?;
    run_op_cancellable(repo, &["push", remote, &refspec])
}

/// Delete the tag on the remote (`git push <remote> --delete refs/tags/<name>`); the local tag stays.
pub fn delete_remote_tag(repo: &Path, remote: &str, name: &str) -> R<String> {
    let (remote, refspec) = tag_args(remote, name)?;
    run_op(repo, &["push", remote, "--delete", &refspec])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::test_util::*;
    use std::fs;

    #[test]
    fn checkout_carries_uncommitted_changes_to_the_other_branch() {
        let d = TempDir::repo("carry");
        commit_with(&d, &[("a.txt", "1\n2\n3\n4\n5\n")], "base");
        sh(&d, &["checkout", "-q", "-b", "other"]);
        commit_with(&d, &[("a.txt", "ONE\n2\n3\n4\n5\n")], "other changes line 1");
        sh(&d, &["checkout", "-q", "main"]);
        // a change to line 5, staged, and a new file: git refuses to switch
        fs::write(d.join("a.txt"), "1\n2\n3\n4\nFIVE\n").unwrap();
        stage(&d, &["a.txt".into()]).unwrap();
        fs::write(d.join("new.txt"), "n\n").unwrap();
        let e = checkout(&d, "other", CheckoutKind::Local).unwrap_err();
        assert!(e.contains("would be overwritten by checkout"), "{e}");
        let o = checkout_carry(&d, "other", CheckoutKind::Local, true).unwrap();
        assert_eq!((o.conflicts, o.stashed, o.error.as_deref()), (false, false, None));
        assert_eq!(run_s(&d, &["branch", "--show-current"]).unwrap().trim(), "other");
        assert_eq!(fs::read_to_string(d.join("a.txt")).unwrap(), "ONE\n2\n3\n4\nFIVE\n", "both changes");
        assert!(d.join("new.txt").exists());
        assert!(run_s(&d, &["stash", "list"]).unwrap().is_empty(), "the stash is used up");
    }

    #[test]
    fn carried_changes_that_conflict_stay_in_the_stash_too() {
        let d = TempDir::repo("carry-conflict");
        commit_with(&d, &[("a.txt", "1\n")], "base");
        sh(&d, &["checkout", "-q", "-b", "other"]);
        commit_with(&d, &[("a.txt", "theirs\n")], "other");
        sh(&d, &["checkout", "-q", "main"]);
        fs::write(d.join("a.txt"), "mine\n").unwrap();
        let o = checkout_carry(&d, "other", CheckoutKind::Local, true).unwrap();
        assert!(o.conflicts && o.stashed, "{o:?}");
        assert!(fs::read_to_string(d.join("a.txt")).unwrap().contains("<<<<<<<"));
        assert_eq!(run_s(&d, &["stash", "list"]).unwrap().lines().count(), 1);
        // Stash and Check Out: the changes wait in the stash, the new branch is clean
        let d2 = TempDir::repo("carry-stash");
        commit_with(&d2, &[("a.txt", "1\n")], "base");
        sh(&d2, &["branch", "other"]);
        fs::write(d2.join("a.txt"), "mine\n").unwrap();
        let o = checkout_carry(&d2, "other", CheckoutKind::Local, false).unwrap();
        assert!(o.stashed && !o.conflicts);
        assert_eq!(fs::read_to_string(d2.join("a.txt")).unwrap(), "1\n");
        // a checkout that fails anyway puts the changes back
        fs::write(d2.join("a.txt"), "again\n").unwrap();
        assert!(checkout_carry(&d2, "nope", CheckoutKind::Local, true).is_err());
        assert_eq!(fs::read_to_string(d2.join("a.txt")).unwrap(), "again\n");
        assert_eq!(run_s(&d2, &["stash", "list"]).unwrap().lines().count(), 1, "only the earlier stash");
    }

    #[test]
    fn carry_that_stops_at_an_untracked_file_reports_a_partial_restore() {
        let d = TempDir::repo("carry-partial");
        commit_with(&d, &[("a.txt", "1\n")], "base");
        sh(&d, &["checkout", "-q", "-b", "other"]);
        commit_with(&d, &[("new.txt", "branch\n")], "other tracks new.txt");
        sh(&d, &["checkout", "-q", "main"]);
        // an edit, and an untracked file that the other branch tracks: git refuses to switch
        fs::write(d.join("a.txt"), "edited\n").unwrap();
        fs::write(d.join("new.txt"), "mine\n").unwrap();
        assert!(checkout(&d, "other", CheckoutKind::Local).unwrap_err().contains("would be overwritten by checkout"));
        let o = checkout_carry(&d, "other", CheckoutKind::Local, true).unwrap();
        assert_eq!((o.conflicts, o.partial, o.stashed), (false, true, true), "{o:?}");
        // git's own reason, not that of a second pop failing on the restored a.txt
        let e = o.error.unwrap();
        assert!(e.contains("new.txt already exists") && !e.contains("would be overwritten by merge"), "{e}");
        assert!(o.output.contains("new.txt already exists"), "{}", o.output);
        assert_eq!(fs::read_to_string(d.join("a.txt")).unwrap(), "edited\n", "the edit came back");
        assert_eq!(fs::read_to_string(d.join("new.txt")).unwrap(), "branch\n", "the branch's file is untouched");
        // the user's new.txt is only in the stash
        assert_eq!(run_s(&d, &["stash", "list"]).unwrap().lines().count(), 1);
        assert_eq!(run_s(&d, &["show", "stash@{0}^3:new.txt"]).unwrap(), "mine\n");
    }

    /// git switches, then a post-checkout hook fails it (a Git LFS hook without git-lfs): it counts
    /// as checked out, for Check Out and New Branch too, and Stash and Check Out leaves the changes in
    /// the stash, not popped onto the new branch.
    #[cfg(unix)]
    #[test]
    fn a_failing_post_checkout_hook_still_checks_out() {
        use std::os::unix::fs::PermissionsExt;
        let d = TempDir::repo("carry-hook");
        commit_with(&d, &[("a.txt", "1\n")], "base");
        sh(&d, &["checkout", "-q", "-b", "other"]);
        commit_with(&d, &[("a.txt", "2\n")], "other");
        sh(&d, &["checkout", "-q", "main"]);
        let hook = d.join(".git/hooks/post-checkout");
        fs::write(&hook, "#!/bin/sh\necho hook failed >&2\nexit 1\n").unwrap();
        fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
        fs::write(d.join("a.txt"), "edited\n").unwrap();
        let o = checkout_carry(&d, "other", CheckoutKind::Local, false).unwrap();
        assert!(o.stashed && o.output.contains("hook failed"), "{o:?}");
        assert_eq!(current_branch(&d).as_deref(), Some("other"));
        assert_eq!(fs::read_to_string(d.join("a.txt")).unwrap(), "2\n", "the changes stay in the stash");
        assert!(checkout(&d, "main", CheckoutKind::Local).unwrap().contains("hook failed"));
        assert_eq!(current_branch(&d).as_deref(), Some("main"));
        assert!(create_branch(&d, "new", "", true).unwrap().contains("hook failed"));
        assert_eq!(current_branch(&d).as_deref(), Some("new"));
        // a checkout that didn't switch still fails
        assert!(checkout(&d, "no-such-branch", CheckoutKind::Local).is_err());
    }

    /// A branch made from `origin/main` is pushed to a branch of its own, not to `main`; one made from
    /// the remote branch of its own name tracks it.
    #[test]
    fn a_new_branch_does_not_track_a_remote_branch_of_another_name() {
        let up = TempDir::bare("new-branch-up");
        let d = TempDir::repo("new-branch");
        // git's default, whatever this computer's settings say
        sh(&d, &["config", "branch.autoSetupMerge", "true"]);
        sh(&d, &["remote", "add", "origin", &up.text()]);
        commit_with(&d, &[("a", "a\n")], "init");
        sh(&d, &["push", "-q", "origin", "main", "main:refs/heads/same"]);
        let main = rev(&up, "main");
        let upstream = |b: &str| branch_config(&d, b, "merge");

        create_branch(&d, "same", "origin/same", false).unwrap();
        assert_eq!(upstream("same").as_deref(), Some("refs/heads/same"));
        create_branch(&d, "plain", "origin/main", false).unwrap();
        assert_eq!(upstream("plain"), None);
        let wt = TempDir::beside(&d, "wt");
        worktree_add(&d, &wt.text(), WorktreeMode::New, "in-wt", "origin/main").unwrap();
        assert_eq!(upstream("in-wt"), None);

        create_branch(&d, "feat", "origin/main", true).unwrap();
        commit_with(&d, &[("a", "b\n")], "work");
        push(&d, "feat", false, None).unwrap();
        assert_eq!(rev(&up, "main"), main, "the push went to main");
        assert_eq!(rev(&up, "feat"), rev(&d, "feat"));
        assert_eq!(upstream("feat").as_deref(), Some("refs/heads/feat"));
    }

    /// The frontend offers a force delete when git's (English) message says the branch isn't merged.
    #[test]
    fn deleting_an_unmerged_branch_needs_force() {
        let r = TempDir::repo("delete-unmerged");
        commit_with(&r, &[("a", "a\n")], "init");
        create_branch(&r, "side", "", true).unwrap();
        commit_with(&r, &[("a", "b\n")], "side");
        checkout(&r, "main", CheckoutKind::Local).unwrap();
        let e = delete_branch(&r, "side", BranchScope::Local, false).unwrap_err();
        assert!(e.contains("not fully merged"), "{e}");
        delete_branch(&r, "side", BranchScope::Local, true).unwrap();
        assert!(!has_branch(&r, "side"));
    }

    #[test]
    fn branches_list_tags_read_once_per_tag_list() {
        let d = TempDir::repo("branch-tags");
        sh(&d, &["commit", "-q", "--allow-empty", "-m", "one"]);
        sh(&d, &["tag", "-a", "v1", "-m", "first release"]);
        let tags = |d: &Path| {
            branches(d).unwrap().into_iter().filter(|b| b.kind == "tag").map(|b| (b.name, b.annotated, b.subject)).collect::<Vec<_>>()
        };
        assert_eq!(tags(&d), [("v1".to_string(), true, "first release".to_string())]);
        assert_eq!(tags(&d).len(), 1, "from what was kept");
        // a new tag, and one moved: read again
        sh(&d, &["tag", "light"]);
        sh(&d, &["commit", "-q", "--allow-empty", "-m", "two"]);
        sh(&d, &["tag", "-f", "-a", "v1", "-m", "moved"]);
        let mut t = tags(&d);
        t.sort();
        assert_eq!(t, [("light".to_string(), false, "one".to_string()), ("v1".to_string(), true, "moved".to_string())]); // a light tag: its commit's subject
        // local branches still come along, newest first overall
        let all = branches(&d).unwrap();
        assert!(all.iter().any(|b| b.kind == "local" && b.name == "main" && b.current));
        assert!(all.windows(2).all(|w| w[0].time >= w[1].time));
    }

    #[test]
    fn ahead_behind_and_gone_follow_the_tips() {
        let d = TempDir::repo("branch-track");
        sh(&d, &["commit", "-q", "--allow-empty", "-m", "one"]);
        sh(&d, &["branch", "up"]);
        sh(&d, &["branch", "--track", "feat", "up"]);
        sh(&d, &["branch", "--track", "same", "up"]);
        let track = |d: &Path| {
            let all = branches(d).unwrap();
            let f = |n: &str| all.iter().find(|b| b.name == n).map(|b| (b.ahead, b.behind, b.gone)).unwrap();
            (f("feat"), f("same"))
        };
        assert_eq!(track(&d), ((0, 0, false), (0, 0, false)));
        sh(&d, &["checkout", "-q", "feat"]);
        sh(&d, &["commit", "-q", "--allow-empty", "-m", "two"]);
        assert_eq!(track(&d), ((1, 0, false), (0, 0, false)));
        sh(&d, &["checkout", "-q", "up"]);
        sh(&d, &["commit", "-q", "--allow-empty", "-m", "three"]);
        assert_eq!(track(&d), ((1, 1, false), (0, 1, false)));
        assert_eq!(track(&d), ((1, 1, false), (0, 1, false)), "from what was kept");
        sh(&d, &["checkout", "-q", "main"]);
        sh(&d, &["branch", "-D", "up"]);
        assert_eq!(track(&d), ((0, 0, true), (0, 0, true)));
    }

    /// main and `side` both change f.txt's middle line: merging or picking `side` conflicts.
    fn conflicting_repo(name: &str) -> TempDir {
        let r = TempDir::repo(name);
        commit_with(&r, &[("f.txt", "a\nb\nc\n"), ("g.txt", "x\n")], "base");
        sh(&r, &["checkout", "-q", "-b", "side"]);
        fs::write(r.join("f.txt"), "a\nSIDE\nc\n").unwrap();
        sh(
            &r,
            &[
                "commit",
                "-q",
                "-a",
                "--author=Orig <orig@example.com>",
                "--date=2020-01-02T03:04:05Z",
                "-m",
                "pick one\n\n#123 keep this line\nbody",
            ],
        );
        commit_with(&r, &[("g.txt", "y\n")], "pick two");
        sh(&r, &["checkout", "-q", "main"]);
        commit_with(&r, &[("f.txt", "a\nMAIN\nc\n")], "main change");
        r
    }

    fn resolve(r: &Path) {
        fs::write(r.join("f.txt"), "a\nBOTH\nc\n").unwrap();
        sh(r, &["add", "f.txt"]);
    }

    #[test]
    fn merge_continue_leaves_out_the_conflicts_block() {
        for comment in [None, Some(";")] {
            let r = conflicting_repo("merge-continue-msg");
            if let Some(c) = comment {
                sh(&r, &["config", "core.commentChar", c]);
            }
            assert!(merge(&r, "side", MergeMethod::Merge, "").is_err());
            let prepared = fs::read_to_string(git_dir(&r).unwrap().join("MERGE_MSG")).unwrap();
            assert!(prepared.contains(&format!("{} Conflicts:\n{}\tf.txt", comment.unwrap_or("#"), comment.unwrap_or("#"))), "{prepared}");
            resolve(&r);
            sequencer(&r, SequencerOp::Merge, SequencerAction::Continue).unwrap();
            assert_eq!(
                run_s(&r, &["log", "-1", "--format=%P%n%B"]).unwrap().lines().skip(1).collect::<Vec<_>>(),
                ["Merge branch 'side'", ""],
                "{comment:?}"
            );
            assert_eq!(run_s(&r, &["log", "-1", "--format=%P"]).unwrap().split_whitespace().count(), 2, "a merge commit");
            assert_eq!(status(&r).unwrap().state.kind, "");
        }
    }

    #[test]
    fn cherry_pick_continue_keeps_the_message_and_author_and_picks_the_rest() {
        let r = conflicting_repo("pick-continue-msg");
        // two commits; the first one conflicts
        assert!(run(&r, &["cherry-pick", "side~1", "side"]).is_err());
        assert_eq!(status(&r).unwrap().state.kind, "cherry-picking");
        resolve(&r);
        sequencer(&r, SequencerOp::CherryPick, SequencerAction::Continue).unwrap();
        assert_eq!(status(&r).unwrap().state.kind, "");
        assert_eq!(subjects_of(&r), ["pick two", "pick one", "main change", "base"]);
        assert_eq!(run_s(&r, &["log", "-1", "--format=%B", "HEAD~1"]).unwrap().trim_end(), "pick one\n\n#123 keep this line\nbody");
        assert_eq!(
            run_s(&r, &["log", "-1", "--format=%an <%ae> %ad", "--date=iso-strict", "HEAD~1"]).unwrap().trim(),
            "Orig <orig@example.com> 2020-01-02T03:04:05Z"
        );
        assert_eq!(fs::read_to_string(r.join("g.txt")).unwrap(), "y\n");

        // one commit (no sequencer state to continue)
        sh(&r, &["reset", "-q", "--hard", "HEAD~2"]);
        assert!(cherry_pick(&r, "side~1", &PickOptions::default()).is_err());
        resolve(&r);
        sequencer(&r, SequencerOp::CherryPick, SequencerAction::Continue).unwrap();
        assert_eq!(status(&r).unwrap().state.kind, "");
        assert_eq!(run_s(&r, &["log", "-1", "--format=%an%n%B"]).unwrap().trim_end(), "Orig\npick one\n\n#123 keep this line\nbody");
    }

    #[test]
    fn merge_methods() {
        let r = TempDir::repo("merge-methods");
        commit_with(&r, &[("a.txt", "a\n")], "base");
        sh(&r, &["checkout", "-q", "-b", "side"]);
        commit_with(&r, &[("s1.txt", "1\n")], "side one");
        let side = commit_with(&r, &[("s2.txt", "2\n")], "side two");
        sh(&r, &["checkout", "-q", "main"]);
        let head = || rev(&r, "HEAD");
        let parents = || run_s(&r, &["log", "-1", "--format=%P"]).unwrap().split_whitespace().count();
        let start = head();

        merge(&r, "side", MergeMethod::Merge, "").unwrap();
        assert_eq!(head(), side, "fast-forward");
        sh(&r, &["reset", "-q", "--hard", &start]);
        merge(&r, "side", MergeMethod::NoFf, "").unwrap();
        assert_eq!(parents(), 2, "a merge commit although a fast-forward was possible");
        sh(&r, &["reset", "-q", "--hard", &start]);
        // something staged would go into the squash commit: refused, the staged file left alone
        fs::write(r.join("mine.txt"), "mine\n").unwrap();
        sh(&r, &["add", "mine.txt"]);
        assert!(merge(&r, "side", MergeMethod::Squash, "Side work").is_err());
        assert_eq!((head(), run_s(&r, &["diff", "--cached", "--name-only"]).unwrap().trim()), (start.clone(), "mine.txt"));
        sh(&r, &["reset", "-q", "--hard", &start]);
        merge(&r, "side", MergeMethod::Squash, "Side work\n\n* side one\n* side two").unwrap();
        assert_eq!((parents(), subjects_of(&r)[0].as_str()), (1, "Side work"));
        assert!(r.join("s1.txt").exists() && r.join("s2.txt").exists());
        assert!(!is_ancestor(&r, "side", "main").unwrap(), "the branch's commits are not in main");

        // a squash with conflicts waits for the banner; Continue commits it with the message
        let r = conflicting_repo("merge-squash-conflict");
        assert!(merge(&r, "side", MergeMethod::Squash, "Squashed side").is_err());
        assert_eq!(status(&r).unwrap().state.kind, "merging");
        // a second squash while that one waits is refused and leaves its message alone
        assert!(merge(&r, "side", MergeMethod::Squash, "Another").is_err());
        resolve(&r);
        sequencer(&r, SequencerOp::Merge, SequencerAction::Continue).unwrap();
        assert_eq!(status(&r).unwrap().state.kind, "");
        assert_eq!(subjects_of(&r)[0], "Squashed side");
    }

    #[test]
    fn cherry_pick_and_revert_options() {
        // M merges side (adds s.txt) into main (which added m.txt)
        let r = TempDir::repo("pick-options");
        let base = commit_with(&r, &[("a.txt", "a\n")], "base");
        sh(&r, &["checkout", "-q", "-b", "side"]);
        commit_with(&r, &[("s.txt", "side\n")], "side change");
        sh(&r, &["checkout", "-q", "main"]);
        commit_with(&r, &[("m.txt", "main\n")], "main change");
        sh(&r, &["merge", "-q", "--no-edit", "side"]);
        let m = rev(&r, "HEAD");
        let o = |record_origin, no_commit, mainline| PickOptions { record_origin, no_commit, mainline };

        // relative to parent 2 (side), the merge brought main's change
        sh(&r, &["checkout", "-q", "-b", "t", &base]);
        cherry_pick(&r, &m, &o(true, false, Some(2))).unwrap();
        assert!(r.join("m.txt").exists() && !r.join("s.txt").exists());
        assert!(run_s(&r, &["log", "-1", "--format=%B"]).unwrap().contains(&format!("(cherry picked from commit {m})")));
        assert!(cherry_pick(&r, &m, &o(false, false, Some(3))).is_err(), "it has 2 parents");

        // relative to parent 1, without committing: side's change staged, HEAD unchanged
        sh(&r, &["reset", "-q", "--hard", &base]);
        cherry_pick(&r, &m, &o(false, true, Some(1))).unwrap();
        assert_eq!(rev(&r, "HEAD"), base);
        assert_eq!(run_s(&r, &["diff", "--cached", "--name-only"]).unwrap().trim(), "s.txt");

        // revert of the merge relative to main, without committing: side's change taken out
        sh(&r, &["reset", "-q", "--hard"]);
        sh(&r, &["checkout", "-q", "main"]);
        revert(&r, &m, &o(false, true, Some(1))).unwrap();
        assert_eq!(rev(&r, "HEAD"), m);
        assert_eq!(run_s(&r, &["diff", "--cached", "--name-status"]).unwrap().trim(), "D\ts.txt");
    }

    #[test]
    fn manage_tags() {
        let r = TempDir::repo("tags");
        fs::write(r.join("a.txt"), "a\n").unwrap();
        stage(&r, &["a.txt".into()]).unwrap();
        commit(&r, "first", CommitOptions::default()).unwrap();
        let c1 = rev(&r, "HEAD");
        create_tag(&r, "light", "HEAD", "").unwrap();
        create_tag(&r, "v1", "HEAD", "Release one\n\nNotes").unwrap();
        fs::write(r.join("a.txt"), "b\n").unwrap();
        stage(&r, &["a.txt".into()]).unwrap();
        commit(&r, "second", CommitOptions::default()).unwrap();
        let c2 = rev(&r, "HEAD");
        create_tag(&r, "rel/v2", "HEAD", "Release two").unwrap();

        // lightweight vs annotated: the hash is the commit, the subject the tag message or commit subject
        let tag_list = |r: &Path| branches(r).unwrap().into_iter().filter(|b| b.kind == "tag").collect::<Vec<_>>();
        let tags = tag_list(&r);
        let get =
            |l: &[BranchInfo], n: &str| l.iter().find(|t| t.name == n).map(|t| (t.hash.clone(), t.annotated, t.time, t.subject.clone()));
        let names = |l: &[BranchInfo]| {
            let mut v: Vec<String> = l.iter().map(|t| t.name.clone()).collect();
            v.sort();
            v
        };
        assert_eq!(names(&tags), ["light", "rel/v2", "v1"]);
        let light = get(&tags, "light").unwrap();
        assert_eq!((light.0.as_str(), light.1, light.3.as_str()), (c1.as_str(), false, "first"));
        assert!(light.2 > 0);
        let v1 = get(&tags, "v1").unwrap();
        assert_eq!((v1.0.as_str(), v1.1, v1.3.as_str()), (c1.as_str(), true, "Release one"));
        assert_eq!(get(&tags, "rel/v2").unwrap().0, c2);
        // branches get neither
        let main = branches(&r).unwrap().into_iter().find(|b| b.kind == "local").unwrap();
        assert!(!main.annotated && main.subject.is_empty());

        // push to a bare remote: annotated tags stay annotated
        let bare = TempDir::bare("tags-bare");
        remote_add(&r, "origin", &bare.to_string_lossy()).unwrap();
        push_tag(&r, "origin", "v1").unwrap();
        push_tag(&r, "origin", "light").unwrap();
        push_tag(&r, "origin", "rel/v2").unwrap();
        let remote = tag_list(&bare);
        assert_eq!(names(&remote), ["light", "rel/v2", "v1"]);
        assert_eq!(get(&remote, "v1").unwrap(), v1);
        assert!(push_tag(&r, "origin", "missing").is_err());
        assert!(push_tag(&r, "-x", "v1").is_err());
        assert!(push_tag(&r, "origin", "--all").is_err());
        assert!(push_tag(&r, "origin", " ").is_err());

        // delete on the remote keeps the local tag; deleting it again is harmless (git only warns)
        delete_remote_tag(&r, "origin", "v1").unwrap();
        assert_eq!(names(&tag_list(&bare)), ["light", "rel/v2"]);
        assert!(get(&tag_list(&r), "v1").is_some());
        delete_remote_tag(&r, "origin", "v1").unwrap();
        assert!(get(&tag_list(&bare), "v1").is_none());
        assert!(delete_remote_tag(&r, "nope", "light").is_err());
        assert!(delete_remote_tag(&r, "--x", "light").is_err());

        // delete locally keeps the remote tag
        delete_tag(&r, "light").unwrap();
        assert_eq!(names(&tag_list(&r)), ["rel/v2", "v1"]);
        assert!(get(&tag_list(&bare), "light").is_some());
        assert!(serde_json::from_str::<BranchScope>("\"tag\"").is_err(), "a tag isn't deleted as a branch");
    }
}
