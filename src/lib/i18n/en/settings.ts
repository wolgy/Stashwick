import type { Area } from '../types'

/** The Settings panel (src/components/SettingsPanel.svelte). */
export default {
  language: 'Language',
  languageAuto: 'Follow system',

  title: 'Settings',
  saved: 'Settings saved',
  /** section titles of the panel */
  sectionAppearance: 'Appearance',
  sectionGit: 'Git',
  sectionEditor: 'Editor and terminal',
  sectionRepositories: 'Repositories',
  gitExecutable: 'Git executable',
  gitExecutableHint: 'Leave empty to use “git” from the PATH.',
  editorCommand: 'Editor command',
  editorCommandHint: 'The file paths are added to the end of this command.',
  editorExamples:
    'e.g. <code>zed</code>, <code>code</code>, <code>subl</code>, <code>idea</code>; quote a path with spaces: <code>"C:\\Program Files\\…\\subl.exe"</code>',
  /** before buttons naming the editors installed (Zed, VS Code, IntelliJ IDEA…); a click fills in the editor command */
  editorsFound: 'Found on this computer:',
  /** tooltip of such a button; {command}: the editor command it fills in */
  useEditorTip: 'Use {command}',
  /** button after the first three editor buttons: shows the others; its tooltip lists them */
  moreEditors: { one: '+{count} more', other: '+{count} more' },
  /** button that folds the editor buttons back to three */
  fewerEditors: 'Show fewer',
  /** below the editor buttons: how they were found, and that this stays on the computer */
  editorsFoundNote: 'Found in this computer’s list of installed apps and in PATH; nothing is sent anywhere.',
  findEditors: 'Find installed editors',
  findEditorsHelp:
    'Show a button for each editor installed on this computer, to fill in the editor command. Off: Stashwick doesn’t look for editors.',
  /** tooltip of the Browse… button beside the editor command */
  browseEditorTip: 'Pick the editor’s program (on macOS its app)',
  /** title of the file dialog that Browse… opens */
  chooseEditor: 'Choose the editor',
  /** the terminal setting: a list of terminal apps; Open in Terminal opens the chosen one */
  terminal: 'Terminal',
  /** list entry; {name}: the system's terminal app (Terminal, Windows Terminal, GNOME Terminal…) */
  terminalSystem: 'System default ({name})',
  /** list entry when no terminal app was found on this computer */
  terminalSystemNone: 'System default (none found)',
  /** list entry: a command typed in below the list */
  terminalCustom: 'Custom command',
  terminalHelp: 'The terminal app that Open in Terminal (on a repository or worktree in the sidebar) opens in that folder.',
  /** below the custom terminal command; {dir} is shown as it is: the user types it into the command */
  terminalCommandHint:
    'The folder is added to the end of this command, or goes where <code>{dir}</code> is: e.g. <code>wezterm start --cwd</code>, <code>foot --working-directory={dir}</code>. On macOS <code>open -na AppName --args …</code> finds an app wherever it is installed.',
  pullStrategy: 'Pull strategy',
  /** pull strategy option: git pull merges */
  pullMerge: 'Merge',
  /** pull strategy option: git pull --rebase */
  pullRebase: 'Rebase',
  /** below "Pull strategy" */
  pullStrategyHelp: 'How Pull combines the remote branch’s new commits with yours.',
  /** switch: fetch in the background; the git commands in its help stay as they are */
  autoFetch: 'Fetch automatically',
  autoFetchHelp:
    'Fetch the workspace’s repositories regularly while Stashwick is focused, so that the ahead and behind counts are current. It never asks you to sign in and stops when you start an operation. In a terminal, a plain git push --force-with-lease no longer protects commits that were fetched but that you haven’t looked at; git config --global push.useForceIfIncludes true restores that.',
  /** number field below the switch, shown while it is on */
  autoFetchMinutes: 'Minutes between fetches',
  autoFetchMinutesHelp: 'At least 1. A repository whose fetch keeps failing is tried less and less often.',
  logPageSize: 'Log page size',
  logPageSizeHelp: 'How many commits the Log loads at a time; at least 100.',
  /** what a single click on a branch or tag in the Log's branch tree does */
  treeClick: 'On single click in the branch tree',
  treeClickHelp: 'Double-click checks the branch out either way; right-click has both Jump to Branch Head and Show in Log Only.',
  /** scroll the full Log to the commit the branch points to and select it */
  treeClickJump: 'Jump to the branch head',
  treeClickFilter: 'Filter the Log',
  treeClickNone: 'Do nothing',
  hiddenWorktreeDirs: 'Hide worktrees in these folders',
  hiddenWorktreeDirsHint: 'One per line.',
  hiddenWorktreeDirsHelp:
    'Hidden from the sidebar only; the Worktrees panel still lists them. A path hides that folder and everything in it; a bare name hides any folder with that name.',
  watchFiles: 'Watch files for changes',
  watchFilesHelp:
    'Refresh as soon as files, branches or HEAD change on disk in any repository or worktree of the workspace. Off: check the open repository every 4 seconds while Stashwick is focused and the others every 30 seconds.',
  /** section of the Log's options */
  sectionLog: 'Log',
  logLabelsFirst: 'Show branch labels before the commit message',
  logLabelsFirstHelp: 'Off: the labels follow the message, so the messages line up.',
  logCompactLabels: 'Show only the first label',
  /** “main +2”: keep the example as it is */
  logCompactLabelsHelp:
    'Each commit gets one label: the first branch or tag, with the stacked tag icons in front of it showing how many it stands for (as IntelliJ IDEA). Hover the label to see them all.',
  logTagLabels: 'Show tag names in the Log rows',
  logTagLabelsHelp: 'Off: tags show in the commit details and the branch tree only.',
  theme: 'Theme',
  themeAuto: 'Follow system',
  themeDark: 'Dark',
  themeLight: 'Light',
  syntaxColors: 'Syntax colours in diffs',
  syntaxColorsHelp: 'Colour the code by its language. Off: plain text.',

  // ───── command line tool ─────
  commandLine: 'Command line',
  installCli: 'Install Command Line Tool…',
  installingCli: 'Installing…',
  installCliTitle: 'Install Command Line Tool',
  /** {path} is where the command was saved; the command to run is shown below the message */
  installCliNeedsAdmin:
    'No folder on your PATH can be written to without an administrator password, so the command was saved as {path}. To finish, run this in a terminal:',
  copyCommand: 'Copy Command',
  /** {path} is the installed command; the folder it is in is on the PATH */
  installCliDone: 'Installed {path}. Run “stashwick .” in a terminal to open the repository you are in, or “stashwick path/to/repo”.',
  /** {path} is the installed command, {dir} its folder, which may not be on the PATH */
  installCliDoneNotOnPath:
    'Installed {path}. Run “stashwick .” in a terminal to open the repository you are in, or “stashwick path/to/repo”. If the command is not found, add {dir} to your PATH.',
  cliMacHint:
    'Adds a <code>stashwick</code> command: <code>stashwick .</code> in a terminal opens the repository you are in, <code>stashwick path/to/repo</code> another one. Install it again after moving Stashwick.',
  /** followed by the line to add, shown on its own */
  cliAppImageHint:
    'To open repositories with <code>stashwick .</code> from a terminal, add this line to your shell profile (e.g. <code>~/.bashrc</code>):',
  /** {name} is the command's name (stashwick) */
  cliLinuxHint: '<code>{name} .</code> in a terminal opens the repository you are in, <code>{name} path/to/repo</code> another one.',
  /** followed by the PowerShell command, shown on its own */
  cliWindowsRun: 'To open the repository you are in from PowerShell, run',
  /** after cliWindowsRun and the command; {dir}: Stashwick's folder, {name}: the command's name (stashwick) */
  cliWindowsAddToPath: 'or add <code>{dir}</code> to your PATH and run <code>{name} .</code>',
} satisfies Area
