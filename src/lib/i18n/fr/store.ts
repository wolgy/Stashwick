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
  signInTitle: 'Connexion',
  signInMessage: 'Git a besoin d’une réponse pour continuer :',
  signInSecret: 'Mot de passe, jeton ou phrase secrète',
  signInText: 'Réponse',
  signIn: 'Se connecter',
  signInHostTitle: 'Hôte inconnu',
  signInHostMessage: 'C’est la première connexion à cet hôte. Vérifiez son empreinte avant de vous connecter : une fois acceptée, elle est ajoutée à vos hôtes connus.',
  signInConnect: 'Se connecter',
  reposAdded: {
    one: '{count} dépôt ajouté à {workspace}',
    many: '{count} dépôts ajoutés à {workspace}',
    other: '{count} dépôts ajoutés à {workspace}',
  },
  openRepoFailed: 'Impossible d’ouvrir le dépôt',
  repoAdded: '{repo} ajouté à {workspace}',
} satisfies Translation<typeof en>
