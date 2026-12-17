import type { Area } from '../types'

/** The sidebar (src/components/Sidebar.svelte). */
export default {
  /** small caption above the workspace name */
  workspaceCaption: 'WORKSPACE',
  switchWorkspace: 'Switch workspace',
  /** `{title}` is the running bulk operation, e.g. "Fetching all repositories" */
  bulkProgress: '{title}: {done} of {total} done',
  filterPlaceholder: 'Filter repositories',
  dragToReorder: 'Drag to reorder',
  showWorktrees: { one: 'Show {count} worktree', other: 'Show {count} worktrees' },
  hideWorktrees: 'Hide worktrees',
  linkedWorktrees: { one: '{count} linked worktree', other: '{count} linked worktrees' },
  linkedWorktree: 'Linked worktree',
  fetchPullFailed: 'Fetch / Pull failed (details in the Console):\n{error}',
  pullFailed: 'Pull failed (details in the Console):\n{error}',
  conflicts: 'Conflicts',
  changedFiles: 'Changed files',
  /** `{time}` is a clock time: when the counts were read */
  changedFilesAsOf: 'Changed files (as of {time})',
  ahead: 'Ahead',
  behind: 'Behind',
  locked: 'Locked',
  /** `{reason}` is the reason given when the worktree was locked */
  lockedReason: 'Locked: {reason}',
  noMatch: 'No match.',
  noRepos: 'No repositories in this workspace yet.',
  addRepository: '+ Add Repository',
  clone: 'Clone…',
  cloneTitle: 'Clone Repository…',
  init: 'Init…',
  initTitle: 'Init Repository… (git init in a folder)',
  scanFolder: 'Scan Folder…',
  scanFolderTitle: 'Find all repositories inside a folder',

  // worktree menu
  unlock: 'Unlock',
  lock: 'Lock…',
  worktrees: 'Worktrees…',
  removeWorktree: 'Remove…',

  // adding repositories
  addReposDialog: 'Add Git repositories',
  scanFolderDialog: 'Scan a folder for Git repositories',
  noReposFound: 'No Git repositories found (searched 3 levels deep).',
  foundRepos: { one: 'Found {count} repository', other: 'Found {count} repositories' },
  pickReposMessage: 'Select the repositories to add to this workspace:',
  addSelected: 'Add selected',

  // workspace menu
  workspaceOverview: 'Workspace Overview',
  fetchAll: 'Fetch All Repositories',
  pullAll: 'Pull All (Fast-Forward Only)',
  newWorkspace: 'New Workspace…',
  newWorkspaceTitle: 'New Workspace',
  /** field label: the workspace's name */
  workspaceName: 'Name',
  sortByName: 'Sort Repositories by Name',
  sortByPath: 'Sort Repositories by Path',
  sortByLastModified: 'Sort Repositories by Last Modified',
  /** workspace menu: folds every section and every repository's worktrees in the list */
  collapseAll: 'Collapse All',
  /** workspace menu: unfolds every section and every repository's worktrees in the list */
  expandAll: 'Expand All',
  /** tooltip of the button that hides the whole sidebar; `{shortcut}` is e.g. ⌘\ */
  hideSidebar: 'Hide sidebar ({shortcut})',
  renameWorkspace: 'Rename Workspace…',
  renameWorkspaceTitle: 'Rename Workspace',
  deleteWorkspace: 'Delete Workspace',
  deleteWorkspaceConfirm: 'Delete workspace "{name}"? Repositories on disk are not touched.',

  // repository menu
  openInEditor: 'Open in Editor',
  openInTerminal: 'Open in Terminal',
  remotes: 'Remotes…',
  /** `{workspace}` is another workspace's name */
  moveToWorkspace: 'Move to "{workspace}"',
  alsoAddToWorkspace: 'Also add to "{workspace}"',
  moveToTop: 'Move to Top',
  moveUp: 'Move Up',
  moveDown: 'Move Down',
  moveToBottom: 'Move to Bottom',
  removeFromWorkspace: 'Remove from Workspace',
  /** Puts the repository under a section: a foldable heading in the workspace's list */
  moveToSection: 'Move to Section…',
  /** {repo}: a repository's folder name */
  moveToSectionTitle: 'Move {repo} to Section',
  /** field label: the section to move the repository to */
  section: 'Section',
  /** option: the repository is listed above the sections, in none of them */
  noSection: '(No section)',
  /** field label: a new section's name, used instead of the one picked above when filled in */
  orNewSection: 'Or a new section',
  /** button */
  move: 'Move',

  // sections: foldable headings in the workspace's list (their header's right-click menu)
  newSection: 'New Section…',
  newSectionTitle: 'New Section',
  /** field label: the section's name */
  sectionName: 'Name',
  showSection: { one: 'Show {count} repository', other: 'Show {count} repositories' },
  hideSection: 'Hide the repositories',
  /** on a folded section's header: repositories or worktrees in it that are behind, diverged, in conflict, mid-merge or whose last fetch failed */
  sectionAttention: { one: '{count} needs attention', other: '{count} need attention' },
  sectionOverview: 'Section Overview',
  fetchSection: 'Fetch All in Section',
  pullSection: 'Pull All in Section (Fast-Forward Only)',
  renameSection: 'Rename Section…',
  renameSectionTitle: 'Rename Section',
  moveSectionUp: 'Move Section Up',
  moveSectionDown: 'Move Section Down',
  /** its repositories stay in the workspace, in no section */
  deleteSection: 'Delete Section (Keep Repositories)',
} satisfies Area
