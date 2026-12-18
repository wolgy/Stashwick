import type { Area } from '../types'

/** The Annotate (git blame) tab (src/components/AnnotateView.svelte). */
export default {
  notCommittedYet: 'Not committed yet',
  notCommittedYetTip: 'Not committed yet (working tree)',
  /** {path}: the file's name in that commit, when it was renamed since */
  asPath: 'as {path}',
  clickForDetails: 'Click for details · double-click to show in Log',
  showInLog: 'Show in Log',
  annotatePrevious: 'Annotate Previous Revision',
  /** Menu item and button; {line}: a line number */
  showLineHistory: 'Show History for Line {line}',
  /** {start}–{end}: the picked line numbers */
  showLinesHistory: 'Show History for Lines {start}–{end}',
  lineHistoryTip: 'Every commit that changed these lines, each with its change to them (git log -L)',
  pickLinesTip: 'Click a line number to pick the line, Shift-click to pick a range, then show their history',
  /** Title of the line history; {line}, {start}, {end}: line numbers */
  lineN: 'line {line}',
  linesNM: 'lines {start}–{end}',
  lineHistory: 'History',
  /** shown when uncommitted lines above the picked ones moved them: their numbers in the last commit */
  inHead: 'lines {start}–{end} in HEAD',
  inHeadTip: 'Uncommitted changes above them moved these lines; the history follows them as they are in the last commit',
  lineHistoryLoading: 'Reading the history…',
  lineHistoryNone: 'No commit changed these lines',
  lineHistoryItemTip: 'Double-click to show the commit in the Log',
  /** {count}: how many commits are listed */
  lineHistoryTruncated: { one: 'Only the newest {count} commit is listed', other: 'Only the newest {count} commits are listed' },
  copyRevision: 'Copy Revision Number',
  copySubject: 'Copy Subject',
  backTip: 'Back to the newer revision',
  back: 'Back',
  /** {rev}: a short hash or a ref name */
  atRev: 'at {rev}',
  workingTree: 'working tree',
  /** the file's length; {n}: the number, formatted. Shown as "{lineCount} · {commitCount}" */
  lineCount: { one: '{n} line', other: '{n} lines' },
  /** how many commits the lines come from; {n}: the number, formatted */
  commitCount: { one: '{n} commit', other: '{n} commits' },
  /** Shown after the counts when only part of the file is annotated; {n}: the number of lines, formatted */
  firstAnnotated: { one: 'first {n} annotated', other: 'first {n} annotated' },
  annotating: 'Annotating…',
  openInEditor: 'Open in Editor',
  emptyFile: 'Empty file',
  workingTreeChanges: '— changes in the working tree',
  /** {path}: a file; {rev}: a short hash */
  annotatePreviousTip: 'Annotate {path} at {rev}',
  noEarlierRevision: 'No earlier revision',
  copyHash: 'Copy Hash',
  hideDetails: 'Hide details',
} satisfies Area
