import type { Area } from '../types'

/** Dialogs, toasts and side panels (Overlays, Panels, Panel, Remotes, Stash, Worktrees, Console). */
export default {
  /** tooltip of the ⋯ button that opens a row's menu */
  more: 'More',

  // ───── Remotes ─────
  remotesTitle: 'Remotes',
  addRemote: 'Add Remote…',
  changeUrl: 'Change URL…',
  /** menu item: rename the remote */
  renameRemote: 'Rename…',
  copyUrl: 'Copy URL',
  /** menu item: remove the remote */
  removeRemote: 'Remove…',
  /** shown under a remote that has no URL */
  noUrl: 'no URL',
  /** button: change the remote's URLs */
  editRemote: 'Edit…',
  editRemoteTooltip: 'Change the fetch / push URL',
  noRemotes: 'No remotes. Add one to push and pull.',
  remotesHint: 'Double-click to change the URL, right-click to rename or remove. Removing a remote never changes anything on the server.',

  // ───── Stashes ─────
  stashesTitle: 'Stashes',
  stashChanges: 'Stash Changes…',
  /** button: apply the stash and remove it */
  stashPop: 'Pop',
  stashPopTooltip: 'Apply and remove',
  stashApplyTooltip: 'Apply, keep the stash',
  stashDeleteTooltip: 'Delete',
  noStashes: 'No stashes',
  /** button: show the files and diffs of a stash */
  stashShow: 'Show',
  stashShowTooltip: 'Show the files and changes in this stash, before applying it',
  stashBackTooltip: 'All stashes',
  stashLoading: 'Reading the stash…',
  stashNoFiles: 'This stash changes no files',
  /** below a stash's file list; {count} untracked files were not listed */
  stashUntrackedOmitted: '{count} more untracked files not listed',
  /** button: git stash branch */
  stashBranch: 'Branch…',
  stashBranchTooltip:
    'New branch where this stash was made, with the stash applied there: for a stash that no longer applies to the current branch',
  /** {ref} is the stash (stash@{1}) */
  stashBranchTitle: 'New Branch from {ref}',
  stashBranchHelp:
    'The branch starts at the commit the stash was made on and is checked out; the stash is applied there and removed from the list. Git refuses if uncommitted changes are in the way.',
  stashBranchOk: 'Create Branch',
  /** Console entry title */
  stashBranchOp: 'Stash branch {branch} from {ref}',
  stashBranchDone: 'Checked out {branch} with the stash applied',
  dropStashTitle: 'Drop Stash',
  /** {ref} is the stash (stash@{0}), {message} its message */
  dropStashConfirm: 'Delete {ref} "{message}"? This cannot be undone.',
  /** button: delete the stash */
  dropStashOk: 'Drop',
  /** Console entry titles; {ref} is the stash (stash@{0}) */
  stashPopOp: 'Stash pop {ref}',
  stashApplyOp: 'Stash apply {ref}',
  stashDropOp: 'Stash drop {ref}',

  // ───── Worktrees ─────
  worktreesTitle: 'Worktrees',
  pruneStale: 'Prune Stale',
  pruneStaleTooltip: 'Forget worktrees whose folder was deleted',
  newWorktree: 'New Worktree…',
  openInStashwick: 'Open in Stashwick',
  unlockWorktree: 'Unlock',
  lockWorktree: 'Lock…',
  moveWorktree: 'Move…',
  /** menu item: remove the worktree */
  removeWorktree: 'Remove…',
  /** tag on the main worktree (the repository's own checkout) */
  tagMain: 'main',
  /** tag on the worktree open in Stashwick */
  tagCurrent: 'current',
  /** tag on a locked worktree; also its tooltip when no reason was given */
  tagLocked: 'locked',
  /** tag on a worktree whose folder is gone */
  tagMissing: 'missing',
  /** a bare repository, in place of a branch name */
  bare: '(bare)',
  /** detached HEAD; {hash} is the short commit hash */
  detachedAt: 'detached {hash}',
  openWorktreeTooltip: 'Switch Stashwick to this worktree',
  openInEditorTooltip: 'Open in editor',
  worktreesHint: 'A branch can be checked out in only one worktree at a time. Double-click to open, right-click for more.',

  // ───── Console ─────
  consoleTitle: 'Console',
  /** button: empty the console */
  clearConsole: 'Clear',
  noOperations: 'No operations yet.',
} satisfies Area
