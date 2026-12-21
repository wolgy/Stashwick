import type { Area } from '../types'

/** The Workspace Overview tab (src/components/WorkspaceOverview.svelte). */
export default {
  // why a row needs attention (one per line in the row's tooltip)
  conflictedFiles: { one: '{count} conflicted file', other: '{count} conflicted files' },
  mergeInProgress: 'merge in progress',
  rebaseInProgress: 'rebase in progress',
  cherryPickInProgress: 'cherry-pick in progress',
  revertInProgress: 'revert in progress',
  lastFetchFailed: 'last fetch / pull failed: {error}',
  /** `{upstream}` is the upstream branch, e.g. origin/main */
  divergedFrom: 'diverged from {upstream} (↑{ahead} ↓{behind})',
  divergedFromUpstream: 'diverged from upstream (↑{ahead} ↓{behind})',
  behindBranch: '{count} behind {upstream}',
  behindUpstream: '{count} behind upstream',
  uncommittedChanges: { one: '{count} uncommitted change', other: '{count} uncommitted changes' },

  // row menu
  fetch: 'Fetch',
  pullFastForward: 'Pull (Fast-Forward Only)',
  /** `{base}` is a branch name */
  compareWith: 'Compare with {base}',
  compareWithBase: 'Compare with Base',

  // header bar
  repositories: { one: '{count} repository', other: '{count} repositories' },
  worktrees: { one: '{count} worktree', other: '{count} worktrees' },
  needAttention: { one: '{count} needs attention', other: '{count} need attention' },
  fetchAll: 'Fetch All',
  fetchAllTitle: 'git fetch --all --prune in every repository',
  pullAll: 'Pull All',
  pullAllTitle: 'Fetch, then fast-forward every repository and worktree where that is safe',

  // table header
  needsAttentionFirst: 'Needs attention first',
  colName: 'Name',
  colBranch: 'Branch',
  colChanges: 'Changes',
  aheadBehindTitle: 'Ahead / behind the upstream',
  colState: 'State',
  colLastCommit: 'Last commit',
  colLastFetch: 'Last fetch / pull',

  // rows
  /** `{repo}` is the main repository's name */
  linkedWorktreeOf: 'Linked worktree of {repo}',
  noUpstream: 'no upstream',
  conflicts: 'Conflicts',
  changedFiles: 'Changed files',
  aheadToPush: 'Ahead (to push)',
  behindToPull: 'Behind (to pull)',
  /** last Fetch All / Pull All result; `{message}` is its first line */
  noteFailed: 'failed: {message}',
  noteSkipped: 'skipped: {message}',
  openTitle: 'Open (double-click the row)',
  fetchTitle: 'Fetch all remotes',
  pull: 'Pull',
  pullTitle: 'Fetch, then fast-forward if that is safe',
  /** button: open the Compare tab */
  compare: 'Compare',
  /** `{branch}` and `{base}` are branch names */
  compareTitle: 'Compare {branch} with {base} (changes since the merge base)',
  noBaseTitle: 'No main/master branch to compare with',
  review: 'Review',
  /** `{base}` is the base branch's name */
  reviewTitle: 'Review Changes: everything since it forked from {base}, uncommitted and untracked files included, with Viewed marks',
  reviewTitleNoBase:
    'Review Changes: everything since it forked from the base branch, uncommitted and untracked files included, with Viewed marks',
  editor: 'Editor',
  openInEditor: 'Open in Editor',
  finish: 'Finish…',
  finishTitle: 'Finish Worktree: merge, squash or rebase its branch into the base branch, then remove the worktree and delete the branch',
  noRepos: 'No repositories in this workspace yet.',
} satisfies Area
