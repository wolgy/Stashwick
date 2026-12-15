import type { Area } from '../types'

/** The conflict resolver (src/components/MergeTool.svelte). */
export default {
  unresolvedTitle: 'Unresolved Conflicts',
  unresolvedConfirm: {
    one: '{count} conflict is not resolved. Save with conflict markers and mark the file as resolved anyway?',
    other: '{count} conflicts are not resolved. Save with conflict markers and mark the file as resolved anyway?',
  },
  saveAnyway: 'Save Anyway',
  /** Console entry title; {path} is the file */
  resolveOp: 'Resolve {path}',
  resolvedToast: '{path} resolved',
  title: 'Merge Conflict: <code>{path}</code>',
  conflictsSummary: { one: '{count} conflict, {unresolved} unresolved', other: '{count} conflicts, {unresolved} unresolved' },
  autoMerged: { one: '{count} change merged automatically', other: '{count} changes merged automatically' },
  openInEditorTip: 'Open the file (with conflict markers) in your editor',
  openInEditor: 'Open in Editor',
  binaryChoose: 'Binary file — choose which version to keep.',
  /** {ours}, {theirs}: the two sides' branch or commit names */
  deletedOursModifiedTheirs: 'Deleted in {ours}, modified in {theirs}.',
  /** {ours}, {theirs}: the two sides' branch or commit names */
  modifiedOursDeletedTheirs: 'Modified in {ours}, deleted in {theirs}.',
  /** {label}: the side's branch or commit name */
  deleteFileSide: 'Delete file — {label}',
  /** {label}: the side's branch or commit name */
  keepSide: 'Keep — {label}',
  /** Column heading: the merged file */
  result: 'Result',
  unchangedLines: { one: '{count} unchanged line', other: '{count} unchanged lines' },
  acceptThisSideTip: 'Accept this side',
  /** Button (verb), next to an arrow */
  accept: 'Accept',
  /** Take the left side */
  left: 'Left',
  /** Take the right side */
  right: 'Right',
  leftRight: 'Left+Right',
  rightLeft: 'Right+Left',
  /** Take the common ancestor's version */
  base: 'Base',
  baseTip: "Keep the common ancestor's version",
  /** Edit the result by hand */
  edit: 'Edit',
  reset: 'Reset',
  acceptLeftWhole: 'Accept Left (whole file)',
  acceptRightWhole: 'Accept Right (whole file)',
  allToLeft: 'All conflicts → Left',
  allToRight: 'All conflicts → Right',
  saveMarkResolved: 'Save & Mark Resolved',
} satisfies Area
