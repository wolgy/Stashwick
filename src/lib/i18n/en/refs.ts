import type { Area } from '../types'

/** Branch and tag pickers (src/components/RefPicker.svelte, BranchesPopup.svelte). */
export default {
  // RefPicker: the kind of each item, shown dimmed after its name
  hintWorkingTree: 'uncommitted changes',
  /** The checked-out branch */
  hintCurrent: 'current',
  /** A local branch */
  hintLocal: 'local',
  /** A remote branch */
  hintRemote: 'remote',
  /** A tag */
  hintTag: 'tag',
  /** Anything else git understands: a hash, HEAD~3… */
  hintRevision: 'revision',
  /** Tooltip; {prefix}: the side of the comparison; {rev}: a branch, tag or revision */
  pickerTitle: '{prefix}: {rev} — click to change',
  /** Tooltip; {prefix}: the side of the comparison */
  pickerTitleWorkingTree: '{prefix}: the working tree — click to change',
  pickerPlaceholder: 'Branch, tag or revision',
  pickerEmpty: 'Type a branch, tag or revision',
  /** On the picker's button while nothing is chosen */
  chooseBranch: 'Choose a branch…',
  /** The picker's list is empty */
  noBranches: 'No branches',
  // BranchesPopup
  /** Enter is a key; keep "Enter" */
  searchPlaceholder: 'Search branches and tags  (Enter = checkout)',
  newBranch: 'New Branch…',
  checkoutTagOrRevision: 'Checkout Tag or Revision…',
  compareBranches: 'Compare Branches…',
  newWorktree: 'New Worktree…',
  manageWorktrees: 'Manage Worktrees…',
  manageRemotes: 'Manage Remotes…',
  /** Section title: local branches */
  local: 'Local',
  /** Section title: remote branches */
  remote: 'Remote',
  tags: 'Tags',
  /** {worktree}: a folder path */
  checkedOutInWorktree: 'Checked out in worktree {worktree}',
  /** Label on a branch checked out in another worktree (noun) */
  worktree: 'worktree',
  /** The branch's upstream was deleted on the remote */
  upstreamGone: 'upstream gone',
  /** Tooltip; {hash}: short commit hash; {subject}: the commit's subject */
  annotatedTagOn: 'Annotated tag on {hash}: {subject}',
  /** Tooltip; {hash}: short commit hash; {subject}: the commit's subject */
  lightweightTagOn: 'Lightweight tag on {hash}: {subject}',
  annotatedTag: 'Annotated tag',
  /** Label on an annotated tag (adjective) */
  annotated: 'annotated',
  /** {query}: the search text */
  noMatch: 'No branches or tags match “{query}”',
} satisfies Area
