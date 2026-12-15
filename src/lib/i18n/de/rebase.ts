import type en from '../en/rebase'
import type { Translation } from '../types'

export default {
  hintPick: 'Commit behalten',
  hintReword: 'Commit behalten, Nachricht ändern',
  hintEdit: 'Nach diesem Commit anhalten, um ihn zu amenden, dann Fortsetzen',
  hintSquash: 'Mit dem Commit darüber zusammenführen und die gemeinsame Nachricht bearbeiten',
  hintFixup: 'Mit dem Commit darüber zusammenführen, Nachricht dieses Commits verwerfen',
  hintDrop: 'Commit entfernen',
  // {action} is the git verb (squash/fixup), so it is quoted rather than conjugated.
  cantCombine: '„{action}“ ist für {hash} nicht möglich: Darüber gibt es keinen behaltenen Commit, mit dem er zusammengeführt werden kann.',
  allDropped: 'Alle Commits werden verworfen. Behalte mindestens einen.',
  emptyMessage: 'Die Nachricht für {hash} ist leer.',
  title: 'Interaktiv ab {from} rebasen',
  help: 'Älteste zuerst: Die Commits werden von oben nach unten angewendet. Squash und fixup führen einen Commit mit dem behaltenen Commit darüber zusammen. Ziehen oder Alt+↑/↓ zum Umsortieren; P R E S F D setzen die Aktion.',
  dragToReorder: 'Ziehen zum Umsortieren',
  squashedInto: 'Gesquasht in {hash} {subject}',
  fixedUpInto: 'Per Fixup in {hash} {subject}',
  intoHash: 'in {hash}',
  nothingToCombineInto: 'nichts zum Zusammenführen',
  alreadyPushedTo: 'Bereits nach {upstream} gepusht',
  pushed: 'gepusht',
  rewordInCombined: 'Die neue Nachricht wird unten in der zusammengeführten Nachricht festgelegt.',
  newCommitMessage: 'Neue Commit-Nachricht',
  combinedFor: {
    one: 'Zusammengeführte Nachricht für <code>{hash}</code> + {count} Commit ({hashes})',
    other: 'Zusammengeführte Nachricht für <code>{hash}</code> + {count} Commits ({hashes})',
  },
  rebuildMessage: 'Aus den Commit-Nachrichten neu erstellen',
  reset: 'Zurücksetzen',
  allPushed: 'Diese Commits sind bereits nach {upstream} gepusht. Nach dem Rebase musst du einen Force-Push ausführen.',
  somePushed: {
    one: '{count} dieser Commits ist bereits nach {upstream} gepusht. Nach dem Rebase musst du einen Force-Push ausführen.',
    other: '{count} dieser Commits sind bereits nach {upstream} gepusht. Nach dem Rebase musst du einen Force-Push ausführen.',
  },
  editStops: 'Der Rebase hält nach jedem mit edit markierten Commit an: Amende ihn und klicke dann im Banner auf Fortsetzen.',
  result: {
    one: 'Ergebnis: {count} Commit (jetzt {now}). Nicht committete Änderungen werden gestasht und wiederhergestellt.',
    other: 'Ergebnis: {count} Commits (jetzt {now}). Nicht committete Änderungen werden gestasht und wiederhergestellt.',
  },
  undoAll: 'Alle Änderungen an der Liste rückgängig machen',
  startOver: 'Neu beginnen',
  rebasing: 'Rebase läuft…',
  startRebasing: 'Rebase starten',
} satisfies Translation<typeof en>
