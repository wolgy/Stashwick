import type en from '../en/panels'
import type { Translation } from '../types'

export default {
  more: 'Plus',

  remotesTitle: 'Dépôts distants',
  addRemote: 'Ajouter un dépôt distant…',
  changeUrl: 'Changer l’URL…',
  renameRemote: 'Renommer…',
  copyUrl: 'Copier l’URL',
  removeRemote: 'Supprimer…',
  noUrl: 'aucune URL',
  editRemote: 'Modifier…',
  editRemoteTooltip: 'Changer l’URL de fetch / push',
  noRemotes: 'Aucun dépôt distant. Ajoutez-en un pour pousser et tirer.',
  remotesHint:
    'Double-cliquez pour changer l’URL, clic droit pour renommer ou supprimer. Supprimer un dépôt distant ne modifie jamais rien sur le serveur.',

  stashesTitle: 'Remises',
  stashChanges: 'Mettre les modifications en remise…',
  // README.fr.md: "restaurer (pop)"
  stashPop: 'Restaurer',
  stashPopTooltip: 'Appliquer et supprimer',
  stashApplyTooltip: 'Appliquer, conserver la remise',
  stashDeleteTooltip: 'Supprimer',
  noStashes: 'Aucune remise',
  stashShow: 'Afficher',
  stashShowTooltip: 'Afficher les fichiers et les modifications de cette remise avant de l’appliquer',
  stashBackTooltip: 'Toutes les remises',
  stashLoading: 'Lecture de la remise…',
  stashNoFiles: 'Cette remise ne modifie aucun fichier',
  stashUntrackedOmitted: '{count} autres fichiers non suivis ne sont pas listés',
  stashBranch: 'Branche…',
  stashBranchTooltip:
    'Nouvelle branche là où cette remise a été créée, avec la remise appliquée : pour une remise qui ne s’applique plus à la branche courante',
  stashBranchTitle: 'Nouvelle branche depuis {ref}',
  stashBranchHelp:
    'La branche part du commit sur lequel la remise a été créée et est extraite ; la remise y est appliquée puis retirée de la liste. Git refuse si des modifications non validées gênent.',
  stashBranchOk: 'Créer la branche',
  stashBranchOp: 'Branche {branch} depuis la remise {ref}',
  stashBranchDone: '{branch} extraite avec la remise appliquée',
  dropStashTitle: 'Supprimer la remise',
  dropStashConfirm: 'Supprimer {ref} « {message} » ? Cette action est irréversible.',
  dropStashOk: 'Supprimer',
  stashPopOp: 'Stash pop {ref}',
  stashApplyOp: 'Stash apply {ref}',
  stashDropOp: 'Stash drop {ref}',

  worktreesTitle: 'Arbres de travail',
  pruneStale: 'Purger les obsolètes',
  pruneStaleTooltip: 'Oublier les arbres de travail dont le dossier a été supprimé',
  newWorktree: 'Nouvel arbre de travail…',
  openInStashwick: 'Ouvrir dans Stashwick',
  unlockWorktree: 'Déverrouiller',
  lockWorktree: 'Verrouiller…',
  moveWorktree: 'Déplacer…',
  removeWorktree: 'Supprimer…',
  tagMain: 'principal',
  tagCurrent: 'actuel',
  tagLocked: 'verrouillé',
  tagMissing: 'manquant',
  bare: '(nu)',
  detachedAt: 'détaché {hash}',
  openWorktreeTooltip: 'Basculer Stashwick vers cet arbre de travail',
  openInEditorTooltip: 'Ouvrir dans l’éditeur',
  worktreesHint:
    'Une branche ne peut être extraite que dans un seul arbre de travail à la fois. Double-cliquez pour ouvrir, clic droit pour plus d’actions.',

  consoleTitle: 'Console',
  clearConsole: 'Effacer',
  noOperations: 'Aucune opération pour l’instant.',
} satisfies Translation<typeof en>
