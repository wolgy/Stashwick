import type { Area } from '../types'

/**
 * Flows in src/lib/actions.ts, syncActions.ts, worktreeActions.ts and menus.ts (push, pull, branches, tags, worktrees…) and their dialogs.
 * Keys starting with `op` are Console entry titles (and the busy indicator) of operations.
 * Branch, tag, remote and worktree names, hashes, paths and git commands are parameters or kept as is.
 */
export default {
  // ───────── fetch / pull ─────────
  /** Console title of fetching all remotes of the repository */
  opFetch: 'Fetch',
  fetchedAll: 'Fetched all remotes',
  opPullRebase: 'Pull (rebase)',
  opPullMerge: 'Pull (merge)',
  /** verb: button and Console title */
  pull: 'Pull',
  pulled: 'Pulled',
  pullDialogTitle: 'Update / Pull',
  pullStrategy: 'Strategy',
  pullMergeOption: 'Merge incoming changes',
  pullRebaseOption: 'Rebase onto incoming changes',
  /** {current}: the current branch */
  opPullIntoRebase: 'Pull {branch} into {current} (rebase)',
  opPullIntoMerge: 'Pull {branch} into {current} (merge)',
  pulledInto: 'Pulled {branch} into {current}',
  /** {worktree}: the folder name of the worktree the branch is checked out in */
  opPullInWorktreeRebase: 'Pull {branch} in {worktree} (rebase)',
  opPullInWorktreeMerge: 'Pull {branch} in {worktree} (merge)',
  pulledBranch: 'Pulled {branch}',
  opUpdateBranch: 'Update {branch}',
  updatedFrom: 'Updated {branch} from {upstream}',

  // ───────── Fetch All / Pull All ─────────
  /** Console title: an automatic fetch (Settings → Fetch automatically) keeps failing */
  autoFetchFailed: 'Auto fetch failed: {repo}',
  fetchAllTitle: 'Fetch All',
  pullAllTitle: 'Pull All',
  /** Fetch All / Pull All of one sidebar section; {section}: its name */
  fetchSectionTitle: 'Fetch "{section}"',
  pullSectionTitle: 'Pull "{section}"',
  /** {repo}: a repository's folder name */
  fetchRepo: 'Fetch {repo}',
  pullRepo: 'Pull {repo}',
  /** {title}: the run, e.g. "Fetch All" */
  bulkStillRunning: '{title} is still running',
  /** Console titles of one repository's result; {title}: the run (e.g. "Fetch All"), {repo}: the repository's folder name */
  bulkRepoFetched: '{title}: {repo} fetched',
  bulkRepoUpdated: '{title}: {repo} updated',
  bulkRepoUpToDate: '{title}: {repo} up to date',
  bulkRepoSkipped: '{title}: {repo} skipped',
  bulkRepoFailed: '{title}: {repo} failed',
  /** Console title for the repositories with nothing new; {count}: how many */
  bulkQuietFetched: '{title}: {count} fetched, no changes',
  bulkQuietUpToDate: '{title}: {count} up to date',
  /** parts of the result toast, joined with " · " into {summary} */
  bulkCountFetched: '{count} fetched',
  bulkCountUpdated: '{count} updated',
  bulkCountUpToDate: '{count} up to date',
  bulkCountSkipped: '{count} skipped',
  bulkCountFailed: '{count} failed',
  /** result toast; {summary}: e.g. "2 updated · 1 skipped" */
  bulkSummary: '{title}: {summary}',
  bulkSummaryDetails: '{title}: {summary} (details in the Console)',
  bulkNothing: '{title}: nothing to do',
  /** the user stopped a Fetch All / Pull All; {summary}: what got done, e.g. "2 fetched · 3 skipped" */
  bulkCancelled: '{title} cancelled: {summary}',

  // ───────── push ─────────
  /** verb: button */
  push: 'Push',
  pushDetached: 'HEAD is detached — create a branch before pushing.',
  pushNothing: 'Nothing to push — {branch} is up to date with {upstream}.',
  pushOutgoing: { one: '{count} commit: {branch} → {upstream}', other: '{count} commits: {branch} → {upstream}' },
  /** more than {count} commits to push */
  pushOutgoingMore: '{count}+ commits: {branch} → {upstream}',
  pushBehind: {
    one: "⚠ The remote has {count} commit you don't have. Pull first, or force push.",
    other: "⚠ The remote has {count} commits you don't have. Pull first, or force push.",
  },
  pushNoRemote: 'This repository has no remote to push to. Add one?',
  /** {remote}/{branch}: the branch on the remote */
  pushNewBranch: 'New branch: {branch} will be published to {remote}/{branch} and set as upstream.',
  /** dialog title and Console title */
  pushTitle: 'Push {branch}',
  pushForce: 'Force push (--force-with-lease)',
  pushTags: 'Push annotated tags (--follow-tags)',
  /** dialog title and button */
  forcePush: 'Force Push',
  /** what a force push would delete, or Update from Base… bring in; {target}: e.g. origin/main; the commits are listed below */
  hasCommits: {
    one: "{target} has {count} commit that {branch} doesn't have (below).",
    other: "{target} has {count} commits that {branch} doesn't have (below).",
  },
  pushed: 'Pushed {branch}',
  /** dialog when the remote refused a push */
  pushRejectedTitle: 'Push of {branch} Rejected',
  /** the server refused the push itself (a hook, a protection rule); its answer follows below */
  pushServerRefused: "The server refused the push. Force pushing wouldn't help: the server decides what it accepts. Its answer:",
  /** Console title: fetching the remote branch a rejected push went to, to show what is on it */
  opPushDiagnose: 'Check the remote branch of {branch}',
  /** {target}: the remote branch, e.g. origin/main; its commits are listed below */
  pushDiverged: {
    one: "{target} has {count} commit that {branch} doesn't have (below), so the push was rejected.",
    other: "{target} has {count} commits that {branch} doesn't have (below), so the push was rejected.",
  },
  /** a force push was refused because the remote branch moved since it was last looked at */
  pushStaleLease: {
    one: "{target} changed after it was last fetched: it has {count} commit that {branch} doesn't have (below). The force push was stopped so that it doesn't delete it unseen.",
    other:
      "{target} changed after it was last fetched: it has {count} commits that {branch} doesn't have (below). The force push was stopped so that it doesn't delete them unseen.",
  },
  pushRemoteMoved: "{target} changed after it was last fetched, but it has no commits that {branch} doesn't have now.",
  /** below the listed commits: how many more there are */
  pushMoreCommits: { one: '…and {count} more', other: '…and {count} more' },
  /** what the Pull button of the rejected-push dialog does, by the pull setting */
  pushHintPullMerge: 'Pull (merge) merges them into {branch}; then push again.',
  pushHintPullRebase: 'Pull (rebase) puts the commits of {branch} on top of them; then push again.',
  pushHintCheckout: 'To pull them, check out {branch} first.',
  pushHintForceMine: 'They are all yours. Force Push replaces {target} with {branch} and removes them from it.',
  pushHintForceTheirs:
    '⚠ Some of them are by other people. Force Push deletes them from {target}: their work is lost unless they still have it.',

  // ───────── branches ─────────
  checkedOutElsewhereTitle: 'Branch is checked out in another worktree',
  /** {path}: the other worktree's folder */
  checkedOutElsewhere:
    '"{branch}" is already checked out in\n{path}\n\nGit allows a branch in only one worktree at a time. Switch to that worktree instead?',
  openWorktree: 'Open Worktree',
  /** {ref}: a branch, tag or revision */
  opCheckout: 'Checkout {ref}',
  checkedOut: 'Checked out {ref}',
  /** Dialog when git refuses a checkout because uncommitted changes would be overwritten; {ref}: the branch, tag or commit */
  carryTitle: 'Check out {ref} with uncommitted changes?',
  carryMessage:
    'Some of your uncommitted changes are in files that differ on {ref}, so git refused to switch. Carry Changes stashes them, checks out {ref} and puts them back there. Stash and Check Out leaves them in the stash.',
  /** Button: stash, check out, pop */
  carryChanges: 'Carry Changes',
  /** Button: stash, check out, keep the stash */
  stashAndCheckout: 'Stash and Check Out',
  carryDone: 'Checked out {ref} with your changes',
  carryStashed: 'Checked out {ref}; your changes are in the stash',
  carryConflicts:
    'Checked out {ref}, but some of your changes conflict with it: resolve the conflicts. The changes are also kept in the stash.',
  /** {error}: git's reason */
  carryNotRestored: 'Checked out {ref}, but your changes could not be put back and are kept in the stash: {error}',
  carryPartial: 'Checked out {ref}, but only some of your changes were put back; all of them are still in the stash: {error}',
  newBranch: 'New Branch',
  /** {start}: the branch, tag or commit the new branch starts from */
  newBranchFrom: 'New Branch from {start}',
  branchName: 'Branch name',
  checkoutBranch: 'Checkout branch',
  opNewBranch: 'New branch {branch}',
  created: 'Created {branch}',
  checkoutRevisionTitle: 'Checkout Tag or Revision',
  revisionLabel: 'Tag, hash or ref',
  /** verb: button and menu item */
  checkout: 'Checkout',
  deleteBranchTitle: 'Delete branch',
  deleteRemoteBranchTitle: 'Delete remote branch',
  deleteBranchConfirm: 'Delete branch "{branch}"?',
  deleteRemoteBranchConfirm: 'Delete remote branch "{branch}"?\nThis deletes it on the server.',
  opDelete: 'Delete {branch}',
  notMergedTitle: 'Branch not fully merged',
  notMerged: '"{branch}" is not fully merged. Delete anyway? Its unmerged commits will only be reachable via reflog.',
  forceDelete: 'Force Delete',
  opForceDelete: 'Force delete {branch}',
  renameBranchTitle: 'Rename Branch',
  newName: 'New name',
  opRename: 'Rename {branch}',
  /** verb: dialog title and button */
  merge: 'Merge',
  /** {rev}: a branch, tag or commit; {current}: the current branch */
  mergeConfirm: 'Merge {rev} into {current}?',
  opMerge: 'Merge {rev}',
  merged: 'Merged {rev}',
  /** {count}: the commits of {rev} not in {current} */
  mergeIntoCount: 'Merge {rev} ({count} commits not in {current}) into {current}',
  mergeMethodsHelp:
    "Merge: when the current branch has no commits of its own, it just moves forward (fast-forward); else a merge commit is made.\nAlways a merge commit (--no-ff): keeps the merged commits visible as a group, revertible as one.\nSquash: all the changes as one new commit; the merged branch's commits stay out of this branch, so deleting it later needs Force Delete.",
  mergeMethodMerge: 'Merge (fast-forward when possible)',
  mergeMethodNoFf: 'Always a merge commit (--no-ff)',
  mergeMethodSquash: 'Squash into one commit',
  squashMergeTitle: 'Squash {rev} into {current}',
  /** verb: dialog title and button */
  rebase: 'Rebase',
  rebaseConfirm: 'Rebase {current} onto {rev}?',
  opRebaseOnto: 'Rebase onto {rev}',
  rebasedOnto: 'Rebased onto {rev}',

  // ───────── tags ─────────
  tagName: 'Tag name',
  tagMessage: 'Message (optional — makes an annotated tag)',
  pushTagTo: 'Push the tag to {remote} after creating',
  pushAfterCreating: 'Push after creating',
  dontPush: "Don't push",
  pushTo: 'Push to {remote}',
  /** {target}: the branch or commit the tag is put on */
  newTagOn: 'New Tag on {target}',
  createTag: 'Create Tag',
  opTag: 'Tag {tag}',
  opPushTag: 'Push tag {tag} to {remote}',
  pushedTo: 'Pushed {tag} to {remote}',
  noRemoteTitle: 'No Remote',
  addRemoteEllipsis: 'Add Remote…',
  noRemote: 'This repository has no remote. Add one?',
  /** noun: a field label */
  remote: 'Remote',
  checkoutTagTitle: 'Checkout Tag',
  checkoutTagConfirm:
    'Check out tag "{tag}" ({hash})?\n\nHEAD will be detached: commits you make there belong to no branch. To work on top of the tag, create a branch from it instead.',
  detachedAt: 'HEAD detached at {tag}',
  pushTagTitle: 'Push Tag {tag}',
  pushTagMessage: 'Push tag "{tag}" ({hash}) to the remote.',
  deleteTagTitle: 'Delete Tag',
  deleteTagConfirm: 'Delete tag "{tag}" in this repository?\n\nIf it was pushed, it stays on the remote (use Delete on Remote for that).',
  opDeleteTag: 'Delete tag {tag}',
  deletedTag: 'Deleted tag {tag}',
  deleteRemoteTagTitle: 'Delete Tag {tag} on Remote',
  deleteRemoteTagConfirm: 'Delete tag "{tag}" on the remote? The local tag stays. Anyone who already fetched it keeps their copy.',
  deleteOnRemote: 'Delete on Remote',
  opDeleteRemoteTag: 'Delete tag {tag} on {remote}',
  deletedOn: 'Deleted {tag} on {remote}',

  // ───────── annotate / review ─────────
  notCommittedYet: 'The file is not committed yet',
  addedIn: 'The file was added in {hash}: there is no earlier revision',
  noBaseBranch:
    'No base branch found (no origin/HEAD, main or master): showing the uncommitted changes. Pick A to compare with another branch.',

  // ───────── finish a worktree ─────────
  methodMerge: 'Merge',
  methodSquash: 'Squash',
  methodRebase: 'Rebase then fast-forward',
  /** {target}: the target branch, {checkout}: the folder name of the worktree it is checked out in */
  finishWhereCheckedOut: '{target} is checked out in {checkout}: it is updated there.',
  /** {mainBranch}: the branch the main worktree has checked out */
  finishWhereMain:
    '{target} is not checked out anywhere. Rebase, and a Merge that can fast-forward, move it directly without touching a checkout; a merge commit or Squash checks it out in the main worktree (now on {mainBranch}) first.',
  finishWhereMainDetached:
    '{target} is not checked out anywhere. Rebase, and a Merge that can fast-forward, move it directly without touching a checkout; a merge commit or Squash checks it out in the main worktree (now on a detached HEAD) first.',
  /** {problem}: why the main worktree can't check it out */
  finishWhereMainProblem:
    '{target} is not checked out anywhere. Rebase, and a Merge that can fast-forward, move it directly without touching a checkout; a merge commit or Squash would need to check it out in the main worktree, which is not possible now: {problem}.',
  /** {checkout}: the main worktree's folder name */
  finishBranchWhere:
    'Afterwards {checkout} is switched to the target branch. If another worktree has the target checked out, it is updated there instead: {checkout} then stays on {branch}, which is kept.',
  /** {worktree}: the worktree's folder name, or the branch for Finish Branch; {reasons}: a bulleted list of reasons */
  cantFinish: "{worktree} can't be finished now:\n\n{reasons}",
  finishWorktree: 'Finish Worktree',
  /** Finish Worktree for the main worktree: it is switched to the target branch instead of removed */
  finishBranch: 'Finish Branch',
  openToCommit: 'Open Worktree to Commit',
  noOtherBranch: 'There is no other local branch to merge {branch} into.',
  finishWorktreeTitle: 'Finish Worktree {worktree}',
  finishBranchTitle: 'Finish Branch {branch}',
  /** {count}: commits on {branch} that are not on {target} */
  finishLand: {
    one: 'Land {branch} ({count} commit not on {target}) on the target branch:',
    other: 'Land {branch} ({count} commits not on {target}) on the target branch:',
  },
  finishLandNoTarget: {
    one: 'Land {branch} ({count} commit not on the target) on the target branch:',
    other: 'Land {branch} ({count} commits not on the target) on the target branch:',
  },
  /** one line per method; "Merge", "Squash" and "Rebase then fast-forward" are the Method options */
  finishMethodsHelp:
    "• Merge: git merge {branch} where the target is checked out.\n• Squash: one new commit on the target with all of {branch}'s changes; you edit its message next. {branch}'s own commits are not in the target then, so deleting {branch} needs -D (force).\n• Rebase then fast-forward: rebase {branch} onto the target in this worktree, then move the target to it.",
  finishConflictNote: 'On a conflict it stops there for you to resolve (banner); the worktree and branch are kept.',
  finishBranchConflictNote: 'On a conflict it stops there for you to resolve (banner); the branch is kept.',
  targetBranch: 'Target branch',
  chooseTarget: 'Choose a target branch.',
  baseBranchOption: '{branch} (base branch)',
  method: 'Method',
  finishNoFf: 'Merge: always create a merge commit (--no-ff)',
  finishRemove: 'Then remove the worktree (git worktree remove)',
  finishDeleteBranch: 'Then delete branch {branch} (-d; -D after Squash)',
  finishPush: 'Then push the target branch',
  continueEllipsis: 'Continue…',
  /** "remove the worktree" refers to the dialog's checkbox "Then remove the worktree" */
  worktreeLockedUntick: '{worktree} is locked: unlock it first, or untick "remove the worktree".',
  branchKept: "{branch} is kept: it can't be deleted while the worktree has it checked out.",
  mainCantCheckout: "{target} is not checked out anywhere, and the main worktree can't check it out: {problem}.",
  squashIntoTitle: 'Squash {branch} into {target}',
  /** followed by the text of finishWhere… */
  squashIntoMessage: {
    one: 'One new commit on {target} with the changes of {count} commit.',
    other: 'One new commit on {target} with the changes of {count} commits.',
  },
  squashDeleteNote: '{branch} is then deleted with -D: its own commits are not part of {target}.',
  commitMessage: 'Commit message',
  squashAndFinish: 'Squash and Finish',
  emptyMessage: 'The commit message is empty.',
  checkoutInMainConfirm:
    '{target} is not checked out anywhere: it will be checked out in the main worktree (now on {mainBranch}) for the merge commit.',
  checkoutInMainConfirmDetached:
    '{target} is not checked out anywhere: it will be checked out in the main worktree (now on a detached HEAD) for the merge commit.',
  /** Console titles; {worktree}: the worktree's folder name */
  opFinishMerge: 'Finish {worktree}: Merge {branch} into {target}',
  opFinishSquash: 'Finish {worktree}: Squash {branch} into {target}',
  opFinishRebase: 'Finish {worktree}: Rebase then fast-forward {branch} into {target}',
  finishStopped: 'Finish Worktree stopped',
  finishBranchStopped: 'Finish Branch stopped',
  /** {worktree}: the folder name of the checkout where it stopped */
  stoppedRebase:
    'The rebase stopped in {worktree} (conflicts: details in the Console). Resolve them with the banner (Resolve Conflicts…, then Continue), or Abort.',
  stoppedSquash:
    'The squash merge stopped in {worktree} (conflicts, or the commit failed: details in the Console). Resolve them with the banner (Resolve Conflicts…, then Continue), or Abort.',
  stoppedMerge:
    'The merge stopped in {worktree} (conflicts: details in the Console). Resolve them with the banner (Resolve Conflicts…, then Continue), or Abort.',
  stoppedAgain: 'The worktree and {branch} are kept. Afterwards, run Finish Worktree again to finish.',
  stoppedAgainRebase: 'The worktree and {branch} are kept. Afterwards, run Finish Worktree again to fast-forward {target} and finish.',
  /** Finish Branch, stopped by a merge or squash in the main worktree, which is on {target} now */
  stoppedOnTarget:
    '{branch} is kept, and {target} is not pushed. Once this is resolved, delete the branch or push yourself if you want to.',
  stoppedAgainBranch: '{branch} is kept. Afterwards, run Finish Branch again to finish.',
  /** the parts of the result toast, joined with ", " (lower case after the first) */
  doneMerged: 'Merged {branch} into {target}',
  doneSquashed: 'Squashed {branch} into {target}',
  doneRebased: 'Rebased and fast-forwarded {branch} into {target}',
  doneAlreadyHad: '{target} already had {branch}',
  doneKept: 'the worktree and {branch} were kept',
  doneRemoved: 'removed the worktree',
  doneDeleted: 'deleted {branch}',
  donePushed: 'pushed {branch}',
  opDeleteBranch: 'Delete branch {branch}',

  // ───────── context menus ─────────
  checkoutEllipsis: 'Checkout…',
  /** {ref}: a branch or tag */
  newBranchFromRef: "New Branch from '{ref}'…",
  mergeRefInto: "Merge '{ref}' into '{current}'",
  rebaseOntoRef: "Rebase '{current}' onto '{ref}'",
  pullRefInto: "Pull '{ref}' into '{current}'",
  pullFfOnly: 'Pull (fast-forward only)',
  pushEllipsis: 'Push…',
  createPullRequestEllipsis: 'Create Pull Request…',
  createPullRequest: 'Create Pull Request',
  prNotOnRemote: "{branch} isn't on {remote} yet: a pull request needs it there. Push it first?",
  /** {count}: commits of {branch} not on {remote} yet */
  prUnpushed: "{branch} has {count} commits that aren't on {remote} yet: the pull request won't have them. Push them first?",
  prOpenAnyway: 'Open Anyway',
  renameEllipsis: 'Rename…',
  showInLog: 'Show in Log',
  compareWithCurrent: 'Compare with Current',
  copyName: 'Copy Name',
  /** branch-tree menu of a remote branch: make it the repository's base branch (see useAsBaseTitle) */
  useAsBaseBranch: 'Use as Base Branch…',
  /** branch-tree menu of the chosen base branch: forget it, so the repository finds its own again (origin/HEAD, then main/master) */
  resetBaseBranch: 'Reset Base Branch to Automatic',
  /** title of the dialog of Use as Base Branch…; {branch}: a remote branch (origin/develop) */
  useAsBaseTitle: 'Use {branch} as Base Branch',
  /** {repo}: repository name; {branch}: the new base branch; {current}: the base branch until now; a list follows */
  useAsBaseIntro: 'In {repo}, {branch} becomes the base branch instead of {current}:',
  /** like useAsBaseIntro, when the repository had no base branch */
  useAsBaseIntroNone: 'In {repo}, {branch} becomes the base branch:',
  /** what changes with the new base branch; {local}: the local branch of the same name (develop) */
  useAsBaseChanges:
    '• Review Changes and Compare Branches… compare against it\n• Finish Worktree merges into {local}\n• Its commits are protected (no rewrite, no force-push)\n• The Log draws it as a main branch',
  /** added to the dialog when the new base branch has no local branch; {local}: its name (develop) */
  useAsBaseNoLocal: 'There is no local branch {local} yet: until there is one, Finish Worktree merges into the local main or master.',
  /** {branch}: the new base branch, whose menu has Reset Base Branch to Automatic */
  useAsBaseNote:
    "Saved in Stashwick's settings for this repository; git is not changed. Undo: right-click {branch} → Reset Base Branch to Automatic.",
  /** {current}: the base branch until now, a remote's main or default branch, which stays protected */
  useAsBaseNoteKept:
    "Saved in Stashwick's settings for this repository; git is not changed. {current} stays protected. Undo: right-click {branch} → Reset Base Branch to Automatic.",
  /** OK button of the Use as Base Branch dialog */
  useAsBase: 'Use as Base',
  copyBranchName: 'Copy Branch Name',
  copyPath: 'Copy Path',
  copyPathReference: 'Copy Path/Reference',
  copyAbsolutePath: 'Absolute Path',
  copyPathFromContentRoot: 'Path From Content Root',
  copyPathFromSourceRoot: 'Path From Source Root',
  copyReference: 'Copy Reference',
  copyPathFromRoot: 'Path From Repository Root',
  copyFileName: 'File Name',
  pushTagEllipsis: 'Push Tag…',
  deleteEllipsis: 'Delete…',
  deleteOnRemoteEllipsis: 'Delete on Remote…',
  openInEditor: 'Open in Editor',
  openInTerminal: 'Open in Terminal',
  reviewChanges: 'Review Changes',
  /** menu item of a worktree: merge or rebase its branch with the newest base branch */
  updateFromBaseEllipsis: 'Update from Base…',
  updateFromBaseTitle: 'Update {branch} from {base}',
  updateMethodsHelp:
    'Merge keeps the commits of {branch} as they are and adds a merge commit when needed. Rebase puts them on top as new commits: if they were already pushed, the next push has to be a force push.',
  /** button */
  update: 'Update',
  /** Update from Base…: another branch was checked out there while its dialog was open */
  updateBranchChanged: '{worktree} is no longer on {branch}: nothing was updated.',
  updateNoBase: 'No base branch found (no origin/HEAD, main or master). Choose one with Use as Base Branch… on a remote branch.',
  finishWorktreeEllipsis: 'Finish Worktree…',
  finishBranchEllipsis: 'Finish Branch…',
  /** {worktree}: the worktree's folder name */
  openWorktreeNamed: "Open Worktree '{worktree}'",
  checkoutInNewWorktree: 'Checkout in New Worktree…',
  deleteBranchAndWorktree: 'Delete Branch and Worktree…',

  // ───────── commits ─────────
  resetTitle: 'Reset {branch} to {hash}',
  mode: 'Mode',
  resetSoft: 'Soft — keep changes staged',
  resetMixed: 'Mixed — keep changes in working tree (unstaged)',
  resetKeep: 'Keep — reset, but abort if local changes would be lost',
  resetHard: 'Hard — discard all changes (destructive)',
  /** verb: button */
  reset: 'Reset',
  /** {mode}: git reset's mode (soft, mixed, keep, hard), not translated */
  opReset: 'Reset ({mode})',
  pushedWarningEdit: "⚠ This commit is already pushed to {upstream}. After editing you'll need to force push.",
  editMessageTitle: 'Edit Commit Message ({hash})',
  commitsRewritten: 'The commits after it are rewritten (new hashes).',
  opEditMessage: 'Edit message of {hash}',
  messageUpdated: 'Commit message updated',
  mergeCommitsNoSquash: "Merge commits can't be squashed.",
  pushedWarningSquash: "⚠ Some of these commits are already pushed to {upstream}. After squashing you'll need to force push.",
  squashTitle: { one: 'Squash {count} Commit', other: 'Squash {count} Commits' },
  squashExplain: 'The commits are combined into one at the position of the oldest. Commits in between are replayed after it.',
  /** verb: button */
  squash: 'Squash',
  opSquash: { one: 'Squash {count} commit', other: 'Squash {count} commits' },
  squashed: { one: 'Squashed {count} commit', other: 'Squashed {count} commits' },
  finishCurrentFirst: 'Finish or abort the current merge / rebase / cherry-pick first.',
  opInteractiveRebase: { one: 'Interactive rebase of {count} commit', other: 'Interactive rebase of {count} commits' },
  /** "edit" is git's rebase verb, kept untranslated; Amend and Continue are buttons */
  rebaseStoppedEdit: 'The rebase stopped at a commit marked edit. Change it (Commit panel, Amend), then click Continue in the banner.',
  rebaseFinished: 'Rebase finished',
  resolveConflictsFirst: 'Resolve all conflicts before committing.',
  nothingToCommit: 'Nothing to commit.',
  nothingStagedTitle: 'Nothing Staged',
  nothingStaged: {
    one: 'No changes are staged. Stage all {count} changed file and commit?',
    other: 'No changes are staged. Stage all {count} changed files and commit?',
  },
  stageAllCommit: 'Stage All & Commit',
  opStageAll: 'Stage all',
  enterMessage: 'Please enter a commit message.',
  opAmend: 'Amend commit',
  /** verb: Console title */
  opCommit: 'Commit',
  amended: 'Commit amended',
  committed: 'Committed',
  /** dialog title and button */
  undoCommit: 'Undo Commit',
  undoPushedConfirm: '{hash} is already pushed to {upstream}. Undo it anyway? Pushing afterwards needs a force push.',
  opUndoCommit: 'Undo commit {hash}',
  commitUndone: 'Commit undone; its changes are staged',
  stageFirst: 'Stage the changes to fold into the commit first.',
  /** "Fixup" is git's rebase verb fixup, kept untranslated */
  fixupTitle: 'Fixup {hash}',
  /** {subject}: the commit's subject line */
  fixupConfirm: {
    one: 'Fold the staged changes ({count} file) into “{subject}”? Its message is kept.',
    other: 'Fold the staged changes ({count} files) into “{subject}”? Its message is kept.',
  },
  fixupRewritten: 'The commits after it are rewritten (new hashes). Unstaged changes are kept.',
  pushedWarningFixup: "⚠ This commit is already pushed to {upstream}. Afterwards you'll need to force push.",
  /** "Fixup" is git's rebase verb fixup, kept untranslated */
  fixup: 'Fixup',
  fixedUp: 'Staged changes folded into the commit',
  copiedCommitMessage: 'Copied the commit message',
  copyCommitMessageFailed: 'Could not copy the commit message',
  copiedCommitPatch: 'Copied the commit as a patch',
  copyCommitPatchFailed: 'Could not copy the commit as a patch',
  opCherryPick: 'Cherry-pick {hash}',
  opRevert: 'Revert {hash}',
  /** {hash}: the commit */
  pickTitle: 'Cherry-Pick {hash}',
  revertTitle: 'Revert {hash}',
  pickRecordOrigin: 'Record the original commit in the message (-x)',
  pickNoCommit: "Don't commit: only change the files and the index (--no-commit)",
  pickParent: 'Changes relative to',
  /** {n}: parent number; {commit}: its short hash, subject and branch */
  pickParentOption: 'Parent {n}: {commit}',
  pickMergeHelp:
    'This is a merge commit: it has a parent for each side of the merge. Its changes are the difference from the parent you choose; parent 1 is usually the branch it was merged into, so its changes are what the merge brought in.',
  pickStaged: 'Changes applied to the files and the index, not committed',
  /** "ours" / "theirs": git's names for the two sides of a conflict */
  opAcceptOurs: 'Accept ours for {path}',
  opAcceptTheirs: 'Accept theirs for {path}',
  /** {op}: the git command in progress (merge, rebase, cherry-pick, revert), not translated */
  abortTitle: 'Abort {op}',
  abortConfirm: 'Abort the {op} and return to the state before it started?',

  // ───────── stash ─────────
  stashTitle: 'Stash Changes',
  /** noun: a field label */
  message: 'Message',
  includeUntracked: 'Include untracked files',
  /** verb: button and Console title */
  stash: 'Stash',
  changesStashed: 'Changes stashed',

  // ───────── ignore ─────────
  /** an option; {patterns}: the patterns that would be added */
  ignoreFiles: { one: 'This file:  {patterns}', other: 'These {count} files:  {patterns}' },
  ignoreFolders: { one: 'This folder:  {patterns}', other: 'These {count} folders:  {patterns}' },
  ignoreExtensions: { one: 'All files with this extension:  {patterns}', other: 'All files with these extensions:  {patterns}' },
  addToGitignore: 'Add to .gitignore',
  addToExclude: 'Add to .git/info/exclude',
  ignoreRootNote: 'Patterns starting with / match from the repository root only.',
  /** verb: label of the field choosing what to ignore */
  ignore: 'Ignore',
  writeTo: 'Write to',
  ignoreShared: '.gitignore in the repository root (commit it to share)',
  ignoreLocal: '.git/info/exclude (only in this clone, not committed)',

  // ───────── worktrees ─────────
  newWorktree: 'New Worktree',
  /** {ref}: the branch, tag or short hash it starts from */
  newWorktreeFrom: 'New Worktree from {ref}',
  newWorktreeExplain:
    'Creates a second working directory for this repository, so you can work on another branch without stashing or switching.',
  /** noun: a field label */
  branch: 'Branch',
  wtModeNew: 'Create a new branch',
  wtModeExisting: 'Check out an existing local branch',
  wtModeRemote: 'Track a remote branch (creates local branch)',
  wtModeDetached: 'Detached HEAD at a revision',
  /** New Worktree dialog: the branch, tag or commit the new branch starts at */
  wtStart: 'Start from',
  wtLocalBranch: 'Local branch',
  wtRemoteBranch: 'Remote branch',
  wtLocalName: 'Local branch name (empty = same as the remote branch)',
  /** a branch, tag or commit to check out detached */
  wtRevision: 'Revision',
  wtFolder: 'Folder (empty = next to the main worktree, named after the branch)',
  wtOpen: 'Open the new worktree in Stashwick',
  /** New Worktree dialog: a text field of patterns such as `.env *.local.yml` */
  wtCopy: 'Copy ignored files (e.g. .env), patterns separated by spaces',
  /** {repo}: the repository's name */
  issueLinksTitle: 'Issue Links in {repo}',
  issueLinksHelp:
    "In commit messages, web addresses and #123 (and GitLab's !123) are links already, to the remote's site. Here you can add your tracker's references, e.g. Jira's SHOP-45: a pattern (a regular expression) and the link, where $0 is the whole match and $1 to $9 its groups. Leave the pattern empty to remove it.",
  issueLinksPattern: 'Pattern',
  issueLinksUrl: 'Link',
  issueLinksBadPattern: 'Not a valid pattern: {error}',
  issueLinksBadUrl: 'The link must start with https:// or http://',
  createWorktree: 'Create Worktree',
  enterBranchName: 'Enter a branch name.',
  chooseBranch: 'Choose a branch.',
  /** {worktree}: the worktree's folder name */
  opAddWorktree: 'Add worktree {worktree}',
  worktreeCreated: 'Worktree created: {path}',
  /** {count}: the ignored files copied into it (New Worktree → Copy ignored files) */
  worktreeCreatedCopied: {
    one: 'Worktree created: {path}. Copied {count} ignored file.',
    other: 'Worktree created: {path}. Copied {count} ignored files.',
  },
  /** the worktree was created, but copying the ignored files failed; {error}: the reason */
  worktreeCopyFailed: 'Worktree created: {path}, but the ignored files were not all copied: {error}',
  opRemoveWorktree: 'Remove worktree {worktree}',
  worktreeDirtyTitle: 'Worktree has local changes',
  worktreeDirty: '"{worktree}" has modified or untracked files. Remove it anyway? Those changes will be lost.',
  forceRemove: 'Force Remove',
  opForceRemoveWorktree: 'Force remove worktree {worktree}',
  worktreeLocked: 'Worktree "{worktree}" is locked. Unlock it first.',
  /** {reason}: the reason given when it was locked */
  worktreeLockedReason: 'Worktree "{worktree}" is locked ({reason}). Unlock it first.',
  removeWorktreeTitle: 'Remove Worktree',
  removeWorktreeConfirm: 'Delete the worktree folder\n{path}',
  removeWorktreeConfirmBranch: 'Delete the worktree folder\n{path}\n\nIf the branch is not merged, you are asked before it is deleted.',
  alsoDeleteBranch: 'Also delete branch "{branch}"',
  /** Checkbox in the Delete Branch and Remove Worktree dialogs: also delete the branch it tracks on the remote */
  alsoDeleteRemoteBranch: 'Also delete the remote branch "{branch}"',
  /** Protected branch: a remote's main, master or default branch (origin/main…) or the chosen base branch; their commits can't be rewritten */
  protectedCommit:
    "{hash} is already on a protected branch (a remote's main, master or default branch, or the chosen base branch): its history can't be changed.",
  removedWorktreeAndBranch: 'Removed worktree {worktree} and branch {branch}',
  removedWorktree: 'Removed worktree {worktree}',
  notInLinkedWorktree: '"{branch}" is not checked out in a linked worktree any more.',
  opUnlockWorktree: 'Unlock worktree {worktree}',
  lockWorktreeTitle: 'Lock Worktree',
  lockReason: 'Reason (optional) — a locked worktree is never pruned or removed',
  /** verb: button */
  lock: 'Lock',
  opLockWorktree: 'Lock worktree {worktree}',
  moveWorktreeTitle: 'Move Worktree',
  newFolder: 'New folder',
  /** verb: button */
  move: 'Move',
  opMoveWorktree: 'Move worktree {worktree}',
  opPruneWorktrees: 'Prune worktrees',
  prunedWorktrees: 'Pruned stale worktree entries',

  // ───────── remotes ─────────
  addRemoteTitle: 'Add Remote',
  /** noun: a field label */
  name: 'Name',
  url: 'URL',
  fetchAfterAdding: 'Fetch after adding',
  enterNameAndUrl: 'Enter a name and a URL for the remote.',
  opAddRemote: 'Add remote {remote}',
  addedRemote: 'Added remote {remote}',
  renameRemoteTitle: 'Rename Remote {remote}',
  renameRemoteLabel: 'New name (remote-tracking branches and upstreams follow)',
  opRenameRemote: 'Rename remote {remote}',
  renamedRemote: 'Renamed {remote} to {newName}',
  removeRemoteTitle: 'Remove Remote',
  removeRemoteConfirm:
    'Remove remote "{remote}"?\n\nIts remote-tracking branches are deleted and branches tracking it lose their upstream. Nothing on the server is changed.',
  opRemoveRemote: 'Remove remote {remote}',
  removedRemote: 'Removed remote {remote}',
  /** {count}: always more than 1 */
  multipleFetchUrls: 'It has {count} fetch URLs; this changes the first.',
  multiplePushUrls: 'It has {count} push URLs; a new push URL replaces all of them.',
  /** dialog title and Console title */
  changeUrlTitle: 'Change URL of {remote}',
  pushUrl: 'Push URL (empty = same as URL)',
  urlEmpty: 'The URL is empty.',
  updatedRemote: 'Updated {remote}',

  // ───────── clone / init ─────────
  cloneTitle: 'Clone Repository',
  cloneExplain: 'HTTPS uses your credential helper and SSH your agent; Stashwick never asks for a password.',
  repoUrl: 'Repository URL or path',
  cloneInto: 'Clone into folder',
  cloneFolderName: 'Folder name (empty = from the URL)',
  /** verb: button */
  clone: 'Clone',
  enterCloneUrl: 'Enter the URL or path of the repository to clone.',
  chooseCloneFolder: 'Choose the folder to clone into.',
  /** {name}: the new repository's folder name */
  opClone: 'Clone {name}',
  clonedInto: 'Cloned into {path}',
  chooseInitFolder: 'Choose a folder for the new Git repository',
  /** "Init" is git init; {name}: the folder's name */
  opInit: 'Init {name}',
  insideRepoTitle: 'Folder is inside a repository',
  /** {error}: git's message saying which repository the folder is inside */
  insideRepo: '{error}.\n\nCreate a separate repository in this folder anyway?',
  createRepository: 'Create Repository',
} satisfies Area
