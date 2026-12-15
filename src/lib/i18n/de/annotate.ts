import type en from '../en/annotate'
import type { Translation } from '../types'

export default {
  notCommittedYet: 'Noch nicht committet',
  notCommittedYetTip: 'Noch nicht committet (Arbeitsverzeichnis)',
  asPath: 'als {path}',
  clickForDetails: 'Klicken für Details · Doppelklick zeigt im Log',
  showInLog: 'Im Log anzeigen',
  annotatePrevious: 'Vorherige Revision annotieren',
  copyRevision: 'Revisionsnummer kopieren',
  copySubject: 'Betreff kopieren',
  backTip: 'Zurück zur neueren Revision',
  back: 'Zurück',
  atRev: 'bei {rev}',
  workingTree: 'Arbeitsverzeichnis',
  lineCount: { one: '{n} Zeile', other: '{n} Zeilen' },
  commitCount: { one: '{n} Commit', other: '{n} Commits' },
  firstAnnotated: { one: 'erste {n} annotiert', other: 'erste {n} annotiert' },
  annotating: 'Wird annotiert…',
  openInEditor: 'Im Editor öffnen',
  emptyFile: 'Leere Datei',
  workingTreeChanges: '– Änderungen im Arbeitsverzeichnis',
  annotatePreviousTip: '{path} bei {rev} annotieren',
  noEarlierRevision: 'Keine frühere Revision',
  copyHash: 'Hash kopieren',
  hideDetails: 'Details ausblenden',
} satisfies Translation<typeof en>
