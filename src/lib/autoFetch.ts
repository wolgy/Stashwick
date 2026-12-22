// Auto fetch (Settings → Fetch automatically): the workspace's repositories are fetched now and then
// while the window has focus, so that ahead / behind counts and remote branches are current. It asks
// nothing and shows no progress; the backend makes it give way to the user's own operations
// (git::auto_fetch).
import { api } from './api'
import { app, logConsole, refreshAll, workspace } from './store.svelte'
import { fetchDue, type LastFetch } from './fetchDue'
import { t } from './i18n'
import { repoName } from './paths'

/** how often to look for repositories that are due */
const CHECK_MS = 30_000

/** the last fetch of each repository (main checkout), by the user or automatic, since the app started */
const fetches = new Map<string, LastFetch>()

/** The user fetched `path` (a repository or a worktree of it): its next auto fetch is a full interval away. */
export function noteFetched(path: string) {
  const main = app.summaries[path]?.main ?? path
  if (fetches.get(main)?.failures) delete app.bulkNotes[main]
  fetches.set(main, { at: Date.now(), failures: 0 })
}

/** An auto fetch of `path` failed. One failure is often just a network that isn't up yet (the computer
 *  woke up); from the second in a row the row gets the ⚠ of a failed fetch, and the Console the reason once. */
function noteFailed(path: string, message: string) {
  const failures = (fetches.get(path)?.failures ?? 0) + 1
  fetches.set(path, { at: Date.now(), failures })
  if (failures < 2) return
  app.bulkNotes[path] = { path, outcome: 'error', message }
  if (failures === 2) logConsole(t('actions.autoFetchFailed', { repo: repoName(path) }), message, false, path)
}

let running = false
async function autoFetch() {
  const { autoFetch: on, autoFetchMinutes } = app.config.settings
  if (!on || running || !app.ready || app.bulk || !document.hasFocus() || !navigator.onLine) return
  const paths = workspace().repos.filter((p) => fetchDue(fetches.get(p), autoFetchMinutes, Date.now()))
  if (!paths.length) return
  running = true
  try {
    const res = await api.autoFetch(paths)
    // skipped: it gave way to an operation, and stays due
    for (const r of res) {
      if (r.outcome === 'error') noteFailed(r.path, r.message)
      else if (r.outcome !== 'skipped') noteFetched(r.path)
    }
    // git says nothing about a repository without news
    if (res.some((r) => r.outcome === 'fetched' && r.message)) await refreshAll()
  } catch (e) {
    console.error('auto fetch:', e)
  } finally {
    running = false
  }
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
