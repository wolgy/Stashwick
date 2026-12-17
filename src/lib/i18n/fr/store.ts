import type en from '../en/store'
import type { Translation } from '../types'

export default {
  loadConfigFailed: 'Impossible de charger la configuration : {error}',
  copied: '{name} copié',
  copyFailed: 'Impossible de copier {name}',
  copyToast: 'Copier le message',
  toastCopied: 'Copié',
  copyToastFailed: 'Impossible de copier le message',
  notWatching: '{repo} n’est pas surveillé ; vérification toutes les quelques secondes à la place',
  opFailed: 'Échec de {title} :\n{error}',
  reposAdded: {
    one: '{count} dépôt ajouté à {workspace}',
    many: '{count} dépôts ajoutés à {workspace}',
    other: '{count} dépôts ajoutés à {workspace}',
  },
  openRepoFailed: 'Impossible d’ouvrir le dépôt',
  repoAdded: '{repo} ajouté à {workspace}',
} satisfies Translation<typeof en>
