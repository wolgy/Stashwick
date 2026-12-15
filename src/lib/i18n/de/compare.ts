import type en from '../en/compare'
import type { Translation } from '../types'

export default {
  sameCommit: '{a} und {b} zeigen auf denselben Commit ({hash}): Es gibt nichts zu vergleichen.',
  alreadyContained: '{b} ist bereits in {a} enthalten und fügt seit der Merge-Base also nichts hinzu. Wechsle zu Direkter Diff, um zu sehen, wie sich die beiden unterscheiden.',
  ownBaseRemote: '{branch} ist selbst der Basis-Branch: Angezeigt wird, was er hat und {remote} nicht (nicht gepushte Commits), sowie seine nicht committeten Änderungen.',
  ownBaseLocal: '{branch} ist selbst der Basis-Branch: Angezeigt werden nur seine nicht committeten Änderungen.',

  changedFiles: 'Geänderte Dateien',
  changesSinceMergeBase: 'Änderungen seit Merge-Base {hash}',
  changedFilesDirect: 'Geänderte Dateien (direkter Diff)',

  showInLog: 'Im Log anzeigen',
  copyRevisionNumber: 'Revisionsnummer kopieren',
  copySubject: 'Betreff kopieren',

  allViewed: 'Alle Dateien sind angesehen',
  noUnviewedAfter: 'Keine nicht angesehene Datei nach dieser',
  noUnviewedBefore: 'Keine nicht angesehene Datei vor dieser',

  showDiff: 'Diff anzeigen',
  annotateAt: 'Annotieren bei {rev}',
  annotate: 'Annotieren',
  showHistory: 'Historie anzeigen',
  copyPath: 'Pfad kopieren',

  workingTreeOnlyB: 'Das Arbeitsverzeichnis kann nur B sein',
  swap: 'A und B vertauschen',
  mergeBaseMode: 'Änderungen seit Merge-Base',
  mergeBaseModeTitle: 'Was B seit dem Abzweigen von A hinzufügt (git diff A...B): zum Prüfen eines Branches',
  directMode: 'Direkter Diff',
  directModeTitle: 'Alles, was sich zwischen A und B unterscheidet (git diff A B)',
  comparing: 'Wird verglichen…',
  mergeBase: 'Merge-Base',
  mergeBaseTitle: 'Merge-Base (gemeinsamer Vorfahr) von A und B: {hash}',
  review: 'Prüfen',
  reviewTitle: 'Änderungen prüfen: der Basis-Branch (A) gegen das Arbeitsverzeichnis dieses Checkouts (B), seit der Merge-Base',

  commitsOnlyIn: 'In {inRef}, nicht in {notRef}',
  commitsOnlyInTitle: 'Commits in {inRef}, die nicht in {notRef} sind',
  noCommits: 'Keine Commits',
  clickToShowInLog: 'Klicken, um im Log anzuzeigen',
  onlyNewest: { one: 'Nur der neueste {n} Commit wird aufgelistet.', other: 'Nur die neuesten {n} Commits werden aufgelistet.' },
  sameCommitEmpty: 'Derselbe Commit',
  noDifferences: 'Keine Unterschiede',
} satisfies Translation<typeof en>
