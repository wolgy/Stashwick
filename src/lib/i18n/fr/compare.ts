import type en from '../en/compare'
import type { Translation } from '../types'

export default {
  sameCommit: '{a} et {b} pointent vers le même commit ({hash}) : il n’y a rien à comparer.',
  alreadyContained:
    '{b} est déjà contenu dans {a} et n’apporte donc rien depuis la base de fusion. Passez au diff direct pour voir en quoi ils diffèrent.',
  ownBaseRemote:
    '{branch} est la branche de base elle-même : cet onglet affiche ce qu’elle contient et que {remote} n’a pas (commits non poussés), ainsi que ses modifications non commitées.',
  ownBaseLocal: '{branch} est la branche de base elle-même : cet onglet n’affiche que ses modifications non commitées.',

  changedFiles: 'Fichiers modifiés',
  changesSinceMergeBase: 'Modifications depuis la base de fusion {hash}',
  changedFilesDirect: 'Fichiers modifiés (diff direct)',

  showInLog: 'Afficher dans le Journal',
  copyRevisionNumber: 'Copier le numéro de révision',
  copySubject: 'Copier le sujet',

  allViewed: 'Tous les fichiers sont vus',
  noUnviewedAfter: 'Aucun fichier non vu après celui-ci',
  noUnviewedBefore: 'Aucun fichier non vu avant celui-ci',

  showDiff: 'Afficher le diff',
  annotateAt: 'Annoter à {rev}',
  annotate: 'Annoter',
  showHistory: 'Afficher l’historique',
  copyPath: 'Copier le chemin',

  workingTreeOnlyB: 'L’arbre de travail ne peut être que B',
  swap: 'Échanger A et B',
  mergeBaseMode: 'Modifications depuis la base de fusion',
  mergeBaseModeTitle: 'Ce que B ajoute depuis sa création à partir de A (git diff A...B) : pour réviser une branche',
  directMode: 'Diff direct',
  directModeTitle: 'Tout ce qui diffère entre A et B (git diff A B)',
  comparing: 'Comparaison…',
  mergeBase: 'base de fusion',
  mergeBaseTitle: 'Base de fusion (ancêtre commun) de A et B : {hash}',
  review: 'Réviser',
  reviewTitle:
    'Réviser les changements : la branche de base (A) contre l’arbre de travail de ce checkout (B), depuis la base de fusion',

  commitsOnlyIn: 'Dans {inRef}, pas dans {notRef}',
  commitsOnlyInTitle: 'Commits de {inRef} absents de {notRef}',
  noCommits: 'Aucun commit',
  clickToShowInLog: 'Cliquer pour afficher dans le Journal',
  onlyNewest: {
    one: 'Seul le commit le plus récent ({n}) est listé.',
    many: 'Seuls les {n} commits les plus récents sont listés.',
    other: 'Seuls les {n} commits les plus récents sont listés.',
  },
  sameCommitEmpty: 'Même commit',
  noDifferences: 'Aucune différence',
} satisfies Translation<typeof en>
