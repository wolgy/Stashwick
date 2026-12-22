import type { Area } from '../types'

/** The diff viewer (src/components/DiffView.svelte). */
export default {
  annotating: 'Annotating…',
  annotatedInPart: 'Annotated in part (the file is too long)',
  notCommittedYet: 'Not committed yet',
  /** Last line of a commit's tooltip; {hash} is a short commit hash */
  doubleClickToShow: 'Double-click to show {hash} in the Log',
  showTheseLines: 'Show these lines',
  unchangedLines: { one: '{count} unchanged line', other: '{count} unchanged lines' },
  linesSelected: { one: '{count} line selected', other: '{count} lines selected' },
  stageSelected: 'Stage Selected',
  rollbackSelected: 'Rollback Selected',
  unstageSelected: 'Unstage Selected',
  /** Button: clear the selected lines */
  clear: 'Clear',
  hideAnnotationsTip: 'Hide the annotations',
  annotateBothTip: 'Annotate both sides with Git Blame',
  closeAnnotations: 'Close Annotations',
  /** Button (verb): show git blame beside the lines */
  annotate: 'Annotate',
  /** Button: open the file of the working tree (not the version shown) in the editor set in Settings */
  openInEditor: 'Open in Editor',
  openInEditorTip: 'Open the working-tree file in your editor',
  /** Tooltip of the greyed-out Open in Editor button: the file was deleted or renamed since */
  notInWorkingTree: 'The working tree has no such file',
  /** Button, on or off: the diff leaves out lines that differ only in spaces and tabs */
  ignoreWhitespace: 'Ignore Whitespace',
  ignoreWhitespaceTip: 'Leave out lines that differ only in spaces and tabs',
  /** the same tooltip where lines can be staged */
  ignoreWhitespaceStagingTip: "Leave out lines that differ only in spaces and tabs; lines and hunks can't be staged meanwhile",
  /** above the diff, instead of selectTip, while whitespace is ignored */
  ignoringTip: 'Whitespace is ignored: to stage or roll back lines, turn Ignore Whitespace off.',
  /** instead of a diff: ignoring whitespace leaves no changed line */
  onlyWhitespace: 'Only whitespace changed',
  showWholeFileTip: 'Show the whole file',
  foldUnchangedTip: 'Fold the unchanged lines',
  showWholeFile: 'Show Whole File',
  collapseUnchanged: 'Collapse Unchanged',
  unified: 'Unified',
  sideBySide: 'Side-by-side',
  selectFile: 'Select a file to see changes',
  binaryFile: 'Binary file',
  /** Heading above the old version of a changed image (left), after a red − */
  imageOld: 'Old version',
  /** Heading above the new version of a changed image (right), after a green + */
  imageNew: 'New version',
  /** Beside a changed image's heading: its size in pixels and its file size, e.g. "640 × 480 · 12.3 kB" */
  imageInfo: '{width} × {height} · {size}',
  /** {size}: the file size, e.g. "12.3 MB" */
  imageTooLarge: 'Image too large to display ({size})',
  imageUnreadable: 'This image cannot be displayed',
  tooLarge: 'File too large to display',
  modeChanged: 'File mode changed',
  renamedNoChanges: 'Renamed without content changes',
  noContentChanges: 'No content changes',
  stageHunk: 'Stage Hunk',
  rollbackHunk: 'Rollback Hunk',
  unstageHunk: 'Unstage Hunk',
  /** {n}: the number of lines, formatted */
  moreLinesHidden: { one: '{n} more line not shown.', other: '{n} more lines not shown.' },
  showAll: 'Show all',
  selectTip: 'Tip: click or drag over line numbers to select lines (Shift-click for a range), then stage or roll back just those lines.',
} satisfies Area
