import type { Area } from '../types'

/** The Log tab (src/components/LogView.svelte). */
export default {
  // commit context menu
  copyRevisionNumber: 'Copy Revision Number',
  copy: 'Copy',
  copySubject: 'Subject',
  copyMessage: 'Message',
  copyPatch: 'Patch',
  undoCommit: 'Undo Commit',
  editCommitMessage: 'Edit Commit Message…',
  fixupCommit: 'Fixup Commit…',
  rebaseFromHere: 'Interactively Rebase from Here…',
  checkoutRevision: 'Checkout Revision',
  /** a submenu with a branch's menu; {branch}: a local or remote branch name */
  branchMenu: "Branch '{branch}'",
  /** a submenu listing the branch submenus when a commit has more than 2 branches */
  branchesMenu: 'Branches',
  /** a submenu with a tag's menu; {tag}: a tag name */
  tagMenu: "Tag '{tag}'",
  /** a submenu listing the tag submenus when a commit has more than 1 tag */
  tagsMenu: 'Tags',
  /** Shown instead of the branch submenus on a commit without a branch (besides the current one) */
  rebaseOntoCommit: 'Rebase onto This Commit',
  newBranch: 'New Branch…',
  newWorktreeHere: 'New Worktree at This Revision…',
  newTag: 'New Tag…',
  cherryPick: 'Cherry-Pick',
  revertCommit: 'Revert Commit',
  cherryPickOptions: 'Cherry-Pick with Options…',
  revertCommitOptions: 'Revert Commit with Options…',
  resetHere: 'Reset Current Branch to Here…',
  compareWithCurrent: 'Compare with Current',
  compareWithWorkingTree: 'Compare with Working Tree',
  openOnRemote: 'Open Commit on Remote',
  // menu for several selected commits
  copyRevisionNumbers: 'Copy Revision Numbers',
  compareTwo: 'Compare These 2 Commits',
  squashCommits: { one: 'Squash {count} Commit…', other: 'Squash {count} Commits…' },
  /** Shown disabled when the selection holds a merge commit. */
  squashCommitsNoMerges: { one: 'Squash {count} Commit… (no merge commits)', other: 'Squash {count} Commits… (no merge commits)' },
  // branch tree
  showInLogOnly: 'Show in Log Only',
  /** branch tree menu: scroll the full Log to the commit the branch or tag points to, without filtering */
  jumpToBranchHead: 'Jump to Branch Head',
  /** the Log's text, user or path filter leaves out the commit a branch or tag points to, so the Log can't scroll to it */
  jumpHidden: 'The text, user or path filter hides the head of {branch}.',
  filterBranches: 'Filter branches',
  /** tooltip of the × on the branch-filter chip above the log */
  clearBranchFilter: 'Clear the branch filter',
  /** tooltip of the eye icon on a branch or tag in the branch tree; the Log then shows only the branches that have an eye */
  eyeShow: 'Show in the Log, with the other branches that have an eye',
  /** tooltip of the eye icon on a branch or tag the Log shows; when no eye is left, the Log shows all branches */
  eyeHide: 'Stop showing in the Log',
  allBranches: 'All branches',
  headCurrent: 'HEAD (Current Branch)',
  /** Branch tree section: local branches */
  local: 'Local',
  /** Branch tree section: remote branches */
  remote: 'Remote',
  tags: 'Tags',
  /** Tooltip of a local branch; {upstream}: its remote-tracking branch */
  tracks: 'tracks {upstream}',
  /** Tooltip of a local branch without a remote-tracking branch */
  noUpstream: 'no upstream',
  /** Second tooltip line of a branch; {worktree}: a folder path */
  checkedOutInWorktreeLine: 'checked out in worktree {worktree}',
  /** {worktree}: a folder path */
  checkedOutInWorktree: 'Checked out in worktree {worktree}',
  /** The branch's upstream was deleted on the remote */
  gone: 'gone',
  /** small mark next to the base branch in the branch tree: keep it short */
  baseMark: 'base',
  baseTip: 'Base branch, found automatically (origin/HEAD, else main or master): Review Changes and Compare Branches… compare against it, Finish Worktree merges into it. To choose another: right-click a remote branch → Use as Base Branch…',
  baseTipChosen: 'Base branch, chosen with Use as Base Branch…: Review Changes and Compare Branches… compare against it, Finish Worktree merges into it, and it is protected. Undo: right-click → Reset Base Branch to Automatic.',
  // file context menu
  showDiff: 'Show Diff',
  /** {hash}: a short commit hash */
  annotateAt: 'Annotate at {hash}',
  showHistory: 'Show History',
  // filters
  filterText: 'Text or hash in message',
  filterUser: 'User',
  filterPath: 'Path',
  /** Button: clears the filters */
  clear: 'Clear',
  /** Accessible name of the menu that picks the commit order */
  order: 'Commit order',
  /** The two commit orders, each followed by its tooltip */
  orderDate: 'By Date',
  orderTopo: 'Topologically',
  orderDateTip: 'Newest commits first, across all branches',
  orderTopoTip: "Each branch's commits kept together, however old they are",
  /** Checkbox in the Log's filter bar (git log --first-parent) */
  firstParent: 'First parent only',
  firstParentTip: 'Follow only the first parent of merge commits: each merge is one row, without the commits it brought in. Shows what was merged into a branch, and when.',
  // columns and commit details
  subject: 'Subject',
  author: 'Author',
  date: 'Date',
  hash: 'Hash',
  colGrip: 'Drag to resize · double-click to fit content',
  colGripAuto: 'Drag to resize · double-click to fit content (auto)',
  noCommits: 'No commits',
  inMain: 'Already on a main branch',
  notInMain: 'Not on a main branch yet',
  /** tooltip of a commit's dot in the graph: on a local main branch (main, master or the remote's default
   * or the base branch's name), not yet on the remote's (protected) one */
  inLocalMainOnly: 'On a local main branch, not yet on the remote’s main branch',
  /** Tooltip of a ref label: HEAD */
  refHead: 'head',
  /** Tooltip of a ref label: a local branch */
  refLocal: 'local',
  /** Tooltip of a ref label: a remote branch */
  refRemote: 'remote',
  /** Tooltip of a ref label: a tag */
  refTag: 'tag',
  /** Tooltip of a label standing for a local branch and its remote branch, e.g. `origin & main` */
  refLocalRemote: 'local and remote',
  /** Tooltip lines of a commit's labels when only the first label of each kind shows; {names}: the names, comma-separated */
  refGroupLocal: 'Local branches: {names}',
  refGroupRemote: 'Remote branches: {names}',
  refGroupTag: 'Tags: {names}',
  /** Label in the commit details (noun) */
  commit: 'Commit',
  /** Button: copies the commit hash */
  copyHash: 'copy',
  /** context menu of a link in a commit message */
  openLink: 'Open Link',
  copyLink: 'Copy Link',
  committer: 'Committer',
  refs: 'Refs',
  parents: 'Parents',
  /** Label in the commit details: the branches whose history includes the commit (where it has got to) */
  inBranches: 'In',
  inBranchesTip: 'The local and remote branches that contain this commit',
  inBranchesLoading: 'Looking…',
  inBranchesNone: 'Not on any branch',
  inBranchesFailed: 'Could not read the branches',
  /** after the first branches; the tooltip lists the others */
  inBranchesMore: { one: 'and {count} more', other: 'and {count} more' },
  selectCommit: 'Select a commit',
  previousFile: 'Previous file',
  nextFile: 'Next file',
} satisfies Area
