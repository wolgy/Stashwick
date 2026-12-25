import type en from '../en/app'
import type { Translation } from '../types'

export default {
  welcome: 'Füge über die Buttons links ein Repository hinzu, klone oder initialisiere eines, um loszulegen.',
  welcomeWorkspaces: 'Workspaces gruppieren zusammengehörige Repositories; du wechselst sie mit der Auswahl oben links.',
  shortcutsHint:
    '{mod}K Commit · {mod}Shift+K Push · {mod}T Pull · {mod}Shift+F / {mod}Shift+T alle abrufen / pullen · {mod}B Branches · {mod}L Log · {mod}F Log durchsuchen · {mod}1–9 Repo wechseln · F5 aktualisieren',

  worktreesTitle: 'Worktrees: auflisten, hinzufügen, öffnen und entfernen',
  branchesTitle: 'Branches ({shortcut})',
  showSidebar: 'Seitenleiste einblenden ({shortcut})',
  commitTab: 'Commit',
  logTab: 'Log',
  annotateTab: 'Annotieren: {name}',
  annotateTabTitle: '{path} annotieren',
  compareTab: 'Vergleichen: {a} ↔ {b}',
  compareTabTitle: '{a} ↔ {b} vergleichen',
  overviewTab: 'Übersicht',
  overviewTabTitle: 'Workspace-Übersicht: jedes Repository und jeder Worktree',
  review: 'Prüfen',
  reviewTitle:
    'Änderungen prüfen: dieser Checkout gegen seinen Basis-Branch seit der Merge-Base, einschließlich nicht committeter und untracked Dateien',
  finish: 'Abschließen…',
  finishTitle:
    'Worktree abschließen: den Branch dieses Worktrees per Merge, Squash oder Rebase in den Basis-Branch bringen, dann den Worktree entfernen und den Branch löschen',
  finishBranchTitle:
    'Branch abschließen: diesen Branch per Merge, Squash oder Rebase in den Basis-Branch bringen, dann zum Basis-Branch wechseln und diesen Branch löschen',
  fetch: 'Abrufen',
  fetchTitle: 'Alle Remotes abrufen',
  pull: 'Pull',
  pullTitle: 'Pull ({shortcut}) – Rechtsklick für Optionen',
  pullOptions: 'Pull mit Optionen…',
  push: 'Push',
  pushTitle: 'Push ({shortcut})',
  stash: 'Stashen',
  stashTitle: 'Änderungen stashen',
  stashes: 'Stashes…',
  stashesTitle: 'Stash-Liste',
  refreshTitle: 'Aktualisieren (F5)',
  settings: 'Einstellungen',

  mergeInProgress: 'Merge läuft',
  rebaseInProgress: 'Rebase läuft',
  cherryPickInProgress: 'Cherry-Pick läuft',
  revertInProgress: 'Revert läuft',
  conflictedFiles: { one: '{count} Datei mit Konflikten', other: '{count} Dateien mit Konflikten' },
  resolveConflicts: 'Konflikte auflösen…',

  ready: 'Bereit',
  cancelOpTitle: '{title} abbrechen',
  tracking: 'folgt {upstream}',
  trackingGone: 'folgt {upstream} (entfernt)',
  console: 'Konsole',
} satisfies Translation<typeof en>
