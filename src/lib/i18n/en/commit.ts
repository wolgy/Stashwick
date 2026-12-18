import type { Area } from '../types'

/** The commit panel (src/components/CommitView.svelte, ChangedFiles.svelte). */
export default {
  // ───── CommitView: file list ─────
  conflictNote: 'This file has merge conflicts. Double-click it or press "Resolve" to open the merge tool.',
  badNamesLeftOut: {
    one: "{count} file left out: the name isn't valid UTF-8. Use a terminal for it.",
    other: "{count} files left out: the name isn't valid UTF-8. Use a terminal for them.",
  },
  /** Console entry title */
  stageFiles: { one: 'Stage {count} file', other: 'Stage {count} files' },
  /** Console entry title */
  unstageFiles: { one: 'Unstage {count} file', other: 'Unstage {count} files' },
  rollbackConfirm: {
    one: 'Roll back {count} file to HEAD? Local changes (staged and unstaged) will be lost.',
    other: 'Roll back {count} files to HEAD? Local changes (staged and unstaged) will be lost.',
  },
  /** Added after rollbackConfirm when some of the files are new */
  rollbackDeletesNew: {
    one: '{count} new file will be deleted from disk.',
    other: '{count} new files will be deleted from disk.',
  },
  rollbackChangesTitle: 'Rollback Changes',
  /** Button and Console entry title (verb) */
  rollback: 'Rollback',
  rollbackLinesTitle: 'Rollback Lines',
  rollbackLinesConfirm: {
    one: 'Discard {count} changed line from the working tree? This cannot be undone.',
    other: 'Discard {count} changed lines from the working tree? This cannot be undone.',
  },
  /** Console entry title */
  stageLinesOp: 'Stage lines',
  /** Console entry title */
  unstageLinesOp: 'Unstage lines',
  /** Console entry title */
  rollbackLinesOp: 'Rollback lines',
  resolveConflict: 'Resolve Conflict…',
  acceptYours: 'Accept Yours',
  acceptTheirs: 'Accept Theirs',
  /** {label}: the side's branch or commit name */
  acceptSide: 'Accept {label}',
  markResolved: 'Mark as Resolved (stage as-is)',
  /** Verb */
  stage: 'Stage',
  /** Verb */
  unstage: 'Unstage',
  rollbackMenu: 'Rollback…',
  addToGitignore: 'Add to .gitignore…',
  openInEditor: 'Open in Editor',
  annotateWithBlame: 'Annotate with Git Blame',
  showHistory: 'Show History',
  unstageAll: 'Unstage All',
  stageAll: 'Stage All',
  rollbackAll: 'Rollback All…',
  refreshTip: 'Refresh the file list',
  stageAllTip: 'Stage all',
  unstageAllTip: 'Unstage all',
  groupedByDirTip: 'Grouped by directory — click for a flat list',
  groupByDirTip: 'Group by directory',
  /** Toggle button: show the files as a folder tree */
  folders: 'Folders',
  workingTreeClean: 'Working tree clean',
  groupConflicts: 'Merge Conflicts',
  groupStaged: 'Staged',
  groupChanges: 'Changes',
  groupUntracked: 'Unversioned Files',
  unstageFolder: 'Unstage folder',
  rollbackFolder: 'Rollback folder',
  stageFolder: 'Stage folder',
  badNameTip: "This name isn't valid UTF-8: Stashwick can't stage or roll back the file",
  /** Button: open the merge tool */
  resolve: 'Resolve',
  /** {n}: the number of rows, formatted */
  moreRowsHidden: { one: '{n} more row not shown.', other: '{n} more rows not shown.' },
  showAll: 'Show all',

  // ───── CommitView: commit box ─────
  messagePlaceholder: 'Commit message',
  mergeMessagePlaceholder: 'Merge commit message (leave empty for the default)',
  /** Checkbox: amend the last commit */
  amend: 'Amend',
  signoff: 'Sign-off',
  stagedCount: '{count} staged',
  /** Button (verb) */
  commit: 'Commit',
  amendCommit: 'Amend Commit',
  commitAndPush: 'Commit and Push…',
  amendAndPush: 'Amend and Push…',
  diffStaged: 'Staged (HEAD ↔ Index)',
  diffUntracked: 'Untracked',
  diffConflict: 'Conflict',
  diffUnstaged: 'Unstaged (Index ↔ Working tree)',

  // ───── ChangedFiles ─────
  changedFiles: 'Changed files',
  /** tooltip of a file's (or the commit's) +N −N line counts */
  lineCountsTip: '{added} lines added, {deleted} lines deleted',
  statusAdded: 'Added',
  statusModified: 'Modified',
  statusDeleted: 'Deleted',
  statusRenamed: 'Renamed',
  statusCopied: 'Copied',
  statusTypeChanged: 'Type changed',
  statusUntracked: 'Untracked',
  /** Tooltip of a file: {status} is e.g. "Modified", {file} the file's path */
  fileStatusTip: '{status}: {file}',
  viewedTip: 'Files marked as viewed. A file whose change differs from when you marked it is unmarked again.',
  viewedProgress: '{viewed}/{total} viewed',
  showViewedTip: 'Show viewed files',
  hideViewedTip: 'Hide viewed files',
  hideViewed: 'Hide viewed',
  allViewed: { other: 'All {count} files viewed' },
  viewedCheckboxTip: 'Viewed (Space)',
} satisfies Area
