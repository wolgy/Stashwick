import type en from '../en/settings'
import type { Translation } from '../types'

export default {
  language: 'Langue',
  languageAuto: 'Langue du système',

  title: 'Paramètres',
  saved: 'Paramètres enregistrés',
  gitExecutable: 'Exécutable Git',
  gitExecutableHint: '(vide = « git » du PATH)',
  editorCommand: 'Commande de l’éditeur',
  editorCommandHint: '(les chemins des fichiers sont ajoutés à la suite)',
  editorExamples:
    'p. ex. <code>zed</code>, <code>code</code>, <code>subl</code>, <code>idea</code> ; mettez entre guillemets un chemin contenant des espaces : <code>"C:\\Program Files\\…\\subl.exe"</code>',
  pullStrategy: 'Stratégie de pull',
  pullMerge: 'Fusion',
  pullRebase: 'Rebase',
  logPageSize: 'Taille de page du Journal',
  hiddenWorktreeDirs: 'Masquer les arbres de travail de ces dossiers',
  hiddenWorktreeDirsHint: '(un par ligne)',
  hiddenWorktreeDirsHelp:
    'Masqués dans la barre latérale uniquement ; le panneau Arbres de travail les liste toujours. Un chemin masque ce dossier et tout ce qu’il contient ; un nom seul masque tout dossier portant ce nom.',
  watchFiles: 'Surveiller les modifications des fichiers',
  watchFilesHelp:
    'Actualiser dès que des fichiers, des branches ou HEAD changent sur le disque dans un dépôt ou un arbre de travail de l’espace de travail. Désactivé : le dépôt ouvert est vérifié toutes les 4 secondes tant que Stashwick a le focus, et les autres toutes les 30 secondes.',
  theme: 'Thème',
  themeAuto: 'Thème du système',
  themeDark: 'Sombre',
  themeLight: 'Clair',

  commandLine: 'Ligne de commande',
  installCli: 'Installer l’outil en ligne de commande…',
  installingCli: 'Installation…',
  installCliTitle: 'Installer l’outil en ligne de commande',
  installCliNeedsAdmin:
    'Aucun dossier de votre PATH n’est accessible en écriture sans mot de passe administrateur ; la commande a donc été enregistrée sous {path}. Pour terminer, exécutez ceci dans un terminal :',
  copyCommand: 'Copier la commande',
  installCliDone:
    '{path} installé. Exécutez « stashwick . » dans un terminal pour ouvrir le dépôt où vous vous trouvez, ou « stashwick path/to/repo ».',
  installCliDoneNotOnPath:
    '{path} installé. Exécutez « stashwick . » dans un terminal pour ouvrir le dépôt où vous vous trouvez, ou « stashwick path/to/repo ». Si la commande est introuvable, ajoutez {dir} à votre PATH.',
  cliMacHint:
    'Ajoute une commande <code>stashwick</code> : <code>stashwick .</code> dans un terminal ouvre le dépôt où vous vous trouvez, <code>stashwick path/to/repo</code> un autre. Réinstallez-la après avoir déplacé Stashwick.',
  cliAppImageHint:
    'Pour ouvrir des dépôts avec <code>stashwick .</code> depuis un terminal, ajoutez cette ligne à votre profil de shell (p. ex. <code>~/.bashrc</code>) :',
  cliLinuxHint:
    '<code>{name} .</code> dans un terminal ouvre le dépôt où vous vous trouvez, <code>{name} path/to/repo</code> un autre.',
  cliWindowsRun: 'Pour ouvrir le dépôt où vous vous trouvez depuis PowerShell, exécutez',
  cliWindowsAddToPath: 'ou ajoutez <code>{dir}</code> à votre PATH et exécutez <code>{name} .</code>',
} satisfies Translation<typeof en>
