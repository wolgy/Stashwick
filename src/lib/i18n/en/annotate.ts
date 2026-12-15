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
