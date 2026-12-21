import type en from '../en/store'
import type { Translation } from '../types'

export default {
  loadConfigFailed: 'Konfiguration konnte nicht geladen werden: {error}',
  copied: '{name} kopiert',
  copyFailed: '{name} konnte nicht kopiert werden',
  copyToast: 'Nachricht kopieren',
  toastCopied: 'Kopiert',
  copyToastFailed: 'Die Nachricht konnte nicht kopiert werden',
  notWatching: '{repo} wird nicht auf Änderungen überwacht, sondern alle paar Sekunden geprüft',
  opFailed: '{title} fehlgeschlagen:\n{error}',
  signInTitle: 'Anmelden',
  signInMessage: 'Git braucht eine Antwort, um fortzufahren:',
  signInSecret: 'Passwort, Token oder Passphrase',
  signInText: 'Antwort',
  signIn: 'Anmelden',
  signInHostTitle: 'Unbekannter Host',
  signInHostMessage:
    'Dies ist die erste Verbindung zu diesem Host. Prüfe seinen Fingerabdruck, bevor du dich verbindest: Einmal akzeptiert, wird er zu deinen bekannten Hosts hinzugefügt.',
  signInConnect: 'Verbinden',
  gitTooOld:
    'Stashwick braucht Git {min} oder neuer, verwendet wird Git {version}: Worktrees werden nicht aufgelistet. Installiere ein neueres Git oder wähle eines unter Einstellungen → Git-Programm.',
  reposAdded: { one: '{count} Repository zu {workspace} hinzugefügt', other: '{count} Repositories zu {workspace} hinzugefügt' },
  openRepoFailed: 'Das Repository konnte nicht geöffnet werden',
  repoAdded: '{repo} zu {workspace} hinzugefügt',
} satisfies Translation<typeof en>
