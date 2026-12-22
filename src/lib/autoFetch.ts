// Auto fetch (Settings → Fetch automatically): the workspace's repositories are fetched now and then
// while the window has focus, so that ahead / behind counts and remote branches are current. It asks
// nothing and shows no progress; the backend makes it give way to the user's own operations
// (git::auto_fetch).
import { api } from './api'
import { app, logConsole, refreshSharing, workspace } from './store.svelte'
import { fetchDue, type LastFetch } from './fetchDue'
import { t } from './i18n'
import { repoName } from './paths'

/** how often to look for repositories that are due */
const CHECK_MS = 30_000
/** how many repositories are fetched at once */
const LIMIT = 4
/** the failure in a row that is shown: one alone is often a network that isn't up yet (the computer woke up) */
const SHOWN_FAILURE = 2

/** the last fetch of each repository (main checkout), by the user or automatic, since the app started */
const fetches = new Map<string, LastFetch>()

/** The user fetched `path` (a repository or a worktree of it): its next auto fetch is a full interval away. */
export function noteFetched(path: string) {
  const main = app.summaries[path]?.main ?? path
  // the note is an auto fetch's own; one of Pull All (diverged…) stays
  if ((fetches.get(main)?.failures ?? 0) >= SHOWN_FAILURE) delete app.bulkNotes[main]
  fetches.set(main, { at: Date.now(), failures: 0 })
}

/** An auto fetch of `path` failed: from SHOWN_FAILURE on its row gets the ⚠ of a failed fetch, and the Console the reason once. */
function noteFailed(path: string, message: string) {
  const failures = (fetches.get(path)?.failures ?? 0) + 1
  fetches.set(path, { at: Date.now(), failures })
  if (failures < SHOWN_FAILURE) return
  app.bulkNotes[path] = { path, outcome: 'error', message, fetched: false }
  if (failures === SHOWN_FAILURE) logConsole(t('actions.autoFetchFailed', { repo: repoName(path) }), message, false, path)
}

/** the repositories being fetched: a remote that hangs keeps only its own from being fetched again */
const running = new Set<string>()
/** Fetch the repositories that are due, as many as LIMIT allows; the next ones as each is done. */
function autoFetch() {
  const { autoFetch: on, autoFetchMinutes } = app.config.settings
  if (!on || !app.ready || app.bulk || !document.hasFocus() || !navigator.onLine) return
  const due = workspace().repos.filter((p) => !running.has(p) && fetchDue(fetches.get(p), autoFetchMinutes, Date.now()))
  for (const p of due.slice(0, LIMIT - running.size)) fetchOne(p)
}

async function fetchOne(path: string) {
  running.add(path)
  let next = true
  try {
    const r = await api.autoFetch(path)
    if (r.outcome === 'error') noteFailed(path, r.message)
    else if (r.outcome === 'skipped')
      next = false // it gave way to an operation: due again at the next check
    else noteFetched(path)
    // git says nothing about a repository without news
    if (r.fetched && r.message) refreshSharing(path)
  } catch (e) {
    next = false
    console.error('auto fetch:', e)
  } finally {
    running.delete(path)
  }
  if (next) autoFetch()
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
