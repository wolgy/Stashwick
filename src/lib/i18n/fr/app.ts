import type en from '../en/app'
import type { Translation } from '../types'

export default {
  welcome: 'Pour commencer, ajoutez, clonez ou initialisez un dépôt avec les boutons à gauche.',
  welcomeWorkspaces: 'Les espaces de travail regroupent des dépôts liés ; changez-en avec le sélecteur en haut à gauche.',
  shortcutsHint:
    '{mod}K commit · {mod}Shift+K push · {mod}T pull · {mod}Shift+F / {mod}Shift+T tout récupérer / tout tirer · {mod}B branches · {mod}L journal · {mod}F chercher dans le journal · {mod}1–9 changer de dépôt · F5 actualiser',

  worktreesTitle: 'Arbres de travail : lister, ajouter, ouvrir et supprimer',
  branchesTitle: 'Branches ({shortcut})',
  showSidebar: 'Afficher la barre latérale ({shortcut})',
  commitTab: 'Commit',
  logTab: 'Journal',
  annotateTab: 'Annoter : {name}',
  annotateTabTitle: 'Annoter {path}',
  compareTab: 'Comparer : {a} ↔ {b}',
  compareTabTitle: 'Comparer {a} ↔ {b}',
  overviewTab: 'Vue d’ensemble',
  overviewTabTitle: 'Vue d’ensemble de l’espace de travail : chaque dépôt et arbre de travail',
  review: 'Réviser',
  reviewTitle:
    'Réviser les changements : ce checkout comparé à sa branche de base depuis la base de fusion, fichiers non commités et non suivis compris',
  finish: 'Terminer…',
  finishTitle:
    'Terminer l’arbre de travail : fusionner, squasher ou rebaser la branche de cet arbre de travail dans la branche de base, puis supprimer l’arbre de travail et la branche',
  finishBranchTitle:
    'Terminer la branche : fusionner, squasher ou rebaser cette branche dans la branche de base, puis basculer vers la branche de base et supprimer celle-ci',
  fetch: 'Récupérer',
  fetchTitle: 'Récupérer tous les dépôts distants',
  pull: 'Tirer',
  pullTitle: 'Tirer ({shortcut}) — clic droit pour les options',
  pullOptions: 'Tirer avec options…',
  push: 'Pousser',
  pushTitle: 'Pousser ({shortcut})',
  stash: 'Remiser',
  stashTitle: 'Mettre les modifications en remise',
  stashes: 'Remises…',
  stashesTitle: 'Liste des remises',
  refreshTitle: 'Actualiser (F5)',
  settings: 'Paramètres',

  mergeInProgress: 'Fusion en cours',
  rebaseInProgress: 'Rebase en cours',
  cherryPickInProgress: 'Cherry-pick en cours',
  revertInProgress: 'Revert en cours',
  conflictedFiles: {
    one: '{count} fichier en conflit',
    many: '{count} fichiers en conflit',
    other: '{count} fichiers en conflit',
  },
  resolveConflicts: 'Résoudre les conflits…',

  ready: 'Prêt',
  cancelOpTitle: 'Arrêter {title}',
  tracking: 'suit {upstream}',
  trackingGone: 'suit {upstream} (supprimé)',
  console: 'Console',
} satisfies Translation<typeof en>
