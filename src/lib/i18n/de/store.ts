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
  reposAdded: { one: '{count} Repository zu {workspace} hinzugefügt', other: '{count} Repositories zu {workspace} hinzugefügt' },
  openRepoFailed: 'Das Repository konnte nicht geöffnet werden',
  repoAdded: '{repo} zu {workspace} hinzugefügt',
} satisfies Translation<typeof en>
