import type { Area } from '../types'

/** The main window: toolbar, tabs, banners, shortcuts (src/App.svelte). */
export default {
  // welcome screen (no repository open)
  welcome: 'Add, clone or init a repository with the buttons on the left to get started.',
  welcomeWorkspaces: 'Workspaces group related repositories; switch with the selector at the top-left.',
  /** keyboard shortcuts; `{mod}` is ⌘ on macOS, "Ctrl+" elsewhere */
  shortcutsHint:
    '{mod}K commit · {mod}Shift+K push · {mod}T pull · {mod}Shift+F / {mod}Shift+T fetch / pull all · {mod}B branches · {mod}L log · {mod}F search log · {mod}1–9 switch repo · F5 refresh',

  // toolbar
  worktreesTitle: 'Worktrees: list, add, open and remove',
  /** `{shortcut}` is a key combination */
  branchesTitle: 'Branches ({shortcut})',
  /** tooltip of the button on the thin strip shown while the sidebar is hidden; `{shortcut}` is e.g. ⌘\ */
  showSidebar: 'Show sidebar ({shortcut})',
  /** tab name */
  commitTab: 'Commit',
  logTab: 'Log',
  /** tab name; `{name}` is a file name */
  annotateTab: 'Annotate: {name}',
  annotateTabTitle: 'Annotate {path}',
  /** tab name; `{a}` and `{b}` are the compared revisions */
  compareTab: 'Compare: {a} ↔ {b}',
  compareTabTitle: 'Compare {a} ↔ {b}',
  overviewTab: 'Overview',
  overviewTabTitle: 'Workspace overview: every repository and worktree',
  review: 'Review',
  reviewTitle: 'Review Changes: this checkout against its base branch since the merge base, uncommitted and untracked files included',
  finish: 'Finish…',
  finishTitle:
    "Finish Worktree: merge, squash or rebase this worktree's branch into the base branch, then remove the worktree and delete the branch",
  /** the same button in the main worktree, on another branch than the base branch */
  finishBranchTitle:
    'Finish Branch: merge, squash or rebase this branch into the base branch, then switch to the base branch and delete this one',
  fetch: 'Fetch',
  fetchTitle: 'Fetch all remotes',
  pull: 'Pull',
  pullTitle: 'Pull ({shortcut}) — right-click for options',
  /** in the toolbar's ⋯ menu: opens the Pull dialog */
  pullOptions: 'Pull with Options…',
  push: 'Push',
  pushTitle: 'Push ({shortcut})',
  /** button: stash the changes */
  stash: 'Stash',
  stashTitle: 'Stash changes',
  stashes: 'Stashes…',
  stashesTitle: 'Stash list',
  refreshTitle: 'Refresh (F5)',
  settings: 'Settings',

  // banner while an operation is in progress
  mergeInProgress: 'Merge in progress',
  rebaseInProgress: 'Rebase in progress',
  cherryPickInProgress: 'Cherry-pick in progress',
  revertInProgress: 'Revert in progress',
  conflictedFiles: { one: '{count} conflicted file', other: '{count} conflicted files' },
  resolveConflicts: 'Resolve Conflicts…',

  // status bar
  ready: 'Ready',
  /** tooltip of the status bar's Cancel button; {title}: the running operation, e.g. "Push main" or "Fetch All" */
  cancelOpTitle: 'Stop {title}',
  /** `{upstream}` is the upstream branch, e.g. origin/main */
  tracking: 'tracking {upstream}',
  trackingGone: 'tracking {upstream} (gone)',
  console: 'Console',
} satisfies Area
