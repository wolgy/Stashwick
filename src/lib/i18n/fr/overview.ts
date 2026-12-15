import type en from '../en/overview'
import type { Translation } from '../types'

export default {
  conflictedFiles: {
    one: '{count} fichier en conflit',
    many: '{count} fichiers en conflit',
    other: '{count} fichiers en conflit',
  },
  mergeInProgress: 'fusion en cours',
  rebaseInProgress: 'rebase en cours',
  cherryPickInProgress: 'cherry-pick en cours',
  revertInProgress: 'revert en cours',
  lastFetchFailed: 'échec du dernier fetch / pull : {error}',
  divergedFrom: 'a divergé de {upstream} (↑{ahead} ↓{behind})',
  divergedFromUpstream: 'a divergé de l’amont (↑{ahead} ↓{behind})',
  behindBranch: '{count} de retard sur {upstream}',
  behindUpstream: '{count} de retard sur l’amont',
  uncommittedChanges: {
    one: '{count} modification non commitée',
    many: '{count} modifications non commitées',
    other: '{count} modifications non commitées',
  },

  fetch: 'Récupérer',
  pullFastForward: 'Tirer (avance rapide uniquement)',
  compareWith: 'Comparer avec {base}',
  compareWithBase: 'Comparer avec la base',

  repositories: { one: '{count} dépôt', many: '{count} dépôts', other: '{count} dépôts' },
  worktrees: {
    one: '{count} arbre de travail',
    many: '{count} arbres de travail',
    other: '{count} arbres de travail',
  },
  needAttention: {
    one: '{count} demande de l’attention',
    many: '{count} demandent de l’attention',
    other: '{count} demandent de l’attention',
  },
  fetchAll: 'Tout récupérer',
  fetchAllTitle: 'git fetch --all --prune dans chaque dépôt',
  pullAll: 'Tout tirer',
  pullAllTitle: 'Récupérer, puis mettre à jour en avance rapide chaque dépôt et arbre de travail où c’est sans risque',

  needsAttentionFirst: 'Ce qui demande de l’attention d’abord',
  colName: 'Nom',
  colBranch: 'Branche',
  colChanges: 'Modifications',
  aheadBehindTitle: 'Avance / retard sur l’amont',
  colState: 'État',
  colLastCommit: 'Dernier commit',
  colLastFetch: 'Dernier fetch / pull',

  linkedWorktreeOf: 'Arbre de travail lié de {repo}',
  noUpstream: 'aucun amont',
  conflicts: 'Conflits',
  changedFiles: 'Fichiers modifiés',
  aheadToPush: 'En avance (à pousser)',
  behindToPull: 'En retard (à tirer)',
  noteFailed: 'échec : {message}',
  noteSkipped: 'ignoré : {message}',
  openTitle: 'Ouvrir (double-cliquer sur la ligne)',
  fetchTitle: 'Récupérer tous les dépôts distants',
  pull: 'Tirer',
  pullTitle: 'Récupérer, puis avancer rapidement si c’est sans risque',
  compare: 'Comparer',
  compareTitle: 'Comparer {branch} avec {base} (modifications depuis la base de fusion)',
  noBaseTitle: 'Aucune branche main/master avec laquelle comparer',
  review: 'Réviser',
  reviewTitle:
    'Réviser les changements : tout ce qui a changé depuis sa création à partir de {base}, fichiers non commités et non suivis compris, avec marques Vu',
  reviewTitleNoBase:
    'Réviser les changements : tout ce qui a changé depuis sa création à partir de la branche de base, fichiers non commités et non suivis compris, avec marques Vu',
  editor: 'Éditeur',
  openInEditor: 'Ouvrir dans l’éditeur',
  finish: 'Terminer…',
  finishTitle:
    'Terminer l’arbre de travail : fusionner, squasher ou rebaser sa branche dans la branche de base, puis supprimer l’arbre de travail et la branche',
  noRepos: 'Aucun dépôt dans cet espace de travail pour l’instant.',
} satisfies Translation<typeof en>
