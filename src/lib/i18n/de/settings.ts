import type en from '../en/settings'
import type { Translation } from '../types'

export default {
  language: 'Sprache',
  languageAuto: 'Wie System',

  title: 'Einstellungen',
  saved: 'Einstellungen gespeichert',
  sectionAppearance: 'Darstellung',
  sectionGit: 'Git',
  sectionEditor: 'Editor und Terminal',
  sectionRepositories: 'Repositorys',
  gitExecutable: 'Git-Programm',
  gitExecutableHint: 'Leer lassen, um „git“ aus dem PATH zu verwenden.',
  editorCommand: 'Editor-Befehl',
  editorCommandHint: 'Die Dateipfade werden an diesen Befehl angehängt.',
  editorExamples:
    'z. B. <code>zed</code>, <code>code</code>, <code>subl</code>, <code>idea</code>; setze einen Pfad mit Leerzeichen in Anführungszeichen: <code>"C:\\Program Files\\…\\subl.exe"</code>',
  editorsFound: 'Auf diesem Computer gefunden:',
  useEditorTip: '{command} verwenden',
  moreEditors: { one: '{count} weiterer', other: '{count} weitere' },
  fewerEditors: 'Weniger anzeigen',
  editorsFoundNote: 'Gefunden in der Liste der installierten Apps dieses Computers und im PATH; nichts wird irgendwohin gesendet.',
  findEditors: 'Installierte Editoren suchen',
  findEditorsHelp:
    'Zeigt für jeden auf diesem Computer installierten Editor eine Schaltfläche, die den Editor-Befehl einträgt. Aus: Stashwick sucht nicht nach Editoren.',
  browseEditorTip: 'Das Programm des Editors wählen (unter macOS seine App)',
  chooseEditor: 'Editor wählen',
  terminal: 'Terminal',
  terminalSystem: 'Systemstandard ({name})',
  terminalSystemNone: 'Systemstandard (keines gefunden)',
  terminalCustom: 'Eigener Befehl',
  terminalHelp:
    'Die Terminal-App, die „Im Terminal öffnen“ (bei einem Repository oder Worktree in der Seitenleiste) in diesem Ordner öffnet.',
  terminalCommandHint:
    'Der Ordner wird ans Ende dieses Befehls angehängt oder steht dort, wo <code>{dir}</code> steht: z. B. <code>wezterm start --cwd</code>, <code>foot --working-directory={dir}</code>. Unter macOS findet <code>open -na AppName --args …</code> eine App, wo immer sie installiert ist.',
  pullStrategy: 'Pull-Strategie',
  pullMerge: 'Merge',
  pullRebase: 'Rebase',
  pullStrategyHelp: 'Wie Pull die neuen Commits des Remote-Branches mit deinen zusammenführt.',
  autoFetch: 'Automatisch fetchen',
  autoFetchHelp:
    'Die Repositorys des Workspace regelmäßig fetchen, solange Stashwick im Fokus ist, damit die Ahead- und Behind-Zahlen aktuell sind. Dabei wirst du nie nach einer Anmeldung gefragt, und der Fetch stoppt, wenn du eine Operation startest. Im Terminal schützt git push --force-with-lease allein dann keine Commits mehr, die gefetcht wurden, die du aber noch nicht gesehen hast; git config --global push.useForceIfIncludes true stellt das wieder her.',
  autoFetchMinutes: 'Minuten zwischen zwei Fetches',
  autoFetchMinutesHelp: 'Mindestens 1. Ein Repository, dessen Fetch immer wieder fehlschlägt, wird immer seltener versucht.',
  logPageSize: 'Seitengröße des Logs',
  logPageSizeHelp: 'Wie viele Commits das Log auf einmal lädt; mindestens 100.',
  treeClick: 'Bei einfachem Klick im Branch-Baum',
  treeClickHelp:
    'Ein Doppelklick checkt den Branch in jedem Fall aus; das Kontextmenü hat sowohl „Zur Branch-Spitze springen“ als auch „Nur im Log anzeigen“.',
  treeClickJump: 'Zur Branch-Spitze springen',
  treeClickFilter: 'Log filtern',
  treeClickNone: 'Nichts tun',
  hiddenWorktreeDirs: 'Worktrees in diesen Ordnern ausblenden',
  hiddenWorktreeDirsHint: 'Einer pro Zeile.',
  hiddenWorktreeDirsHelp:
    'Nur in der Seitenleiste ausgeblendet; das Worktree-Panel listet sie weiterhin. Ein Pfad blendet diesen Ordner und alles darin aus; ein bloßer Name blendet jeden Ordner mit diesem Namen aus.',
  watchFiles: 'Dateien auf Änderungen überwachen',
  watchFilesHelp:
    'Aktualisiert sofort, wenn sich Dateien, Branches oder HEAD in einem Repository oder Worktree des Workspace auf dem Datenträger ändern. Aus: Das geöffnete Repository wird alle 4 Sekunden geprüft, solange Stashwick im Fokus ist, die anderen alle 30 Sekunden.',
  sectionLog: 'Log',
  logLabelsFirst: 'Branch-Labels vor der Commit-Nachricht anzeigen',
  logLabelsFirstHelp: 'Aus: Die Labels stehen hinter der Nachricht, sodass die Nachrichten bündig sind.',
  logCompactLabels: 'Nur das erste Label anzeigen',
  logCompactLabelsHelp:
    'Jeder Commit erhält ein Label: den ersten Branch oder Tag; die gestapelten Tag-Symbole davor zeigen, für wie viele es steht (wie in IntelliJ IDEA). Mit der Maus über das Label fahren, um alle zu sehen.',
  logTagLabels: 'Tag-Namen in den Log-Zeilen anzeigen',
  logTagLabelsHelp: 'Aus: Tags erscheinen nur in den Commit-Details und im Branch-Baum.',
  theme: 'Design',
  themeAuto: 'Wie System',
  themeDark: 'Dunkel',
  themeLight: 'Hell',
  syntaxColors: 'Syntaxfarben in Diffs',
  syntaxColorsHelp: 'Code nach seiner Sprache einfärben. Aus: reiner Text.',

  commandLine: 'Kommandozeile',
  installCli: 'Kommandozeilenwerkzeug installieren…',
  installingCli: 'Wird installiert…',
  installCliTitle: 'Kommandozeilenwerkzeug installieren',
  installCliNeedsAdmin:
    'In keinen Ordner deines PATH kann ohne Administratorpasswort geschrieben werden, daher wurde der Befehl als {path} gespeichert. Führe zum Abschluss Folgendes in einem Terminal aus:',
  copyCommand: 'Befehl kopieren',
  installCliDone:
    '{path} installiert. Führe „stashwick .“ in einem Terminal aus, um das Repository zu öffnen, in dem du dich befindest, oder „stashwick path/to/repo“.',
  installCliDoneNotOnPath:
    '{path} installiert. Führe „stashwick .“ in einem Terminal aus, um das Repository zu öffnen, in dem du dich befindest, oder „stashwick path/to/repo“. Wird der Befehl nicht gefunden, füge {dir} deinem PATH hinzu.',
  cliMacHint:
    'Fügt einen Befehl <code>stashwick</code> hinzu: <code>stashwick .</code> in einem Terminal öffnet das Repository, in dem du dich befindest, <code>stashwick path/to/repo</code> ein anderes. Installiere ihn erneut, nachdem du Stashwick verschoben hast.',
  cliAppImageHint:
    'Um Repositories mit <code>stashwick .</code> aus einem Terminal zu öffnen, füge diese Zeile deinem Shell-Profil hinzu (z. B. <code>~/.bashrc</code>):',
  cliLinuxHint:
    '<code>{name} .</code> in einem Terminal öffnet das Repository, in dem du dich befindest, <code>{name} path/to/repo</code> ein anderes.',
  cliWindowsRun: 'Um das Repository, in dem du dich befindest, aus PowerShell zu öffnen, führe Folgendes aus:',
  cliWindowsAddToPath: 'oder füge <code>{dir}</code> deinem PATH hinzu und führe <code>{name} .</code> aus',
} satisfies Translation<typeof en>
