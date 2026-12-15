import type en from '../en/annotate'
import type { Translation } from '../types'

export default {
  notCommittedYet: 'Pas encore commité',
  notCommittedYetTip: 'Pas encore commité (arbre de travail)',
  asPath: 'sous le nom {path}',
  clickForDetails: 'Cliquer pour les détails · double-cliquer pour afficher dans le Journal',
  showInLog: 'Afficher dans le Journal',
  annotatePrevious: 'Annoter la révision précédente',
  copyRevision: 'Copier le numéro de révision',
  copySubject: 'Copier le sujet',
  backTip: 'Revenir à la révision plus récente',
  back: 'Retour',
  atRev: 'à {rev}',
  workingTree: 'arbre de travail',
  lineCount: { one: '{n} ligne', many: '{n} lignes', other: '{n} lignes' },
  commitCount: { one: '{n} commit', many: '{n} commits', other: '{n} commits' },
  firstAnnotated: { one: '{n} première ligne annotée', many: '{n} premières lignes annotées', other: '{n} premières lignes annotées' },
  annotating: 'Annotation…',
  openInEditor: 'Ouvrir dans l’éditeur',
  emptyFile: 'Fichier vide',
  workingTreeChanges: '— modifications dans l’arbre de travail',
  annotatePreviousTip: 'Annoter {path} à {rev}',
  noEarlierRevision: 'Aucune révision antérieure',
  copyHash: 'Copier le hash',
  hideDetails: 'Masquer les détails',
} satisfies Translation<typeof en>
