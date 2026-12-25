import type en from '../en/settings'
import type { Translation } from '../types'

export default {
  language: 'Langue',
  languageAuto: 'Langue du système',

  title: 'Paramètres',
  saved: 'Paramètres enregistrés',
  sectionAppearance: 'Apparence',
  sectionGit: 'Git',
  sectionEditor: 'Éditeur et terminal',
  sectionRepositories: 'Dépôts',
  gitExecutable: 'Exécutable Git',
  gitExecutableHint: 'Laissez vide pour utiliser « git » du PATH.',
  editorCommand: 'Commande de l’éditeur',
  editorCommandHint: 'Les chemins des fichiers sont ajoutés à la fin de cette commande.',
  editorExamples:
    'p. ex. <code>zed</code>, <code>code</code>, <code>subl</code>, <code>idea</code> ; mettez entre guillemets un chemin contenant des espaces : <code>"C:\\Program Files\\…\\subl.exe"</code>',
  editorsFound: 'Trouvés sur cet ordinateur :',
  useEditorTip: 'Utiliser {command}',
  moreEditors: { one: '{count} de plus', other: '{count} de plus' },
  fewerEditors: 'Afficher moins',
  editorsFoundNote: 'Trouvés dans la liste des apps installées de cet ordinateur et dans le PATH ; rien n’est envoyé nulle part.',
  findEditors: 'Rechercher les éditeurs installés',
  findEditorsHelp:
    'Affiche un bouton pour chaque éditeur installé sur cet ordinateur, pour remplir la commande de l’éditeur. Désactivé : Stashwick ne recherche pas d’éditeurs.',
  browseEditorTip: 'Choisir le programme de l’éditeur (sur macOS, son app)',
  chooseEditor: 'Choisir l’éditeur',
  terminal: 'Terminal',
  terminalSystem: 'Celui du système ({name})',
  terminalSystemNone: 'Celui du système (aucun trouvé)',
  terminalCustom: 'Commande personnalisée',
  terminalHelp:
    'L’application de terminal qu’« Ouvrir dans le terminal » (sur un dépôt ou un worktree de la barre latérale) ouvre dans ce dossier.',
  terminalCommandHint:
    'Le dossier est ajouté à la fin de cette commande, ou placé là où se trouve <code>{dir}</code> : p. ex. <code>wezterm start --cwd</code>, <code>foot --working-directory={dir}</code>. Sur macOS, <code>open -na NomApp --args …</code> trouve l’application où qu’elle soit installée.',
  pullStrategy: 'Stratégie de pull',
  pullMerge: 'Fusion',
  pullRebase: 'Rebase',
  pullStrategyHelp: 'Comment Tirer combine les nouveaux commits de la branche distante avec les vôtres.',
  autoFetch: 'Récupérer automatiquement',
  autoFetchHelp:
    'Récupérer régulièrement les dépôts de l’espace de travail tant que Stashwick a le focus, pour que les nombres de commits en avance et en retard soient à jour. Aucune connexion n’est demandée, et la récupération s’arrête quand vous lancez une opération. Dans un terminal, git push --force-with-lease seul ne protège plus les commits récupérés que vous n’avez pas encore vus ; git config --global push.useForceIfIncludes true rétablit cette protection.',
  autoFetchMinutes: 'Minutes entre deux récupérations',
  autoFetchMinutesHelp: 'Au moins 1. Un dépôt dont la récupération échoue sans cesse est réessayé de moins en moins souvent.',
  logPageSize: 'Taille de page du Journal',
  logPageSizeHelp: 'Nombre de commits que le Journal charge à la fois ; au moins 100.',
  treeClick: 'Sur un simple clic dans l’arbre des branches',
  treeClickHelp:
    'Le double-clic extrait toujours la branche ; le clic droit propose à la fois Aller à la tête de la branche et Afficher seulement dans le Journal.',
  treeClickJump: 'Aller à la tête de la branche',
  treeClickFilter: 'Filtrer le Journal',
  treeClickNone: 'Ne rien faire',
  hiddenWorktreeDirs: 'Masquer les arbres de travail de ces dossiers',
  hiddenWorktreeDirsHint: 'Un par ligne.',
  hiddenWorktreeDirsHelp:
    'Masqués dans la barre latérale uniquement ; le panneau Arbres de travail les liste toujours. Un chemin masque ce dossier et tout ce qu’il contient ; un nom seul masque tout dossier portant ce nom.',
  watchFiles: 'Surveiller les modifications des fichiers',
  watchFilesHelp:
    'Actualiser dès que des fichiers, des branches ou HEAD changent sur le disque dans un dépôt ou un arbre de travail de l’espace de travail. Désactivé : le dépôt ouvert est vérifié toutes les 4 secondes tant que Stashwick a le focus, et les autres toutes les 30 secondes.',
  sectionLog: 'Journal',
  logLabelsFirst: 'Afficher les étiquettes de branche avant le message du commit',
  logLabelsFirstHelp: 'Désactivé : les étiquettes suivent le message, et les messages restent alignés.',
  logCompactLabels: 'N’afficher que la première étiquette',
  logCompactLabelsHelp:
    'Chaque commit a une étiquette : la première branche ou le premier tag ; les icônes de tag empilées devant indiquent combien elle en regroupe (comme IntelliJ IDEA). Survolez l’étiquette pour toutes les voir.',
  logTagLabels: 'Afficher les noms des tags dans les lignes du journal',
  logTagLabelsHelp: 'Désactivé : les tags n’apparaissent que dans les détails du commit et l’arbre des branches.',
  theme: 'Thème',
  themeAuto: 'Thème du système',
  themeDark: 'Sombre',
  themeLight: 'Clair',
  syntaxColors: 'Coloration syntaxique dans les diffs',
  syntaxColorsHelp: 'Colorer le code selon son langage. Désactivé : texte brut.',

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
  cliLinuxHint: '<code>{name} .</code> dans un terminal ouvre le dépôt où vous vous trouvez, <code>{name} path/to/repo</code> un autre.',
  cliWindowsRun: 'Pour ouvrir le dépôt où vous vous trouvez depuis PowerShell, exécutez',
  cliWindowsAddToPath: 'ou ajoutez <code>{dir}</code> à votre PATH et exécutez <code>{name} .</code>',
} satisfies Translation<typeof en>
