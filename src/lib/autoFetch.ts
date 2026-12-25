// Auto fetch (Settings → Fetch automatically): the workspace's repositories are fetched now and then
// while the window has focus, so that ahead / behind counts and remote branches are current. It asks
// nothing and shows no progress; the backend makes it give way to the user's own operations
// (git::auto_fetch).
import { api, type BulkResult } from './api'
import { app, logConsole, refreshFetched, workspace } from './store.svelte'
import { fetchDue, type LastFetch } from './fetchDue'
import { t } from './i18n'
import { repoName } from './paths'
import { repoConfigKey } from './repoConfig'

/** how often to look for repositories that are due */
const CHECK_MS = 30_000
/** how many repositories are fetched at once */
const LIMIT = 4
/** the failure in a row that is shown: one alone is often a network that isn't up yet (the computer woke up) */
const SHOWN_FAILURE = 2

/** the last fetch of each repository (by repoConfigKey: one for all its worktrees), by the user or automatic, since the app started */
const fetches = new Map<string, LastFetch>()
const recordFetch = (path: string, failures: number) => fetches.set(repoConfigKey(path), { at: Date.now(), failures })

/** `path` (a repository or a worktree of it) was fetched, by the user or automatically: its next auto fetch is a full interval away. */
export function noteFetched(path: string) {
  const key = repoConfigKey(path)
  // the notes of a fetch that failed are over; what a pull met after its fetch (diverged…) stays
  for (const [p, note] of Object.entries(app.bulkNotes)) if (!note.fetched && repoConfigKey(p) === key) delete app.bulkNotes[p]
  recordFetch(path, 0)
}

/** Auto fetch `r` failed: from SHOWN_FAILURE on its row gets the ⚠ of a failed fetch, and the Console the reason once. */
function noteFailed(r: BulkResult) {
  const path = r.path
  const failures = (fetches.get(repoConfigKey(path))?.failures ?? 0) + 1
  recordFetch(path, failures)
  if (failures < SHOWN_FAILURE) return
  app.bulkNotes[path] = r
  if (failures === SHOWN_FAILURE) logConsole(t('actions.autoFetchFailed', { repo: repoName(path) }), r.message, false, path)
}

/** the repositories being fetched: a remote that hangs keeps only its own from being fetched again */
const running = new Set<string>()
/** Fetch the repositories that are due, as many as LIMIT allows; the next ones as each is done. */
function autoFetch() {
  const { autoFetch: on, autoFetchMinutes } = app.config.settings
  if (!on || !app.ready || app.bulk || !document.hasFocus() || !navigator.onLine) return
  const due = workspace().repos.filter((p) => !running.has(p) && fetchDue(fetches.get(repoConfigKey(p)), autoFetchMinutes, Date.now()))
  for (const p of due.slice(0, LIMIT - running.size)) fetchOne(p)
}

async function fetchOne(path: string) {
  running.add(path)
  try {
    const r = await api.autoFetch(path)
    if (r.outcome === 'skipped') return // it gave way to an operation: due again at the next check
    if (r.outcome === 'error') noteFailed(r)
    else if (r.fetched) noteFetched(path)
    else recordFetch(path, 0) // no remote: nothing was fetched, so what Pull All noted stays
    // git says nothing about a repository without news; one that failed may have fetched its other remotes
    if (r.message) refreshFetched(path)
  } catch (e) {
    return console.error('auto fetch:', e)
  } finally {
    running.delete(path)
  }
  autoFetch()
}

/** Auto fetch while the window has focus, and right when it gets it back. Returns the function that stops it. */
export function startAutoFetch(): () => void {
  const timer = setInterval(autoFetch, CHECK_MS)
  window.addEventListener('focus', autoFetch)
  return () => {
    clearInterval(timer)
    window.removeEventListener('focus', autoFetch)
  }
}
